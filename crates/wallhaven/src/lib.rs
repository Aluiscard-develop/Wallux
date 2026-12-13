//! Buscar y bajar fondos de [Wallhaven](https://wallhaven.cc) (ADR 0006).
//!
//! - Solo contenido SFW (`purity=100`) y sin clave de API: no hay cuenta ni secretos que guardar.
//! - La red la pone quien llama, detrás del trait [`Red`]: en la ventana es [`Curl`], que lanza el
//!   programa `curl` sin shell, solo por HTTPS y con un tope de bytes; en las pruebas, un doble.
//! - Toda dirección que llega de la API se comprueba ([`es_de_wallhaven`]) antes de pedirla, y lo
//!   que se baja tiene que ser de verdad un PNG o un JPEG.
//!
//! El rotador no enlaza este crate: solo lo usa `wallux-ventana`.

use std::fmt::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde::Deserialize;

/// Dirección de la API de búsqueda.
pub const API: &str = "https://wallhaven.cc/api/v1/search";
/// Fondos por página (lo que da la API sin clave).
pub const POR_PAGINA: usize = 24;
/// Tope de una respuesta de búsqueda.
pub const MAX_BUSQUEDA: usize = 512 * 1024;
/// Tope de una miniatura (`thumbs.small` pesa unos 20–60 KB).
pub const MAX_MINIATURA: usize = 2 * 1024 * 1024;
/// Tope de una imagen completa.
pub const MAX_IMAGEN: usize = 64 * 1024 * 1024;
/// Segundos que puede tardar una petición.
const ESPERA_MAX: u32 = 60;

/// Por qué no se pudo buscar o bajar algo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No se llegó al servidor o respondió con un error.
    Red(String),
    /// La respuesta pasa del tope de bytes.
    Grande(usize),
    /// La respuesta no es lo que se esperaba (JSON roto, imagen que no es imagen…).
    Respuesta(String),
    /// Una dirección que no es `https://…wallhaven.cc/…`.
    Direccion(String),
    /// No se pudo escribir en el disco.
    Disco(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Red(e) => write!(f, "no se pudo conectar con Wallhaven: {e}"),
            Self::Grande(tope) => {
                write!(f, "la respuesta de Wallhaven pasa de {} KB", tope / 1024)
            }
            Self::Respuesta(e) => write!(f, "respuesta inesperada de Wallhaven: {e}"),
            Self::Direccion(url) => write!(f, "dirección rechazada (no es de Wallhaven): {url}"),
            Self::Disco(e) => write!(f, "no se pudo guardar la imagen: {e}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Resultado<T> = Result<T, Error>;

/// Quien trae bytes de la red. `tope`: más bytes que eso es un error.
pub trait Red: Send + Sync {
    fn traer(&self, url: &str, tope: usize) -> Resultado<Vec<u8>>;
}

/// [`Red`] con el programa `curl`: sin shell, solo HTTPS (también en las redirecciones), TLS 1.2
/// o más, con tiempo máximo y tope de tamaño.
#[derive(Debug, Clone, Copy, Default)]
pub struct Curl;

impl Red for Curl {
    fn traer(&self, url: &str, tope: usize) -> Resultado<Vec<u8>> {
        if !url.starts_with("https://") {
            return Err(Error::Direccion(url.to_owned()));
        }
        let salida = Command::new("curl")
            .args([
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--tlsv1.2",
                "--silent",
                "--show-error",
                "--fail",
                "--location",
                "--max-redirs",
                "3",
                "--max-time",
                &ESPERA_MAX.to_string(),
                "--max-filesize",
                &tope.to_string(),
                "--user-agent",
                concat!("Wallux/", env!("CARGO_PKG_VERSION")),
                "--url",
                url,
            ])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| Error::Red(format!("no se pudo lanzar curl ({e}); ¿está instalado?")))?;
        if !salida.status.success() {
            // 63: «--max-filesize» superado.
            if salida.status.code() == Some(63) {
                return Err(Error::Grande(tope));
            }
            let texto = String::from_utf8_lossy(&salida.stderr);
            return Err(Error::Red(texto.trim().to_owned()));
        }
        // Sin Content-Length, curl no puede cortar antes: se comprueba al final.
        if salida.stdout.len() > tope {
            return Err(Error::Grande(tope));
        }
        Ok(salida.stdout)
    }
}

/// Orden de los resultados.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orden {
    /// Los más votados del último mes (`toplist`).
    #[default]
    Populares,
    /// Los últimos subidos (`date_added`).
    Recientes,
    /// Los que mejor encajan con el texto (`relevance`).
    Relevancia,
    /// Al azar (`random`); la API devuelve una semilla para pedir más páginas del mismo azar.
    Azar,
}

