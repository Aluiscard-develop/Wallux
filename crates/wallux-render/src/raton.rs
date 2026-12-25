//! Posición del ratón para el parallax y los efectos que siguen al cursor.
//!
//! Plasma no le pasa el cursor al fondo, así que un script de KWin (`empaquetado/kwin/wallux-raton`)
//! llama a `Cursor("x y")` en el servicio de D-Bus de `wallux-render` con la posición global en
//! píxeles lógicos. Aquí se guarda; cada pantalla la convierte a sus coordenadas.
//!
//! El mismo servicio atiende `Silencio(nodo, si)`: el fondo de Plasma pide callar la escena de su
//! pantalla (pausa automática con «silenciar», `pausa.js`) sin pararla.
//!
//! Y lo que necesitan los guiones de SceneScript que no sale del cursor: `Clic(tipo, "x y")`
//! cuando se aprieta o se suelta el botón izquierdo sobre el escritorio (lo manda `Escena.qml`,
//! que sabe si encima hay un icono), y `Medio(tipo, json)` con la música que suena (MPRIS, de
//! `Musica.qml`). Se apuntan en una lista con número; cada escena lee lo nuevo en cada cuadro.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// Nombre en el bus de sesión e interfaz.
pub const SERVICIO: &str = "com.github.aluiscard.WalluxRender";

/// Avisos que se guardan para las escenas que aún no los leyeron.
const AVISOS_GUARDADOS: usize = 64;

/// Algo que les pasa a los guiones.
#[derive(Debug, Clone, PartialEq)]
pub enum Aviso {
    /// Botón izquierdo apretado (`true`) o suelto, en píxeles lógicos del escritorio global.
    Boton { abajo: bool, x: f32, y: f32 },
    /// Música: `tipo` es `status`, `properties`, `playback`, `timeline` o `thumbnail`, y `datos`,
    /// el objeto en JSON con los nombres de Wallpaper Engine.
    Medio { tipo: String, datos: String },
}

#[derive(Debug, Default)]
struct Registro {
    /// Número del último aviso.
    ultimo: u64,
    avisos: VecDeque<(u64, Aviso)>,
    /// Lo último de cada tipo de música, para la escena que arranca después.
    medio: BTreeMap<String, String>,
}

/// Última posición global del cursor y los avisos para los guiones.
#[derive(Debug, Default)]
pub struct Raton {
    /// `x` e `y` como `f32` empaquetados; `u64::MAX` = aún no se sabe.
    xy: AtomicU64,
    registro: Mutex<Registro>,
}

impl Raton {
    pub fn nuevo() -> Self {
        Self {
            xy: AtomicU64::new(u64::MAX),
            registro: Mutex::default(),
        }
    }

    fn registro(&self) -> std::sync::MutexGuard<'_, Registro> {
        self.registro
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn apuntar(&self, aviso: Aviso) {
        let mut r = self.registro();
        if let Aviso::Medio { tipo, datos } = &aviso {
            r.medio.insert(tipo.clone(), datos.clone());
        }
        r.ultimo += 1;
        let n = r.ultimo;
        r.avisos.push_back((n, aviso));
        while r.avisos.len() > AVISOS_GUARDADOS {
            r.avisos.pop_front();
        }
    }

    /// Botón izquierdo apretado o suelto en `x`, `y` (también mueve el cursor allí).
    pub fn boton(&self, abajo: bool, x: f32, y: f32) {
        self.poner(x, y);
        self.apuntar(Aviso::Boton { abajo, x, y });
    }

    /// Cambio en la música que suena.
    pub fn medio(&self, tipo: &str, datos: &str) {
        self.apuntar(Aviso::Medio {
            tipo: tipo.to_owned(),
            datos: datos.to_owned(),
        });
    }

    /// Avisos posteriores a `visto` y el número del último. Con `visto` en `None` (la escena
    /// acaba de empezar), el estado de la música de ahora, sin los botones de antes.
    pub fn avisos_desde(&self, visto: Option<u64>) -> (Vec<Aviso>, u64) {
        let r = self.registro();
        let nuevos = match visto {
            None => r
                .medio
                .iter()
                .map(|(tipo, datos)| Aviso::Medio {
                    tipo: tipo.clone(),
                    datos: datos.clone(),
                })
                .collect(),
            Some(v) => r
                .avisos
                .iter()
                .filter(|(n, _)| *n > v)
                .map(|(_, a)| a.clone())
                .collect(),
        };
        (nuevos, r.ultimo)
    }

