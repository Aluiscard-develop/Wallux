//! Fondo de la pantalla de bloqueo (ADR 0005): qué claves de `kscreenlockerrc` pone Wallux para un
//! fondo y el respaldo de las que había, para devolverlas. Lo escribe `kde::bloqueo`.
//!
//! El vídeo va con el fondo «Wallux» (lo reproduce él mismo, callado y sin pausa automática). Las
//! escenas no pueden ir así: las pinta `wallux-render` para los escritorios de Plasma y la pantalla
//! de bloqueo es otro proceso. Ellas, y la web, van con el fondo de imagen de KDE y su vista previa
//! (un GIF se anima).
//!
//! Con «cada pantalla con su fondo» (`wallux bloqueo --por-pantalla`) todo va con el fondo «Wallux»
//! y la lista de [`Pantalla`] en `PorPantalla`: cada ventana del greeter elige la suya con
//! `ui/pantalla.js` (por nombre de salida, luego por posición y tamaño). Las escenas y la web van
//! con su vista previa (`…+imagen`).

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::we::{Fondo, Tipo};
use crate::{Error, Resultado, escribir_atomico};

pub const PLUGIN_IMAGEN: &str = "org.kde.image";
pub const PLUGIN_WALLUX: &str = "com.github.aluiscard.wallux";

/// Una clave de `kscreenlockerrc`; `valor: None` la borra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clave {
    pub grupos: Vec<&'static str>,
    pub clave: &'static str,
    pub valor: Option<String>,
}

fn clave(grupos: &[&'static str], clave: &'static str, valor: Option<String>) -> Clave {
    Clave {
        grupos: grupos.to_vec(),
        clave,
        valor,
    }
}

const GREETER: [&str; 1] = ["Greeter"];
const IMAGEN: [&str; 4] = ["Greeter", "Wallpaper", PLUGIN_IMAGEN, "General"];
const WALLUX: [&str; 4] = ["Greeter", "Wallpaper", PLUGIN_WALLUX, "General"];

/// Lo que se escribe en el grupo del fondo «Wallux», para poder borrarlo al quitar.
const CLAVES_WALLUX: [&str; 8] = [
    "WallpaperSource",
    "WallpaperWorkShopId",
    "MuteAudio",
    "DisplayMode",
    "PausaVentanas",
    "AlBloquear",
    "Transicion",
    "PorPantalla",
];

/// Una pantalla y lo que se ve en ella, para la pantalla de bloqueo y el inicio de sesión. Cómo la
/// encuentra luego el greeter: `ui/pantalla.js`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pantalla {
    /// Número de la pantalla en Plasma.
    pub numero: i32,
    /// Nombre de la salida (`DP-1`), si kscreen lo dio.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nombre: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ancho: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alto: Option<i32>,
    /// `WallpaperSource` para el fondo «Wallux» (`…+video` o `…+imagen`).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fuente: String,
    /// URL de la imagen para el inicio de sesión (la pone `inicio`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub imagen: Option<String>,
    /// URL del vídeo o GIF que va encima de la imagen en el inicio de sesión (la pone `inicio`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animado: Option<String>,
}

impl Pantalla {
    /// La pantalla `numero` en `posicion` con `tamano` (como las da Plasma).
    pub fn nueva(
        numero: i32,
        nombre: Option<String>,
        posicion: Option<(i32, i32)>,
        tamano: Option<(i32, i32)>,
    ) -> Self {
        Self {
            numero,
            nombre,
            x: posicion.map(|p| p.0),
            y: posicion.map(|p| p.1),
            ancho: tamano.map(|t| t.0),
            alto: tamano.map(|t| t.1),
            fuente: String::new(),
            imagen: None,
            animado: None,
        }
    }
}

/// Lo que hay que escribir para que cada pantalla tenga su fondo. La primera de la lista es la que
/// se usa si el greeter no encuentra la suya (una pantalla nueva).
pub fn claves_por_pantalla(lista: &[Pantalla]) -> Resultado<Vec<Clave>> {
    let primera = lista.first().ok_or_else(|| {
        Error::usuario("ninguna pantalla tiene un fondo de Wallux que se pueda ver al bloquear")
    })?;
    let json = serde_json::to_string(lista)
        .map_err(|e| Error::sistema(format!("no se pudo escribir la lista de pantallas: {e}")))?;
    let fijo = |k: &'static str, v: &str| clave(&WALLUX, k, Some(v.to_owned()));
    Ok(vec![
        fijo("WallpaperSource", &primera.fuente),
        clave(&WALLUX, "WallpaperWorkShopId", None),
        fijo("MuteAudio", "true"),
        fijo("DisplayMode", "1"),
        fijo("PausaVentanas", "nunca"),
        fijo("AlBloquear", "nada"),
        fijo("Transicion", "ninguna"),
        fijo("PorPantalla", &json),
        clave(&GREETER, "WallpaperPlugin", Some(PLUGIN_WALLUX.into())),
    ])
}

