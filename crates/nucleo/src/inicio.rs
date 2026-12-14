//! Fondo de cada pantalla en el inicio de sesión (SDDM). El tema «wallux» de SDDM
//! (`empaquetado/sddm/`, se instala una vez con permisos de administrador) es Breeze con una línea
//! cambiada: cada pantalla busca su imagen en `pantallas.js` de [`CARPETA`].
//!
//! SDDM corre como otro usuario y no puede leer el `HOME`, así que aquí se copian las imágenes a
//! esa carpeta (es del usuario, la crea el instalador) y se escribe la lista. Si la carpeta no
//! existe, el inicio de sesión no es de Wallux y no se hace nada.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use crate::bloqueo::Pantalla;
use crate::{Error, Resultado, escribir_atomico};

/// Donde el instalador deja la carpeta que SDDM lee.
pub const CARPETA: &str = "/var/lib/wallux/inicio";

/// La lista que lee el tema de SDDM. No se borra nunca: sin ella el tema no carga.
pub const LISTA: &str = "pantallas.js";

/// Si el inicio de sesión es de Wallux (existe la carpeta del instalador).
pub fn activo(carpeta: &Path) -> bool {
    carpeta.is_dir()
}

/// Un vídeo más grande que esto no se copia al inicio de sesión (queda la imagen quieta): con
/// `/var/lib` y el `HOME` en discos distintos no se puede enlazar y cada cambio de fondo lo copiaría.
pub const MAX_VIDEO: u64 = 1 << 30;

/// Lo que se le pone a una pantalla en el inicio de sesión.
#[derive(Debug, Clone)]
pub struct Entrada {
    pub pantalla: Pantalla,
    /// Id del fondo (va en el nombre de las copias).
    pub id: String,
    /// Imagen quieta (la vista previa). Si es GIF, también se anima.
    pub imagen: Option<PathBuf>,
    /// Vídeo que va encima (fondos de vídeo).
    pub video: Option<PathBuf>,
}

/// Nombre de la copia de un archivo de una pantalla: número, id del fondo, qué es y la misma
/// extensión (Qt mira la extensión para leerlo). Solo letras, números, `-`, `_` y `.`.
fn nombre_copia(numero: i32, id: &str, que: &str, archivo: &Path) -> String {
    let limpio: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let extension = archivo
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "img".into());
    format!("{numero}-{limpio}-{que}.{extension}")
}

/// El texto de `pantallas.js`: JSON es JavaScript válido.
pub fn texto_lista(lista: &[Pantalla]) -> Resultado<String> {
    let json = serde_json::to_string_pretty(lista)
        .map_err(|e| Error::sistema(format!("no se pudo escribir la lista de pantallas: {e}")))?;
    Ok(format!(
        "// Lo escribe Wallux (wallux inicio). Cada pantalla y su fondo.\n.pragma library\n\nvar lista = {json};\n"
    ))
}

/// Deja legible para SDDM (el rotador corre con `UMask=0077`).
fn legible(ruta: &Path) -> Resultado<()> {
    std::fs::set_permissions(ruta, std::fs::Permissions::from_mode(0o644))
        .map_err(|e| Error::io(ruta, &e))
}

/// Si otro usuario (SDDM) puede leer el archivo tal como está.
fn legible_por_otros(ruta: &Path) -> bool {
    std::fs::metadata(ruta).is_ok_and(|m| m.permissions().mode() & 0o004 != 0)
}

/// Deja `origen` en `destino` para que SDDM lo lea. Un vídeo se enlaza (sin copiar cientos de MB)
/// si ya es legible para todos y está en el mismo disco; nunca se cambian los permisos del
/// original, que puede ser de Wallpaper Engine. Si no, se copia.
fn poner(origen: &Path, destino: &Path, enlazar: bool) -> Resultado<()> {
    if destino.is_file() {
        // El mismo fondo en la misma pantalla ya está.
        return Ok(());
    }
    let nombre = destino
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let temporal = destino.with_file_name(format!(".{nombre}.tmp"));
    let _ = std::fs::remove_file(&temporal);
    let enlazado =
        enlazar && legible_por_otros(origen) && std::fs::hard_link(origen, &temporal).is_ok();
    if !enlazado {
        std::fs::copy(origen, &temporal).map_err(|e| {
            let _ = std::fs::remove_file(&temporal);
            Error::io(origen, &e)
        })?;
        legible(&temporal)?;
    }
    std::fs::rename(&temporal, destino).map_err(|e| Error::io(destino, &e))
}

fn es_gif(ruta: &Path) -> bool {
    ruta.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gif"))
}

fn url(ruta: &Path) -> String {
    format!("file://{}", ruta.display())
}

