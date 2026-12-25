//! Opciones de Wallux al estilo de los ajustes de Wallpaper Engine: reproducción (qué hacer con
//! el fondo según las ventanas, la pantalla, la batería…), calidad de las escenas y avanzado.
//!
//! Las de reproducción (y los FPS) viven en la configuración del fondo «Wallux» de cada pantalla
//! (claves de `main.xml`, las lee `pausa.js`); el resto, en `~/.config/wallux/opciones.toml`, que
//! lee `wallux-render`. Este módulo solo describe las opciones y guarda el archivo: escribir en
//! Plasma es cosa de `kde`.

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::ajustes_fondo::{Propiedad, Tipo, interpretar};
use crate::rutas::Rutas;
use crate::{Error, Resultado, escribir_atomico};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grupo {
    Reproduccion,
    Calidad,
    Avanzado,
}

impl Grupo {
    pub fn nombre(self) -> &'static str {
        match self {
            Grupo::Reproduccion => "Reproducción",
            Grupo::Calidad => "Calidad",
            Grupo::Avanzado => "Avanzado",
        }
    }
}

/// Dónde se guarda una opción.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Donde {
    /// Clave del fondo «Wallux» en Plasma, en todas las pantallas que lo usan.
    Plasma(&'static str),
    /// `opciones.toml`.
    Wallux,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Opcion {
    pub grupo: Grupo,
    pub donde: Donde,
    /// Clave, tipo, texto, valor de fábrica (`original`) y cuándo se muestra.
    pub propiedad: Propiedad,
    pub ayuda: &'static str,
}

const ACCIONES_VENTANA: &[(&str, &str)] = &[
    ("nada", "Seguir"),
    ("silenciar", "Silenciar"),
    ("lento", "Cámara lenta"),
    ("pausar", "Pausar esta pantalla"),
    ("pausar-todas", "Pausar (también por otra pantalla)"),
    ("liberar", "Parar y liberar memoria"),
    (
        "liberar-todas",
        "Parar y liberar (también por otra pantalla)",
    ),
];
const ACCIONES: &[(&str, &str)] = &[
    ("nada", "Seguir"),
    ("silenciar", "Silenciar"),
    ("lento", "Cámara lenta"),
    ("pausar", "Pausar"),
    ("liberar", "Parar y liberar memoria"),
];
const ACCIONES_OCULTO: &[(&str, &str)] = &[
    ("nada", "Seguir"),
    ("pausar", "Pausar"),
    ("liberar", "Parar y liberar memoria"),
];
const CALIDADES: &[(&str, &str)] = &[
    ("baja", "Baja"),
    ("media", "Media"),
    ("alta", "Alta"),
    ("ultra", "Ultra"),
    ("propia", "A tu gusto"),
];

fn lista(ops: &[(&str, &str)]) -> Tipo {
    Tipo::Desplegable(
        ops.iter()
            .map(|(v, e)| ((*v).to_owned(), (*e).to_owned()))
            .collect(),
    )
}

fn deslizador(min: f64, max: f64, paso: f64) -> Tipo {
    Tipo::Deslizador {
        min,
        max,
        paso: Some(paso),
    }
}

struct Def {
    clave: &'static str,
    grupo: Grupo,
    donde: Donde,
    tipo: Tipo,
    texto: &'static str,
    original: Value,
    condicion: Option<&'static str>,
    ayuda: &'static str,
}

#[allow(clippy::too_many_lines)] // una tabla
fn definiciones() -> Vec<Def> {
    use Donde::{Plasma, Wallux};
    use Grupo::{Avanzado, Calidad, Reproduccion};
    let d = |clave, grupo, donde, tipo, texto, original, ayuda| Def {
        clave,
        grupo,
        donde,
        tipo,
        texto,
        original,
        condicion: None,
        ayuda,
    };
    vec![
        d(
            "completa",
            Reproduccion,
            Plasma("AlCompleta"),
            lista(ACCIONES_VENTANA),
            "Otra app a pantalla completa",
            json!("pausar"),
            "Lo que hace el fondo mientras una ventana tapa la pantalla entera.",
        ),
        d(
            "maximizada",
            Reproduccion,
            Plasma("AlMaximizar"),
            lista(ACCIONES_VENTANA),
            "Otra app maximizada",
            json!("nada"),
            "",
        ),
        d(
            "foco",
            Reproduccion,
            Plasma("AlFoco"),
            lista(ACCIONES_VENTANA),
            "Otra app con el foco",
            json!("nada"),
            "La ventana activa, aunque no esté maximizada.",
        ),
        d(
            "abierta",
            Reproduccion,
            Plasma("AlAbierta"),
            lista(ACCIONES_VENTANA),
            "Cualquier ventana abierta",
            json!("nada"),
            "Cualquier ventana sin minimizar.",
        ),
        d(
            "sonido",
            Reproduccion,
            Plasma("AlSonar"),
            lista(ACCIONES),
            "Otra app con sonido",
            json!("nada"),
            "Música o vídeo que enseña el reproductor de Plasma (Spotify, el navegador…).",
        ),
        Def {
            condicion: Some("sonido.value != 'nada'"),
            ..d(
                "sonido_excluido",
                Reproduccion,
                Plasma("SonidoExcluido"),
                Tipo::Texto,
                "Apps con sonido que no cuentan",
                json!(""),
                "Id o nombre de la app, separados por comas; * vale cualquier texto.",
            )
        },
        d(
            "apagada",
            Reproduccion,
            Plasma("AlApagar"),
            lista(ACCIONES_OCULTO),
            "Pantalla apagada",
            json!("pausar"),
            "Cuando la pantalla se apaga para ahorrar energía (lo avisa wallux-render).",
        ),
        d(
            "bloqueo",
            Reproduccion,
            Plasma("AlBloquear"),
            lista(ACCIONES_OCULTO),
            "Pantalla bloqueada",
            json!("pausar"),
            "",
        ),
        d(
            "bateria",
            Reproduccion,
            Plasma("ConBateria"),
            lista(ACCIONES),
            "Con batería",
            json!("nada"),
            "",
        ),
        d(
            "gamemode",
            Reproduccion,
            Plasma("ConJuego"),
            lista(ACCIONES),
            "Con GameMode",
            json!("nada"),
            "",
        ),
        d(
            "reglas",
            Reproduccion,
            Plasma("ReglasApps"),
            Tipo::Texto,
            "Reglas por aplicación",
            json!(""),
            "app[@abierta|foco|maximizada|completa]=acción, separadas por comas. Ej.: \
             steam_app_*@completa=liberar, krita=nada. La app es su id o el título.",
        ),
        d(
            "excluidas",
            Reproduccion,
            Plasma("Excluidas"),
            Tipo::Texto,
            "Ventanas que no cuentan",
            json!(""),
            "Id de la app o título, separados por comas; * vale cualquier texto.",
        ),
        d(
            "velocidad_lenta",
            Reproduccion,
            Plasma("VelocidadLenta"),
            deslizador(5.0, 90.0, 5.0),
            "Velocidad de la cámara lenta (%)",
            json!(25),
            "",
        ),
        d(
            "retardo",
            Reproduccion,
            Plasma("RetardoReanudar"),
            deslizador(0.0, 10000.0, 250.0),
            "Esperar al seguir (ms)",
            json!(1000),
            "Así un Alt+Tab no arranca y para el fondo.",
        ),
        d(
            "desenfoque",
            Reproduccion,
            Plasma("DesenfoquePausa"),
            deslizador(0.0, 100.0, 5.0),
            "Desenfocar en pausa",
            json!(0),
            "",
        ),
        d(
            "calidad",
            Calidad,
            Wallux,
            lista(CALIDADES),
            "Calidad",
            json!("alta"),
            "Cambia los FPS y lo de abajo de una vez.",
        ),
        d(
            "fps",
            Calidad,
            Plasma("Fps"),
            deslizador(5.0, 60.0, 1.0),
            "FPS",
            json!(30),
            "Cuadros por segundo de vídeos, escenas y fondos web, en todas las pantallas.",
        ),
        d(
            "posprocesado",
            Calidad,
            Wallux,
            Tipo::Interruptor,
            "Posprocesado (resplandor)",
            json!(true),
            "El bloom de las escenas que lo traen.",
        ),
        d(
            "texturas",
            Calidad,
            Wallux,
            lista(&[
                ("completa", "Completa"),
                ("mitad", "Mitad"),
                ("cuarto", "Un cuarto"),
            ]),
            "Resolución de las texturas",
            json!("completa"),
            "Menos gasta menos memoria de la gráfica; las imágenes pequeñas no se tocan.",
        ),
        d(
            "suavizado",
            Calidad,
            Wallux,
            lista(&[
                ("no", "No"),
                ("x2", "2× (supermuestreo)"),
                ("x4", "4× (supermuestreo)"),
            ]),
            "Suavizado de bordes",
            json!("no"),
            "Pinta la escena más grande y la reduce: bordes más finos, más trabajo para la gráfica.",
        ),
        d(
            "sin_vram",
            Avanzado,
            Wallux,
            Tipo::Interruptor,
            "Pausar si se acaba la memoria de la gráfica",
            json!(true),
            "Suelta las escenas en vez de seguir fallando; vuelven al cambiar de fondo o de calidad.",
        ),
        d(
            "prioridad",
            Avanzado,
            Wallux,
            lista(&[("normal", "Normal"), ("baja", "Baja"), ("minima", "Mínima")]),
            "Prioridad del renderizador",
            json!("normal"),
            "Baja deja la CPU antes a juegos y programas. Reinicia wallux-render.",
        ),
        d(
            "registro",
            Avanzado,
            Wallux,
            lista(&[("normal", "Normal"), ("detalle", "Con detalle")]),
            "Registro",
            json!("normal"),
            "Con detalle, wallux-render cuenta también cargas, tiempos y memoria (journalctl --user -u wallux-render).",
        ),
        d(
            "devtools",
            Avanzado,
            Wallux,
            Tipo::Interruptor,
            "Inspector de los fondos web (DevTools)",
            json!(false),
            "Abre el inspector de Chromium en http://localhost:9222. Vale al reiniciar Plasma.",
        ),
        d(
            "chromium",
            Avanzado,
            Wallux,
            Tipo::Texto,
            "Opciones de Chromium (fondos web)",
            json!(""),
            "Como «CEF command line» (p. ej. --ignore-gpu-blocklist). Valen para todo Plasma, al reiniciarlo.",
        ),
    ]
}

/// Todas las opciones, en orden.
pub fn catalogo() -> Vec<Opcion> {
    definiciones()
        .into_iter()
        .enumerate()
        .map(|(i, d)| Opcion {
            grupo: d.grupo,
            donde: d.donde,
            propiedad: Propiedad {
                clave: d.clave.to_owned(),
                tipo: d.tipo,
                texto: d.texto.to_owned(),
                original: d.original,
                orden: i64::try_from(i).unwrap_or(0),
                condicion: d.condicion.map(str::to_owned),
            },
            ayuda: d.ayuda,
        })
        .collect()
}

pub fn opcion(clave: &str) -> Option<Opcion> {
    catalogo().into_iter().find(|o| o.propiedad.clave == clave)
}

/// Las claves de Plasma que se leen (las del catálogo y las antiguas de las que salen los casos).
pub fn claves_plasma() -> Vec<&'static str> {
    let mut claves: Vec<&'static str> = catalogo()
        .iter()
        .filter_map(|o| match o.donde {
            Donde::Plasma(k) => Some(k),
            Donde::Wallux => None,
        })
        .collect();
    claves.extend(["PausaVentanas", "EnVezDePausa"]);
    claves
}