/// Las claves con valor previo que se guardan en el respaldo, en el orden de [`RespaldoBloqueo`].
pub fn respaldadas() -> [Clave; 3] {
    [
        clave(&GREETER, "WallpaperPlugin", None),
        clave(&IMAGEN, "Image", None),
        clave(&IMAGEN, "PreviewImage", None),
    ]
}

/// Lo que hay que escribir para poner `fondo`. `fuente` es su `WallpaperSource` (el de
/// `kde::fuente_para`).
pub fn claves_para(fondo: &Fondo, fuente: &str) -> Resultado<Vec<Clave>> {
    if fondo.tipo == Tipo::Video {
        let fijo = |k: &'static str, v: &str| clave(&WALLUX, k, Some(v.to_owned()));
        return Ok(vec![
            fijo("WallpaperSource", fuente),
            fijo("WallpaperWorkShopId", &fondo.id),
            fijo("MuteAudio", "true"),
            fijo("DisplayMode", "1"),
            // En la pantalla de bloqueo no hay ventanas que miren, y el bloqueo es justo cuando se ve.
            fijo("PausaVentanas", "nunca"),
            fijo("AlBloquear", "nada"),
            fijo("Transicion", "ninguna"),
            // Una sola para todas: se olvida la lista de «cada pantalla con su fondo».
            clave(&WALLUX, "PorPantalla", None),
            clave(&GREETER, "WallpaperPlugin", Some(PLUGIN_WALLUX.into())),
        ]);
    }
    let vista = fondo.vista_previa.as_ref().ok_or_else(|| {
        Error::usuario(format!(
            "«{}» no trae vista previa: en la pantalla de bloqueo solo van vídeos o fondos con \
             vista previa",
            fondo.titulo
        ))
    })?;
    let url = format!("file://{}", vista.display());
    Ok(vec![
        clave(&IMAGEN, "Image", Some(url.clone())),
        clave(&IMAGEN, "PreviewImage", Some(url)),
        clave(&GREETER, "WallpaperPlugin", Some(PLUGIN_IMAGEN.into())),
    ])
}

/// Lo que hay que escribir para dejar la pantalla de bloqueo como estaba.
pub fn claves_para_quitar(r: &RespaldoBloqueo) -> Vec<Clave> {
    let [plugin, imagen, vista] = respaldadas();
    let mut claves: Vec<Clave> = CLAVES_WALLUX
        .iter()
        .map(|k| clave(&WALLUX, k, None))
        .collect();
    for (mut c, valor) in [(imagen, &r.imagen), (vista, &r.vista), (plugin, &r.plugin)] {
        c.valor.clone_from(valor);
        claves.push(c);
    }
    claves
}

/// Lo que había en la pantalla de bloqueo antes de que Wallux pusiera nada, y si debe seguir al
/// escritorio. Que exista quiere decir que la pantalla de bloqueo es de Wallux.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespaldoBloqueo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plugin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imagen: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vista: Option<String>,
    /// Cambia sola cada vez que Wallux pone un fondo en el escritorio.
    #[serde(default)]
    pub sigue: bool,
    /// Cada pantalla con el último fondo que tuvo (`--por-pantalla`). Va con `sigue`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub por_pantalla: bool,
}