    pub fn poner(&self, x: f32, y: f32) {
        let valor = (u64::from(x.to_bits()) << 32) | u64::from(y.to_bits());
        self.xy.store(valor, Ordering::Relaxed);
    }

    /// Posición global, si el script de KWin ya mandó alguna.
    pub fn leer(&self) -> Option<[f32; 2]> {
        let v = self.xy.load(Ordering::Relaxed);
        #[allow(clippy::cast_possible_truncation)] // se desempaquetan los 32 bits de cada uno
        (v != u64::MAX).then(|| [f32::from_bits((v >> 32) as u32), f32::from_bits(v as u32)])
    }

    /// Posición dentro de una pantalla en `origen` de tamaño `tam`, de 0 a 1 (y hacia abajo).
    /// `None` si no se sabe o el cursor está en otra pantalla.
    pub fn en_pantalla(&self, origen: [i32; 2], tam: [u32; 2]) -> Option<[f32; 2]> {
        let [x, y] = self.leer()?;
        relativo([x, y], origen, tam)
    }
}

/// Un punto global dentro de una pantalla en `origen` de tamaño `tam`, de 0 a 1. `None` si cae
/// fuera.
pub fn relativo([x, y]: [f32; 2], origen: [i32; 2], tam: [u32; 2]) -> Option<[f32; 2]> {
    #[allow(clippy::cast_precision_loss)] // coordenadas de pantalla
    let (u, v) = (
        (x - origen[0] as f32) / tam[0].max(1) as f32,
        (y - origen[1] as f32) / tam[1].max(1) as f32,
    );
    ((0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v)).then_some([u, v])
}

/// Nodos de `PipeWire` cuyas escenas deben ir sin sonido, y a qué velocidad va cada una (la del
/// fondo y la cámara lenta de la pausa automática, `Velocidad(nodo, v)`).
#[derive(Debug, Default)]
pub struct Silencios {
    nodos: Mutex<BTreeSet<u32>>,
    velocidades: Mutex<BTreeMap<u32, f32>>,
    /// Nodos cuya escena se suelta de la memoria («liberar» de la pausa automática).
    liberados: Mutex<BTreeSet<u32>>,
}

impl Silencios {
    /// `1` (o nada) es la normal; se limita a 0–4.
    pub fn poner_velocidad(&self, nodo: u32, v: f32) {
        let mut mapa = self
            .velocidades
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let v = if v.is_finite() {
            v.clamp(0.0, 4.0)
        } else {
            1.0
        };
        if (v - 1.0).abs() < f32::EPSILON {
            mapa.remove(&nodo);
        } else {
            mapa.insert(nodo, v);
        }
    }

    pub fn velocidad(&self, nodo: u32) -> f32 {
        self.velocidades
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(&nodo)
            .copied()
            .unwrap_or(1.0)
    }

    pub fn poner(&self, nodo: u32, si: bool) {
        let mut nodos = self
            .nodos
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if si {
            nodos.insert(nodo);
        } else {
            nodos.remove(&nodo);
        }
    }

    pub fn liberar(&self, nodo: u32, si: bool) {
        let mut nodos = self
            .liberados
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if si {
            nodos.insert(nodo);
        } else {
            nodos.remove(&nodo);
        }
    }

    pub fn liberado(&self, nodo: u32) -> bool {
        self.liberados
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&nodo)
    }

    pub fn tiene(&self, nodo: u32) -> bool {
        self.nodos
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(&nodo)
    }
}

struct Servicio(
    Arc<Raton>,
    Arc<Silencios>,
    Arc<crate::ritmo::Ritmos>,
    Arc<crate::dpms::Apagadas>,
);