/// Valores del fondo «Wallux» leídos de Plasma (por clave de Plasma) → por clave de opción.
/// Un caso vacío sale, como en `pausa.js`, de la clave antigua `PausaVentanas`.
pub fn desde_plasma(plasma: &Map<String, Value>) -> Map<String, Value> {
    let texto = |k: &str| plasma.get(k).and_then(Value::as_str).unwrap_or("");
    let nivel = ["nunca", "completa", "maximizada", "foco", "cualquiera"]
        .iter()
        .position(|n| *n == texto("PausaVentanas"))
        .unwrap_or(1);
    let visible = if texto("EnVezDePausa") == "lento" {
        "lento"
    } else {
        "pausar"
    };
    let antiguo = |n: usize, accion: &'static str| if nivel >= n { accion } else { "nada" };
    let mut fuera = Map::new();
    for o in catalogo() {
        let Donde::Plasma(k) = o.donde else { continue };
        let mut v = plasma
            .get(k)
            .cloned()
            .unwrap_or_else(|| o.propiedad.original.clone());
        if v.as_str() == Some("") {
            let derivado = match o.propiedad.clave.as_str() {
                "completa" => Some(antiguo(1, "pausar")),
                "maximizada" => Some(antiguo(2, visible)),
                "foco" => Some(antiguo(3, visible)),
                "abierta" => Some(antiguo(4, visible)),
                _ => None,
            };
            // Plasma da «» por una clave que no se ha guardado nunca: vale lo de fábrica.
            v = derivado.map_or_else(|| o.propiedad.original.clone(), |d| json!(d));
        }
        // Plasma devuelve los números como texto o como número según la versión.
        if matches!(o.propiedad.tipo, Tipo::Deslizador { .. }) {
            let n = v
                .as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()));
            if let Some(n) = n {
                #[allow(clippy::cast_possible_truncation)] // deslizadores pequeños
                let entero = n.round() as i64;
                #[allow(clippy::cast_precision_loss)]
                let es_entero = (entero as f64 - n).abs() < f64::EPSILON;
                v = if es_entero { json!(entero) } else { json!(n) };
            }
        }
        fuera.insert(o.propiedad.clave, v);
    }
    fuera
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Texturas {
    #[default]
    Completa,
    Mitad,
    Cuarto,
}

