//! Bajar la imagen o el vídeo de un enlace para usarlo en las propiedades de un fondo (sobre todo
//! «Wallux ASCII»): `wallux ascii <enlace>`, `wallux propiedades` y la ventana.
//!
//! Primero se baja la dirección con `curl`: si lo que llega ya es una imagen o un vídeo (se mira el
//! contenido, no el nombre), es ese. Si es una página (`YouTube`, `Vimeo`, `TikTok`, X…), la entiende
//! `yt-dlp`. Los dos son programas aparte: ni el binario ni el rotador cargan nada de red.
//!
//! Lo bajado queda en `~/.local/share/wallux/enlaces/`; pedir el mismo enlace no lo repite.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufRead, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nucleo::agregar::slug;
use nucleo::ajustes_fondo::{self as af, Propiedad, Tipo};
use nucleo::rutas::Rutas;
use nucleo::we::{Biblioteca, Fondo};
use nucleo::{Error, Resultado};

/// Ids que puede tener en la biblioteca el fondo de serie que convierte a ASCII: `wallux agregar`
/// los saca del título, que hoy es «Wallux ASCII» y antes fue «Wallux Imagen ASCII».
pub const FONDOS_ASCII: [&str; 2] = ["wallux-wallux-ascii", "wallux-wallux-imagen-ascii"];
/// Su propiedad con el archivo.
pub const PROPIEDAD_ASCII: &str = "imagen";

/// El «Wallux ASCII» instalado y su propiedad de archivo. Un `wallux-wallux-ascii` antiguo (solo
/// escenas, sin archivo) no vale.
pub fn fondo_ascii(biblioteca: &Biblioteca) -> Option<(&Fondo, Propiedad)> {
    FONDOS_ASCII
        .iter()
        .filter_map(|id| biblioteca.por_id(id))
        .find_map(|f| {
            let p = af::leer_proyecto(&f.carpeta)
                .ok()?
                .into_iter()
                .find(|p| p.clave == PROPIEDAD_ASCII && matches!(p.tipo, Tipo::Archivo(_)))?;
            Some((f, p))
        })
}

/// Quien baja un enlace: [`bajar`], o un doble en las pruebas de la ventana.
pub type Bajador = fn(&Rutas, &str) -> Resultado<PathBuf>;

/// Tope de lo que se baja, en bytes.
const MAXIMO: &str = "1073741824";

/// Solo vídeo (el fondo va callado), en los formatos que el motor web de Plasma sabe reproducir
/// (HEVC no) y, si el sitio dice cuánto ocupa, el que no sea enorme.
const FORMATO: &str = "bv*[vcodec~='^(vp|av01|avc|h264)'][filesize<?800M][filesize_approx<?800M]\
                       /b[vcodec~='^(vp|av01|avc|h264)']/b/bv*";
/// 480p sobra para letras de 5 px (640 columnas en 1920), ocupa la mitad que 720p y cuesta menos
/// de decodificar todo el día; VP9 lo reproduce cualquier Qt.
const ORDEN: &str = "res:480,vcodec:vp9";

/// Así marca `yt-dlp` sus líneas de avance (van a la salida, mezcladas con la ruta final).
const AVANCE: &str = "[wallux] ";

/// Sitios que siempre son una página: ni se intenta bajarlos directos (sería bajar su HTML).
const PAGINAS: [&str; 12] = [
    "youtube.com",
    "youtu.be",
    "youtube-nocookie.com",
    "vimeo.com",
    "tiktok.com",
    "twitch.tv",
    "dailymotion.com",
    "x.com",
    "twitter.com",
    "instagram.com",
    "facebook.com",
    "reddit.com",
];

pub fn es_enlace(texto: &str) -> bool {
    let t = texto.trim();
    ["https://", "http://"].iter().any(|p| {
        t.get(..p.len())
            .is_some_and(|inicio| inicio.eq_ignore_ascii_case(p))
            && t.len() > p.len()
    })
}

