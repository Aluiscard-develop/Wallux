//! Explorar el Workshop de Wallpaper Engine desde Wallux (idea de waywallen).
//!
//! Sin cuenta ni claves: la búsqueda lee la página pública del Workshop (solo saca los números de
//! los fondos) y los datos salen de `ISteamRemoteStorage/GetPublishedFileDetails`, que no pide
//! clave. Suscribirse lo hace el cliente de Steam: Wallux abre la página del fondo en Steam
//! (`steam://url/CommunityFilePage/<id>`) y Steam lo descarga; Wallux nunca guarda la sesión ni
//! la contraseña de Steam. La red va por `curl`, como `wallux salud`, para no meter un cliente
//! HTTP en el binario.

use std::path::{Path, PathBuf};
use std::process::Command;

use nucleo::rutas::Rutas;
use nucleo::{Error, Resultado, steam::APP_WE};
use serde::Serialize;

const BUSCAR: &str = "https://steamcommunity.com/workshop/browse/";
const DETALLES: &str =
    "https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/";
/// Cuántos fondos trae cada página de la búsqueda.
pub const POR_PAGINA: u32 = 30;

/// Cómo ordenar la búsqueda (los mismos órdenes que la web del Workshop).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orden {
    /// Lo más popular de la semana.
    #[default]
    Tendencia,
    Recientes,
    Valorados,
    Suscritos,
}

impl Orden {
    pub const NOMBRES: [&'static str; 4] = ["tendencia", "recientes", "valorados", "suscritos"];

    pub fn desde_texto(t: &str) -> Option<Self> {
        Some(match t {
            "tendencia" | "popular" => Self::Tendencia,
            "recientes" | "nuevos" => Self::Recientes,
            "valorados" => Self::Valorados,
            "suscritos" => Self::Suscritos,
            _ => return None,
        })
    }

    pub fn desde_indice(i: usize) -> Self {
        match i {
            1 => Self::Recientes,
            2 => Self::Valorados,
            3 => Self::Suscritos,
            _ => Self::Tendencia,
        }
    }

    fn parametros(self) -> &'static [&'static str] {
        match self {
            Self::Tendencia => &["browsesort=trend", "days=7"],
            Self::Recientes => &["browsesort=mostrecent"],
            Self::Valorados => &["browsesort=toprated"],
            Self::Suscritos => &["browsesort=totaluniquesubscribers"],
        }
    }
}

/// Etiqueta de Steam para cada tipo de fondo de Wallux.
pub fn etiqueta_de_tipo(tipo: &str) -> Option<&'static str> {
    Some(match tipo {
        "escena" => "Scene",
        "video" => "Video",
        "web" => "Web",
        _ => return None,
    })
}

/// Lo que se busca.
#[derive(Debug, Clone, Default)]
pub struct Busqueda {
    pub texto: String,
    /// `escena`, `video` o `web`.
    pub tipo: Option<String>,
    pub orden: Orden,
    /// Desde 1.
    pub pagina: u32,
    /// También lo que no es para todos los públicos (por defecto solo «Everyone»).
    pub todo_publico: bool,
}

/// Un fondo del Workshop.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Articulo {
    pub id: String,
    pub titulo: String,
    /// `escena`, `video`, `web`, `aplicacion`, `preset` o `""` si no lo dice.
    pub tipo: String,
    pub etiquetas: Vec<String>,
    pub suscripciones: u64,
    pub favoritos: u64,
    pub bytes: u64,
    pub vista_previa: String,
    pub descripcion: String,
    /// Ya está descargado en la biblioteca de Steam.
    pub instalado: bool,
}

impl Articulo {
    /// Solo fondos: las aplicaciones, preajustes y paquetes de recursos no se pueden poner.
    pub fn es_fondo(&self) -> bool {
        matches!(self.tipo.as_str(), "escena" | "video" | "web")
    }

    /// La página del fondo en el cliente de Steam (allí está «Suscribirse»).
    pub fn en_steam(&self) -> String {
        en_steam(&self.id)
    }

    pub fn en_web(&self) -> String {
        format!(
            "https://steamcommunity.com/sharedfiles/filedetails/?id={}",
            self.id
        )
    }
}

pub fn en_steam(id: &str) -> String {
    format!("steam://url/CommunityFilePage/{id}")
}

/// Un número de fondo del Workshop (solo cifras).
pub fn es_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
}

fn curl(args: &[&str]) -> Resultado<String> {
    let s = Command::new("curl")
        .args(["-fsSL", "-g", "--max-time", "20", "-A", "Wallux"])
        .args(args)
        .output()
        .map_err(|e| Error::sistema(format!("no se pudo ejecutar curl: {e}")))?;
    if s.status.success() {
        Ok(String::from_utf8_lossy(&s.stdout).into_owned())
    } else {
        Err(Error::sistema(format!(
            "no se pudo hablar con Steam ({})",
            String::from_utf8_lossy(&s.stderr).trim()
        )))
    }
}

