//! Agregar fondos propios: una imagen, un vídeo, una carpeta web o un proyecto de Wallpaper Engine
//! exportado. Se copian a la carpeta de Wallux (`~/.local/share/wallux/fondos/<id>/`) con un
//! `project.json` escrito por Wallux, así el plugin los dibuja como cualquier otro fondo y nunca se
//! escribe en las carpetas de Wallpaper Engine.
//!
//! Una imagen se envuelve en una página web con la imagen incrustada (`data:`), porque el plugin
//! no tiene tipo «imagen» y así no depende de que la página pueda leer otros archivos locales.
//!
//! Un shader (`.glsl`, `.frag`), igual: una página que lo pinta con WebGL a pantalla completa
//! (estilo Shadertoy o GLSL Sandbox), con tamaño y velocidad en sus propiedades.
//!
//! Un modelo 3D glTF (`.glb`, `.gltf`; idea de waywallen), igual: una página con un visor WebGL2
//! propio (`plantillas/modelo.html`) y el modelo incrustado en `modelo.js`, con giro, cámara,
//! luz, fondo y animación en sus propiedades.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[cfg(test)]
use crate::we::Tipo;
use crate::we::{Fondo, leer_fondo};
use crate::{Error, Resultado, escribir_atomico};

/// Prefijo de los ids de los fondos agregados: nunca choca con un id numérico del Workshop.
pub const PREFIJO: &str = "wallux-";

const VIDEOS: [&str; 6] = ["mp4", "webm", "mkv", "mov", "avi", "m4v"];
const IMAGENES: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];
const SHADERS: [&str; 4] = ["glsl", "frag", "fs", "shader"];
const PLANTILLA_SHADER: &str = include_str!("plantillas/shader.html");
const MODELOS: [&str; 2] = ["glb", "gltf"];
const PLANTILLA_MODELO: &str = include_str!("plantillas/modelo.html");

/// Cómo se optimizan las imágenes al agregarlas (`agregar.toml`, idea de skwd-wall): se reducen a
/// `lado_maximo` y se guardan en JPEG (o PNG si tienen transparencia) solo si así ocupan menos o
/// había que reducirlas. Los GIF no se tocan (pueden ser animados). El trabajo con píxeles lo hace
/// quien llama (ver [`agregar_con`]): este módulo no decodifica imágenes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Optimizar {
    pub activo: bool,
    /// Lado mayor en píxeles.
    pub lado_maximo: u32,
    /// Calidad JPEG (1–100).
    pub calidad: u8,
}

impl Default for Optimizar {
    fn default() -> Self {
        Self {
            activo: true,
            lado_maximo: 3840,
            calidad: 90,
        }
    }
}

/// Lados que se ofrecen en la ventana.
pub const LADOS: [u32; 5] = [1920, 2560, 3840, 5120, 7680];

