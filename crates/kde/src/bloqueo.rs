//! Fondo de la pantalla de bloqueo (ADR 0005). Qué claves se ponen lo decide `nucleo::bloqueo`;
//! aquí se leen y escriben en `kscreenlockerrc` con `kreadconfig6` y `kwriteconfig6`, y se guarda el
//! respaldo antes del primer cambio. El greeter lee el archivo cada vez que se bloquea.

use std::path::Path;
use std::process::Command;

use nucleo::bloqueo::{self, Clave, Pantalla, RespaldoBloqueo};
use nucleo::we::Fondo;
use nucleo::{Error, Resultado};

/// Lo que Wallux necesita de `kscreenlockerrc`. Las pruebas usan un doble.
pub trait Bloqueo {
    /// Valor de la clave; `None` si no está o está vacía.
    fn leer(&self, clave: &Clave) -> Resultado<Option<String>>;
    /// Escribe `clave.valor`, o borra la clave si es `None`.
    fn escribir(&self, clave: &Clave) -> Resultado<()>;
}

/// Para compartir un mismo `kscreenlockerrc` (o su doble) entre la ventana y su servicio local.
impl<T: Bloqueo + ?Sized> Bloqueo for std::sync::Arc<T> {
    fn leer(&self, clave: &Clave) -> Resultado<Option<String>> {
        (**self).leer(clave)
    }
    fn escribir(&self, clave: &Clave) -> Resultado<()> {
        (**self).escribir(clave)
    }
}

/// Deja de cambiar con el escritorio, sin tocar lo que hay puesto. `Ok(false)` si no era de Wallux.
pub fn dejar_de_seguir(respaldo: &Path) -> Resultado<bool> {
    let Some(mut r) = RespaldoBloqueo::leer(respaldo)? else {
        return Ok(false);
    };
    r.sigue = false;
    r.por_pantalla = false;
    r.guardar(respaldo)?;
    Ok(true)
}

/// El escritorio de verdad.
#[derive(Debug, Clone, Copy, Default)]
pub struct BloqueoKde;

const ARCHIVO: &str = "kscreenlockerrc";

fn orden(programa: &str, clave: &Clave) -> Command {
    let mut c = Command::new(programa);
    c.args(["--file", ARCHIVO]);
    for g in &clave.grupos {
        c.args(["--group", g]);
    }
    c.args(["--key", clave.clave]);
    c
}