/// El servidor del enlace, en minúsculas y sin usuario ni puerto.
fn servidor(enlace: &str) -> String {
    let resto = enlace.trim().split_once("://").map_or("", |(_, r)| r);
    let autoridad = resto.split(['/', '?', '#']).next().unwrap_or_default();
    let anfitrion = autoridad.rsplit('@').next().unwrap_or_default();
    let anfitrion = anfitrion.split(':').next().unwrap_or_default();
    anfitrion.trim_end_matches('.').to_ascii_lowercase()
}

/// Si el enlace es de un sitio de vídeos conocido (o un subdominio suyo: `m.`, `www.`, `music.`…).
fn es_pagina_de_video(enlace: &str) -> bool {
    let s = servidor(enlace);
    PAGINAS
        .iter()
        .any(|p| s == *p || s.strip_suffix(p).is_some_and(|antes| antes.ends_with('.')))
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

fn con_ytdlp(carpeta: &Path, enlace: &str, avance: &mut dyn FnMut(&str)) -> Resultado<PathBuf> {
    let mut hijo = Command::new("yt-dlp")
        // Sin tu configuración: podría pedir solo audio u otra carpeta.
        .args(["--ignore-config", "--no-playlist", "--playlist-items", "1"])
        .args(["--no-warnings", "--restrict-filenames"])
        .args(["--socket-timeout", "20", "--retries", "3"])
        .args(["--match-filters", "!is_live", "--max-filesize", MAXIMO])
        .args(["-f", FORMATO, "-S", ORDEN])
        .args(["-o", "%(title).60B-%(id).40B.%(ext)s"])
        // `--print` lo calla todo; el avance se pide aparte, una línea cada vez.
        .args(["--progress", "--newline", "--progress-template"])
        .arg(format!(
            "download:{AVANCE}%(progress._percent_str)s de %(progress._total_bytes_str,progress._total_bytes_estimate_str)s"
        ))
        .args(["--print", "after_move:filepath", "-P"])
        .arg(carpeta)
        .args(["--", enlace])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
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
    // Los errores, en otro hilo: si se llenara su tubería, yt-dlp se quedaría esperando.
    let errores = hijo.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            let mut texto = String::new();
            let _ = e.read_to_string(&mut texto);
            texto
        })
    });
    let mut rutas = Vec::new();
    if let Some(salida) = hijo.stdout.take() {
        for linea in std::io::BufReader::new(salida).lines() {
            let Ok(linea) = linea else { break };
            match linea.strip_prefix(AVANCE) {
                Some(cuanto) => avance(&limpiar_avance(cuanto)),
                None => rutas.push(PathBuf::from(linea.trim())),
            }
        }
    }
    let estado = hijo
        .wait()
        .map_err(|e| Error::sistema(format!("yt-dlp: {e}")))?;
    let errores = errores.and_then(|h| h.join().ok()).unwrap_or_default();
    if !estado.success() {
        return Err(Error::usuario(explicar(&errores)));
    }
    rutas.into_iter().rfind(|r| r.is_file()).ok_or_else(|| {
        Error::usuario("no se bajó nada: los directos y los vídeos de más de 1 GB no valen")
    })
}

/// «  5.2% de    N/A» → «5.2%»; «44.4% de 12.30MiB» → «44.4% de 12.30MiB».
fn limpiar_avance(texto: &str) -> String {
    let partes: Vec<&str> = texto.split_whitespace().collect();
    match partes.as_slice() {
        [cuanto, "de", total] if !total.contains("N/A") && *total != "NA" => {
            format!("{cuanto} de {total}")
        }
        [cuanto, ..] => (*cuanto).to_owned(),
        [] => String::new(),
    }
}

/// Baja `enlace` y devuelve la ruta del archivo. Puede tardar: en la ventana va en otro hilo.
pub fn bajar(rutas: &Rutas, enlace: &str) -> Resultado<PathBuf> {
    bajar_con(rutas, enlace, &mut |_| {})
}