/// Pone el fondo de cada pantalla y reescribe la lista; borra lo que ya no se usa. Devuelve
/// `Ok(false)` si el inicio de sesión no es de Wallux. Los avisos (vídeo demasiado grande, archivo
/// que no se pudo copiar) van en `avisos`: esa pantalla se queda con lo que sí se pudo poner.
pub fn actualizar(
    carpeta: &Path,
    entradas: &[Entrada],
    avisos: &mut Vec<String>,
) -> Resultado<bool> {
    if !activo(carpeta) {
        return Ok(false);
    }
    let mut lista = Vec::with_capacity(entradas.len());
    let mut usadas = vec![LISTA.to_owned()];
    for e in entradas {
        let mut p = e.pantalla.clone();
        p.fuente = String::new();
        p.imagen = None;
        p.animado = None;
        if let Some(imagen) = &e.imagen {
            let nombre = nombre_copia(p.numero, &e.id, "imagen", imagen);
            let destino = carpeta.join(&nombre);
            match poner(imagen, &destino, false) {
                Ok(()) => {
                    p.imagen = Some(url(&destino));
                    if es_gif(imagen) {
                        p.animado = Some(url(&destino));
                    }
                    usadas.push(nombre);
                }
                Err(err) => avisos.push(format!("pantalla {}: {err}", p.numero)),
            }
        }
        if let Some(video) = &e.video {
            let tamano = std::fs::metadata(video).map(|m| m.len());
            match tamano {
                Ok(t) if t > MAX_VIDEO => avisos.push(format!(
                    "pantalla {}: el vídeo pesa {} MB (más de {} MB); queda la imagen quieta",
                    p.numero,
                    t >> 20,
                    MAX_VIDEO >> 20
                )),
                Ok(_) => {
                    let nombre = nombre_copia(p.numero, &e.id, "video", video);
                    let destino = carpeta.join(&nombre);
                    match poner(video, &destino, true) {
                        Ok(()) => {
                            p.animado = Some(url(&destino));
                            usadas.push(nombre);
                        }
                        Err(err) => avisos.push(format!("pantalla {}: {err}", p.numero)),
                    }
                }
                Err(err) => {
                    avisos.push(format!("pantalla {}: {}", p.numero, Error::io(video, &err)));
                }
            }
        }
        if p.imagen.is_some() || p.animado.is_some() {
            lista.push(p);
        }
    }
    let ruta = carpeta.join(LISTA);
    escribir_atomico(&ruta, texto_lista(&lista)?.as_bytes())?;
    legible(&ruta)?;
    let leidas = std::fs::read_dir(carpeta).map_err(|e| Error::io(carpeta, &e))?;
    for entrada in leidas.flatten() {
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        if !usadas.contains(&nombre) && entrada.path().is_file() {
            let _ = std::fs::remove_file(entrada.path());
        }
    }
    Ok(true)
}

/// Si el tema instalado en SDDM ya sabe poner vídeo y GIF (es de antes si le falta
/// `WalluxAnimado.qml`: hay que volver a ejecutar `wallux inicio --instalar`).
pub fn tema_al_dia(tema: &Path) -> bool {
    tema.join("WalluxAnimado.qml").is_file()
}

