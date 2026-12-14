//! Acciones del reverso de la tarjeta que hablan con el escritorio: copiar al portapapeles y
//! abrir la carpeta del fondo. Usan `wl-copy` (Wayland) o `xclip` (X11) y `xdg-open`; si no
//! están, devuelven un error que se muestra en el selector.

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Stdio};

use nucleo::{Error, Resultado};

use crate::idioma::{tr, trf};

/// Tipo MIME de una imagen por su extensión.
fn mime(ruta: &Path) -> &'static str {
    match ruta
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => "image/png",
    }
}

fn copiar(datos: &[u8], tipo: &str) -> Resultado<()> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let intentos: [(&str, Vec<&str>); 2] = if wayland {
        [
            ("wl-copy", vec!["--type", tipo]),
            ("xclip", vec!["-selection", "clipboard", "-t", tipo]),
        ]
    } else {
        [
            ("xclip", vec!["-selection", "clipboard", "-t", tipo]),
            ("wl-copy", vec!["--type", tipo]),
        ]
    };
    for (programa, argumentos) in intentos {
        let Ok(mut hijo) = Command::new(programa)
            .args(&argumentos)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        else {
            continue;
        };
        if let Some(mut entrada) = hijo.stdin.take() {
            let _ = entrada.write_all(datos);
        }
        // wl-copy y xclip se quedan sirviendo el portapapeles: no se espera a que terminen.
        return Ok(());
    }
    Err(Error::sistema(tr(
        "no se pudo copiar: instala wl-clipboard (wl-copy) o xclip",
    )))
}

pub fn copiar_texto(texto: &str) -> Resultado<()> {
    copiar(texto.as_bytes(), "text/plain;charset=utf-8")
}

pub fn copiar_imagen(ruta: &Path) -> Resultado<()> {
    let datos = std::fs::read(ruta).map_err(|e| Error::io(ruta, &e))?;
    copiar(&datos, mime(ruta))
}

pub fn abrir_carpeta(carpeta: &Path) -> Resultado<()> {
    Command::new("xdg-open")
        .arg(carpeta)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| Error::sistema(trf("no se pudo abrir la carpeta: {}", &[&e])))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mime_por_extension() {
        assert_eq!(mime(Path::new("a/preview.JPG")), "image/jpeg");
        assert_eq!(mime(Path::new("preview.gif")), "image/gif");
        assert_eq!(mime(Path::new("preview")), "image/png");
    }
}
