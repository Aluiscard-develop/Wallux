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

/// Nombre de la copia de la imagen de una pantalla: número, id del fondo y la misma extensión
/// (Qt mira la extensión para leerla). Solo letras, números, `-` y `_`.
fn nombre_copia(numero: i32, id: &str, imagen: &Path) -> String {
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
    let extension = imagen
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| e.chars().all(|c| c.is_ascii_alphanumeric()))
        .unwrap_or_else(|| "img".into());
    format!("{numero}-{limpio}.{extension}")
}

/// El texto de `pantallas.js`: JSON es JavaScript válido.
pub fn texto_lista(lista: &[Pantalla]) -> Resultado<String> {
    let json = serde_json::to_string_pretty(lista)
        .map_err(|e| Error::sistema(format!("no se pudo escribir la lista de pantallas: {e}")))?;
    Ok(format!(
        "// Lo escribe Wallux (wallux inicio). Cada pantalla y su imagen.\n.pragma library\n\nvar lista = {json};\n"
    ))
}

/// Deja legible para SDDM (el rotador corre con `UMask=0077`).
fn legible(ruta: &Path) -> Resultado<()> {
    std::fs::set_permissions(ruta, std::fs::Permissions::from_mode(0o644))
        .map_err(|e| Error::io(ruta, &e))
}

/// Copia la imagen de cada pantalla (`(pantalla, id del fondo, imagen)`) y reescribe la lista.
/// Borra las copias que ya no se usan. `Ok(false)` si el inicio de sesión no es de Wallux.
pub fn actualizar(carpeta: &Path, pantallas: &[(Pantalla, String, PathBuf)]) -> Resultado<bool> {
    if !activo(carpeta) {
        return Ok(false);
    }
    let mut lista = Vec::with_capacity(pantallas.len());
    let mut usadas = vec![LISTA.to_owned()];
    for (pantalla, id, imagen) in pantallas {
        let nombre = nombre_copia(pantalla.numero, id, imagen);
        let destino = carpeta.join(&nombre);
        // El mismo fondo en la misma pantalla ya está copiado.
        if !destino.is_file() {
            let temporal = carpeta.join(format!(".{nombre}.tmp"));
            std::fs::copy(imagen, &temporal).map_err(|e| Error::io(imagen, &e))?;
            legible(&temporal)?;
            std::fs::rename(&temporal, &destino).map_err(|e| Error::io(&destino, &e))?;
        }
        let mut p = pantalla.clone();
        p.fuente = String::new();
        p.imagen = Some(format!("file://{}", destino.display()));
        lista.push(p);
        usadas.push(nombre);
    }
    let ruta = carpeta.join(LISTA);
    escribir_atomico(&ruta, texto_lista(&lista)?.as_bytes())?;
    legible(&ruta)?;
    let entradas = std::fs::read_dir(carpeta).map_err(|e| Error::io(carpeta, &e))?;
    for entrada in entradas.flatten() {
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        if !usadas.contains(&nombre) && entrada.path().is_file() {
            let _ = std::fs::remove_file(entrada.path());
        }
    }
    Ok(true)
}

#[cfg(test)]
mod pruebas {
    use super::*;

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

    #[test]
    fn sin_carpeta_no_se_toca_nada() {
        let dir = Temporal::nueva("sin");
        let carpeta = dir.path().join("inicio");
        assert!(!actualizar(&carpeta, &[]).unwrap());
        assert!(!carpeta.exists());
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

        let primera = [
            (pantalla(0, "DP-1"), "111".to_owned(), a.clone()),
            (
                pantalla(1, "HDMI-A-1"),
                "wallux-mi fondo".to_owned(),
                b.clone(),
            ),
        ];
        assert!(actualizar(&carpeta, &primera).unwrap());
        let copia = carpeta.join("1-wallux-mi_fondo.jpg");
        assert_eq!(std::fs::read_to_string(&copia).unwrap(), "jpg");
        let modo = std::fs::metadata(&copia).unwrap().permissions().mode() & 0o777;
        assert_eq!(modo, 0o644, "SDDM es otro usuario");
        let texto = std::fs::read_to_string(carpeta.join(LISTA)).unwrap();
        assert!(texto.contains(".pragma library"));
        assert!(texto.contains(&format!("file://{}", copia.display())));
        assert!(texto.contains("\"HDMI-A-1\""));
        assert!(!texto.contains("fuente"), "SDDM solo quiere la imagen");

        // La pantalla 1 cambia de fondo: la copia vieja sobra.
        let segunda = [
            (pantalla(0, "DP-1"), "111".to_owned(), a),
            (pantalla(1, "HDMI-A-1"), "222".to_owned(), b),
        ];
        actualizar(&carpeta, &segunda).unwrap();
        assert!(!copia.exists());
        assert!(carpeta.join("1-222.jpg").is_file());
        assert!(carpeta.join("0-111.gif").is_file());
        assert!(carpeta.join(LISTA).is_file());
    }
}