/// Los números de los fondos de una página del Workshop, en orden y sin repetir.
pub fn ids_de_pagina(html: &str) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    // Steam cambió la página: hoy cada fondo es solo un enlace `filedetails/?id=`; las otras dos
    // marcas son de la página de antes y de la de un autor.
    for marca in [
        "id=\"sharedfile_",
        "data-publishedfileid=\"",
        "/sharedfiles/filedetails/?id=",
    ] {
        let mut resto = html;
        while let Some(i) = resto.find(marca) {
            resto = &resto[i + marca.len()..];
            let fin = resto
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(resto.len());
            let id = &resto[..fin];
            if es_id(id) && !ids.iter().any(|x| x == id) {
                ids.push(id.to_owned());
            }
        }
    }
    ids
}

fn numero(v: &serde_json::Value) -> u64 {
    v.as_u64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0)
}

fn tipo_de(etiquetas: &[String]) -> &'static str {
    for e in etiquetas {
        match e.as_str() {
            "Scene" => return "escena",
            "Video" => return "video",
            "Web" => return "web",
            "Application" => return "aplicacion",
            "Preset" => return "preset",
            _ => {}
        }
    }
    ""
}

/// Lee la respuesta de `GetPublishedFileDetails`. Deja fuera lo que no es de Wallpaper Engine o
/// que Steam no encontró. `instalado` queda en `false`.
pub fn articulos_de_detalles(json: &str) -> Resultado<Vec<Articulo>> {
    let v: serde_json::Value = serde_json::from_str(json)
        .map_err(|e| Error::sistema(format!("Steam respondió algo que no se entiende: {e}")))?;
    let lista = v["response"]["publishedfiledetails"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let mut articulos = Vec::new();
    for d in lista {
        let id = d["publishedfileid"].as_str().unwrap_or_default().to_owned();
        let app = numero(&d["consumer_app_id"]);
        if numero(&d["result"]) != 1 || !es_id(&id) || app.to_string() != APP_WE {
            continue;
        }
        let etiquetas: Vec<String> = d["tags"]
            .as_array()
            .map(|t| {
                t.iter()
                    .filter_map(|e| e["tag"].as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let descripcion: String = d["description"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(400)
            .collect();
        articulos.push(Articulo {
            tipo: tipo_de(&etiquetas).to_owned(),
            titulo: d["title"].as_str().unwrap_or(&id).trim().to_owned(),
            suscripciones: numero(&d["subscriptions"]),
            favoritos: numero(&d["favorited"]),
            bytes: numero(&d["file_size"]),
            vista_previa: d["preview_url"].as_str().unwrap_or_default().to_owned(),
            descripcion,
            etiquetas,
            id,
            instalado: false,
        });
    }
    Ok(articulos)
}

/// Marca los que ya están en la carpeta del Workshop de Steam.
pub fn marcar_instalados(rutas: &Rutas, articulos: &mut [Articulo]) {
    let carpeta = rutas.carpetas_de_fondos()[0].clone();
    for a in articulos {
        a.instalado = carpeta.join(&a.id).join("project.json").is_file();
    }
}

/// Los datos de unos fondos (sin clave de Steam).
pub fn detalles(rutas: &Rutas, ids: &[String]) -> Resultado<Vec<Articulo>> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    if let Some(malo) = ids.iter().find(|i| !es_id(i)) {
        return Err(Error::usuario(format!(
            "«{malo}» no es un número del Workshop"
        )));
    }
    let mut args = vec!["-X".to_owned(), "POST".to_owned(), DETALLES.to_owned()];
    args.extend(["--data".to_owned(), format!("itemcount={}", ids.len())]);
    for (i, id) in ids.iter().enumerate() {
        args.extend(["--data".to_owned(), format!("publishedfileids[{i}]={id}")]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut articulos = articulos_de_detalles(&curl(&args)?)?;
    // Steam devuelve en el orden pedido, pero no lo promete.
    articulos.sort_by_key(|a| ids.iter().position(|i| *i == a.id));
    marcar_instalados(rutas, &mut articulos);
    Ok(articulos)
}

/// Los parámetros de la página de búsqueda (sin codificar; `curl --data-urlencode` lo hace).
pub fn parametros_de_busqueda(b: &Busqueda) -> Vec<String> {
    let mut p = vec![
        format!("appid={APP_WE}"),
        "section=readytouseitems".to_owned(),
        format!("numperpage={POR_PAGINA}"),
        format!("p={}", b.pagina.max(1)),
    ];
    p.extend(b.orden.parametros().iter().map(|s| (*s).to_owned()));
    if !b.texto.trim().is_empty() {
        p.push(format!("searchtext={}", b.texto.trim()));
    }
    if let Some(e) = b.tipo.as_deref().and_then(etiqueta_de_tipo) {
        p.push(format!("requiredtags[]={e}"));
    }
    if !b.todo_publico {
        p.push("requiredtags[]=Everyone".to_owned());
    }
    p
}

/// Busca en el Workshop y trae los datos de lo encontrado (solo fondos que se pueden poner).
pub fn buscar(rutas: &Rutas, b: &Busqueda) -> Resultado<Vec<Articulo>> {
    let mut args = vec!["-G".to_owned(), BUSCAR.to_owned()];
    for p in parametros_de_busqueda(b) {
        args.extend(["--data-urlencode".to_owned(), p]);
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let ids = ids_de_pagina(&curl(&args)?);
    let mut articulos = detalles(rutas, &ids)?;
    articulos.retain(Articulo::es_fondo);
    Ok(articulos)
}

/// Carpeta donde se guardan las vistas previas descargadas.
pub fn cache_previas(rutas: &Rutas) -> PathBuf {
    rutas.miniaturas().join("workshop")
}

/// Descarga la vista previa (una vez) y devuelve dónde quedó.
pub fn descargar_previa(carpeta: &Path, a: &Articulo) -> Option<PathBuf> {
    if !es_id(&a.id) || !a.vista_previa.starts_with("https://") {
        return None;
    }
    for ext in ["gif", "jpg", "png", "webp"] {
        let hecha = carpeta.join(format!("{}.{ext}", a.id));
        if hecha.is_file() {
            return Some(hecha);
        }
    }
    std::fs::create_dir_all(carpeta).ok()?;
    let parcial = carpeta.join(format!("{}.parcial", a.id));
    let ok = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "20",
            "--max-filesize",
            "20000000",
            "-o",
        ])
        .arg(&parcial)
        .arg(&a.vista_previa)
        .status()
        .is_ok_and(|s| s.success());
    // La extensión la dice el contenido (las direcciones de Steam no la llevan), para que el
    // lector de imágenes sepa qué es.
    let ext = ok
        .then(|| std::fs::read(&parcial).ok())
        .flatten()
        .and_then(|b| extension(&b));
    let destino = ext.map(|e| carpeta.join(format!("{}.{e}", a.id)));
    if let Some(destino) = destino.filter(|d| std::fs::rename(&parcial, d).is_ok()) {
        Some(destino)
    } else {
        let _ = std::fs::remove_file(&parcial);
        None
    }
}

/// Qué imagen es, por sus primeros bytes.
pub fn extension(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"GIF8") {
        Some("gif")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("jpg")
    } else if bytes.starts_with(b"\x89PNG") {
        Some("png")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// «120 345»: miles separados, como en el resto de la ventana.
pub fn miles(n: u64) -> String {
    let t = n.to_string();
    let mut s = String::with_capacity(t.len() + t.len() / 3);
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i).is_multiple_of(3) {
            s.push('\u{a0}');
        }
        s.push(c);
    }
    s
}

/// Abre la página del fondo en Steam para suscribirse (o en el navegador si no hay Steam).
pub fn abrir_en_steam(id: &str) -> Resultado<()> {
    if !es_id(id) {
        return Err(Error::usuario(format!(
            "«{id}» no es un número del Workshop"
        )));
    }
    let ok = Command::new("xdg-open")
        .arg(en_steam(id))
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(Error::sistema(format!(
            "no se pudo abrir Steam; ábrelo en el navegador: \
             https://steamcommunity.com/sharedfiles/filedetails/?id={id}"
        )))
    }
}

/// Tamaño legible: «12,3 MB».
pub fn tamano(bytes: u64) -> String {
    #[allow(clippy::cast_precision_loss)] // tamaños de archivo: la precisión sobra
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} GB", mb / 1024.0).replace('.', ",")
    } else {
        format!("{mb:.1} MB").replace('.', ",")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn saca_los_ids_de_la_pagina_sin_repetir() {
        let html = r#"<div class="workshopItem"><a href="x?id=111"><div id="sharedfile_111"
            class="workshopItemPreviewHolder"></div></a></div>
            <div id="sharedfile_222" class="workshopItemPreviewHolder"></div>
            <span data-publishedfileid="333"></span><div id="sharedfile_111"></div>
            <div id="sharedfile_"></div>"#;
        assert_eq!(ids_de_pagina(html), ["111", "222", "333"]);
        // La página de hoy: solo enlaces (repetidos en la imagen y en el título).
        let html = r#"<a href="https://steamcommunity.com/sharedfiles/filedetails/?id=1084171187&searchtext=lluvia">
            <img></a><a href="https://steamcommunity.com/sharedfiles/filedetails/?id=1084171187">t</a>
            <a href="https://steamcommunity.com/sharedfiles/filedetails/?id=1556287335">"#;
        assert_eq!(ids_de_pagina(html), ["1084171187", "1556287335"]);
    }

    #[test]
    fn lee_los_detalles_y_deja_fuera_lo_ajeno() {
        let json = r#"{"response":{"result":1,"resultcount":3,"publishedfiledetails":[
            {"publishedfileid":"111","result":1,"consumer_app_id":431960,"title":" Lluvia ",
             "file_size":"5242880","preview_url":"https://x/p.gif","subscriptions":1200,
             "favorited":"30","tags":[{"tag":"Scene"},{"tag":"Everyone"}],"description":"hola"},
            {"publishedfileid":"222","result":9},
            {"publishedfileid":"333","result":1,"consumer_app_id":480,"title":"Otro juego"},
            {"publishedfileid":"444","result":1,"consumer_app_id":431960,"title":"Herramienta",
             "tags":[{"tag":"Application"}]}]}}"#;
        let a = articulos_de_detalles(json).unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0].titulo, "Lluvia");
        assert_eq!(a[0].tipo, "escena");
        assert_eq!(a[0].bytes, 5_242_880);
        assert_eq!(a[0].favoritos, 30);
        assert!(a[0].es_fondo());
        assert!(!a[1].es_fondo());
        assert_eq!(a[0].en_steam(), "steam://url/CommunityFilePage/111");
        assert!(articulos_de_detalles("no es json").is_err());
    }

    #[test]
    fn arma_la_busqueda() {
        let b = Busqueda {
            texto: " lluvia neón ".into(),
            tipo: Some("video".into()),
            orden: Orden::Recientes,
            pagina: 0,
            todo_publico: false,
        };
        let p = parametros_de_busqueda(&b);
        assert!(p.contains(&"appid=431960".to_owned()));
        assert!(p.contains(&"p=1".to_owned()));
        assert!(p.contains(&"browsesort=mostrecent".to_owned()));
        assert!(p.contains(&"searchtext=lluvia neón".to_owned()));
        assert!(p.contains(&"requiredtags[]=Video".to_owned()));
        assert!(p.contains(&"requiredtags[]=Everyone".to_owned()));
        let todo = parametros_de_busqueda(&Busqueda {
            todo_publico: true,
            ..Busqueda::default()
        });
        assert!(todo.contains(&"days=7".to_owned()));
        assert!(
            !todo
                .iter()
                .any(|x| x.starts_with("searchtext") || x.contains("Everyone"))
        );
    }

    #[test]
    fn marca_lo_instalado() {
        let tmp = std::env::temp_dir().join(format!("wallux-ws-{}", std::process::id()));
        let rutas = Rutas {
            steam: tmp.join("steam"),
            config: tmp.join("config"),
            estado: tmp.join("estado"),
            cache: tmp.join("cache"),
            datos: tmp.join("datos"),
            runtime: tmp.join("run"),
            config_usuario: tmp.join("cu"),
        };
        let carpeta = rutas.carpetas_de_fondos()[0].join("111");
        std::fs::create_dir_all(&carpeta).unwrap();
        std::fs::write(carpeta.join("project.json"), "{}").unwrap();
        let mut a = articulos_de_detalles(
            r#"{"response":{"publishedfiledetails":[
            {"publishedfileid":"111","result":1,"consumer_app_id":431960,"tags":[{"tag":"Video"}]},
            {"publishedfileid":"222","result":1,"consumer_app_id":431960,"tags":[{"tag":"Web"}]}]}}"#,
        )
        .unwrap();
        marcar_instalados(&rutas, &mut a);
        assert!(a[0].instalado);
        assert!(!a[1].instalado);
        assert_eq!(a[0].titulo, "111");
        let _ = std::fs::remove_dir_all(tmp);
    }

    #[test]
    fn valida_ids_y_tamanos() {
        assert!(es_id("2345678901"));
        assert!(!es_id("12a"));
        assert!(!es_id(""));
        assert!(abrir_en_steam("1; rm").is_err());
        assert_eq!(tamano(5_242_880), "5,0 MB");
        assert_eq!(tamano(3 * 1_073_741_824), "3,0 GB");
        assert_eq!(Orden::desde_texto("valorados"), Some(Orden::Valorados));
        assert_eq!(Orden::desde_indice(9), Orden::Tendencia);
        assert_eq!(miles(120_345), "120\u{a0}345");
        assert_eq!(miles(999), "999");
        assert_eq!(extension(b"GIF89a.."), Some("gif"));
        assert_eq!(extension(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("jpg"));
        assert_eq!(extension(b"<html>"), None);
    }
}
