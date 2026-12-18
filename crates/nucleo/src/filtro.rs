//! Búsqueda en la biblioteca: texto, tipo y etiquetas, combinables.

use crate::metadatos::{Familia, Forma, Metadatos};
use crate::we::{Fondo, Tipo};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filtro {
    /// Se busca en el título, el id y las etiquetas, sin distinguir mayúsculas ni tildes. Una
    /// palabra que empieza por `-` excluye los fondos que la tengan.
    pub texto: String,
    /// Vacío = cualquier tipo.
    pub tipos: Vec<Tipo>,
    /// El fondo debe tener todas estas etiquetas.
    pub etiquetas: Vec<String>,
}

/// Minúsculas y sin tildes, para que «video» encuentre «Vídeo».
pub fn normalizar(texto: &str) -> String {
    texto
        .chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            otro => otro,
        })
        .collect()
}

impl Filtro {
    pub fn vacio(&self) -> bool {
        self.texto.trim().is_empty() && self.tipos.is_empty() && self.etiquetas.is_empty()
    }

    pub fn coincide(&self, fondo: &Fondo) -> bool {
        self.coincide_con(fondo, None)
    }

    /// Como `coincide`, con las medidas del fondo para las condiciones de metadatos del texto
    /// (`ancho:1920..3840`, `duracion:<30s`, `tamano:>=10MiB`, `color:azul`, `forma:alto`…; ver
    /// [`Condicion`]). Sin medidas, esas condiciones no se cumplen.
    pub fn coincide_con(&self, fondo: &Fondo, meta: Option<&Metadatos>) -> bool {
        if !self.tipos.is_empty() && !self.tipos.contains(&fondo.tipo) {
            return false;
        }
        if !self
            .etiquetas
            .iter()
            .all(|e| fondo.etiquetas.iter().any(|f| f.eq_ignore_ascii_case(e)))
        {
            return false;
        }
        let texto = self.texto.trim();
        if texto.is_empty() {
            return true;
        }
        let titulo = normalizar(&fondo.titulo);
        let etiquetas: Vec<String> = fondo.etiquetas.iter().map(|e| normalizar(e)).collect();
        let tiene = |palabra: &str| {
            titulo.contains(palabra)
                || fondo.id.contains(palabra)
                || etiquetas.iter().any(|e| e.contains(palabra))
        };
        let cumple = |termino: &str| match Condicion::leer(termino) {
            Some(c) => c.cumple(fondo, meta),
            None => tiene(&normalizar(termino)),
        };
        texto.split_whitespace().all(|palabra| {
            let (negar, resto) = match palabra.strip_prefix('-') {
                Some(r) => (true, r),
                None => (false, palabra),
            };
            if resto.is_empty() {
                return true;
            }
            // `a|b`: basta con uno. En `color:rojo|azul` la clave vale para los siguientes.
            let clave = resto.split_once(':').map(|(c, _)| c);
            let alguno = resto
                .split('|')
                .filter(|t| !t.is_empty())
                .enumerate()
                .any(|(i, t)| match clave {
                    Some(c) if i > 0 && !t.contains(':') => cumple(&format!("{c}:{t}")),
                    _ => cumple(t),
                });
            alguno != negar
        })
    }

    /// Si el texto tiene condiciones que necesitan medidas (color, forma, resolución, duración o
    /// peso): sin ellas no hace falta medir ni abrir archivos.
    pub fn usa_medidas(&self) -> bool {
        self.texto
            .split(|c: char| c.is_whitespace() || c == '|')
            .map(|t| t.trim_start_matches('-'))
            .filter_map(Condicion::leer)
            .any(|c| !matches!(c, Condicion::Tipo(_) | Condicion::Etiqueta(_)))
    }

    pub fn aplicar<'a>(&self, fondos: impl IntoIterator<Item = &'a Fondo>) -> Vec<&'a Fondo> {
        fondos.into_iter().filter(|f| self.coincide(f)).collect()
    }
}

/// Una condición de metadatos del texto de búsqueda: `clave:valor`. Claves (en español o en
/// inglés): `tipo`/`type`, `etiqueta`/`tag`, `color`/`colour`, `forma`/`shape`,
/// `ancho`/`width`, `alto`/`height`, `duracion`/`duration` y `tamano`/`size`. Los números
/// admiten `a..b`, `<x`, `<=x`, `>x`, `>=x` o `x`; la duración, `s`, `m` y `h` (segundos si no
/// lleva unidad); el tamaño, `KB`, `MB`, `GB`, `KiB`, `MiB` y `GiB` (bytes si no lleva).
#[derive(Debug, Clone, PartialEq)]
pub enum Condicion {
    Tipo(Tipo),
    Etiqueta(String),
    Color(Familia),
    Forma(Forma),
    Ancho(Rango),
    Alto(Rango),
    /// En milisegundos.
    Duracion(Rango),
    /// En bytes.
    Tamano(Rango),
}

