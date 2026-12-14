//! Reglas de automatización (`reglas.toml`, como las de skwd-wall): «cuando pase esto, haz
//! aquello». El rotador las mira cada minuto; al entrar una regla nueva, hace su acción una vez.
//!
//! ```toml
//! latitud = 9.93      # para `sol:` (opcional)
//! longitud = -84.08
//!
//! [[regla]]
//! nombre = "Noche"
//! cuando = "hora:20:00-06:00"                 # o una lista: basta con que se cumpla una
//! hacer = "playlist:Noche"   # playlist:… | fondo:<id> | azar | detener | pausar | reanudar
//! pantalla = 1                                # opcional
//! ```
//!
//! `cuando` usa la misma forma que la búsqueda: los términos separados por espacios se cumplen
//! todos, `a|b` basta con uno y `-` niega. Términos (en español o en inglés): `hora:20:00-06:00`,
//! `dia:lun-vie` (`dia:sab,dom`), `fecha:12-01..12-31`, `sol:dia|noche|amanecer|atardecer`,
//! `bateria:<20`, `enchufado:si|no`, `pantallas:>=2`, `programa:krita` (un programa abierto, por
//! el nombre de su proceso), `escritorio:2` (el escritorio virtual de KWin, desde 1) y
//! `tema:oscuro|claro` (los colores de Plasma). Con varios textos en `cuando`, la regla vale si se
//! cumple cualquiera de ellos (así caben grupos de «todas» dentro de «alguna»).
//!
//! Las de programa, escritorio y tema se miran cada pocos segundos (no cada minuto): un juego o
//! un cambio de escritorio no esperan.
//!
//! Este módulo es puro: el rotador le pasa la hora, la batería, las pantallas, los programas, el
//! escritorio y el tema en un [`Contexto`].

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::filtro::Rango;
use crate::{Error, Resultado, escribir_atomico};

/// El archivo entero.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Reglas {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub latitud: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub longitud: Option<f64>,
    #[serde(default, rename = "regla", skip_serializing_if = "Vec::is_empty")]
    pub reglas: Vec<Regla>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Regla {
    pub nombre: String,
    #[serde(default = "verdadero", skip_serializing_if = "es_verdadero")]
    pub activa: bool,
    /// Textos de condición: basta con que se cumpla uno.
    #[serde(with = "uno_o_varios")]
    pub cuando: Vec<String>,
    pub hacer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pantalla: Option<i32>,
}

fn verdadero() -> bool {
    true
}

// serde pide `&bool`.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn es_verdadero(b: &bool) -> bool {
    *b
}

/// `cuando = "…"` o `cuando = ["…", "…"]`.
mod uno_o_varios {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum UnoOVarios {
        Uno(String),
        Varios(Vec<String>),
    }

    pub fn serialize<S: Serializer>(v: &[String], s: S) -> Result<S::Ok, S::Error> {
        match v {
            [uno] => uno.serialize(s),
            varios => varios.serialize(s),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
        Ok(match UnoOVarios::deserialize(d)? {
            UnoOVarios::Uno(t) => vec![t],
            UnoOVarios::Varios(v) => v,
        })
    }
}

/// Lo que hace una regla al entrar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accion {
    Playlist(String),
    Fondo(String),
    /// Un fondo al azar de la biblioteca.
    Azar,
    /// Para las playlists (el fondo que haya se queda).
    Detener,
    /// Congela el fondo animado (ahorra batería) o lo vuelve a mover.
    Pausar,
    Reanudar,
}

impl Accion {
    pub fn leer(texto: &str) -> Resultado<Self> {
        let texto = texto.trim();
        let (clave, valor) = texto.split_once(':').unwrap_or((texto, ""));
        let valor = valor.trim();
        let accion = match (clave.to_lowercase().as_str(), valor) {
            ("playlist", v) if !v.is_empty() => Accion::Playlist(v.to_owned()),
            ("fondo" | "wallpaper", v) if !v.is_empty() => Accion::Fondo(v.to_owned()),
            ("azar" | "random", "") => Accion::Azar,
            ("detener" | "stop", "") => Accion::Detener,
            ("pausar" | "pause", "") => Accion::Pausar,
            ("reanudar" | "resume", "") => Accion::Reanudar,
            _ => {
                return Err(Error::usuario(format!(
                    "acción no válida «{texto}»: usa playlist:<nombre>, fondo:<id>, azar, \
                     detener, pausar o reanudar"
                )));
            }
        };
        Ok(accion)
    }