impl Orden {
    pub const TODOS: [Self; 4] = [
        Self::Populares,
        Self::Recientes,
        Self::Relevancia,
        Self::Azar,
    ];

    fn clave(self) -> &'static str {
        match self {
            Self::Populares => "toplist",
            Self::Recientes => "date_added",
            Self::Relevancia => "relevance",
            Self::Azar => "random",
        }
    }

    /// Nombre para mostrar (en español; la ventana lo traduce).
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Populares => "Populares",
            Self::Recientes => "Recientes",
            Self::Relevancia => "Relevancia",
            Self::Azar => "Al azar",
        }
    }

    /// El orden en la posición `i` de [`Orden::TODOS`]; fuera de rango, el de por defecto.
    pub fn de_indice(i: i32) -> Self {
        usize::try_from(i)
            .ok()
            .and_then(|i| Self::TODOS.get(i))
            .copied()
            .unwrap_or_default()
    }
}

/// Una búsqueda: texto (puede ir vacío), orden y página (desde 1).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Busqueda {
    pub texto: String,
    pub orden: Orden,
    pub pagina: u32,
    /// Semilla de la página anterior, para que «Más» siga el mismo azar.
    pub semilla: Option<String>,
}

impl Busqueda {
    /// La dirección de la API para esta búsqueda. Siempre SFW (`purity=100`), todas las
    /// categorías.
    pub fn url(&self) -> String {
        let mut url = format!(
            "{API}?categories=111&purity=100&sorting={}&page={}",
            self.orden.clave(),
            self.pagina.max(1)
        );
        let texto = self.texto.trim();
        if !texto.is_empty() {
            url.push_str("&q=");
            url.push_str(&codificar(texto));
        }
        if self.orden == Orden::Azar
            && let Some(semilla) = self.semilla.as_deref().filter(|s| es_seguro(s))
        {
            url.push_str("&seed=");
            url.push_str(semilla);
        }
        url
    }

    /// La búsqueda de la página siguiente a `actual`.
    #[must_use]
    pub fn siguiente(&self, actual: &Pagina) -> Self {
        Self {
            pagina: actual.pagina + 1,
            semilla: actual.semilla.clone(),
            ..self.clone()
        }
    }
}

/// Codifica para una dirección todo lo que no sea letra, número o `-._~`.
fn codificar(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len());
    for b in texto.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            salida.push(char::from(b));
        } else {
            let _ = write!(salida, "%{b:02X}");
        }
    }
    salida
}

/// Solo letras y números ASCII (ids y semillas): sirven tal cual en un nombre de archivo o una
/// dirección.
fn es_seguro(texto: &str) -> bool {
    !texto.is_empty() && texto.len() <= 32 && texto.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// Si `url` es `https://wallhaven.cc/…` o de un subdominio suyo, sin usuario ni puerto.
pub fn es_de_wallhaven(url: &str) -> bool {
    let Some(resto) = url.strip_prefix("https://") else {
        return false;
    };
    let anfitrion = resto.split(['/', '?', '#']).next().unwrap_or_default();
    if anfitrion.contains(['@', ':']) {
        return false;
    }
    anfitrion == "wallhaven.cc" || anfitrion.ends_with(".wallhaven.cc")
}

/// Un fondo de los resultados.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fondo {
    pub id: String,
    /// Página del fondo en wallhaven.cc.
    pub pagina: String,
    /// La imagen completa.
    pub imagen: String,
    /// Miniatura pequeña (`thumbs.small`).
    pub miniatura: String,
    /// «1920x1080».
    pub resolucion: String,
    /// `general`, `anime` o `people`.
    pub categoria: String,
}

impl Fondo {
    /// Título para la biblioteca de Wallux.
    pub fn titulo(&self) -> String {
        format!("Wallhaven {} ({})", self.id, self.resolucion)
    }

