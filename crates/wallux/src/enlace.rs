//! Bajar la imagen o el vídeo de un enlace para usarlo en las propiedades de un fondo (sobre todo
//! «Wallux ASCII»): `wallux ascii <enlace>`, `wallux propiedades` y la ventana.
//!
//! Primero se baja la dirección con `curl`: si lo que llega ya es una imagen o un vídeo (se mira el
//! contenido, no el nombre), es ese. Si es una página (`YouTube`, `Vimeo`, `TikTok`, X…), la entiende
//! `yt-dlp`. Los dos son programas aparte: ni el binario ni el rotador cargan nada de red.
//!
//! Lo bajado queda en `~/.local/share/wallux/enlaces/`; pedir el mismo enlace no lo repite.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

use nucleo::agregar::slug;
use nucleo::rutas::Rutas;
use nucleo::{Error, Resultado};

/// Id en la biblioteca del fondo de serie que convierte a ASCII, y su propiedad con el archivo.
pub const FONDO_ASCII: &str = "wallux-wallux-imagen-ascii";
pub const PROPIEDAD_ASCII: &str = "imagen";

/// Quien baja un enlace: [`bajar`], o un doble en las pruebas de la ventana.
pub type Bajador = fn(&Rutas, &str) -> Resultado<PathBuf>;

/// Tope de lo que se baja, en bytes.
const MAXIMO: &str = "1073741824";

/// Solo vídeo (el fondo va callado), en los formatos que el motor web de Plasma sabe reproducir
/// (HEVC no) y, si el sitio dice cuánto ocupa, el que no sea enorme.
const FORMATO: &str = "bv*[vcodec~='^(vp|av01|avc|h264)'][filesize<?800M][filesize_approx<?800M]\
                       /b[vcodec~='^(vp|av01|avc|h264)']/b/bv*";
/// 720p sobra para letras de 5 px, y VP9 lo reproduce cualquier Qt.
const ORDEN: &str = "res:720,vcodec:vp9";

pub fn es_enlace(texto: &str) -> bool {
    let t = texto.trim();
    ["https://", "http://"].iter().any(|p| {
        t.get(..p.len())
            .is_some_and(|inicio| inicio.eq_ignore_ascii_case(p))
            && t.len() > p.len()
    })
}

/// Extensión según los primeros bytes; `None` si no es una imagen ni un vídeo que se pueda usar.
fn extension(b: &[u8]) -> Option<&'static str> {
    let caja = b.get(4..8);
    let marca = b.get(8..12);
    Some(match b {
        _ if b.starts_with(b"\x89PNG") => "png",
        _ if b.starts_with(b"\xff\xd8\xff") => "jpg",
        _ if b.starts_with(b"GIF8") => "gif",
        _ if b.starts_with(b"BM") => "bmp",
        _ if b.starts_with(b"RIFF") && marca == Some(b"WEBP") => "webp",
        _ if caja == Some(b"ftyp") && matches!(marca, Some(b"avif" | b"avis")) => "avif",
        _ if caja == Some(b"ftyp") && matches!(marca, Some(b"heic" | b"heix" | b"mif1")) => {
            return None;
        }
        _ if caja == Some(b"ftyp") => "mp4",
        // Matroska: WebM y MKV empiezan igual, y Chromium los abre con el mismo lector.
        _ if b.starts_with(b"\x1a\x45\xdf\xa3") => "webm",
        _ if b.starts_with(b"OggS") => "ogv",
        _ => return None,
    })
}

/// Nombre sin extensión para lo que se baja directo: legible, y distinto para cada enlace.
fn nombre(enlace: &str) -> String {
    let limpio = enlace.split(['?', '#']).next().unwrap_or(enlace);
    let ultimo = limpio.rsplit('/').next().unwrap_or_default();
    let ultimo = ultimo.rsplit_once('.').map_or(ultimo, |(n, _)| n);
    let mut h = DefaultHasher::new();
    enlace.hash(&mut h);
    format!("{}-{:08x}", slug(ultimo), h.finish() & 0xffff_ffff)
}