    pub fn texto(&self) -> String {
        match self {
            Accion::Playlist(n) => format!("playlist:{n}"),
            Accion::Fondo(id) => format!("fondo:{id}"),
            Accion::Azar => "azar".into(),
            Accion::Detener => "detener".into(),
            Accion::Pausar => "pausar".into(),
            Accion::Reanudar => "reanudar".into(),
        }
    }
}

/// Momento del día según el sol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sol {
    Dia,
    Noche,
    /// Media hora antes y después de la salida.
    Amanecer,
    /// Media hora antes y después de la puesta.
    Atardecer,
}

/// Una condición suelta del texto.
#[derive(Debug, Clone, PartialEq)]
pub enum Condicion {
    /// Minutos del día `[desde, hasta)`; si `hasta < desde`, cruza la medianoche, y si son
    /// iguales, es todo el día.
    Hora(u16, u16),
    /// Días de la semana (0 = lunes).
    Dias([bool; 7]),
    /// Mes y día, ambos incluidos; puede cruzar el año.
    Fecha((u8, u8), (u8, u8)),
    Sol(Sol),
    Bateria(Rango),
    Enchufado(bool),
    Pantallas(Rango),
    /// Nombre del programa, ya normalizado (sin tildes, en minúsculas).
    Programa(String),
    /// Escritorio virtual, desde 1.
    Escritorio(u32),
    /// `true` = tema oscuro.
    Tema(bool),
}

/// Lo que el rotador sabe ahora mismo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contexto {
    /// Minuto del día, hora local (0–1439).
    pub minuto: u16,
    /// 0 = lunes … 6 = domingo.
    pub dia_semana: u8,
    pub mes: u8,
    pub dia: u8,
    /// 1–366.
    pub dia_del_ano: u16,
    /// Diferencia de la hora local con UTC, en minutos.
    pub desfase_min: i32,
    /// Carga de la batería (sin batería, `None`).
    pub bateria: Option<u8>,
    /// Sin batería se cuenta como enchufado.
    pub enchufado: bool,
    pub pantallas: u32,
    /// Nombres de los procesos en marcha, normalizados (solo si alguna regla los usa).
    pub programas: Vec<String>,
    /// Escritorio virtual, desde 1 (0 = no se sabe).
    pub escritorio: u32,
    /// Tema de Plasma oscuro (`None` = no se sabe).
    pub oscuro: Option<bool>,
}

/// Qué sensores hacen falta (leer la batería o preguntar las pantallas cuesta).
// Un interruptor por sensor: son independientes, no un estado.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Necesita {
    pub bateria: bool,
    pub pantallas: bool,
    pub programas: bool,
    pub escritorio: bool,
    pub tema: bool,
}

impl Necesita {
    /// Alguna regla depende de algo que cambia en cualquier momento: se mira cada pocos
    /// segundos en vez de cada minuto.
    pub fn deprisa(self) -> bool {
        self.programas || self.escritorio || self.tema
    }
}

/// Si el proceso `nombre` (como en `/proc/<pid>/comm`, que corta a 15 letras, o el nombre de su
/// ejecutable) es el programa `buscado` (ya normalizado). Se aceptan los dos cortes.
pub fn es_programa(nombre: &str, buscado: &str) -> bool {
    let nombre = crate::filtro::normalizar(nombre);
    nombre == buscado || (nombre.len() == 15 && buscado.starts_with(&nombre))
}

const DIAS: [[&str; 3]; 7] = [
    ["lun", "lunes", "mon"],
    ["mar", "martes", "tue"],
    ["mie", "miercoles", "wed"],
    ["jue", "jueves", "thu"],
    ["vie", "viernes", "fri"],
    ["sab", "sabado", "sat"],
    ["dom", "domingo", "sun"],
];

fn dia_de(texto: &str) -> Option<usize> {
    let t = crate::filtro::normalizar(texto.trim());
    DIAS.iter().position(|nombres| {
        nombres
            .iter()
            .any(|n| *n == t || (t.len() >= 3 && n.starts_with(t.as_str())))
    })
}

/// `20:00`, `20`, `8:30`.
fn minuto_de(texto: &str) -> Option<u16> {
    let (h, m) = texto.split_once(':').unwrap_or((texto, "0"));
    let (h, m): (u16, u16) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h <= 24 && m < 60 && h * 60 + m <= 1440).then_some((h * 60 + m) % 1440)
}

