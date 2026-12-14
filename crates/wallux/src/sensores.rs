//! Lo que las reglas necesitan saber del sistema: la hora local y la batería.

use std::path::Path;

use chrono::{Datelike, Local, Timelike};
use nucleo::reglas::{Contexto, Necesita};

/// La hora local ahora y, si las reglas la piden, la batería (las pantallas las cuenta el
/// servicio).
pub fn contexto(necesita: Necesita) -> Contexto {
    let ahora = Local::now();
    let (bateria, enchufado) = if necesita.bateria {
        bateria(Path::new("/sys/class/power_supply"))
    } else {
        (None, true)
    };
    // Todos estos valores son pequeños (minuto < 1440, día < 367…).
    #[allow(clippy::cast_possible_truncation)]
    Contexto {
        minuto: (ahora.hour() * 60 + ahora.minute()) as u16,
        dia_semana: ahora.weekday().num_days_from_monday() as u8,
        mes: ahora.month() as u8,
        dia: ahora.day() as u8,
        dia_del_ano: ahora.ordinal() as u16,
        desfase_min: ahora.offset().local_minus_utc() / 60,
        bateria,
        enchufado,
        pantallas: 0,
    }
}

/// Carga de la batería (la media si hay varias) y si está enchufado. Sin batería: `(None, true)`.
pub fn bateria(carpeta: &Path) -> (Option<u8>, bool) {
    let leer = |ruta: &Path| {
        std::fs::read_to_string(ruta)
            .ok()
            .map(|t| t.trim().to_owned())
    };
    let mut cargas = Vec::new();
    let mut descargando = false;
    let mut corriente = false;
    for entrada in std::fs::read_dir(carpeta).into_iter().flatten().flatten() {
        let ruta = entrada.path();
        match leer(&ruta.join("type")).as_deref() {
            Some("Battery") => {
                if let Some(c) = leer(&ruta.join("capacity")).and_then(|c| c.parse::<u8>().ok()) {
                    cargas.push(c.min(100));
                }
                descargando |= leer(&ruta.join("status")).as_deref() == Some("Discharging");
            }
            Some("Mains" | "USB") => {
                corriente |= leer(&ruta.join("online")).as_deref() == Some("1");
            }
            _ => {}
        }
    }
    if cargas.is_empty() {
        return (None, true);
    }
    let media = cargas.iter().map(|&c| u32::from(c)).sum::<u32>()
        / u32::try_from(cargas.len()).unwrap_or(1);
    (u8::try_from(media).ok(), corriente || !descargando)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_la_bateria() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(bateria(dir.path()), (None, true));
        let bat = dir.path().join("BAT0");
        std::fs::create_dir(&bat).unwrap();
        std::fs::write(bat.join("type"), "Battery\n").unwrap();
        std::fs::write(bat.join("capacity"), "42\n").unwrap();
        std::fs::write(bat.join("status"), "Discharging\n").unwrap();
        let ac = dir.path().join("AC");
        std::fs::create_dir(&ac).unwrap();
        std::fs::write(ac.join("type"), "Mains\n").unwrap();
        std::fs::write(ac.join("online"), "0\n").unwrap();
        assert_eq!(bateria(dir.path()), (Some(42), false));
        std::fs::write(ac.join("online"), "1\n").unwrap();
        assert_eq!(bateria(dir.path()), (Some(42), true));
        let c = contexto(Necesita::default());
        assert!(c.minuto < 1440 && c.dia_semana < 7 && (1..=12).contains(&c.mes));
    }
}