fn ya_bajado(carpeta: &Path, nombre: &str) -> Option<PathBuf> {
    std::fs::read_dir(carpeta).ok()?.flatten().find_map(|e| {
        let ruta = e.path();
        let es = ruta.file_stem().is_some_and(|n| n == nombre)
            && ruta.extension().is_some_and(|x| x != "part");
        es.then_some(ruta)
    })
}

/// La imagen o el vídeo si el enlace apunta directo a uno; `None` si es otra cosa o no se pudo.
fn directo(carpeta: &Path, enlace: &str) -> Resultado<Option<PathBuf>> {
    let nombre = nombre(enlace);
    if let Some(ruta) = ya_bajado(carpeta, &nombre) {
        return Ok(Some(ruta));
    }
    let parcial = carpeta.join(format!("{nombre}.part"));
    let salio = Command::new("curl")
        .args([
            "-fsSL",
            "-g",
            "--connect-timeout",
            "20",
            "--max-time",
            "900",
        ])
        .args(["--proto", "=http,https", "--max-filesize", MAXIMO])
        .args(["-A", "Wallux", "-o"])
        .arg(&parcial)
        .args(["--", enlace])
        // Si falla, lo intenta yt-dlp y es él quien lo explica.
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    let mut inicio = Vec::new();
    if salio && let Ok(f) = std::fs::File::open(&parcial) {
        let _ = f.take(16).read_to_end(&mut inicio);
    }
    let Some(ext) = extension(&inicio) else {
        let _ = std::fs::remove_file(&parcial);
        return Ok(None);
    };
    let ruta = carpeta.join(format!("{nombre}.{ext}"));
    std::fs::rename(&parcial, &ruta).map_err(|e| Error::io(&ruta, &e))?;
    Ok(Some(ruta))
}

/// Lo que dice `yt-dlp` al fallar, sin su prefijo, y qué se puede hacer.
fn explicar(errores: &str) -> String {
    let linea = errores
        .lines()
        .rev()
        .find_map(|l| l.trim().strip_prefix("ERROR:"))
        .unwrap_or("no se pudo bajar")
        .trim();
    // «[youtube] Ia4VP_PfTK0: Video unavailable» → «Video unavailable».
    let que = match linea.split_once(": ") {
        Some((antes, resto)) if antes.starts_with('[') => resto,
        _ => linea,
    };
    let que = que.split("; please report").next().unwrap_or(que);
    let en = que.to_lowercase();
    if en.contains("not a bot") {
        return "el sitio pide iniciar sesión para ver ese vídeo; prueba más tarde o baja el vídeo tú \
                y usa: wallux ascii <archivo>"
            .into();
    }
    let consejo = if en.contains("unsupported url") {
        " (ese sitio no tiene un vídeo que se pueda sacar)"
    } else if ["javascript", "requested format", "403", "n challenge"]
        .iter()
        .any(|x| en.contains(x))
    {
        " (actualiza yt-dlp y, para YouTube, instala deno: sudo pacman -Syu yt-dlp deno)"
    } else {
        ""
    };
    format!("no se pudo bajar el vídeo: {que}{consejo}")
}

fn con_ytdlp(carpeta: &Path, enlace: &str) -> Resultado<PathBuf> {
    let salida = Command::new("yt-dlp")
        // Sin tu configuración: podría pedir solo audio u otra carpeta.
        .args(["--ignore-config", "--no-playlist", "--playlist-items", "1"])
        .args(["--no-progress", "--no-warnings", "--restrict-filenames"])
        .args(["--socket-timeout", "20", "--retries", "3"])
        .args(["--match-filters", "!is_live", "--max-filesize", MAXIMO])
        .args(["-f", FORMATO, "-S", ORDEN])
        .args(["-o", "%(title).60B-%(id).40B.%(ext)s"])
        .args(["--print", "after_move:filepath", "-P"])
        .arg(carpeta)
        .args(["--", enlace])
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Error::usuario(
                    "ese enlace no es directo a una imagen o un vídeo; para YouTube y otros sitios \
                     hace falta yt-dlp (en Arch y CachyOS: sudo pacman -S yt-dlp deno)",
                )
            } else {
                Error::sistema(format!("no se pudo ejecutar yt-dlp: {e}"))
            }
        })?;
    if !salida.status.success() {
        return Err(Error::usuario(explicar(&String::from_utf8_lossy(
            &salida.stderr,
        ))));
    }
    let texto = String::from_utf8_lossy(&salida.stdout);
    texto
        .lines()
        .map(|l| PathBuf::from(l.trim()))
        .rfind(|r| r.is_file())
        .ok_or_else(|| {
            Error::usuario("no se bajó nada: los directos y los vídeos de más de 1 GB no valen")
        })
}