/// `12-24` (mes-día).
fn fecha_de(texto: &str) -> Option<(u8, u8)> {
    let (m, d) = texto.split_once('-')?;
    let (m, d): (u8, u8) = (m.trim().parse().ok()?, d.trim().parse().ok()?);
    ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some((m, d))
}

fn si_no(texto: &str) -> Option<bool> {
    match crate::filtro::normalizar(texto).as_str() {
        "si" | "yes" | "true" | "1" => Some(true),
        "no" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn numero(texto: &str) -> Option<f64> {
    texto.trim().trim_end_matches('%').parse().ok()
}

impl Condicion {
    pub fn leer(termino: &str) -> Option<Self> {
        let (clave, valor) = termino.split_once(':')?;
        let condicion = match crate::filtro::normalizar(clave).as_str() {
            "hora" | "time" => {
                let (a, b) = valor.split_once('-')?;
                Condicion::Hora(minuto_de(a)?, minuto_de(b)?)
            }
            "dia" | "dias" | "day" | "days" => {
                let mut dias = [false; 7];
                for parte in valor.split(',') {
                    match parte.split_once('-') {
                        Some((a, b)) => {
                            let (a, b) = (dia_de(a)?, dia_de(b)?);
                            let mut d = a;
                            loop {
                                dias[d] = true;
                                if d == b {
                                    break;
                                }
                                d = (d + 1) % 7;
                            }
                        }
                        None => dias[dia_de(parte)?] = true,
                    }
                }
                Condicion::Dias(dias)
            }
            "fecha" | "date" => {
                if let Some((a, b)) = valor.split_once("..") {
                    Condicion::Fecha(fecha_de(a)?, fecha_de(b)?)
                } else {
                    let f = fecha_de(valor)?;
                    Condicion::Fecha(f, f)
                }
            }
            "sol" | "sun" => Condicion::Sol(match crate::filtro::normalizar(valor).as_str() {
                "dia" | "day" => Sol::Dia,
                "noche" | "night" => Sol::Noche,
                "amanecer" | "sunrise" => Sol::Amanecer,
                "atardecer" | "sunset" => Sol::Atardecer,
                _ => return None,
            }),
            "bateria" | "battery" => Condicion::Bateria(Rango::leer(valor, numero)?),
            "enchufado" | "plugged" => Condicion::Enchufado(si_no(valor)?),
            "pantallas" | "screens" => Condicion::Pantallas(Rango::leer(valor, numero)?),
            "programa" | "app" | "program" => {
                let nombre = crate::filtro::normalizar(valor.trim());
                if nombre.is_empty() {
                    return None;
                }
                Condicion::Programa(nombre)
            }
            "escritorio" | "desktop" => {
                Condicion::Escritorio(valor.trim().parse().ok().filter(|n| *n > 0)?)
            }
            "tema" | "theme" => Condicion::Tema(match crate::filtro::normalizar(valor).as_str() {
                "oscuro" | "dark" => true,
                "claro" | "light" => false,
                _ => return None,
            }),
            _ => return None,
        };
        Some(condicion)
    }

    /// `sol` da la salida y la puesta de hoy en minutos locales (`None`: sin lugar).
    pub fn cumple(&self, c: &Contexto, sol: Option<Dia>) -> bool {
        match *self {
            Condicion::Hora(desde, hasta) => {
                match desde.cmp(&hasta) {
                    // `hora:0-24`: todo el día.
                    std::cmp::Ordering::Equal => true,
                    std::cmp::Ordering::Less => (desde..hasta).contains(&c.minuto),
                    std::cmp::Ordering::Greater => c.minuto >= desde || c.minuto < hasta,
                }
            }
            Condicion::Dias(dias) => dias[usize::from(c.dia_semana % 7)],
            Condicion::Fecha(desde, hasta) => {
                let hoy = (c.mes, c.dia);
                if desde <= hasta {
                    (desde..=hasta).contains(&hoy)
                } else {
                    hoy >= desde || hoy <= hasta
                }
            }
            Condicion::Sol(momento) => sol.is_some_and(|s| s.momento(c.minuto, momento)),
            Condicion::Bateria(r) => c.bateria.is_some_and(|b| r.contiene(f64::from(b))),
            Condicion::Enchufado(si) => c.enchufado == si,
            Condicion::Pantallas(r) => r.contiene(f64::from(c.pantallas)),
            Condicion::Programa(ref buscado) => c.programas.iter().any(|p| es_programa(p, buscado)),
            Condicion::Escritorio(n) => c.escritorio == n,
            Condicion::Tema(oscuro) => c.oscuro == Some(oscuro),
        }
    }
}

/// Un texto de `cuando` ya leído: términos que se cumplen todos; cada uno, una lista de
/// alternativas (`a|b`) y si va negado.
#[derive(Debug, Clone, PartialEq)]
pub struct Grupo(Vec<(bool, Vec<Condicion>)>);

impl Grupo {
    pub fn leer(texto: &str) -> Resultado<Self> {
        let mut terminos = Vec::new();
        for palabra in texto.split_whitespace() {
            let (negar, resto) = match palabra.strip_prefix('-') {
                Some(r) => (true, r),
                None => (false, palabra),
            };
            let clave = resto.split_once(':').map(|(c, _)| c);
            let mut alternativas = Vec::new();
            for (i, t) in resto.split('|').filter(|t| !t.is_empty()).enumerate() {
                let t = match clave {
                    Some(c) if i > 0 && !t.contains(':') => format!("{c}:{t}"),
                    _ => t.to_owned(),
                };
                let condicion = Condicion::leer(&t).ok_or_else(|| {
                    Error::usuario(format!(
                        "condición no válida «{t}»: usa hora:, dia:, fecha:, sol:, bateria:, \
                         enchufado:, pantallas:, programa:, escritorio: o tema:"
                    ))
                })?;
                alternativas.push(condicion);
            }
            if !alternativas.is_empty() {
                terminos.push((negar, alternativas));
            }
        }
        Ok(Grupo(terminos))
    }

    pub fn cumple(&self, c: &Contexto, sol: Option<Dia>) -> bool {
        self.0
            .iter()
            .all(|(negar, alternativas)| alternativas.iter().any(|a| a.cumple(c, sol)) != *negar)
    }

    fn condiciones(&self) -> impl Iterator<Item = &Condicion> {
        self.0.iter().flat_map(|(_, a)| a)
    }
}

/// Una regla lista para evaluar.
#[derive(Debug, Clone, PartialEq)]
pub struct Leida {
    pub nombre: String,
    pub grupos: Vec<Grupo>,
    pub accion: Accion,
    pub pantalla: Option<i32>,
}

impl Leida {
    pub fn cumple(&self, c: &Contexto, sol: Option<Dia>) -> bool {
        self.grupos.iter().any(|g| g.cumple(c, sol))
    }
}

impl Regla {
    pub fn leer(&self) -> Resultado<Leida> {
        let con_nombre = |e: Error| Error::usuario(format!("regla «{}»: {e}", self.nombre));
        let grupos = self
            .cuando
            .iter()
            .map(|t| Grupo::leer(t))
            .collect::<Resultado<Vec<_>>>()
            .map_err(con_nombre)?;
        if grupos.is_empty() {
            return Err(con_nombre(Error::usuario("falta «cuando»")));
        }
        Ok(Leida {
            nombre: self.nombre.clone(),
            grupos,
            accion: Accion::leer(&self.hacer).map_err(con_nombre)?,
            pantalla: self.pantalla,
        })
    }
}

impl Reglas {
    pub fn leer(ruta: &Path) -> Resultado<Self> {
        let reglas: Self = match std::fs::read_to_string(ruta) {
            Ok(texto) => toml::from_str(&texto)
                .map_err(|e| Error::usuario(format!("{} no es válido: {e}", ruta.display())))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => return Err(Error::io(ruta, &e)),
        };
        reglas.leidas()?;
        Ok(reglas)
    }

    pub fn guardar(&self, ruta: &Path) -> Resultado<()> {
        let texto = toml::to_string_pretty(self)
            .map_err(|e| Error::sistema(format!("no se pudieron escribir las reglas: {e}")))?;
        escribir_atomico(ruta, texto.as_bytes())
    }

    /// Las activas, ya leídas (el primer error, si alguna está mal escrita).
    pub fn leidas(&self) -> Resultado<Vec<Leida>> {
        self.reglas
            .iter()
            .filter(|r| r.activa)
            .map(Regla::leer)
            .collect()
    }

    pub fn buscar_mut(&mut self, nombre: &str) -> Resultado<&mut Regla> {
        self.reglas
            .iter_mut()
            .find(|r| r.nombre == nombre)
            .ok_or_else(|| Error::usuario(format!("no existe la regla «{nombre}»")))
    }

    /// Añade una regla (o la reemplaza si ya hay una con ese nombre), comprobando que se lee.
    pub fn poner(&mut self, regla: Regla) -> Resultado<()> {
        if regla.nombre.trim().is_empty() {
            return Err(Error::usuario("la regla necesita un nombre"));
        }
        regla.leer()?;
        match self.reglas.iter_mut().find(|r| r.nombre == regla.nombre) {
            Some(r) => *r = regla,
            None => self.reglas.push(regla),
        }
        Ok(())
    }

    pub fn borrar(&mut self, nombre: &str) -> Resultado<()> {
        let antes = self.reglas.len();
        self.reglas.retain(|r| r.nombre != nombre);
        if self.reglas.len() == antes {
            return Err(Error::usuario(format!("no existe la regla «{nombre}»")));
        }
        Ok(())
    }

    /// Salida y puesta del sol de hoy, si hay lugar.
    pub fn sol(&self, c: &Contexto) -> Option<Dia> {
        Some(Dia::calcular(
            self.latitud?,
            self.longitud?,
            c.dia_del_ano,
            c.desfase_min,
        ))
    }
}

/// Qué sensores usan estas reglas.
pub fn necesita(reglas: &[Leida]) -> Necesita {
    let mut n = Necesita::default();
    for c in reglas
        .iter()
        .flat_map(|r| r.grupos.iter())
        .flat_map(Grupo::condiciones)
    {
        match c {
            Condicion::Bateria(_) | Condicion::Enchufado(_) => n.bateria = true,
            Condicion::Pantallas(_) => n.pantallas = true,
            Condicion::Programa(_) => n.programas = true,
            Condicion::Escritorio(_) => n.escritorio = true,
            Condicion::Tema(_) => n.tema = true,
            _ => {}
        }
    }
    n
}

/// La regla que manda en cada pantalla: la primera (en el orden del archivo) que se cumple.
/// Una regla sin pantalla es para todas.
pub fn elegir<'a>(reglas: &'a [Leida], c: &Contexto, sol: Option<Dia>) -> Vec<&'a Leida> {
    let mut elegidas: Vec<&Leida> = Vec::new();
    for r in reglas {
        if elegidas.iter().any(|e| e.pantalla == r.pantalla) || !r.cumple(c, sol) {
            continue;
        }
        elegidas.push(r);
    }
    elegidas
}