/// Rango cerrado de números (`f64` para admitir `1.5GiB`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rango {
    pub desde: f64,
    pub hasta: f64,
}

impl Rango {
    pub(crate) fn contiene(self, v: f64) -> bool {
        (self.desde..=self.hasta).contains(&v)
    }

    /// `unidad` convierte cada número (con su sufijo) a la medida de la condición.
    pub(crate) fn leer(texto: &str, unidad: impl Fn(&str) -> Option<f64>) -> Option<Self> {
        let rango = |desde, hasta| Some(Rango { desde, hasta });
        if let Some((a, b)) = texto.split_once("..") {
            let desde = if a.is_empty() { 0.0 } else { unidad(a)? };
            let hasta = if b.is_empty() {
                f64::INFINITY
            } else {
                unidad(b)?
            };
            return rango(desde, hasta);
        }
        // Lo más largo primero: `<=` antes que `<`.
        if let Some(v) = texto.strip_prefix("<=") {
            return rango(0.0, unidad(v)?);
        }
        if let Some(v) = texto.strip_prefix(">=") {
            return rango(unidad(v)?, f64::INFINITY);
        }
        if let Some(v) = texto.strip_prefix('<') {
            let v = unidad(v)?;
            return rango(0.0, v - v.abs().max(1.0) * 1e-9);
        }
        if let Some(v) = texto.strip_prefix('>') {
            let v = unidad(v)?;
            return rango(v + v.abs().max(1.0) * 1e-9, f64::INFINITY);
        }
        let v = unidad(texto.strip_prefix('=').unwrap_or(texto))?;
        rango(v, v)
    }
}

fn numero_con_sufijo(texto: &str, sufijos: &[(&str, f64)]) -> Option<f64> {
    let bajo = texto.to_ascii_lowercase();
    for &(sufijo, factor) in sufijos {
        if let Some(n) = bajo.strip_suffix(sufijo) {
            let n: f64 = n.trim().parse().ok()?;
            return Some(n * factor);
        }
    }
    bajo.parse().ok()
}

fn milisegundos(texto: &str) -> Option<f64> {
    // Sin unidad, segundos.
    if let Ok(segundos) = texto.parse::<f64>() {
        return Some(segundos * 1000.0);
    }
    numero_con_sufijo(
        texto,
        &[
            ("ms", 1.0),
            ("min", 60_000.0),
            ("s", 1000.0),
            ("m", 60_000.0),
            ("h", 3_600_000.0),
        ],
    )
}

fn bytes(texto: &str) -> Option<f64> {
    const K: f64 = 1024.0;
    numero_con_sufijo(
        texto,
        &[
            ("kib", K),
            ("mib", K * K),
            ("gib", K * K * K),
            ("kb", 1e3),
            ("mb", 1e6),
            ("gb", 1e9),
            ("k", K),
            ("m", K * K),
            ("g", K * K * K),
            ("b", 1.0),
        ],
    )
}

fn pixeles(texto: &str) -> Option<f64> {
    numero_con_sufijo(texto, &[("px", 1.0)])
}

impl Condicion {
    /// `None` si el término no es una condición (se busca como palabra).
    pub fn leer(termino: &str) -> Option<Self> {
        let (clave, valor) = termino.split_once(':')?;
        if valor.is_empty() {
            return None;
        }
        Some(match normalizar(clave).as_str() {
            "tipo" | "type" => Condicion::Tipo(match normalizar(valor).as_str() {
                "escena" | "scene" | "we" => Tipo::Scene,
                "video" | "vid" => Tipo::Video,
                "web" => Tipo::Web,
                _ => return None,
            }),
            "etiqueta" | "tag" => Condicion::Etiqueta(normalizar(valor)),
            "color" | "colour" => Condicion::Color(Familia::desde_texto(valor)?),
            "forma" | "shape" => Condicion::Forma(match normalizar(valor).as_str() {
                "ancho" | "ancha" | "horizontal" | "wide" | "landscape" => Forma::Ancha,
                "alto" | "alta" | "vertical" | "tall" | "portrait" => Forma::Alta,
                "cuadrado" | "cuadrada" | "square" => Forma::Cuadrada,
                _ => return None,
            }),
            "ancho" | "width" | "w" => Condicion::Ancho(Rango::leer(valor, pixeles)?),
            "alto" | "height" | "h" => Condicion::Alto(Rango::leer(valor, pixeles)?),
            "duracion" | "duration" | "dur" => {
                Condicion::Duracion(Rango::leer(valor, milisegundos)?)
            }
            "tamano" | "size" | "peso" => Condicion::Tamano(Rango::leer(valor, bytes)?),
            _ => return None,
        })
    }

