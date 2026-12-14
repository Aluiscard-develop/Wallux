//! Lo que las reglas necesitan saber del sistema: la hora local, la batería, los programas
//! abiertos y si el tema de Plasma es oscuro (el escritorio virtual lo pregunta el servicio).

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
        programas: if necesita.programas {
            programas(Path::new("/proc"))
        } else {
            Vec::new()
        },
        escritorio: 0,
        oscuro: if necesita.tema {
            dirs_kdeglobals().and_then(|r| tema_oscuro(&r))
        } else {
            None
        },
    }
}

/// Nombres de los procesos en marcha (`comm` y el nombre del ejecutable de `cmdline`),
/// normalizados y sin repetir.
pub fn programas(proc: &Path) -> Vec<String> {
    let mut nombres = std::collections::BTreeSet::new();
    for entrada in std::fs::read_dir(proc).into_iter().flatten().flatten() {
        let ruta = entrada.path();
        let es_pid = ruta
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.bytes().all(|b| b.is_ascii_digit()));
        if !es_pid {
            continue;
        }
        if let Ok(comm) = std::fs::read_to_string(ruta.join("comm")) {
            nombres.insert(nucleo::filtro::normalizar(comm.trim()));
        }
        // El primer argumento: «/usr/bin/krita», o «C:\\Juegos\\juego.exe» con Proton.
        if let Ok(linea) = std::fs::read(ruta.join("cmdline")) {
            let primero = linea.split(|&b| b == 0).next().unwrap_or_default();
            let primero = String::from_utf8_lossy(primero);
            if let Some(nombre) = primero.rsplit(['/', '\\']).next()
                && !nombre.is_empty()
            {
                nombres.insert(nucleo::filtro::normalizar(nombre));
            }
        }
    }
    nombres.into_iter().collect()
}

fn dirs_kdeglobals() -> Option<std::path::PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))?;
    Some(config.join("kdeglobals"))
}

/// Si el esquema de colores de Plasma es oscuro: la luz del fondo de las ventanas
/// (`[Colors:Window] BackgroundNormal`). `None` si no se puede leer.
pub fn tema_oscuro(kdeglobals: &Path) -> Option<bool> {
    let texto = std::fs::read_to_string(kdeglobals).ok()?;
    let mut en_ventana = false;
    for linea in texto.lines() {
        let linea = linea.trim();
        if linea.starts_with('[') {
            en_ventana = linea == "[Colors:Window]";
        } else if en_ventana && let Some(valor) = linea.strip_prefix("BackgroundNormal=") {
            let rgb: Vec<f32> = valor
                .split(',')
                .filter_map(|v| v.trim().parse::<f32>().ok())
                .collect();
            if let [r, g, b, ..] = rgb[..] {
                return Some((0.299 * r + 0.587 * g + 0.114 * b) / 255.0 < 0.5);
            }
        }
    }
    None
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
        assert_eq!(c.programas, Vec::<String>::new());
        assert!(c.minuto < 1440 && c.dia_semana < 7 && (1..=12).contains(&c.mes));
    }

    #[test]
    fn lee_los_programas_y_el_tema() {
        let dir = tempfile::tempdir().unwrap();
        let pid = dir.path().join("42");
        std::fs::create_dir(&pid).unwrap();
        std::fs::write(pid.join("comm"), "Krita\n").unwrap();
        std::fs::write(pid.join("cmdline"), b"/usr/bin/krita\0--nosplash\0").unwrap();
        let juego = dir.path().join("43");
        std::fs::create_dir(&juego).unwrap();
        std::fs::write(juego.join("comm"), "Cyberpunk2077.e\n").unwrap();
        std::fs::write(juego.join("cmdline"), b"Z:\\Juegos\\Cyberpunk2077.exe\0").unwrap();
        std::fs::create_dir(dir.path().join("self")).unwrap();
        assert_eq!(
            programas(dir.path()),
            ["cyberpunk2077.e", "cyberpunk2077.exe", "krita"]
        );

        let kdeglobals = dir.path().join("kdeglobals");
        std::fs::write(
            &kdeglobals,
            "[Colors:View]\nBackgroundNormal=255,255,255\n[Colors:Window]\nBackgroundNormal=32,35,38\n",
        )
        .unwrap();
        assert_eq!(tema_oscuro(&kdeglobals), Some(true));
        std::fs::write(
            &kdeglobals,
            "[Colors:Window]\nBackgroundNormal=239,240,241\n",
        )
        .unwrap();
        assert_eq!(tema_oscuro(&kdeglobals), Some(false));
        assert_eq!(tema_oscuro(&dir.path().join("no")), None);
    }
}