impl Optimizar {
    pub fn leer(ruta: &Path) -> Resultado<Self> {
        match std::fs::read_to_string(ruta) {
            Ok(texto) => toml::from_str(&texto)
                .map_err(|e| Error::usuario(format!("{} no es válido: {e}", ruta.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::io(ruta, &e)),
        }
    }

    pub fn guardar(&self, ruta: &Path) -> Resultado<()> {
        let texto = toml::to_string_pretty(self)
            .map_err(|e| Error::sistema(format!("no se pudo escribir {}: {e}", ruta.display())))?;
        escribir_atomico(ruta, texto.as_bytes())
    }
}

/// Recibe los bytes de una imagen y su extensión; devuelve la versión optimizada y su extensión
/// nueva, o `None` para dejarla como está.
pub type Ajuste<'a> = &'a dyn Fn(&[u8], &str) -> Option<(Vec<u8>, String)>;

/// Qué se va a agregar, según la ruta de origen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Imagen,
    Video,
    /// Carpeta con `index.html`.
    Web,
    /// Carpeta con su propio `project.json` (un fondo de Wallpaper Engine copiado o exportado).
    Proyecto,
    /// Un sombreador de fragmentos GLSL.
    Shader,
    /// Un modelo 3D glTF 2.0.
    Modelo,
}

fn extension(ruta: &Path) -> String {
    ruta.extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// Elegir el `project.json` o el `index.html` de una carpeta es elegir la carpeta (los diálogos
/// de abrir archivo no siempre dejan elegir carpetas).
pub fn normalizar(origen: &Path) -> &Path {
    let nombre = origen
        .file_name()
        .map(|n| n.to_string_lossy().to_ascii_lowercase());
    match (nombre.as_deref(), origen.parent()) {
        (Some("project.json" | "index.html"), Some(carpeta)) if origen.is_file() => carpeta,
        _ => origen,
    }
}

/// Lo que es `origen`, o un error que explica qué se acepta.
pub fn clasificar(origen: &Path) -> Resultado<Clase> {
    let origen = normalizar(origen);
    if origen.is_dir() {
        if origen.join("project.json").is_file() {
            return Ok(Clase::Proyecto);
        }
        if origen.join("index.html").is_file() {
            return Ok(Clase::Web);
        }
        return Err(Error::usuario(format!(
            "{} no tiene project.json ni index.html: no parece un fondo",
            origen.display()
        )));
    }
    if !origen.is_file() {
        return Err(Error::usuario(format!("no existe {}", origen.display())));
    }
    let ext = extension(origen);
    if VIDEOS.contains(&ext.as_str()) {
        Ok(Clase::Video)
    } else if IMAGENES.contains(&ext.as_str()) {
        Ok(Clase::Imagen)
    } else if SHADERS.contains(&ext.as_str()) {
        Ok(Clase::Shader)
    } else if MODELOS.contains(&ext.as_str()) {
        Ok(Clase::Modelo)
    } else if ext == "html" || ext == "htm" {
        Err(Error::usuario(
            "para un fondo web elige la carpeta que contiene el index.html (con sus scripts e imágenes)",
        ))
    } else {
        Err(Error::usuario(format!(
            "no sé usar «{}» como fondo: elige una imagen ({}), un vídeo ({}), un shader ({}), \
             un modelo 3D ({}) o una carpeta web",
            origen
                .file_name()
                .map_or_else(Default::default, |n| n.to_string_lossy()),
            IMAGENES.join(", "),
            VIDEOS.join(", "),
            SHADERS.join(", "),
            MODELOS.join(", ")
        )))
    }
}

/// Parte legible de un id: minúsculas, letras y números ASCII separados por guiones.
pub fn slug(titulo: &str) -> String {
    let mut salida = String::new();
    for c in titulo.chars().flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            otro => otro,
        };
        if c.is_ascii_alphanumeric() {
            salida.push(c);
        } else if !salida.is_empty() && !salida.ends_with('-') {
            salida.push('-');
        }
        if salida.len() >= 40 {
            break;
        }
    }
    let salida = salida.trim_end_matches('-');
    if salida.is_empty() {
        "fondo".into()
    } else {
        salida.into()
    }
}

/// Id libre en `destino` para este título (`wallux-mi-fondo`, `wallux-mi-fondo-2`…).
fn id_libre(destino: &Path, titulo: &str) -> String {
    let base = format!("{PREFIJO}{}", slug(titulo));
    let mut id = base.clone();
    let mut n = 2;
    while destino.join(&id).exists() || destino.join(format!(".{id}.tmp")).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Título por defecto: el nombre del archivo o de la carpeta, sin extensión.
fn titulo_de(origen: &Path) -> String {
    origen
        .file_stem()
        .map(|n| {
            n.to_string_lossy()
                .replace(['_', '.'], " ")
                .trim()
                .to_owned()
        })
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "Fondo".into())
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(datos: &[u8]) -> String {
    let mut salida = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let b = [
            trozo[0],
            trozo.get(1).copied().unwrap_or(0),
            trozo.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= trozo.len() {
                salida.push(char::from(BASE64[((n >> (18 - 6 * i)) & 63) as usize]));
            } else {
                salida.push('=');
            }
        }
    }
    salida
}

fn mime(ext: &str) -> &'static str {
    match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        _ => "image/bmp",
    }
}