/// `"x y"` en dos números.
fn par(texto: &str) -> Option<(f32, f32)> {
    let mut partes = texto
        .split_whitespace()
        .filter_map(|t| t.parse::<f32>().ok());
    Some((partes.next()?, partes.next()?))
}

/// Los colores de la carátula, como los da Wallpaper Engine (`MediaThumbnailEvent`), con los
/// componentes de 0 a 1. Solo carátulas de archivo (`file://`): Wallux no baja nada de la red.
pub fn colores_caratula(url: &str) -> String {
    let sin = serde_json::json!({
        "hasThumbnail": false,
        "primaryColor": [0.0, 0.0, 0.0], "secondaryColor": [0.0, 0.0, 0.0],
        "tertiaryColor": [0.0, 0.0, 0.0], "textColor": [1.0, 1.0, 1.0],
        "highContrastColor": [1.0, 1.0, 1.0],
    });
    let Some(ruta) = url.strip_prefix("file://") else {
        return sin.to_string();
    };
    let ruta = ruta.replace("%20", " ");
    let Ok(imagen) = image::open(&ruta) else {
        return sin.to_string();
    };
    let pequena = imagen.thumbnail(48, 48).to_rgb8();
    let pixeles: Vec<[u8; 3]> = pequena.pixels().map(|p| p.0).collect();
    #[allow(clippy::cast_precision_loss)] // como mucho 48×48 píxeles
    let n = pixeles.len().max(1) as f32;
    let mut media = [0.0f32; 3];
    for p in &pixeles {
        for k in 0..3 {
            media[k] += f32::from(p[k]) / 255.0 / n;
        }
    }
    let oscura = 0.299 * media[0] + 0.587 * media[1] + 0.114 * media[2] < 0.5;
    let paleta = nucleo::tema::paleta(pixeles.iter().copied(), oscura);
    let uno = |c: nucleo::tema::Rgb| {
        [
            f32::from(c.0) / 255.0,
            f32::from(c.1) / 255.0,
            f32::from(c.2) / 255.0,
        ]
    };
    let (texto, contraste) = if oscura {
        ([1.0, 1.0, 1.0], [1.0, 1.0, 0.6])
    } else {
        ([0.0, 0.0, 0.0], [0.1, 0.1, 0.3])
    };
    serde_json::json!({
        "hasThumbnail": true,
        "primaryColor": media,
        "secondaryColor": uno(paleta.acento),
        "tertiaryColor": uno(paleta.boton),
        "textColor": texto,
        "highContrastColor": contraste,
    })
    .to_string()
}

#[zbus::interface(name = "com.github.aluiscard.WalluxRender")]
impl Servicio {
    /// `"x y"` en píxeles lógicos del escritorio global (texto: los números de los scripts de
    /// KWin no siempre llegan con el mismo tipo de D-Bus).
    fn cursor(&self, posicion: &str) {
        if let Some((x, y)) = par(posicion) {
            self.0.poner(x, y);
        }
    }

    /// `tipo`: `apretar` o `soltar`; `posicion` como en `cursor`.
    fn clic(&self, tipo: &str, posicion: &str) {
        if let Some((x, y)) = par(posicion) {
            self.0.boton(tipo == "apretar", x, y);
        }
    }

    /// `tipo` como en Wallpaper Engine; `caratula` lleva la dirección de la imagen y aquí se
    /// convierte en sus colores (`thumbnail`).
    fn medio(&self, tipo: &str, datos: &str) {
        if tipo == "caratula" {
            let url: String = serde_json::from_str(datos).unwrap_or_default();
            self.0.medio("thumbnail", &colores_caratula(&url));
        } else {
            self.0.medio(tipo, datos);
        }
    }

    fn silencio(&self, nodo: u32, si: bool) {
        self.1.poner(nodo, si);
    }

    /// Velocidad de la escena de ese nodo (1 = normal; 0,25 = cámara lenta).
    fn velocidad(&self, nodo: u32, v: f64) {
        #[allow(clippy::cast_possible_truncation)] // se limita a 0–4
        self.1.poner_velocidad(nodo, v as f32);
    }

    /// Cada cuánto sale un cuadro por pantalla (`crate::ritmo`), en JSON.
    fn ritmo(&self) -> String {
        self.2.informe()
    }