/// El sol de un día: salida y puesta en minutos locales, o todo el día de día o de noche.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dia {
    Normal { salida: u16, puesta: u16 },
    SiempreDia,
    SiempreNoche,
}

impl Dia {
    /// Cálculo de la NOAA (ecuación del tiempo y declinación por series de Fourier): basta con
    /// un par de minutos de error.
    pub fn calcular(latitud: f64, longitud: f64, dia_del_ano: u16, desfase_min: i32) -> Self {
        use std::f64::consts::PI;
        let g = 2.0 * PI / 365.0 * (f64::from(dia_del_ano) - 1.0);
        let ecuacion = 229.18
            * (0.000_075 + 0.001_868 * g.cos()
                - 0.032_077 * g.sin()
                - 0.014_615 * (2.0 * g).cos()
                - 0.040_849 * (2.0 * g).sin());
        let declinacion = 0.006_918 - 0.399_912 * g.cos() + 0.070_257 * g.sin()
            - 0.006_758 * (2.0 * g).cos()
            + 0.000_907 * (2.0 * g).sin()
            - 0.002_697 * (3.0 * g).cos()
            + 0.001_48 * (3.0 * g).sin();
        let lat = latitud.to_radians();
        let cos_h = 90.833_f64.to_radians().cos() / (lat.cos() * declinacion.cos())
            - lat.tan() * declinacion.tan();
        if cos_h > 1.0 {
            return Dia::SiempreNoche;
        }
        if cos_h < -1.0 {
            return Dia::SiempreDia;
        }
        let h = cos_h.acos().to_degrees();
        let local = |utc: f64| {
            let m = (utc + f64::from(desfase_min)).round().rem_euclid(1440.0);
            // Entre 0 y 1439: cabe en u16.
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let m = m as u16;
            m % 1440
        };
        Dia::Normal {
            salida: local(720.0 - 4.0 * (longitud + h) - ecuacion),
            puesta: local(720.0 - 4.0 * (longitud - h) - ecuacion),
        }
    }