fn correr(mut c: Command, programa: &str) -> Resultado<String> {
    let salida = c
        .output()
        .map_err(|e| Error::sistema(format!("no se pudo ejecutar {programa}: {e}")))?;
    if !salida.status.success() {
        return Err(Error::sistema(format!(
            "{programa} falló: {}",
            String::from_utf8_lossy(&salida.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&salida.stdout).into_owned())
}

impl Bloqueo for BloqueoKde {
    fn leer(&self, clave: &Clave) -> Resultado<Option<String>> {
        let texto = correr(orden("kreadconfig6", clave), "kreadconfig6")?;
        let texto = texto.trim_end_matches('\n');
        Ok((!texto.is_empty()).then(|| texto.to_owned()))
    }

    fn escribir(&self, clave: &Clave) -> Resultado<()> {
        let mut c = orden("kwriteconfig6", clave);
        match &clave.valor {
            Some(v) => c.arg(v),
            None => c.arg("--delete"),
        };
        correr(c, "kwriteconfig6").map(drop)
    }
}

/// Pone `fondo` en la pantalla de bloqueo. `sigue`: si a partir de ahora cambia con el escritorio
/// (`None` lo deja como estaba). Antes del primer cambio guarda lo que había.
pub fn poner(
    b: &dyn Bloqueo,
    respaldo: &Path,
    fondo: &Fondo,
    sigue: Option<bool>,
) -> Resultado<()> {
    let claves = bloqueo::claves_para(fondo, &crate::fuente_para(fondo))?;
    let mut r = respaldo_o_nuevo(b, respaldo)?;
    if let Some(s) = sigue {
        r.sigue = s;
    }
    r.por_pantalla = false;
    r.fijos.clear();
    r.guardar(respaldo)?;
    claves.iter().try_for_each(|c| b.escribir(c))
}

/// El respaldo que hay o, antes del primer cambio, lo que hay ahora en la pantalla de bloqueo.
fn respaldo_o_nuevo(b: &dyn Bloqueo, respaldo: &Path) -> Resultado<RespaldoBloqueo> {
    if let Some(r) = RespaldoBloqueo::leer(respaldo)? {
        return Ok(r);
    }
    let [plugin, imagen, vista] = bloqueo::respaldadas();
    Ok(RespaldoBloqueo {
        plugin: b.leer(&plugin)?,
        imagen: b.leer(&imagen)?,
        vista: b.leer(&vista)?,
        sigue: false,
        por_pantalla: false,
        fijos: Vec::new(),
    })
}

/// Fija (`Some`) o suelta (`None`) el fondo de bloqueo de una pantalla y pasa a «cada pantalla
/// con su fondo». No escribe en `kscreenlockerrc`: luego hay que llamar a [`poner_por_pantalla`]
/// con la lista que ya lleva los fijos.
pub fn fijar(
    b: &dyn Bloqueo,
    respaldo: &Path,
    pantalla: i32,
    fondo: Option<&str>,
) -> Resultado<()> {
    let mut r = respaldo_o_nuevo(b, respaldo)?;
    r.fijar(pantalla, fondo.map(str::to_owned));
    r.sigue = false;
    r.por_pantalla = true;
    r.guardar(respaldo)
}

/// Los fondos fijos de cada pantalla (vacío si no hay respaldo o no va por pantalla).
pub fn fijos(respaldo: &Path) -> Vec<bloqueo::FijoBloqueo> {
    RespaldoBloqueo::leer(respaldo)
        .ok()
        .flatten()
        .filter(|r| r.por_pantalla)
        .map(|r| r.fijos)
        .unwrap_or_default()
}

/// `WallpaperSource` del fondo «Wallux» para la pantalla de bloqueo: el vídeo tal cual; escena y
/// web, su vista previa como imagen.
pub fn fuente_de_bloqueo(fondo: &Fondo) -> Resultado<String> {
    if fondo.tipo == nucleo::we::Tipo::Video {
        return Ok(crate::fuente_para(fondo));
    }
    let vista = fondo.vista_previa.as_ref().ok_or_else(|| {
        Error::usuario(format!(
            "«{}» no trae vista previa: en la pantalla de bloqueo solo van vídeos o fondos con \
             vista previa",
            fondo.titulo
        ))
    })?;
    Ok(format!(
        "file://{}+imagen",
        crate::codificar_ruta(&vista.to_string_lossy())
    ))
}

/// Pone en cada pantalla de bloqueo el fondo de su pantalla. Las que no pueden (sin vista previa)
/// se saltan y vuelven como avisos; el greeter les da el de la primera.
pub fn poner_por_pantalla(
    b: &dyn Bloqueo,
    respaldo: &Path,
    pantallas: &[(Pantalla, Fondo)],
) -> Resultado<Vec<String>> {
    let mut avisos = Vec::new();
    let mut lista = Vec::with_capacity(pantallas.len());
    for (p, fondo) in pantallas {
        match fuente_de_bloqueo(fondo) {
            Ok(fuente) => {
                let mut p = p.clone();
                p.fuente = fuente;
                lista.push(p);
            }
            Err(e) => avisos.push(format!("pantalla {}: {e}", p.numero)),
        }
    }
    let claves = bloqueo::claves_por_pantalla(&lista)?;
    let mut r = respaldo_o_nuevo(b, respaldo)?;
    r.sigue = false;
    r.por_pantalla = true;
    r.guardar(respaldo)?;
    claves.iter().try_for_each(|c| b.escribir(c))?;
    Ok(avisos)
}

/// Si la pantalla de bloqueo lleva el fondo de cada pantalla, lo pone al día. `Ok(None)` si no.
pub fn seguir_pantallas(
    b: &dyn Bloqueo,
    respaldo: &Path,
    pantallas: &[(Pantalla, Fondo)],
) -> Resultado<Option<Vec<String>>> {
    match RespaldoBloqueo::leer(respaldo)? {
        Some(r) if r.por_pantalla => poner_por_pantalla(b, respaldo, pantallas).map(Some),
        _ => Ok(None),
    }
}

/// Si la pantalla de bloqueo lleva el fondo de cada pantalla (`--por-pantalla`).
pub fn por_pantalla(respaldo: &Path) -> bool {
    RespaldoBloqueo::leer(respaldo).is_ok_and(|r| r.is_some_and(|r| r.por_pantalla))
}

/// Si la pantalla de bloqueo sigue al escritorio, le pone `fondo`. `Ok(false)` si no sigue.
pub fn seguir(b: &dyn Bloqueo, respaldo: &Path, fondo: &Fondo) -> Resultado<bool> {
    match RespaldoBloqueo::leer(respaldo)? {
        Some(r) if r.sigue => poner(b, respaldo, fondo, None).map(|()| true),
        _ => Ok(false),
    }
}

/// Devuelve lo que había antes de Wallux. `Ok(false)` si no había nada que devolver.
pub fn quitar(b: &dyn Bloqueo, respaldo: &Path) -> Resultado<bool> {
    let Some(r) = RespaldoBloqueo::leer(respaldo)? else {
        return Ok(false);
    };
    bloqueo::claves_para_quitar(&r)
        .iter()
        .try_for_each(|c| b.escribir(c))?;
    RespaldoBloqueo::borrar(respaldo)?;
    Ok(true)
}

/// Qué hay en la pantalla de bloqueo: el plugin y, si es de Wallux, si sigue al escritorio.
pub fn describir(b: &dyn Bloqueo, respaldo: &Path) -> Resultado<(Option<String>, Option<bool>)> {
    let [plugin, ..] = bloqueo::respaldadas();
    let r = RespaldoBloqueo::leer(respaldo)?;
    Ok((b.leer(&plugin)?, r.map(|r| r.sigue)))
}

#[cfg(test)]
mod pruebas {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use nucleo::we::Tipo;

    use super::*;

    /// `kscreenlockerrc` en memoria: «grupos/clave» → valor.
    #[derive(Default)]
    struct Doble(RefCell<BTreeMap<String, String>>);

    fn ruta(c: &Clave) -> String {
        format!("{}/{}", c.grupos.join("/"), c.clave)
    }

    impl Bloqueo for Doble {
        fn leer(&self, clave: &Clave) -> Resultado<Option<String>> {
            Ok(self.0.borrow().get(&ruta(clave)).cloned())
        }
        fn escribir(&self, clave: &Clave) -> Resultado<()> {
            let mut m = self.0.borrow_mut();
            match &clave.valor {
                Some(v) => m.insert(ruta(clave), v.clone()),
                None => m.remove(&ruta(clave)),
            };
            Ok(())
        }
    }

    fn fondo(tipo: Tipo) -> Fondo {
        Fondo {
            id: "7".into(),
            titulo: "Siete".into(),
            tipo,
            carpeta: PathBuf::from("/w/7"),
            archivo: "v.mp4".into(),
            vista_previa: Some(PathBuf::from("/w/7/preview.gif")),
            etiquetas: Vec::new(),
        }
    }

    const PLUGIN: &str = "Greeter/WallpaperPlugin";
    const IMAGEN: &str = "Greeter/Wallpaper/org.kde.image/General/Image";

    #[test]
    fn poner_respalda_una_vez_y_quitar_lo_deja_como_estaba() {
        let dir = tempfile::tempdir().unwrap();
        let respaldo = dir.path().join("bloqueo.toml");
        let d = Doble::default();
        d.0.borrow_mut()
            .insert(IMAGEN.into(), "file:///mio.png".into());
        let antes = d.0.borrow().clone();

        poner(&d, &respaldo, &fondo(Tipo::Video), Some(true)).unwrap();
        assert_eq!(
            d.0.borrow().get(PLUGIN).map(String::as_str),
            Some(bloqueo::PLUGIN_WALLUX)
        );
        poner(&d, &respaldo, &fondo(Tipo::Scene), None).unwrap();
        assert_eq!(
            d.0.borrow().get(IMAGEN).map(String::as_str),
            Some("file:///w/7/preview.gif")
        );
        let r = RespaldoBloqueo::leer(&respaldo).unwrap().unwrap();
        assert_eq!(
            r.imagen.as_deref(),
            Some("file:///mio.png"),
            "el de antes del primero"
        );
        assert!(r.sigue, "None no cambia si sigue");

        assert!(quitar(&d, &respaldo).unwrap());
        assert_eq!(*d.0.borrow(), antes);
        assert!(!quitar(&d, &respaldo).unwrap());
    }

    #[test]
    fn cada_pantalla_con_su_fondo_y_quitar_lo_deja_como_estaba() {
        let dir = tempfile::tempdir().unwrap();
        let respaldo = dir.path().join("bloqueo.toml");
        let d = Doble::default();
        d.0.borrow_mut()
            .insert(IMAGEN.into(), "file:///mio.png".into());
        let antes = d.0.borrow().clone();
        let mut sin_vista = fondo(Tipo::Web);
        sin_vista.vista_previa = None;
        let pantallas = [
            (
                Pantalla::nueva(0, Some("DP-1".into()), Some((0, 0)), Some((1920, 1080))),
                fondo(Tipo::Video),
            ),
            (
                Pantalla::nueva(1, Some("DP-2".into()), Some((1920, 0)), Some((1080, 1920))),
                fondo(Tipo::Scene),
            ),
            (Pantalla::nueva(2, None, None, None), sin_vista),
        ];
        assert_eq!(seguir_pantallas(&d, &respaldo, &pantallas).unwrap(), None);
        assert!(d.0.borrow().get(PLUGIN).is_none(), "sin pedirlo no se toca");

        let avisos = poner_por_pantalla(&d, &respaldo, &pantallas).unwrap();
        assert_eq!(avisos.len(), 1, "la web sin vista previa se salta");
        assert!(por_pantalla(&respaldo));
        let lista =
            d.0.borrow()
                .get("Greeter/Wallpaper/com.github.aluiscard.wallux/General/PorPantalla")
                .cloned()
                .unwrap();
        assert!(lista.contains("v.mp4+video") && lista.contains("preview.gif+imagen"));
        assert!(
            !seguir(&d, &respaldo, &fondo(Tipo::Scene)).unwrap(),
            "no es «igual»"
        );
        assert!(
            seguir_pantallas(&d, &respaldo, &pantallas)
                .unwrap()
                .is_some()
        );

        // Volver a un solo fondo deja de seguir a cada pantalla.
        poner(&d, &respaldo, &fondo(Tipo::Video), None).unwrap();
        assert!(!por_pantalla(&respaldo));
        assert!(quitar(&d, &respaldo).unwrap());
        assert_eq!(*d.0.borrow(), antes);
    }

    #[test]
    fn seguir_solo_si_se_pidio() {
        let dir = tempfile::tempdir().unwrap();
        let respaldo = dir.path().join("bloqueo.toml");
        let d = Doble::default();
        assert!(!seguir(&d, &respaldo, &fondo(Tipo::Video)).unwrap());
        assert!(d.0.borrow().is_empty(), "sin respaldo no se toca nada");

        poner(&d, &respaldo, &fondo(Tipo::Video), Some(false)).unwrap();
        assert!(!seguir(&d, &respaldo, &fondo(Tipo::Scene)).unwrap());
        assert_eq!(
            d.0.borrow().get(PLUGIN).map(String::as_str),
            Some(bloqueo::PLUGIN_WALLUX)
        );

        poner(&d, &respaldo, &fondo(Tipo::Video), Some(true)).unwrap();
        assert!(seguir(&d, &respaldo, &fondo(Tipo::Scene)).unwrap());
        assert_eq!(
            d.0.borrow().get(PLUGIN).map(String::as_str),
            Some(bloqueo::PLUGIN_IMAGEN)
        );
        assert_eq!(
            describir(&d, &respaldo).unwrap(),
            (Some(bloqueo::PLUGIN_IMAGEN.into()), Some(true))
        );
        assert!(dejar_de_seguir(&respaldo).unwrap());
        assert_eq!(describir(&d, &respaldo).unwrap().1, Some(false));
        assert!(!seguir(&d, &respaldo, &fondo(Tipo::Video)).unwrap());
        quitar(&d, &respaldo).unwrap();
        assert!(!dejar_de_seguir(&respaldo).unwrap());
    }
}