/// Como [`bajar`], contando a `avance` cuánto lleva un vídeo de una página («44.4% de 12MiB»).
pub fn bajar_con(rutas: &Rutas, enlace: &str, avance: &mut dyn FnMut(&str)) -> Resultado<PathBuf> {
    let enlace = enlace.trim();
    if !es_enlace(enlace) {
        return Err(Error::usuario(format!(
            "«{enlace}» no es un enlace http(s)"
        )));
    }
    let carpeta = rutas.enlaces();
    std::fs::create_dir_all(&carpeta).map_err(|e| Error::io(&carpeta, &e))?;
    if !es_pagina_de_video(enlace)
        && let Some(ruta) = directo(&carpeta, enlace)?
    {
        return Ok(ruta);
    }
    con_ytdlp(&carpeta, enlace, avance)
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
    fn encuentra_wallux_ascii_con_su_id_nuevo_o_el_antiguo() {
        let d = tempfile::tempdir().unwrap();
        let fondo = |id: &str, propiedades: &str| {
            let carpeta = d.path().join(id);
            std::fs::create_dir_all(&carpeta).unwrap();
            std::fs::write(
                carpeta.join("project.json"),
                format!(
                    r#"{{"title":"Wallux ASCII","general":{{"properties":{{{propiedades}}}}}}}"#
                ),
            )
            .unwrap();
            Fondo {
                id: id.into(),
                titulo: "Wallux ASCII".into(),
                tipo: nucleo::we::Tipo::Web,
                carpeta,
                archivo: "index.html".into(),
                vista_previa: None,
                etiquetas: Vec::new(),
            }
        };
        let archivo = r#""imagen":{"type":"file","text":"Imagen","value":"","order":0}"#;
        // Agregado con el título de ahora.
        let b = Biblioteca::nueva(vec![fondo("wallux-wallux-ascii", archivo)]);
        assert_eq!(fondo_ascii(&b).unwrap().0.id, "wallux-wallux-ascii");
        // El «Wallux ASCII» viejo (solo escenas) no vale; el de imagen, con su id de antes, sí.
        let viejo =
            r#""paleta":{"type":"combo","text":"Paleta","value":"a","options":[],"order":0}"#;
        let b = Biblioteca::nueva(vec![
            fondo("wallux-wallux-ascii", viejo),
            fondo("wallux-wallux-imagen-ascii", archivo),
        ]);
        assert_eq!(fondo_ascii(&b).unwrap().0.id, "wallux-wallux-imagen-ascii");
        assert!(fondo_ascii(&Biblioteca::nueva(Vec::new())).is_none());
    }

    #[test]
    fn los_sitios_de_videos_no_se_bajan_directos() {
        for si in [
            "https://www.youtube.com/watch?v=Ia4VP_PfTK0",
            "https://youtu.be/Ia4VP_PfTK0",
            "https://m.youtube.com/shorts/abc",
            "HTTPS://Music.YouTube.com./watch?v=1",
            "https://user@vimeo.com:443/123",
        ] {
            assert!(es_pagina_de_video(si), "{si}");
        }
        for no in [
            "https://i.imgur.com/a.gif",
            "https://notyoutube.com/a.mp4",
            "https://example.com/youtube.com/a.png",
            "https://x.com.evil.org/a.webm",
        ] {
            assert!(!es_pagina_de_video(no), "{no}");
        }
    }

    #[test]
    fn el_avance_de_yt_dlp_se_lee_bien() {
        assert_eq!(limpiar_avance("  5.2% de        N/A"), "5.2%");
        assert_eq!(limpiar_avance("100.0% de NA"), "100.0%");
        assert_eq!(limpiar_avance(" 44.4% de  12.30MiB"), "44.4% de 12.30MiB");
        assert_eq!(limpiar_avance(""), "");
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