/// Página que llena la pantalla con la imagen (recortando lo que sobra, como «rellenar»).
pub fn pagina_de_imagen(datos: &[u8], ext: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>Wallux</title><style>\
         html,body{{margin:0;width:100%;height:100%;overflow:hidden;background:#000}}\
         body{{background:url(\"data:{};base64,{}\") center/cover no-repeat}}\
         </style></head><body></body></html>\n",
        mime(ext),
        base64(datos)
    )
}

/// Página que pinta el shader `codigo` en toda la pantalla. `None` si el texto no puede ir dentro
/// de la página tal cual (no es texto o cierra la etiqueta `<script>`).
pub fn pagina_de_shader(codigo: &str) -> Option<String> {
    if codigo.to_ascii_lowercase().contains("</script") || codigo.contains('\0') {
        return None;
    }
    Some(PLANTILLA_SHADER.replace("/*WALLUX_SHADER*/", codigo))
}

/// Propiedades de un fondo de shader: tamaño de la imagen (menos = más ligero) y velocidad.
fn propiedades_de_shader() -> Value {
    json!({
        "escala": {"type": "slider", "text": "Tamaño de la imagen (%)", "value": 100,
                   "min": 25, "max": 100, "step": 5, "order": 0},
        "velocidad": {"type": "slider", "text": "Velocidad (%)", "value": 100,
                      "min": 0, "max": 300, "step": 10, "order": 1},
    })
}

/// Propiedades de un fondo de modelo 3D (las lee `plantillas/modelo.html`).
fn propiedades_de_modelo() -> Value {
    json!({
        "giro": {"type": "slider", "text": "Velocidad de giro", "value": 30,
                 "min": -100, "max": 100, "step": 5, "order": 0},
        "altura": {"type": "slider", "text": "Altura de la cámara (°)", "value": 12,
                   "min": -10, "max": 60, "step": 1, "order": 1},
        "distancia": {"type": "slider", "text": "Distancia (%)", "value": 100,
                      "min": 50, "max": 250, "step": 5, "order": 2},
        "exposicion": {"type": "slider", "text": "Luz (%)", "value": 100,
                       "min": 20, "max": 300, "step": 10, "order": 3},
        "animacion": {"type": "slider", "text": "Animación (-1 = quieto)", "value": 0,
                      "min": -1, "max": 20, "step": 1, "order": 4},
        "velanim": {"type": "slider", "text": "Velocidad de la animación (%)", "value": 100,
                    "min": 0, "max": 300, "step": 10, "order": 5},
        "colorarriba": {"type": "color", "text": "Color del fondo (arriba)",
                        "value": "0.16 0.19 0.26", "order": 6},
        "colorabajo": {"type": "color", "text": "Color del fondo (abajo)",
                       "value": "0.03 0.035 0.05", "order": 7},
        "sombra": {"type": "bool", "text": "Sombra en el suelo", "value": true, "order": 8},
    })
}

/// `modelo.js` para la página del modelo: el `.glb` en base64, o el `.gltf` con sus archivos
/// (búferes e imágenes al lado) metidos dentro como `data:`, para no leer archivos locales.
pub fn modelo_js(origen: &Path) -> Resultado<String> {
    let datos = std::fs::read(origen).map_err(|e| Error::io(origen, &e))?;
    if datos.starts_with(b"glTF") {
        return Ok(format!(
            "window.WALLUX_MODELO={{glb:\"{}\"}};\n",
            base64(&datos)
        ));
    }
    let mut gltf: Value = serde_json::from_slice(&datos)
        .map_err(|_| Error::usuario(format!("{} no parece un modelo glTF", origen.display())))?;
    if gltf.get("asset").is_none() {
        return Err(Error::usuario(format!(
            "{} no parece un modelo glTF (falta «asset»)",
            origen.display()
        )));
    }
    let carpeta = origen.parent().unwrap_or(Path::new("."));
    for lista in ["buffers", "images"] {
        let Some(cosas) = gltf.get_mut(lista).and_then(Value::as_array_mut) else {
            continue;
        };
        for cosa in cosas {
            let Some(uri) = cosa.get("uri").and_then(Value::as_str) else {
                continue;
            };
            if uri.starts_with("data:") {
                continue;
            }
            let nombre = decodificar_uri(uri);
            // Solo archivos al lado del modelo o debajo: nada de `..` ni rutas absolutas.
            let relativa = Path::new(&nombre);
            if relativa.is_absolute()
                || relativa
                    .components()
                    .any(|c| !matches!(c, std::path::Component::Normal(_)))
            {
                return Err(Error::usuario(format!(
                    "el modelo pide un archivo fuera de su carpeta: {uri}"
                )));
            }
            let archivo = carpeta.join(relativa);
            let bytes = std::fs::read(&archivo).map_err(|e| Error::io(&archivo, &e))?;
            let tipo = if lista == "buffers" {
                "application/octet-stream"
            } else {
                mime(&extension(&archivo))
            };
            cosa["uri"] = format!("data:{tipo};base64,{}", base64(&bytes)).into();
        }
    }
    Ok(format!("window.WALLUX_MODELO={{gltf:{gltf}}};\n"))
}

/// `%20` y compañía de una URI relativa.
fn decodificar_uri(uri: &str) -> String {
    let b = uri.as_bytes();
    let mut salida = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = |c: u8| char::from(c).to_digit(16);
        if b[i] == b'%'
            && let (Some(a), Some(c)) = (
                b.get(i + 1).copied().and_then(hex),
                b.get(i + 2).copied().and_then(hex),
            )
        {
            salida.push(u8::try_from(a * 16 + c).unwrap_or(b'?'));
            i += 3;
        } else {
            salida.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&salida).into_owned()
}

/// Copia una carpeta entera (solo archivos y carpetas normales; los enlaces simbólicos se saltan
/// para no sacar nada de fuera).
fn copiar_carpeta(origen: &Path, destino: &Path) -> Resultado<()> {
    std::fs::create_dir_all(destino).map_err(|e| Error::io(destino, &e))?;
    for entrada in std::fs::read_dir(origen).map_err(|e| Error::io(origen, &e))? {
        let entrada = entrada.map_err(|e| Error::io(origen, &e))?;
        let tipo = entrada
            .file_type()
            .map_err(|e| Error::io(&entrada.path(), &e))?;
        let hacia = destino.join(entrada.file_name());
        if tipo.is_dir() {
            copiar_carpeta(&entrada.path(), &hacia)?;
        } else if tipo.is_file() {
            std::fs::copy(entrada.path(), &hacia).map_err(|e| Error::io(&entrada.path(), &e))?;
        }
    }
    Ok(())
}

fn copiar(origen: &Path, destino: &Path) -> Resultado<()> {
    std::fs::copy(origen, destino)
        .map(drop)
        .map_err(|e| Error::io(origen, &e))
}

fn escribir_proyecto(carpeta: &Path, proyecto: &Value) -> Resultado<()> {
    let texto = serde_json::to_string_pretty(proyecto)
        .map_err(|e| Error::sistema(format!("no se pudo escribir project.json: {e}")))?;
    escribir_atomico(&carpeta.join("project.json"), texto.as_bytes())
}

/// Busca una vista previa ya hecha en una carpeta web (`preview.jpg`, `preview.png`…).
fn vista_previa_en(carpeta: &Path) -> Option<String> {
    ["preview.jpg", "preview.png", "preview.gif", "preview.jpeg"]
        .into_iter()
        .find(|n| carpeta.join(n).is_file())
        .map(str::to_owned)
}

/// Llena la carpeta `temporal` con el fondo listo para usar.
fn preparar(
    origen: &Path,
    clase: Clase,
    temporal: &Path,
    titulo: &str,
    etiquetas: &[String],
    ajuste: Ajuste,
) -> Resultado<()> {
    let mut proyecto = match clase {
        Clase::Proyecto => {
            copiar_carpeta(origen, temporal)?;
            let ruta = temporal.join("project.json");
            let texto = std::fs::read_to_string(&ruta).map_err(|e| Error::io(&ruta, &e))?;
            let texto = texto.strip_prefix('\u{feff}').unwrap_or(&texto);
            serde_json::from_str(texto).map_err(|e| {
                Error::usuario(format!(
                    "el project.json de {} no es válido: {e}",
                    origen.display()
                ))
            })?
        }
        Clase::Web => {
            copiar_carpeta(origen, temporal)?;
            let mut p = json!({"type": "web", "file": "index.html"});
            if let Some(previa) = vista_previa_en(temporal) {
                p["preview"] = previa.into();
            }
            p
        }
        Clase::Video => {
            std::fs::create_dir_all(temporal).map_err(|e| Error::io(temporal, &e))?;
            let nombre = format!("video.{}", extension(origen));
            copiar(origen, &temporal.join(&nombre))?;
            json!({"type": "video", "file": nombre})
        }
        Clase::Imagen => {
            std::fs::create_dir_all(temporal).map_err(|e| Error::io(temporal, &e))?;
            let ext = extension(origen);
            let datos = std::fs::read(origen).map_err(|e| Error::io(origen, &e))?;
            let (datos, ext) = ajuste(&datos, &ext).unwrap_or((datos, ext));
            let previa = format!("preview.{ext}");
            std::fs::write(temporal.join(&previa), &datos)
                .map_err(|e| Error::io(&temporal.join(&previa), &e))?;
            let pagina = temporal.join("index.html");
            std::fs::write(&pagina, pagina_de_imagen(&datos, &ext))
                .map_err(|e| Error::io(&pagina, &e))?;
            json!({"type": "web", "file": "index.html", "preview": previa})
        }
        Clase::Shader => {
            std::fs::create_dir_all(temporal).map_err(|e| Error::io(temporal, &e))?;
            let codigo = std::fs::read_to_string(origen).map_err(|e| Error::io(origen, &e))?;
            let pagina = pagina_de_shader(&codigo).ok_or_else(|| {
                Error::usuario(format!("{} no parece un shader GLSL", origen.display()))
            })?;
            let ruta = temporal.join("index.html");
            std::fs::write(&ruta, pagina).map_err(|e| Error::io(&ruta, &e))?;
            let copia = temporal.join(format!("shader.{}", extension(origen)));
            copiar(origen, &copia)?;
            json!({"type": "web", "file": "index.html",
                   "general": {"properties": propiedades_de_shader()}})
        }
        Clase::Modelo => {
            std::fs::create_dir_all(temporal).map_err(|e| Error::io(temporal, &e))?;
            let js = modelo_js(origen)?;
            let ruta = temporal.join("modelo.js");
            std::fs::write(&ruta, js).map_err(|e| Error::io(&ruta, &e))?;
            let pagina = temporal.join("index.html");
            std::fs::write(&pagina, PLANTILLA_MODELO).map_err(|e| Error::io(&pagina, &e))?;
            json!({"type": "web", "file": "index.html",
                   "general": {"properties": propiedades_de_modelo()}})
        }
    };
    if !proyecto.is_object() {
        return Err(Error::usuario(format!(
            "el project.json de {} no tiene el formato esperado",
            origen.display()
        )));
    }
    proyecto["title"] = titulo.into();
    if !etiquetas.is_empty() {
        proyecto["tags"] = etiquetas.into();
    }
    // Para distinguirlos si alguien abre la carpeta.
    proyecto["wallux"] = json!({"origen": origen.to_string_lossy()});
    escribir_proyecto(temporal, &proyecto)
}

/// Copia `origen` a `destino/<id>/` y devuelve el fondo ya listo. `titulo` vacío o `None` usa el
/// nombre del archivo (o el título del `project.json` si es un proyecto).
pub fn agregar(
    origen: &Path,
    destino: &Path,
    titulo: Option<&str>,
    etiquetas: &[String],
) -> Resultado<Fondo> {
    agregar_con(origen, destino, titulo, etiquetas, &|_, _| None)
}

/// Como [`agregar`], pasando una imagen por `ajuste` antes de guardarla.
pub fn agregar_con(
    origen: &Path,
    destino: &Path,
    titulo: Option<&str>,
    etiquetas: &[String],
    ajuste: Ajuste,
) -> Resultado<Fondo> {
    let clase = clasificar(origen)?;
    let origen = normalizar(origen);
    let origen_real = origen.canonicalize().map_err(|e| Error::io(origen, &e))?;
    if let Ok(destino_real) = destino.canonicalize()
        && origen_real.starts_with(&destino_real)
    {
        return Err(Error::usuario("ese fondo ya está en la carpeta de Wallux"));
    }
    let titulo = match titulo.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => t.to_owned(),
        None if clase == Clase::Proyecto => {
            leer_fondo(origen).map_or_else(|| titulo_de(origen), |f| f.titulo)
        }
        None => titulo_de(origen),
    };
    if clase == Clase::Proyecto && leer_fondo(origen).is_none() {
        return Err(Error::usuario(format!(
            "{} tiene project.json pero el plugin no puede ponerlo (¿tipo application o sin archivo?)",
            origen.display()
        )));
    }

    std::fs::create_dir_all(destino).map_err(|e| Error::io(destino, &e))?;
    let id = id_libre(destino, &titulo);
    let temporal = destino.join(format!(".{id}.tmp"));
    let final_ = destino.join(&id);
    let hecho = preparar(&origen_real, clase, &temporal, &titulo, etiquetas, ajuste)
        .and_then(|()| std::fs::rename(&temporal, &final_).map_err(|e| Error::io(&final_, &e)));
    if let Err(e) = hecho {
        let _ = std::fs::remove_dir_all(&temporal);
        return Err(e);
    }
    leer_fondo(&final_).ok_or_else(|| {
        Error::sistema(format!(
            "se copió a {} pero no se pudo leer como fondo",
            final_.display()
        ))
    })
}

/// Carpeta de los fondos agregados dentro de la de datos de Wallux.
pub fn carpeta(datos: &Path) -> PathBuf {
    datos.join("fondos")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Dir(PathBuf);
    impl Dir {
        fn nuevo(nombre: &str) -> Self {
            let d = std::env::temp_dir()
                .join(format!("wallux-agregar-{nombre}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Self(d)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn base64_como_el_estandar() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64(&[0xff, 0xfe]), "//4=");
    }

    #[test]
    fn slug_legible() {
        assert_eq!(slug("Mi Atardecer (4K)"), "mi-atardecer-4k");
        assert_eq!(slug("Año nuevo — playa"), "ano-nuevo-playa");
        assert_eq!(slug("  ¡¿?!  "), "fondo");
        assert!(slug(&"x".repeat(100)).len() <= 40);
    }

    #[test]
    fn clasifica_y_explica_lo_que_no_sirve() {
        let d = Dir::nuevo("clase");
        let web = d.0.join("web");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join("index.html"), "<p>").unwrap();
        std::fs::write(d.0.join("a.MP4"), "v").unwrap();
        std::fs::write(d.0.join("b.jpeg"), "i").unwrap();
        std::fs::write(d.0.join("c.html"), "h").unwrap();
        std::fs::write(d.0.join("d.txt"), "t").unwrap();
        assert_eq!(clasificar(&web).unwrap(), Clase::Web);
        assert_eq!(clasificar(&d.0.join("a.MP4")).unwrap(), Clase::Video);
        assert_eq!(clasificar(&d.0.join("b.jpeg")).unwrap(), Clase::Imagen);
        assert!(clasificar(&d.0.join("c.html")).is_err());
        assert!(clasificar(&d.0.join("d.txt")).is_err());
        assert!(clasificar(&d.0.join("no-existe.png")).is_err());
        assert!(clasificar(&d.0).is_err(), "carpeta sin index.html");
        assert_eq!(clasificar(&web.join("index.html")).unwrap(), Clase::Web);
        assert_eq!(normalizar(&web.join("index.html")), web);
    }

    #[test]
    fn agrega_un_shader_como_pagina_web() {
        let d = Dir::nuevo("shader");
        let origen = d.0.join("ondas.frag");
        let codigo = "void mainImage(out vec4 c, in vec2 p) { c = vec4(p / iResolution.xy, \
                      0.5 + 0.5 * sin(iTime), 1.0); }";
        std::fs::write(&origen, codigo).unwrap();
        assert_eq!(clasificar(&origen).unwrap(), Clase::Shader);
        let destino = d.0.join("fondos");
        let fondo = agregar(&origen, &destino, None, &[]).unwrap();
        assert_eq!(fondo.tipo, Tipo::Web);
        let html = std::fs::read_to_string(fondo.ruta_archivo()).unwrap();
        assert!(html.contains(codigo) && !html.contains("/*WALLUX_SHADER*/"));
        assert!(destino.join(&fondo.id).join("shader.frag").is_file());
        let proyecto: Value = serde_json::from_str(
            &std::fs::read_to_string(destino.join(&fondo.id).join("project.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(proyecto["general"]["properties"]["escala"]["value"], 100);
        // Lo que cerraría la etiqueta de la página no entra.
        assert_eq!(pagina_de_shader("x </SCRIPT> y"), None);
    }

    #[test]
    fn agrega_un_modelo_3d_como_pagina_web() {
        let d = Dir::nuevo("modelo");
        let destino = d.0.join("fondos");
        // Un .glb: va entero en base64.
        let glb = d.0.join("Zorro.glb");
        std::fs::write(&glb, b"glTF\x02\0\0\0").unwrap();
        assert_eq!(clasificar(&glb).unwrap(), Clase::Modelo);
        let f = agregar(&glb, &destino, None, &[]).unwrap();
        assert_eq!((f.titulo.as_str(), f.tipo), ("Zorro", Tipo::Web));
        let js = std::fs::read_to_string(f.carpeta.join("modelo.js")).unwrap();
        assert_eq!(
            js,
            format!(
                "window.WALLUX_MODELO={{glb:\"{}\"}};\n",
                base64(b"glTF\x02\0\0\0")
            )
        );
        let html = std::fs::read_to_string(f.ruta_archivo()).unwrap();
        assert!(html.contains("<script src=\"modelo.js\">"));
        let proyecto: Value =
            serde_json::from_str(&std::fs::read_to_string(f.carpeta.join("project.json")).unwrap())
                .unwrap();
        assert_eq!(proyecto["general"]["properties"]["giro"]["value"], 30);

        // Un .gltf: sus archivos de al lado entran como data:.
        let carpeta = d.0.join("pato");
        std::fs::create_dir_all(carpeta.join("tex")).unwrap();
        std::fs::write(carpeta.join("pato 0.bin"), b"abc").unwrap();
        std::fs::write(carpeta.join("tex/piel.png"), b"PNG").unwrap();
        let gltf = carpeta.join("pato.gltf");
        std::fs::write(
            &gltf,
            r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"pato%200.bin","byteLength":3}],
                "images":[{"uri":"tex/piel.png"},{"uri":"data:image/png;base64,AA=="}]}"#,
        )
        .unwrap();
        let js = modelo_js(&gltf).unwrap();
        assert!(
            js.contains("data:application/octet-stream;base64,YWJj"),
            "{js}"
        );
        assert!(js.contains("data:image/png;base64,UE5H"), "{js}");
        assert!(js.contains("data:image/png;base64,AA=="));

        // Nada fuera de su carpeta, y lo que no es glTF se dice.
        std::fs::write(
            &gltf,
            r#"{"asset":{},"buffers":[{"uri":"../secreto.bin"}]}"#,
        )
        .unwrap();
        assert!(modelo_js(&gltf).is_err());
        std::fs::write(&gltf, r#"{"buffers":[]}"#).unwrap();
        assert!(modelo_js(&gltf).is_err());
        std::fs::write(&gltf, "no").unwrap();
        assert!(agregar(&gltf, &destino, None, &[]).is_err());
        assert_eq!(decodificar_uri("a%20b%zz"), "a b%zz");
    }

    #[test]
    fn agrega_una_imagen_como_pagina_web() {
        let d = Dir::nuevo("imagen");
        let origen = d.0.join("Mi playa.png");
        std::fs::write(&origen, b"PNG!").unwrap();
        let destino = d.0.join("fondos");
        let fondo = agregar(&origen, &destino, None, &["Playa".into()]).unwrap();
        assert_eq!(fondo.id, "wallux-mi-playa");
        assert_eq!(fondo.titulo, "Mi playa");
        assert_eq!(fondo.tipo, Tipo::Web);
        assert_eq!(fondo.etiquetas, ["Playa"]);
        assert_eq!(
            fondo.vista_previa,
            Some(destino.join("wallux-mi-playa/preview.png"))
        );
        let html = std::fs::read_to_string(fondo.ruta_archivo()).unwrap();
        assert!(html.contains("data:image/png;base64,UE5HIQ=="));
        assert!(origen.exists(), "el original no se toca");

        // Otro con el mismo nombre no pisa al primero.
        let otro = agregar(&origen, &destino, Some(" "), &[]).unwrap();
        assert_eq!(otro.id, "wallux-mi-playa-2");
        assert!(!destino.join(".wallux-mi-playa-2.tmp").exists());

        // Con ajuste: se guarda lo que devuelve, con su extensión.
        let ajustada = agregar_con(&origen, &destino, Some("Ajustada"), &[], &|datos, ext| {
            assert_eq!((datos, ext), (&b"PNG!"[..], "png"));
            Some((b"JPG".to_vec(), "jpg".into()))
        })
        .unwrap();
        assert_eq!(
            ajustada.vista_previa,
            Some(destino.join("wallux-ajustada/preview.jpg"))
        );
        let html = std::fs::read_to_string(ajustada.ruta_archivo()).unwrap();
        assert!(html.contains("data:image/jpeg;base64,SlBH"), "{html}");
    }

    #[test]
    fn ajustes_de_optimizar() {
        let d = Dir::nuevo("optimizar");
        let ruta = d.0.join("agregar.toml");
        assert_eq!(Optimizar::leer(&ruta).unwrap(), Optimizar::default());
        let o = Optimizar {
            activo: false,
            lado_maximo: 2560,
            calidad: 80,
        };
        o.guardar(&ruta).unwrap();
        assert_eq!(Optimizar::leer(&ruta).unwrap(), o);
        std::fs::write(&ruta, "lado_maximo = 1920\n").unwrap();
        let parcial = Optimizar::leer(&ruta).unwrap();
        assert!(parcial.activo && parcial.lado_maximo == 1920 && parcial.calidad == 90);
    }

    #[test]
    fn agrega_video_web_y_proyecto() {
        let d = Dir::nuevo("varios");
        let destino = d.0.join("fondos");

        let video = d.0.join("clip.webm");
        std::fs::write(&video, b"webm").unwrap();
        let f = agregar(&video, &destino, Some("Lluvia"), &[]).unwrap();
        assert_eq!((f.id.as_str(), f.tipo), ("wallux-lluvia", Tipo::Video));
        assert_eq!(std::fs::read(f.ruta_archivo()).unwrap(), b"webm");

        let web = d.0.join("reloj");
        std::fs::create_dir_all(web.join("js")).unwrap();
        std::fs::write(web.join("index.html"), "<script src=js/a.js>").unwrap();
        std::fs::write(web.join("js/a.js"), "1").unwrap();
        std::fs::write(web.join("preview.jpg"), "j").unwrap();
        let f = agregar(&web.join("index.html"), &destino, None, &[]).unwrap();
        assert_eq!((f.titulo.as_str(), f.tipo), ("reloj", Tipo::Web));
        assert!(f.carpeta.join("js/a.js").is_file());
        assert_eq!(f.vista_previa, Some(f.carpeta.join("preview.jpg")));

        let proyecto = d.0.join("123456");
        std::fs::create_dir_all(&proyecto).unwrap();
        std::fs::write(
            proyecto.join("project.json"),
            r#"{"type":"scene","file":"scene.pkg","title":"Ciudad","tags":["Sci-Fi"]}"#,
        )
        .unwrap();
        std::fs::write(proyecto.join("scene.pkg"), "pkg").unwrap();
        let f = agregar(&proyecto, &destino, None, &[]).unwrap();
        assert_eq!(
            (f.id.as_str(), f.titulo.as_str(), f.tipo),
            ("wallux-ciudad", "Ciudad", Tipo::Scene)
        );
        assert_eq!(f.etiquetas, ["Sci-Fi"]);
        let original = std::fs::read_to_string(proyecto.join("project.json")).unwrap();
        assert!(
            !original.contains("wallux"),
            "el project.json original no se toca"
        );

        // Lo que ya está en la carpeta de Wallux no se vuelve a copiar.
        assert!(agregar(&f.carpeta, &destino, None, &[]).is_err());
        // Un proyecto que el plugin no puede poner se rechaza sin dejar restos.
        let app = d.0.join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(
            app.join("project.json"),
            r#"{"type":"application","file":"a.exe"}"#,
        )
        .unwrap();
        assert!(agregar(&app, &destino, None, &[]).is_err());
        assert_eq!(std::fs::read_dir(&destino).unwrap().count(), 3);
    }
}