impl RespaldoBloqueo {
    /// `None` si Wallux no ha tocado la pantalla de bloqueo (o ya la devolvió).
    pub fn leer(ruta: &Path) -> Resultado<Option<Self>> {
        match std::fs::read_to_string(ruta) {
            Ok(texto) => toml::from_str(&texto)
                .map(Some)
                .map_err(|e| Error::usuario(format!("{} no es válido: {e}", ruta.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(Error::io(ruta, &e)),
        }
    }

    pub fn guardar(&self, ruta: &Path) -> Resultado<()> {
        let texto = toml::to_string_pretty(self).map_err(|e| {
            Error::sistema(format!(
                "no se pudo escribir el respaldo de la pantalla de bloqueo: {e}"
            ))
        })?;
        escribir_atomico(ruta, texto.as_bytes())
    }

    pub fn borrar(ruta: &Path) -> Resultado<()> {
        match std::fs::remove_file(ruta) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io(ruta, &e)),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use std::path::PathBuf;

    use super::*;

    fn fondo(tipo: Tipo, vista: Option<&str>) -> Fondo {
        Fondo {
            id: "123".into(),
            titulo: "Prueba".into(),
            tipo,
            carpeta: PathBuf::from("/w/123"),
            archivo: "a".into(),
            vista_previa: vista.map(PathBuf::from),
            etiquetas: Vec::new(),
        }
    }

    fn valor<'a>(claves: &'a [Clave], k: &str) -> Option<&'a str> {
        claves.iter().find(|c| c.clave == k)?.valor.as_deref()
    }

    #[test]
    fn el_video_va_con_el_fondo_wallux_callado_y_sin_pausa() {
        let c = claves_para(&fondo(Tipo::Video, None), "file:///w/123/a+video").unwrap();
        assert_eq!(valor(&c, "WallpaperPlugin"), Some(PLUGIN_WALLUX));
        assert_eq!(valor(&c, "WallpaperSource"), Some("file:///w/123/a+video"));
        assert_eq!(valor(&c, "MuteAudio"), Some("true"));
        assert_eq!(valor(&c, "AlBloquear"), Some("nada"));
        assert_eq!(valor(&c, "PausaVentanas"), Some("nunca"));
        // El plugin se cambia al final: cuando el greeter lo lea, su configuración ya está.
        assert_eq!(c.last().unwrap().clave, "WallpaperPlugin");
        assert!(
            c.iter()
                .filter(|c| c.clave != "WallpaperPlugin")
                .all(|c| c.grupos == WALLUX)
        );
    }

    #[test]
    fn escena_y_web_van_con_su_vista_previa() {
        for tipo in [Tipo::Scene, Tipo::Web] {
            let c = claves_para(&fondo(tipo, Some("/w/123/preview.gif")), "x").unwrap();
            assert_eq!(valor(&c, "WallpaperPlugin"), Some(PLUGIN_IMAGEN));
            assert_eq!(valor(&c, "Image"), Some("file:///w/123/preview.gif"));
            assert_eq!(valor(&c, "PreviewImage"), Some("file:///w/123/preview.gif"));
        }
    }

    #[test]
    fn cada_pantalla_va_en_la_lista_y_la_primera_de_reserva() {
        let mut a = Pantalla::nueva(0, Some("DP-1".into()), Some((0, 0)), Some((1920, 1080)));
        a.fuente = "file:///w/1/v.mp4+video".into();
        let mut b = Pantalla::nueva(1, None, Some((1920, 0)), Some((1080, 1920)));
        b.fuente = "file:///w/2/preview.gif+imagen".into();
        let c = claves_por_pantalla(&[a, b]).unwrap();
        assert_eq!(valor(&c, "WallpaperPlugin"), Some(PLUGIN_WALLUX));
        assert_eq!(c.last().unwrap().clave, "WallpaperPlugin");
        assert_eq!(
            valor(&c, "WallpaperSource"),
            Some("file:///w/1/v.mp4+video")
        );
        let lista: serde_json::Value =
            serde_json::from_str(valor(&c, "PorPantalla").unwrap()).unwrap();
        assert_eq!(lista[0]["nombre"], "DP-1");
        assert_eq!(lista[1]["alto"], 1920);
        assert!(lista[1].get("nombre").is_none(), "sin nombre no se inventa");
        assert!(claves_por_pantalla(&[]).is_err());
        // Volver a una sola borra la lista.
        let una = claves_para(&fondo(Tipo::Video, None), "x").unwrap();
        assert!(
            una.iter()
                .any(|c| c.clave == "PorPantalla" && c.valor.is_none())
        );
    }

    #[test]
    fn sin_vista_previa_no_se_puede() {
        let e = claves_para(&fondo(Tipo::Scene, None), "x").unwrap_err();
        assert!(e.to_string().contains("vista previa"));
    }

    #[test]
    fn quitar_devuelve_lo_de_antes_y_borra_lo_de_wallux() {
        let r = RespaldoBloqueo {
            plugin: None,
            imagen: Some("file:///fondo.png".into()),
            vista: None,
            sigue: true,
            por_pantalla: false,
        };
        let c = claves_para_quitar(&r);
        assert_eq!(c.last().unwrap().clave, "WallpaperPlugin");
        assert_eq!(c.last().unwrap().valor, None, "no había: se borra");
        assert_eq!(valor(&c, "Image"), Some("file:///fondo.png"));
        assert_eq!(valor(&c, "PreviewImage"), None);
        for k in CLAVES_WALLUX {
            assert!(
                c.iter()
                    .any(|c| c.clave == k && c.grupos == WALLUX && c.valor.is_none())
            );
        }
    }

    #[test]
    fn respaldo_guarda_lee_y_borra() {
        let dir = std::env::temp_dir().join(format!("wallux-bloqueo-{}", std::process::id()));
        let ruta = dir.join("bloqueo.toml");
        assert_eq!(RespaldoBloqueo::leer(&ruta).unwrap(), None);
        let r = RespaldoBloqueo {
            plugin: Some("org.kde.image".into()),
            imagen: Some("file:///a b.png".into()),
            vista: None,
            sigue: true,
            por_pantalla: true,
        };
        r.guardar(&ruta).unwrap();
        assert_eq!(RespaldoBloqueo::leer(&ruta).unwrap(), Some(r));
        RespaldoBloqueo::borrar(&ruta).unwrap();
        RespaldoBloqueo::borrar(&ruta).unwrap();
        assert_eq!(RespaldoBloqueo::leer(&ruta).unwrap(), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