    fn momento(self, minuto: u16, momento: Sol) -> bool {
        let cerca = |a: u16| {
            let d = (i32::from(minuto) - i32::from(a)).rem_euclid(1440);
            d <= 30 || d >= 1410
        };
        match (self, momento) {
            (Dia::SiempreDia, Sol::Dia) | (Dia::SiempreNoche, Sol::Noche) => true,
            (Dia::SiempreDia | Dia::SiempreNoche, _) => false,
            (Dia::Normal { salida, puesta }, Sol::Dia | Sol::Noche) => {
                let de_dia = if salida <= puesta {
                    (salida..puesta).contains(&minuto)
                } else {
                    minuto >= salida || minuto < puesta
                };
                de_dia == (momento == Sol::Dia)
            }
            (Dia::Normal { salida, .. }, Sol::Amanecer) => cerca(salida),
            (Dia::Normal { puesta, .. }, Sol::Atardecer) => cerca(puesta),
        }
    }
}

/// `HH:MM`.
pub fn hora_texto(minuto: u16) -> String {
    format!("{:02}:{:02}", minuto / 60, minuto % 60)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn ctx(hhmm: &str, dia_semana: u8) -> Contexto {
        Contexto {
            minuto: minuto_de(hhmm).unwrap(),
            dia_semana,
            mes: 12,
            dia: 13,
            dia_del_ano: 347,
            desfase_min: -360,
            bateria: None,
            enchufado: true,
            pantallas: 2,
            ..Contexto::default()
        }
    }

    fn regla(nombre: &str, cuando: &[&str], hacer: &str, pantalla: Option<i32>) -> Regla {
        Regla {
            nombre: nombre.into(),
            activa: true,
            cuando: cuando.iter().map(|&s| s.to_owned()).collect(),
            hacer: hacer.into(),
            pantalla,
        }
    }

    #[test]
    fn condiciones() {
        let g = |t: &str, c: &Contexto| Grupo::leer(t).unwrap().cumple(c, None);
        let noche = ctx("23:10", 5);
        assert!(g("hora:20:00-06:00", &noche));
        assert!(g("hora:20-6", &ctx("05:59", 0)));
        assert!(!g("hora:20-6", &ctx("06:00", 0)));
        assert!(g("dia:sab,dom", &noche));
        assert!(!g("dia:lun-vie", &noche));
        assert!(g("dia:vie-lun", &ctx("10:00", 0)));
        assert!(g("day:sat|sun", &noche));
        assert!(g("-dia:lun", &noche));
        assert!(g("fecha:12-01..12-31 pantallas:>=2", &noche));
        assert!(g("fecha:12-20..01-06|12-13", &noche));
        assert!(!g("fecha:12-20..01-06", &noche));
        assert!(g("enchufado:si", &noche));
        // Sin batería, `bateria:` no se cumple nunca.
        assert!(!g("bateria:<20", &noche));
        let con_bateria = Contexto {
            bateria: Some(15),
            enchufado: false,
            ..noche.clone()
        };
        assert!(g("bateria:<20 enchufado:no", &con_bateria));
        assert!(!g("bateria:20..", &con_bateria));
        assert!(Grupo::leer("hora:25-3").is_err());
        assert!(Grupo::leer("luna:llena").is_err());
        assert!(Accion::leer("bailar").is_err());
        assert_eq!(
            Accion::leer(" playlist: Noche ").unwrap(),
            Accion::Playlist("Noche".into())
        );
        assert_eq!(Accion::leer("pause").unwrap(), Accion::Pausar);
        assert_eq!(Accion::leer("reanudar").unwrap().texto(), "reanudar");
    }

    #[test]
    fn programas_escritorio_y_tema() {
        let g = |t: &str, c: &Contexto| Grupo::leer(t).unwrap().cumple(c, None);
        let c = Contexto {
            programas: vec![
                "krita".into(),
                "steamwebhelper".into(),
                "cyberpunk2077.e".into(),
            ],
            escritorio: 2,
            oscuro: Some(true),
            ..ctx("10:00", 0)
        };
        assert!(g("programa:Krita", &c));
        assert!(g("app:gimp|krita", &c));
        assert!(!g("programa:gimp", &c));
        assert!(!g("-programa:krita", &c));
        // `comm` corta a 15 letras: el nombre completo también vale.
        assert!(g("programa:cyberpunk2077.exe", &c));
        assert!(g("escritorio:2", &c) && !g("escritorio:1", &c));
        assert!(g("tema:oscuro", &c) && g("theme:dark", &c) && !g("tema:claro", &c));
        assert!(!g("tema:oscuro", &ctx("10:00", 0)));
        assert!(Grupo::leer("escritorio:0").is_err());
        assert!(Grupo::leer("tema:gris").is_err());
        let leidas = vec![
            regla("Juego", &["programa:steam"], "pausar", None)
                .leer()
                .unwrap(),
        ];
        let n = necesita(&leidas);
        assert!(n.programas && n.deprisa() && !n.bateria && !n.escritorio);
    }

    #[test]
    fn sol_en_san_jose() {
        // San José (Costa Rica), 13 de diciembre, UTC−6: sale ~5:43 y se pone ~17:17.
        let Dia::Normal { salida, puesta } = Dia::calcular(9.93, -84.08, 347, -360) else {
            panic!("debería haber salida y puesta");
        };
        assert!((338..=348).contains(&salida), "{}", hora_texto(salida));
        assert!((1030..=1045).contains(&puesta), "{}", hora_texto(puesta));
        // Tromsø en diciembre: noche polar.
        assert_eq!(Dia::calcular(69.65, 18.96, 347, 60), Dia::SiempreNoche);
        let reglas = Reglas {
            latitud: Some(9.93),
            longitud: Some(-84.08),
            reglas: vec![],
        };
        let sol = reglas.sol(&ctx("12:00", 0));
        let g = |t: &str, c: &Contexto| Grupo::leer(t).unwrap().cumple(c, sol);
        assert!(g("sol:dia", &ctx("12:00", 0)));
        assert!(g("sol:noche", &ctx("20:00", 0)));
        assert!(g("sol:amanecer", &ctx("05:30", 0)));
        assert!(g("sol:atardecer -sol:noche", &ctx("17:00", 0)));
        // Sin lugar, `sol:` no se cumple.
        assert!(
            !Grupo::leer("sol:dia")
                .unwrap()
                .cumple(&ctx("12:00", 0), None)
        );
    }

    #[test]
    fn elegir_y_guardar() {
        let mut reglas = Reglas::default();
        reglas
            .poner(regla("Noche", &["hora:20-6"], "playlist:Noche", None))
            .unwrap();
        reglas
            .poner(regla(
                "Finde",
                &["dia:sab,dom", "fecha:12-24"],
                "fondo:123",
                None,
            ))
            .unwrap();
        reglas
            .poner(regla("Vertical", &["hora:0-24"], "azar", Some(1)))
            .unwrap();
        assert!(
            reglas
                .poner(regla("Mal", &["hora:x"], "azar", None))
                .is_err()
        );
        let leidas = reglas.leidas().unwrap();
        let nombres = |c: &Contexto| -> Vec<String> {
            elegir(&leidas, c, None)
                .iter()
                .map(|r| r.nombre.clone())
                .collect()
        };
        // La primera que se cumple manda en su pantalla; la de la pantalla 1 va aparte.
        assert_eq!(nombres(&ctx("23:00", 5)), ["Noche", "Vertical"]);
        assert_eq!(nombres(&ctx("12:00", 5)), ["Finde", "Vertical"]);
        assert_eq!(nombres(&ctx("12:00", 2)), ["Vertical"]);
        assert_eq!(necesita(&leidas), Necesita::default());

        reglas.buscar_mut("Noche").unwrap().activa = false;
        assert_eq!(reglas.leidas().unwrap().len(), 2);

        let dir = std::env::temp_dir().join(format!("wallux-reglas-{}", std::process::id()));
        let ruta = dir.join("reglas.toml");
        reglas.latitud = Some(9.93);
        reglas.guardar(&ruta).unwrap();
        let texto = std::fs::read_to_string(&ruta).unwrap();
        assert!(texto.contains("cuando = \"hora:20-6\""), "{texto}");
        assert!(texto.contains("activa = false"), "{texto}");
        assert_eq!(Reglas::leer(&ruta).unwrap(), reglas);
        reglas.borrar("Finde").unwrap();
        assert!(reglas.borrar("Finde").is_err());
        std::fs::write(
            &ruta,
            "[[regla]]\nnombre='x'\ncuando='hora:99'\nhacer='azar'\n",
        )
        .unwrap();
        assert!(Reglas::leer(&ruta).is_err());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