/// Baja `enlace` y devuelve la ruta del archivo. Puede tardar: en la ventana va en otro hilo.
pub fn bajar(rutas: &Rutas, enlace: &str) -> Resultado<PathBuf> {
    let enlace = enlace.trim();
    if !es_enlace(enlace) {
        return Err(Error::usuario(format!(
            "«{enlace}» no es un enlace http(s)"
        )));
    }
    let carpeta = rutas.enlaces();
    std::fs::create_dir_all(&carpeta).map_err(|e| Error::io(&carpeta, &e))?;
    match directo(&carpeta, enlace)? {
        Some(ruta) => Ok(ruta),
        None => con_ytdlp(&carpeta, enlace),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn distingue_enlaces_de_rutas() {
        assert!(es_enlace("https://www.youtube.com/watch?v=Ia4VP_PfTK0"));
        assert!(es_enlace("  HTTP://a.b/c.gif "));
        for no in [
            "",
            "https://",
            "/home/yo/a.mp4",
            "~/a.gif",
            "file:///a.png",
            "ñandú",
        ] {
            assert!(!es_enlace(no), "{no}");
        }
    }

    #[test]
    fn reconoce_el_archivo_por_su_contenido() {
        assert_eq!(extension(b"\x89PNG\r\n\x1a\n"), Some("png"));
        assert_eq!(extension(b"GIF89a"), Some("gif"));
        assert_eq!(extension(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(extension(b"RIFF\0\0\0\0AVI LIST"), None);
        assert_eq!(extension(b"\0\0\0\x20ftypisom"), Some("mp4"));
        assert_eq!(extension(b"\0\0\0\x20ftypavif"), Some("avif"));
        assert_eq!(extension(b"\0\0\0\x20ftypheic"), None);
        assert_eq!(extension(b"\x1a\x45\xdf\xa3"), Some("webm"));
        assert_eq!(extension(b"<!DOCTYPE html>"), None);
        assert_eq!(extension(b""), None);
    }

    #[test]
    fn nombre_legible_y_distinto_por_enlace() {
        let a = nombre("https://x.org/f/Mi%20Gato.gif?v=1");
        assert!(a.starts_with("mi-20gato-"), "{a}");
        assert_ne!(a, nombre("https://x.org/f/Mi%20Gato.gif?v=2"));
        assert!(nombre("https://x.org/").starts_with("fondo-"));
    }

    #[test]
    fn lo_ya_bajado_no_se_repite() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(ya_bajado(d.path(), "gato-1"), None);
        std::fs::write(d.path().join("gato-1.part"), "").unwrap();
        assert_eq!(ya_bajado(d.path(), "gato-1"), None, "a medias");
        let ruta = d.path().join("gato-1.gif");
        std::fs::write(&ruta, "GIF89a").unwrap();
        assert_eq!(ya_bajado(d.path(), "gato-1"), Some(ruta));
    }

    #[test]
    fn explica_los_fallos_de_yt_dlp() {
        let t = explicar("WARNING: algo\nERROR: [youtube] Ia4: Video unavailable\n");
        assert_eq!(t, "no se pudo bajar el vídeo: Video unavailable");
        assert!(explicar("ERROR: Unsupported URL: https://a.b").contains("ese sitio"));
        let t = explicar("ERROR: [youtube] x: Requested format is not available. Use --list");
        assert!(t.contains("deno"), "{t}");
        let t = explicar("ERROR: [youtube] x: Sign in to confirm you’re not a bot. Use --cookies");
        assert!(
            t.contains("iniciar sesión") && !t.contains("cookies"),
            "{t}"
        );
        assert!(explicar("").contains("no se pudo bajar"));
    }
}