    /// Extensión de la imagen completa (`png` o `jpg`), si es una que Wallux sabe agregar.
    fn extension(&self) -> Option<&'static str> {
        let ext = self.imagen.rsplit('.').next()?.to_ascii_lowercase();
        match ext.as_str() {
            "png" => Some("png"),
            "jpg" | "jpeg" => Some("jpg"),
            _ => None,
        }
    }
}

/// Una página de resultados.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Pagina {
    pub fondos: Vec<Fondo>,
    pub pagina: u32,
    pub ultima: u32,
    pub total: u64,
    pub semilla: Option<String>,
}

impl Pagina {
    pub fn hay_mas(&self) -> bool {
        self.pagina < self.ultima
    }
}

#[derive(Deserialize)]
struct RespuestaJson {
    data: Vec<FondoJson>,
    #[serde(default)]
    meta: MetaJson,
}

#[derive(Deserialize, Default)]
struct MetaJson {
    #[serde(default)]
    current_page: u32,
    #[serde(default)]
    last_page: u32,
    // A veces llega como texto.
    #[serde(default)]
    total: serde_json::Value,
    #[serde(default)]
    seed: Option<String>,
}

#[derive(Deserialize)]
struct FondoJson {
    id: String,
    #[serde(default)]
    url: String,
    path: String,
    #[serde(default)]
    purity: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    resolution: String,
    thumbs: MiniaturasJson,
}

#[derive(Deserialize)]
struct MiniaturasJson {
    small: String,
}

/// Lee la respuesta de la API. Descarta lo que no sea SFW (por si acaso), los ids raros y las
/// direcciones que no son de Wallhaven.
pub fn analizar(json: &[u8]) -> Resultado<Pagina> {
    let r: RespuestaJson =
        serde_json::from_slice(json).map_err(|e| Error::Respuesta(e.to_string()))?;
    let fondos = r
        .data
        .into_iter()
        .filter(|f| f.purity.is_empty() || f.purity == "sfw")
        .filter(|f| es_seguro(&f.id))
        .filter(|f| es_de_wallhaven(&f.path) && es_de_wallhaven(&f.thumbs.small))
        .map(|f| Fondo {
            pagina: if es_de_wallhaven(&f.url) {
                f.url
            } else {
                format!("https://wallhaven.cc/w/{}", f.id)
            },
            id: f.id,
            imagen: f.path,
            miniatura: f.thumbs.small,
            resolucion: f.resolution,
            categoria: f.category,
        })
        .collect();
    let total = match &r.meta.total {
        serde_json::Value::Number(n) => n.as_u64().unwrap_or(0),
        serde_json::Value::String(s) => s.parse().unwrap_or(0),
        _ => 0,
    };
    Ok(Pagina {
        fondos,
        pagina: r.meta.current_page.max(1),
        ultima: r.meta.last_page.max(1),
        total,
        semilla: r.meta.seed.filter(|s| es_seguro(s)),
    })
}

/// Hace la búsqueda.
pub fn buscar(red: &dyn Red, busqueda: &Busqueda) -> Resultado<Pagina> {
    analizar(&red.traer(&busqueda.url(), MAX_BUSQUEDA)?)
}

/// Baja la miniatura de un fondo (bytes de la imagen, sin decodificar).
pub fn bajar_miniatura(red: &dyn Red, fondo: &Fondo) -> Resultado<Vec<u8>> {
    if !es_de_wallhaven(&fondo.miniatura) {
        return Err(Error::Direccion(fondo.miniatura.clone()));
    }
    red.traer(&fondo.miniatura, MAX_MINIATURA)
}

/// Si los bytes empiezan como un PNG o un JPEG.
fn es_imagen(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
}