    pub fn cumple(&self, fondo: &Fondo, meta: Option<&Metadatos>) -> bool {
        let numero = |v: Option<f64>, r: &Rango| v.is_some_and(|v| r.contiene(v));
        // Las medidas caben de sobra en f64.
        #[allow(clippy::cast_precision_loss)]
        match self {
            Condicion::Tipo(t) => fondo.tipo == *t,
            Condicion::Etiqueta(e) => fondo
                .etiquetas
                .iter()
                .any(|f| normalizar(f).contains(e.as_str())),
            Condicion::Color(c) => meta.is_some_and(|m| m.familia() == *c),
            // Una página web se adapta a cualquier pantalla: vale para todas las formas.
            Condicion::Forma(f) => {
                fondo.tipo == Tipo::Web || meta.and_then(Metadatos::forma) == Some(*f)
            }
            Condicion::Ancho(r) => {
                numero(meta.filter(|m| m.ancho > 0).map(|m| f64::from(m.ancho)), r)
            }
            Condicion::Alto(r) => numero(meta.filter(|m| m.alto > 0).map(|m| f64::from(m.alto)), r),
            Condicion::Duracion(r) => numero(meta.and_then(|m| m.duracion_ms).map(|d| d as f64), r),
            Condicion::Tamano(r) => numero(meta.filter(|m| m.bytes > 0).map(|m| m.bytes as f64), r),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::path::PathBuf;

    fn fondo(id: &str, titulo: &str, tipo: Tipo, etiquetas: &[&str]) -> Fondo {
        Fondo {
            id: id.into(),
            titulo: titulo.into(),
            tipo,
            carpeta: PathBuf::from("/w"),
            archivo: "x".into(),
            vista_previa: None,
            etiquetas: etiquetas.iter().map(|&e| e.to_owned()).collect(),
        }
    }

    #[test]
    fn combina_texto_tipo_y_etiquetas() {
        let fondos = [
            fondo("111", "Ciudad Neón", Tipo::Video, &["Cyberpunk", "Anime"]),
            fondo("222", "Bosque de noche", Tipo::Scene, &["Anime"]),
            fondo("333", "Reloj web", Tipo::Web, &[]),
        ];
        let ids = |f: &Filtro| {
            f.aplicar(&fondos)
                .iter()
                .map(|f| f.id.clone())
                .collect::<Vec<_>>()
        };

        assert_eq!(ids(&Filtro::default()).len(), 3);
        let neon = Filtro {
            texto: "  ciudad NEON ".into(),
            ..Filtro::default()
        };
        assert_eq!(ids(&neon), ["111"]);
        let anime = Filtro {
            etiquetas: vec!["anime".into()],
            ..Filtro::default()
        };
        assert_eq!(ids(&anime), ["111", "222"]);
        let escenas_anime = Filtro {
            tipos: vec![Tipo::Scene],
            ..anime
        };
        assert_eq!(ids(&escenas_anime), ["222"]);
        assert_eq!(
            ids(&Filtro {
                texto: "33".into(),
                ..Filtro::default()
            }),
            ["333"]
        );
        let nada = Filtro {
            texto: "nada".into(),
            ..Filtro::default()
        };
        assert_eq!(ids(&nada), Vec::<String>::new());
        let por_etiqueta = Filtro {
            texto: "cyber".into(),
            ..Filtro::default()
        };
        assert_eq!(ids(&por_etiqueta), ["111"]);
        let sin_anime = Filtro {
            texto: "-anime -".into(),
            ..Filtro::default()
        };
        assert_eq!(ids(&sin_anime), ["333"]);
        assert!(Filtro::default().vacio());
    }

    #[test]
    fn normaliza_tildes() {
        assert_eq!(normalizar("Vídeo ÁRBOL"), "video arbol");
    }

    #[test]
    fn condiciones_de_metadatos() {
        let video = fondo("1", "Lluvia", Tipo::Video, &["Anime", "Noche"]);
        let meta = Metadatos {
            ancho: 3840,
            alto: 2160,
            bytes: 20 * 1024 * 1024,
            duracion_ms: Some(25_000),
            color: 220,
            ..Metadatos::default()
        };
        let pasa = |texto: &str| {
            Filtro {
                texto: texto.into(),
                ..Filtro::default()
            }
            .coincide_con(&video, Some(&meta))
        };
        assert!(pasa("width:1920..3840"));
        assert!(pasa("ancho:>=3840 alto:<3000"));
        assert!(!pasa("ancho:>3840"));
        assert!(pasa("duration:<30s"));
        assert!(!pasa("duracion:<20"));
        assert!(pasa("duracion:..1m"));
        assert!(pasa("size:>=10MiB"));
        assert!(!pasa("tamano:<1MB"));
        assert!(pasa("color:azul forma:ancha"));
        assert!(pasa("color:rojo|azul"));
        assert!(pasa("-color:rojo"));
        assert!(!pasa("-forma:wide"));
        assert!(pasa("type:video tag:anim"));
        assert!(pasa("bosque|lluvia"));
        assert!(!pasa("etiqueta:ciudad"));
        // Lo que no es condición se busca como palabra; sin medidas, no se cumplen.
        assert!(!pasa("xyz:1"));
        assert!(
            !Filtro {
                texto: "ancho:>1".into(),
                ..Filtro::default()
            }
            .coincide(&video)
        );
    }
}
