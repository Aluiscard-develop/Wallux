//! Opciones de Wallux (`nucleo::opciones`) puestas en marcha: las de reproducción y los FPS van al
//! fondo «Wallux» de Plasma; calidad y avanzado, a `opciones.toml` (lo lee `wallux-render`).
//! Algunas tocan servicios de systemd del usuario: la prioridad del renderizador y el entorno de
//! los fondos web en plasmashell. Esas van en archivos propios (`*.service.d/wallux-*.conf`) que
//! se borran al volver a lo de fábrica, así que todo se puede deshacer.

use std::path::{Path, PathBuf};
use std::process::Command;

use kde::{Plasma, Shell};
use nucleo::opciones::{self, Donde, Opcion, Opciones, Prioridad};
use nucleo::rutas::Rutas;
use nucleo::{Error, Resultado};
use serde_json::{Map, Value, json};

/// Una opción con su valor de ahora.
#[derive(Debug, Clone)]
pub struct Fila {
    pub opcion: Opcion,
    pub valor: Value,
}

/// Todas las opciones con su valor. Las de Plasma salen de la pantalla pedida (o de la primera con
/// el fondo «Wallux»); si ninguna lo usa, lo de fábrica y `en_plasma` es `false`.
pub fn leer<S: Shell>(
    rutas: &Rutas,
    plasma: &Plasma<S>,
    pantalla: Option<i32>,
) -> Resultado<(Vec<Fila>, bool)> {
    let archivo = Opciones::leer(&opciones::ruta(rutas))?.valores();
    let pantallas = plasma.leer_claves(&opciones::claves_plasma())?;
    let elegida = pantallas
        .iter()
        .find(|(p, _)| pantalla.is_none_or(|n| n == *p))
        .map(|(_, v)| v.clone());
    let en_plasma = elegida.is_some();
    let de_plasma = opciones::desde_plasma(&elegida.unwrap_or_default());
    let filas = opciones::catalogo()
        .into_iter()
        .map(|o| {
            let clave = &o.propiedad.clave;
            let valor = match o.donde {
                Donde::Plasma(_) => de_plasma.get(clave).cloned(),
                Donde::Wallux => archivo.get(clave).cloned(),
            }
            .unwrap_or_else(|| o.propiedad.original.clone());
            Fila { opcion: o, valor }
        })
        .collect();
    Ok((filas, en_plasma))
}

/// Valores por clave de opción, para las condiciones (`ajustes_fondo::visible`).
pub fn valores(filas: &[Fila]) -> Map<String, Value> {
    filas
        .iter()
        .map(|f| (f.opcion.propiedad.clave.clone(), f.valor.clone()))
        .collect()
}

/// Cambia una opción. Devuelve qué pasó, para enseñarlo.
pub fn cambiar<S: Shell>(
    rutas: &Rutas,
    plasma: &Plasma<S>,
    pantalla: Option<i32>,
    clave: &str,
    texto: &str,
) -> Resultado<String> {
    let (o, valor) = opciones::interpretar_opcion(clave, texto)?;
    match o.donde {
        Donde::Plasma(k) => {
            let n = plasma.escribir_claves(pantalla, &Map::from_iter([(k.to_owned(), valor)]))?;
            Ok(format!(
                "«{}» cambiado en {n} pantalla(s).",
                o.propiedad.texto
            ))
        }
        Donde::Wallux => cambiar_en_archivo(rutas, plasma, &o, valor),
    }
}

fn cambiar_en_archivo<S: Shell>(
    rutas: &Rutas,
    plasma: &Plasma<S>,
    o: &Opcion,
    valor: Value,
) -> Resultado<String> {
    let ruta = opciones::ruta(rutas);
    let antes = Opciones::leer(&ruta).unwrap_or_default();
    let mut nuevas = antes.clone();
    let fps = nuevas.poner(&o.propiedad.clave, valor)?;
    nuevas.guardar(&ruta)?;
    let mut hecho = vec![format!("«{}» cambiado.", o.propiedad.texto)];
    if let Some(fps) = fps {
        match plasma.escribir_claves(None, &Map::from_iter([("Fps".to_owned(), json!(fps))])) {
            Ok(_) => hecho.push(format!("FPS a {fps} en todas las pantallas.")),
            Err(e) => hecho.push(format!("Los FPS no se cambiaron: {e}")),
        }
    }
    hecho.extend(servicios(rutas, &antes, &nuevas)?);
    Ok(hecho.join(" "))
}

/// Lo que cambia en systemd si cambiaron la prioridad o lo de los fondos web.
fn servicios(rutas: &Rutas, antes: &Opciones, nuevas: &Opciones) -> Resultado<Vec<String>> {
    let mut hecho = Vec::new();
    if antes.prioridad != nuevas.prioridad {
        prioridad(&rutas.config_usuario, nuevas.prioridad)?;
        recargar_systemd();
        hecho.push(if reiniciar("wallux-render.service") {
            "wallux-render reiniciado con la prioridad nueva.".to_owned()
        } else {
            "Valdrá cuando arranque wallux-render.".to_owned()
        });
    }
    if antes.devtools != nuevas.devtools || antes.chromium != nuevas.chromium {
        web(&rutas.config_usuario, nuevas.devtools, &nuevas.chromium)?;
        recargar_systemd();
        hecho.push(
            "Vale al reiniciar Plasma: systemctl --user restart plasma-plasmashell".to_owned(),
        );
    }
    Ok(hecho)
}