    /// Que la escena de ese nodo suelte la memoria (`si`) o vuelva a cargarse.
    fn liberar(&self, nodo: u32, si: bool) {
        self.1.liberar(nodo, si);
    }

    /// Nombres de las salidas apagadas (DPMS), en JSON: `["DP-2"]`.
    fn apagadas(&self) -> String {
        self.3.informe()
    }
}

/// Publica el servicio en el bus de sesión. Mientras viva la conexión, atiende llamadas.
pub fn publicar(
    raton: Arc<Raton>,
    silencios: Arc<Silencios>,
    ritmos: Arc<crate::ritmo::Ritmos>,
    apagadas: Arc<crate::dpms::Apagadas>,
) -> zbus::Result<zbus::Connection> {
    zbus::block_on(async {
        zbus::connection::Builder::session()
            .name(SERVICIO)
            .serve_at("/", Servicio(raton, silencios, ritmos, apagadas))
            .build()
            .await
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn situa_el_cursor_en_cada_pantalla() {
        let r = Raton::nuevo();
        assert_eq!(r.leer(), None);
        r.poner(2400.0, 540.0);
        assert_eq!(r.leer(), Some([2400.0, 540.0]));
        assert_eq!(r.en_pantalla([0, 0], [1920, 1080]), None);
        assert_eq!(r.en_pantalla([1920, 0], [960, 1080]), Some([0.5, 0.5]));
    }

    #[test]
    fn guarda_los_avisos_para_cada_escena() {
        let r = Raton::nuevo();
        r.medio("playback", r#"{"state":1}"#);
        r.boton(true, 10.0, 20.0);
        // Una escena nueva ve la música de ahora, no los clics de antes.
        let (nuevos, n) = r.avisos_desde(None);
        assert_eq!(nuevos.len(), 1);
        assert!(matches!(&nuevos[0], Aviso::Medio { tipo, .. } if tipo == "playback"));
        assert_eq!(r.leer(), Some([10.0, 20.0]));
        r.boton(false, 12.0, 20.0);
        let (nuevos, m) = r.avisos_desde(Some(n));
        assert_eq!(
            nuevos,
            vec![Aviso::Boton {
                abajo: false,
                x: 12.0,
                y: 20.0
            }]
        );
        assert_eq!(r.avisos_desde(Some(m)).0, vec![]);
        for _ in 0..100 {
            r.boton(true, 0.0, 0.0);
        }
        assert_eq!(r.avisos_desde(Some(0)).0.len(), AVISOS_GUARDADOS);
    }

    #[test]
    fn colores_de_la_caratula() {
        let dir = std::env::temp_dir().join(format!("wallux-caratula-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("roja.png");
        image::RgbImage::from_pixel(8, 8, image::Rgb([200, 20, 20]))
            .save(&ruta)
            .unwrap();
        let v: serde_json::Value =
            serde_json::from_str(&colores_caratula(&format!("file://{}", ruta.display()))).unwrap();
        assert_eq!(v["hasThumbnail"], true);
        assert!(v["primaryColor"][0].as_f64().unwrap() > 0.7);
        assert_eq!(v["textColor"][0], 1.0);
        let lejos: serde_json::Value =
            serde_json::from_str(&colores_caratula("https://x/y.jpg")).unwrap();
        assert_eq!(lejos["hasThumbnail"], false);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recuerda_que_nodos_van_callados() {
        let s = Silencios::default();
        assert!(!s.tiene(42));
        s.poner(42, true);
        s.poner(42, true);
        assert!(s.tiene(42) && !s.tiene(7));
        s.poner(42, false);
        assert!(!s.tiene(42));
        assert!((s.velocidad(42) - 1.0).abs() < 1e-6);
        s.poner_velocidad(42, 0.25);
        assert!((s.velocidad(42) - 0.25).abs() < 1e-6);
        s.poner_velocidad(42, 9.0);
        assert!((s.velocidad(42) - 4.0).abs() < 1e-6);
        s.poner_velocidad(42, 1.0);
        assert!((s.velocidad(42) - 1.0).abs() < 1e-6);
    }
}