/// Donde `inicio.sh` instala el tema.
pub const TEMA: &str = "/usr/share/sddm/themes/wallux";

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    /// Carpeta de prueba propia de cada caso; se borra al soltarla.
    struct Temporal(PathBuf);
    impl Temporal {
        fn nueva(caso: &str) -> Self {
            let ruta =
                std::env::temp_dir().join(format!("wallux-inicio-{caso}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&ruta);
            std::fs::create_dir_all(&ruta).unwrap();
            Self(ruta)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Temporal {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn pantalla(numero: i32, nombre: &str) -> Pantalla {
        Pantalla::nueva(
            numero,
            Some(nombre.into()),
            Some((0, 0)),
            Some((1920, 1080)),
        )
    }

    fn entrada(
        numero: i32,
        nombre: &str,
        id: &str,
        imagen: Option<&Path>,
        video: Option<&Path>,
    ) -> Entrada {
        Entrada {
            pantalla: pantalla(numero, nombre),
            id: id.into(),
            imagen: imagen.map(Path::to_path_buf),
            video: video.map(Path::to_path_buf),
        }
    }

    fn modo(ruta: &Path) -> u32 {
        std::fs::metadata(ruta).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn sin_carpeta_no_se_toca_nada() {
        let dir = Temporal::nueva("sin");
        let carpeta = dir.path().join("inicio");
        let mut avisos = Vec::new();
        assert!(!actualizar(&carpeta, &[], &mut avisos).unwrap());
        assert!(!carpeta.exists());
        assert_eq!(avisos, Vec::<String>::new());
    }

    #[test]
    fn copia_cada_imagen_legible_y_borra_las_viejas() {
        let dir = Temporal::nueva("copia");
        let carpeta = dir.path().join("inicio");
        std::fs::create_dir(&carpeta).unwrap();
        let a = dir.path().join("preview.gif");
        let b = dir.path().join("vista previa.JPG");
        std::fs::write(&a, "gif").unwrap();
        std::fs::write(&b, "jpg").unwrap();
        let mut avisos = Vec::new();

        let primera = [
            entrada(0, "DP-1", "111", Some(&a), None),
            entrada(1, "HDMI-A-1", "wallux-mi fondo", Some(&b), None),
        ];
        assert!(actualizar(&carpeta, &primera, &mut avisos).unwrap());
        let copia = carpeta.join("1-wallux-mi_fondo-imagen.jpg");
        assert_eq!(std::fs::read_to_string(&copia).unwrap(), "jpg");
        assert_eq!(modo(&copia), 0o644, "SDDM es otro usuario");
        let texto = std::fs::read_to_string(carpeta.join(LISTA)).unwrap();
        assert!(texto.contains(".pragma library"));
        assert!(texto.contains(&format!("file://{}", copia.display())));
        assert!(texto.contains("\"HDMI-A-1\""));
        assert!(
            !texto.contains("fuente"),
            "SDDM no quiere la fuente del bloqueo"
        );
        // El GIF se anima: la misma copia va como «animado»; el JPG no.
        let gif = carpeta.join("0-111-imagen.gif");
        assert_eq!(
            texto.matches(&format!("file://{}", gif.display())).count(),
            2
        );
        assert_eq!(texto.matches("\"animado\"").count(), 1);

        // La pantalla 1 cambia de fondo: la copia vieja sobra.
        let segunda = [
            entrada(0, "DP-1", "111", Some(&a), None),
            entrada(1, "HDMI-A-1", "222", Some(&b), None),
        ];
        actualizar(&carpeta, &segunda, &mut avisos).unwrap();
        assert!(!copia.exists());
        assert!(carpeta.join("1-222-imagen.jpg").is_file());
        assert!(gif.is_file());
        assert!(carpeta.join(LISTA).is_file());
        assert!(avisos.is_empty(), "{avisos:?}");
    }

    #[test]
    fn el_video_se_enlaza_si_es_legible_y_se_copia_si_no() {
        let dir = Temporal::nueva("video");
        let carpeta = dir.path().join("inicio");
        std::fs::create_dir(&carpeta).unwrap();
        let vista = dir.path().join("preview.jpg");
        let publico = dir.path().join("publico.mp4");
        let privado = dir.path().join("privado.WEBM");
        std::fs::write(&vista, "jpg").unwrap();
        std::fs::write(&publico, "mp4").unwrap();
        std::fs::write(&privado, "webm").unwrap();
        std::fs::set_permissions(&publico, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&privado, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mut avisos = Vec::new();

        let lista = [
            entrada(0, "DP-1", "v1", Some(&vista), Some(&publico)),
            entrada(1, "DP-2", "v2", None, Some(&privado)),
        ];
        assert!(actualizar(&carpeta, &lista, &mut avisos).unwrap());
        assert!(avisos.is_empty(), "{avisos:?}");

        let enlazado = carpeta.join("0-v1-video.mp4");
        assert_eq!(
            std::fs::metadata(&enlazado).unwrap().ino(),
            std::fs::metadata(&publico).unwrap().ino(),
            "mismo disco y legible: enlace, sin copiar"
        );
        let copiado = carpeta.join("1-v2-video.webm");
        assert_ne!(
            std::fs::metadata(&copiado).unwrap().ino(),
            std::fs::metadata(&privado).unwrap().ino()
        );
        assert_eq!(modo(&copiado), 0o644);
        assert_eq!(modo(&privado), 0o600, "el original no se toca");

        let texto = std::fs::read_to_string(carpeta.join(LISTA)).unwrap();
        assert!(texto.contains(&format!("\"animado\": \"file://{}\"", enlazado.display())));
        assert!(texto.contains(&format!("\"animado\": \"file://{}\"", copiado.display())));
        // Sin vista previa, la pantalla 1 va solo con el vídeo.
        assert_eq!(texto.matches("\"imagen\"").count(), 1);

        // Quitar el fondo de vídeo borra el enlace, no el original.
        actualizar(&carpeta, &lista[..1], &mut avisos).unwrap();
        assert!(!copiado.exists());
        assert!(privado.is_file());
    }

    #[test]
    fn lo_que_falla_se_avisa_y_la_pantalla_se_salta() {
        let dir = Temporal::nueva("falla");
        let carpeta = dir.path().join("inicio");
        std::fs::create_dir(&carpeta).unwrap();
        let mut avisos = Vec::new();
        let lista = [entrada(
            0,
            "DP-1",
            "x",
            Some(&dir.path().join("no-esta.jpg")),
            Some(&dir.path().join("no-esta.mp4")),
        )];
        assert!(actualizar(&carpeta, &lista, &mut avisos).unwrap());
        assert_eq!(avisos.len(), 2, "{avisos:?}");
        let texto = std::fs::read_to_string(carpeta.join(LISTA)).unwrap();
        assert!(texto.contains("var lista = []"), "{texto}");
        assert!(
            std::fs::read_dir(&carpeta).unwrap().count() == 1,
            "no quedan temporales"
        );
    }

    #[test]
    fn el_tema_viejo_se_reconoce() {
        let dir = Temporal::nueva("tema");
        assert!(!tema_al_dia(dir.path()));
        std::fs::write(dir.path().join("WalluxAnimado.qml"), "").unwrap();
        assert!(tema_al_dia(dir.path()));
    }
}