/// Todo como venía: las claves de Plasma, `opciones.toml` y los archivos de systemd.
pub fn de_fabrica<S: Shell>(rutas: &Rutas, plasma: &Plasma<S>) -> Resultado<String> {
    let ruta = opciones::ruta(rutas);
    let antes = Opciones::leer(&ruta).unwrap_or_default();
    let mut hecho = Vec::new();
    match plasma.escribir_claves(None, &opciones::plasma_de_fabrica()) {
        Ok(n) => hecho.push(format!(
            "Reproducción y FPS como venían en {n} pantalla(s)."
        )),
        Err(e) => hecho.push(format!("Reproducción sin tocar: {e}")),
    }
    if ruta.exists() {
        std::fs::remove_file(&ruta).map_err(|e| Error::io(&ruta, &e))?;
    }
    hecho.push("Calidad y avanzado como venían.".into());
    hecho.extend(servicios(rutas, &antes, &Opciones::default())?);
    Ok(hecho.join(" "))
}

fn drop_in(config_usuario: &Path, servicio: &str, nombre: &str) -> PathBuf {
    config_usuario
        .join("systemd/user")
        .join(format!("{servicio}.d"))
        .join(nombre)
}

/// Escribe (o borra, si no hay contenido) un archivo de systemd propio.
fn escribir_o_borrar(ruta: &Path, contenido: Option<String>) -> Resultado<()> {
    match contenido {
        Some(texto) => nucleo::escribir_atomico(ruta, texto.as_bytes()),
        None if ruta.exists() => {
            std::fs::remove_file(ruta).map_err(|e| Error::io(ruta, &e))?;
            // La carpeta `*.service.d` era nuestra si quedó vacía.
            if let Some(carpeta) = ruta.parent() {
                let _ = std::fs::remove_dir(carpeta);
            }
            Ok(())
        }
        None => Ok(()),
    }
}

/// `Nice=` del renderizador; «normal» quita el archivo.
pub fn prioridad(config_usuario: &Path, p: Prioridad) -> Resultado<()> {
    let ruta = drop_in(
        config_usuario,
        "wallux-render.service",
        "wallux-prioridad.conf",
    );
    let contenido = (p != Prioridad::Normal).then(|| {
        format!(
            "# Lo escribe Wallux (Ajustes → Avanzado → Prioridad del renderizador).\n\
             [Service]\nNice={}\n",
            p.nice()
        )
    });
    escribir_o_borrar(&ruta, contenido)
}

/// Un valor para `Environment="…"` de systemd: comillas, barras y `%` escapados.
fn entre_comillas(texto: &str) -> String {
    texto
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
}

/// Entorno de plasmashell para los fondos web: inspector de Chromium y sus opciones.
pub fn web(config_usuario: &Path, devtools: bool, chromium: &str) -> Resultado<()> {
    if chromium.contains(['\n', '\r']) {
        return Err(Error::usuario(
            "las opciones de Chromium van en una sola línea",
        ));
    }
    let ruta = drop_in(
        config_usuario,
        "plasma-plasmashell.service",
        "wallux-web.conf",
    );
    let mut lineas = Vec::new();
    if devtools {
        lineas.push("Environment=QTWEBENGINE_REMOTE_DEBUGGING=9222".to_owned());
    }
    let chromium = chromium.trim();
    if !chromium.is_empty() {
        lineas.push(format!(
            "Environment=\"QTWEBENGINE_CHROMIUM_FLAGS={}\"",
            entre_comillas(chromium)
        ));
    }
    let contenido = (!lineas.is_empty()).then(|| {
        format!(
            "# Lo escribe Wallux (Ajustes → Avanzado, fondos web).\n[Service]\n{}\n",
            lineas.join("\n")
        )
    });
    escribir_o_borrar(&ruta, contenido)
}

fn recargar_systemd() {
    let _ = Command::new("systemctl")
        .args(["--user", "daemon-reload"])
        .status();
}

/// Reinicia el servicio si está en marcha. `false` si no lo estaba o falló.
fn reiniciar(servicio: &str) -> bool {
    Command::new("systemctl")
        .args(["--user", "try-restart", servicio])
        .status()
        .is_ok_and(|s| s.success())
        && Command::new("systemctl")
            .args(["--user", "is-active", "--quiet", servicio])
            .status()
            .is_ok_and(|s| s.success())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Dir(PathBuf);
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn prioridad_y_web_se_escriben_y_se_borran() {
        let d = Dir(std::env::temp_dir().join(format!("wallux-servicios-{}", std::process::id())));
        prioridad(&d.0, Prioridad::Baja).unwrap();
        let ruta =
            d.0.join("systemd/user/wallux-render.service.d/wallux-prioridad.conf");
        assert!(std::fs::read_to_string(&ruta).unwrap().contains("Nice=10"));
        prioridad(&d.0, Prioridad::Normal).unwrap();
        assert!(!ruta.exists() && !ruta.parent().unwrap().exists());

        web(&d.0, true, r#"--a="b c" 50%"#).unwrap();
        let ruta =
            d.0.join("systemd/user/plasma-plasmashell.service.d/wallux-web.conf");
        let texto = std::fs::read_to_string(&ruta).unwrap();
        assert!(texto.contains("QTWEBENGINE_REMOTE_DEBUGGING=9222"));
        assert!(texto.contains(r#"Environment="QTWEBENGINE_CHROMIUM_FLAGS=--a=\"b c\" 50%%""#));
        assert!(web(&d.0, false, "a\nb").is_err());
        web(&d.0, false, "  ").unwrap();
        assert!(!ruta.exists());
    }
}