impl Texturas {
    /// Cuántas veces se reduce a la mitad.
    pub fn reduccion(self) -> u32 {
        match self {
            Texturas::Completa => 0,
            Texturas::Mitad => 1,
            Texturas::Cuarto => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Suavizado {
    #[default]
    No,
    X2,
    X4,
}

impl Suavizado {
    /// Cuánto más grande se pinta, por lado.
    pub fn factor(self) -> f32 {
        match self {
            Suavizado::No => 1.0,
            Suavizado::X2 => std::f32::consts::SQRT_2,
            Suavizado::X4 => 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Prioridad {
    #[default]
    Normal,
    Baja,
    Minima,
}

impl Prioridad {
    /// Valor de `nice`.
    pub fn nice(self) -> i32 {
        match self {
            Prioridad::Normal => 0,
            Prioridad::Baja => 10,
            Prioridad::Minima => 19,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Registro {
    #[default]
    Normal,
    Detalle,
}

/// Lo que guarda `opciones.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Opciones {
    pub calidad: String,
    pub posprocesado: bool,
    pub texturas: Texturas,
    pub suavizado: Suavizado,
    pub sin_vram: bool,
    pub prioridad: Prioridad,
    pub registro: Registro,
    pub devtools: bool,
    pub chromium: String,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            calidad: "alta".into(),
            posprocesado: true,
            texturas: Texturas::Completa,
            suavizado: Suavizado::No,
            sin_vram: true,
            prioridad: Prioridad::Normal,
            registro: Registro::Normal,
            devtools: false,
            chromium: String::new(),
        }
    }
}

/// Lo que pone cada calidad de serie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preset {
    pub fps: u32,
    pub posprocesado: bool,
    pub texturas: Texturas,
    pub suavizado: Suavizado,
}

pub fn preset(nombre: &str) -> Option<Preset> {
    let p = |fps, posprocesado, texturas, suavizado| Preset {
        fps,
        posprocesado,
        texturas,
        suavizado,
    };
    Some(match nombre {
        "baja" => p(15, false, Texturas::Cuarto, Suavizado::No),
        "media" => p(30, true, Texturas::Mitad, Suavizado::No),
        "alta" => p(30, true, Texturas::Completa, Suavizado::No),
        "ultra" => p(60, true, Texturas::Completa, Suavizado::X4),
        _ => return None,
    })
}

pub fn ruta(rutas: &Rutas) -> std::path::PathBuf {
    rutas.config.join("opciones.toml")
}

impl Opciones {
    /// Sin archivo, las de fábrica; uno roto también (y se avisa al guardar encima).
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

    /// Si pasar de estas a `otras` obliga a volver a cargar las escenas.
    pub fn recarga_escenas(&self, otras: &Opciones) -> bool {
        (self.posprocesado, self.texturas, self.suavizado)
            != (otras.posprocesado, otras.texturas, otras.suavizado)
    }

    /// Por clave de opción.
    pub fn valores(&self) -> Map<String, Value> {
        match serde_json::to_value(self) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        }
    }

    /// Cambia una opción de las que van en el archivo. Elegir una calidad de serie pone sus
    /// valores; tocar uno de ellos a mano la deja en «a tu gusto». Devuelve los FPS que hay que
    /// poner en las pantallas, si la calidad los cambia.
    pub fn poner(&mut self, clave: &str, valor: Value) -> Resultado<Option<u32>> {
        let mut todo = self.valores();
        if !todo.contains_key(clave) {
            return Err(Error::usuario(format!(
                "«{clave}» no es una opción de Wallux"
            )));
        }
        todo.insert(clave.to_owned(), valor);
        let mut nuevas: Opciones = serde_json::from_value(Value::Object(todo))
            .map_err(|e| Error::usuario(format!("«{clave}»: {e}")))?;
        let mut fps = None;
        if clave == "calidad" {
            if let Some(p) = preset(&nuevas.calidad) {
                nuevas.posprocesado = p.posprocesado;
                nuevas.texturas = p.texturas;
                nuevas.suavizado = p.suavizado;
                fps = Some(p.fps);
            }
        } else if matches!(clave, "posprocesado" | "texturas" | "suavizado") {
            nuevas.calidad = "propia".into();
        }
        *self = nuevas;
        Ok(fps)
    }
}

/// Comprueba `texto` para la opción `clave` y lo convierte en el valor que se guarda.
pub fn interpretar_opcion(clave: &str, texto: &str) -> Resultado<(Opcion, Value)> {
    let o = opcion(clave).ok_or_else(|| {
        let claves: Vec<String> = catalogo().into_iter().map(|o| o.propiedad.clave).collect();
        Error::usuario(format!(
            "no hay ninguna opción «{clave}» (son: {})",
            claves.join(", ")
        ))
    })?;
    let v = interpretar(&o.propiedad, texto)?;
    // Los deslizadores de Plasma son enteros.
    let v = match (&o.propiedad.tipo, v.as_f64()) {
        #[allow(clippy::cast_possible_truncation)] // dentro del rango del deslizador
        (Tipo::Deslizador { .. }, Some(n)) => json!(n.round() as i64),
        _ => v,
    };
    Ok((o, v))
}

/// Lo de fábrica en Plasma, por clave de Plasma (incluidas las antiguas).
pub fn plasma_de_fabrica() -> Map<String, Value> {
    let mut m: Map<String, Value> = catalogo()
        .into_iter()
        .filter_map(|o| match o.donde {
            Donde::Plasma(k) => Some((k.to_owned(), o.propiedad.original)),
            Donde::Wallux => None,
        })
        .collect();
    m.insert("PausaVentanas".into(), json!("completa"));
    m.insert("EnVezDePausa".into(), json!("pausar"));
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn catalogo_sin_claves_repetidas_y_con_valores_validos() {
        let c = catalogo();
        let mut claves: Vec<&str> = c.iter().map(|o| o.propiedad.clave.as_str()).collect();
        claves.sort_unstable();
        claves.dedup();
        assert_eq!(claves.len(), c.len());
        for o in &c {
            let texto = crate::ajustes_fondo::en_texto(&o.propiedad.original);
            assert!(
                interpretar_opcion(&o.propiedad.clave, &texto).is_ok(),
                "{}",
                o.propiedad.clave
            );
        }
        // Lo que va al archivo existe en `Opciones` y lo de fábrica casa.
        let fabrica = Opciones::default().valores();
        for o in c.iter().filter(|o| o.donde == Donde::Wallux) {
            assert_eq!(
                fabrica.get(&o.propiedad.clave),
                Some(&o.propiedad.original),
                "{}",
                o.propiedad.clave
            );
        }
    }

    #[test]
    fn los_casos_vacios_salen_de_la_clave_antigua() {
        let plasma: Map<String, Value> = serde_json::from_value(json!({
            "PausaVentanas": "maximizada", "EnVezDePausa": "lento",
            "AlCompleta": "", "AlMaximizar": "", "AlFoco": "silenciar", "Fps": "24"
        }))
        .unwrap();
        let v = desde_plasma(&plasma);
        assert_eq!(v["completa"], "pausar");
        assert_eq!(v["maximizada"], "lento");
        assert_eq!(v["foco"], "silenciar");
        assert_eq!(v["abierta"], "nada");
        assert_eq!(v["fps"], json!(24));
        let vacio: Map<String, Value> =
            serde_json::from_value(json!({ "AlApagar": "", "Fps": 15.0 })).unwrap();
        let v = desde_plasma(&vacio);
        assert_eq!(
            (v["apagada"].clone(), v["fps"].clone()),
            (json!("pausar"), json!(15))
        );
        // Sin nada guardado, lo de fábrica.
        let v = desde_plasma(&Map::new());
        assert_eq!(v["completa"], "pausar");
        assert_eq!(v["apagada"], "pausar");
        assert_eq!(v["retardo"], json!(1000));
    }

    #[test]
    fn calidad_de_serie_y_a_tu_gusto() {
        let mut o = Opciones::default();
        assert_eq!(o.poner("calidad", json!("baja")).unwrap(), Some(15));
        assert_eq!(
            (o.posprocesado, o.texturas, o.suavizado),
            (false, Texturas::Cuarto, Suavizado::No)
        );
        assert_eq!(o.poner("suavizado", json!("x2")).unwrap(), None);
        assert_eq!(o.calidad, "propia");
        assert!(o.poner("texturas", json!("enorme")).is_err());
        assert!(o.poner("nada", json!(1)).is_err());
        assert_eq!(o.suavizado, Suavizado::X2);
        assert!(o.recarga_escenas(&Opciones::default()));
        let solo_registro = Opciones {
            registro: Registro::Detalle,
            ..Opciones::default()
        };
        assert!(!solo_registro.recarga_escenas(&Opciones::default()));
    }

    #[test]
    fn interpreta_y_guarda() {
        let (_, v) = interpretar_opcion("retardo", "1500").unwrap();
        assert_eq!(v, json!(1500));
        assert!(interpretar_opcion("retardo", "-1").is_err());
        let (o, v) = interpretar_opcion("completa", "liberar-todas").unwrap();
        assert_eq!(
            (o.donde, v),
            (Donde::Plasma("AlCompleta"), json!("liberar-todas"))
        );
        assert!(interpretar_opcion("inventada", "1").is_err());

        let carpeta = std::env::temp_dir().join(format!("wallux-opciones-{}", std::process::id()));
        let ruta = carpeta.join("opciones.toml");
        assert_eq!(Opciones::leer(&ruta).unwrap(), Opciones::default());
        let mut o = Opciones::default();
        o.poner("prioridad", json!("baja")).unwrap();
        o.guardar(&ruta).unwrap();
        assert_eq!(Opciones::leer(&ruta).unwrap(), o);
        std::fs::write(&ruta, "registro = \"detalle\"\n").unwrap();
        let parcial = Opciones::leer(&ruta).unwrap();
        assert!(parcial.registro == Registro::Detalle && parcial.posprocesado);
        let _ = std::fs::remove_dir_all(carpeta);
    }

    #[test]
    fn de_fabrica_lleva_las_antiguas() {
        let m = plasma_de_fabrica();
        assert_eq!(m["PausaVentanas"], "completa");
        assert_eq!(m["AlCompleta"], "pausar");
        assert!(claves_plasma().contains(&"EnVezDePausa"));
    }
}