/// Baja la imagen completa a `carpeta/wallhaven-<id>.<ext>` y devuelve la ruta. Se escribe a un
/// temporal y se renombra, así nunca queda una imagen a medias con el nombre bueno.
pub fn bajar_imagen(red: &dyn Red, fondo: &Fondo, carpeta: &Path) -> Resultado<PathBuf> {
    if !es_de_wallhaven(&fondo.imagen) {
        return Err(Error::Direccion(fondo.imagen.clone()));
    }
    if !es_seguro(&fondo.id) {
        return Err(Error::Respuesta(format!("id raro: {}", fondo.id)));
    }
    let ext = fondo
        .extension()
        .ok_or_else(|| Error::Respuesta(format!("formato no admitido: {}", fondo.imagen)))?;
    let bytes = red.traer(&fondo.imagen, MAX_IMAGEN)?;
    if !es_imagen(&bytes) {
        return Err(Error::Respuesta("lo bajado no es un PNG ni un JPEG".into()));
    }
    std::fs::create_dir_all(carpeta).map_err(|e| Error::Disco(e.to_string()))?;
    let destino = carpeta.join(format!("wallhaven-{}.{ext}", fondo.id));
    let temporal = carpeta.join(format!(".wallhaven-{}.{ext}.parte", fondo.id));
    std::fs::write(&temporal, &bytes)
        .and_then(|()| std::fs::rename(&temporal, &destino))
        .map_err(|e| {
            let _ = std::fs::remove_file(&temporal);
            Error::Disco(e.to_string())
        })?;
    Ok(destino)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Mutex;

    /// Red falsa: devuelve lo guardado para cada dirección y anota lo que se pidió.
    #[derive(Default)]
    struct RedFalsa {
        respuestas: HashMap<String, Vec<u8>>,
        pedidas: Mutex<Vec<String>>,
    }

    impl Red for RedFalsa {
        fn traer(&self, url: &str, tope: usize) -> Resultado<Vec<u8>> {
            self.pedidas.lock().unwrap().push(url.to_owned());
            let bytes = self
                .respuestas
                .get(url)
                .cloned()
                .ok_or_else(|| Error::Red(format!("404 {url}")))?;
            if bytes.len() > tope {
                return Err(Error::Grande(tope));
            }
            Ok(bytes)
        }
    }

    const RESPUESTA: &str = r#"{
        "data": [
            {"id": "94x38z", "url": "https://wallhaven.cc/w/94x38z", "purity": "sfw",
             "category": "anime", "resolution": "1920x1080",
             "path": "https://w.wallhaven.cc/full/94/wallhaven-94x38z.jpg",
             "thumbs": {"small": "https://th.wallhaven.cc/small/94/94x38z.jpg"}},
            {"id": "ab12cd", "url": "https://wallhaven.cc/w/ab12cd", "purity": "sketchy",
             "path": "https://w.wallhaven.cc/full/ab/wallhaven-ab12cd.png",
             "thumbs": {"small": "https://th.wallhaven.cc/small/ab/ab12cd.jpg"}},
            {"id": "zz99zz", "url": "https://malo.example/w/zz99zz", "purity": "sfw",
             "path": "https://malo.example/x.png",
             "thumbs": {"small": "https://th.wallhaven.cc/small/zz/zz99zz.jpg"}},
            {"id": "../x", "purity": "sfw",
             "path": "https://w.wallhaven.cc/full/xx/x.png",
             "thumbs": {"small": "https://th.wallhaven.cc/small/xx/x.jpg"}}
        ],
        "meta": {"current_page": 1, "last_page": 3, "per_page": 24, "total": "60",
                 "seed": "Ab3dE9"}
    }"#;

    fn fondo() -> Fondo {
        analizar(RESPUESTA.as_bytes()).unwrap().fondos.remove(0)
    }

    #[test]
    fn la_busqueda_es_siempre_sfw_y_codifica_el_texto() {
        let b = Busqueda {
            texto: " noche & ciudad ".into(),
            orden: Orden::Recientes,
            pagina: 0,
            semilla: Some("abc".into()),
        };
        assert_eq!(
            b.url(),
            "https://wallhaven.cc/api/v1/search?categories=111&purity=100&sorting=date_added\
             &page=1&q=noche%20%26%20ciudad"
        );
    }

    #[test]
    fn al_azar_sigue_la_semilla_al_pedir_mas() {
        let b = Busqueda {
            orden: Orden::Azar,
            pagina: 1,
            ..Busqueda::default()
        };
        let pagina = analizar(RESPUESTA.as_bytes()).unwrap();
        let siguiente = b.siguiente(&pagina);
        assert_eq!(siguiente.pagina, 2);
        assert!(
            siguiente
                .url()
                .ends_with("sorting=random&page=2&seed=Ab3dE9")
        );
        // Una semilla con caracteres raros no se pega a la dirección.
        let rara = Busqueda {
            semilla: Some("a&b=c".into()),
            ..siguiente
        };
        assert!(!rara.url().contains("seed"));
    }

    #[test]
    fn analizar_descarta_lo_que_no_es_sfw_ni_de_wallhaven() {
        let p = analizar(RESPUESTA.as_bytes()).unwrap();
        let ids: Vec<&str> = p.fondos.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(ids, ["94x38z"]);
        assert_eq!((p.pagina, p.ultima, p.total), (1, 3, 60));
        assert!(p.hay_mas());
        assert_eq!(p.fondos[0].titulo(), "Wallhaven 94x38z (1920x1080)");
        assert!(matches!(analizar(b"<html>"), Err(Error::Respuesta(_))));
    }

    #[test]
    fn solo_direcciones_https_de_wallhaven() {
        assert!(es_de_wallhaven("https://w.wallhaven.cc/full/a.jpg"));
        assert!(es_de_wallhaven("https://wallhaven.cc/api"));
        for mala in [
            "http://w.wallhaven.cc/a.jpg",
            "https://wallhaven.cc.malo.example/a.jpg",
            "https://malowallhaven.cc/a.jpg",
            "https://user@w.wallhaven.cc/a.jpg",
            "https://w.wallhaven.cc:8080/a.jpg",
            "file:///etc/passwd",
        ] {
            assert!(!es_de_wallhaven(mala), "{mala}");
        }
    }

    #[test]
    fn buscar_pide_la_direccion_de_la_api() {
        let b = Busqueda::default();
        let mut red = RedFalsa::default();
        red.respuestas
            .insert(b.url(), RESPUESTA.as_bytes().to_vec());
        let p = buscar(&red, &b).unwrap();
        assert_eq!(p.fondos.len(), 1);
        assert_eq!(*red.pedidas.lock().unwrap(), [b.url()]);
    }

    #[test]
    fn bajar_imagen_la_deja_en_la_carpeta() {
        let dir = tempfile::tempdir().unwrap();
        let f = fondo();
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.extend_from_slice(&[0; 32]);
        let mut red = RedFalsa::default();
        red.respuestas.insert(f.imagen.clone(), jpeg.clone());
        let ruta = bajar_imagen(&red, &f, dir.path()).unwrap();
        assert_eq!(ruta, dir.path().join("wallhaven-94x38z.jpg"));
        assert_eq!(std::fs::read(&ruta).unwrap(), jpeg);
        // No queda el temporal.
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn bajar_imagen_rechaza_lo_que_no_es_imagen() {
        let dir = tempfile::tempdir().unwrap();
        let f = fondo();
        let mut red = RedFalsa::default();
        red.respuestas
            .insert(f.imagen.clone(), b"<html>error</html>".to_vec());
        assert!(matches!(
            bajar_imagen(&red, &f, dir.path()),
            Err(Error::Respuesta(_))
        ));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn no_se_pide_nada_fuera_de_wallhaven() {
        let dir = tempfile::tempdir().unwrap();
        let mut f = fondo();
        f.imagen = "https://malo.example/x.jpg".into();
        f.miniatura = "http://th.wallhaven.cc/small/x.jpg".into();
        let red = RedFalsa::default();
        assert!(matches!(
            bajar_imagen(&red, &f, dir.path()),
            Err(Error::Direccion(_))
        ));
        assert!(matches!(
            bajar_miniatura(&red, &f),
            Err(Error::Direccion(_))
        ));
        assert!(red.pedidas.lock().unwrap().is_empty());
        assert!(matches!(
            Curl.traer("http://wallhaven.cc", 10),
            Err(Error::Direccion(_))
        ));
    }

    #[test]
    fn el_tope_de_la_miniatura_se_respeta() {
        let f = fondo();
        let mut red = RedFalsa::default();
        red.respuestas
            .insert(f.miniatura.clone(), vec![0; MAX_MINIATURA + 1]);
        assert_eq!(bajar_miniatura(&red, &f), Err(Error::Grande(MAX_MINIATURA)));
    }

    #[test]
    fn orden_por_indice() {
        assert_eq!(Orden::de_indice(3), Orden::Azar);
        assert_eq!(Orden::de_indice(-1), Orden::Populares);
        assert_eq!(Orden::de_indice(9), Orden::Populares);
    }
}
