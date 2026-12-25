//! `wallux salud` y la vista «Estado» de la ventana (idea de waywallen): si los servicios están en
//! marcha y cuánta memoria usan, el ritmo de cuadros del renderizador, los últimos registros y si
//! hay una versión nueva publicada.

use std::process::Command;

use serde::Serialize;

/// Dónde se publican las versiones (sin red o sin publicar, solo se dice que no se pudo mirar).
const VERSIONES: &str = "https://api.github.com/repos/Aluiscard-develop/Wallux/releases/latest";

#[derive(Debug, Clone, Serialize)]
pub struct EstadoServicio {
    pub nombre: &'static str,
    pub activo: bool,
    /// Memoria residente en kB, si está en marcha.
    pub rss_kb: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Salud {
    pub version: &'static str,
    pub servicios: Vec<EstadoServicio>,
    /// `[{ escritorio, cuadros, fps, p50, p95, p99 }]` de `wallux-render`, si responde.
    pub ritmo: Option<serde_json::Value>,
    pub registros: Vec<String>,
    /// La última versión publicada, si es más nueva que esta.
    pub nueva: Option<String>,
    /// No se pudo mirar si hay versión nueva.
    pub sin_comprobar: bool,
}

fn salida(programa: &str, args: &[&str]) -> Option<String> {
    let s = Command::new(programa).args(args).output().ok()?;
    s.status
        .success()
        .then(|| String::from_utf8_lossy(&s.stdout).into_owned())
}

fn servicio(nombre: &'static str) -> EstadoServicio {
    let datos = salida(
        "systemctl",
        &["--user", "show", "-p", "ActiveState,MainPID", nombre],
    )
    .unwrap_or_default();
    let campo = |k: &str| {
        datos
            .lines()
            .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
            .unwrap_or_default()
            .to_owned()
    };
    let activo = campo("ActiveState") == "active";
    let rss_kb = campo("MainPID")
        .parse::<u32>()
        .ok()
        .filter(|p| *p > 0)
        .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/status")).ok())
        .and_then(|s| {
            s.lines()
                .find_map(|l| l.strip_prefix("VmRSS:"))
                .and_then(|v| v.split_whitespace().next()?.parse().ok())
        });
    EstadoServicio {
        nombre,
        activo,
        rss_kb,
    }
}

/// `"v0.4.1"` > `"0.3.0"`: compara número a número (lo que no es número, cuenta como 0).
pub fn es_mas_nueva(publicada: &str, esta: &str) -> bool {
    let partes = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches('v')
            .split(['.', '-'])
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (partes(publicada), partes(esta));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    false
}

/// Todo lo que enseña la vista. `con_red`: también mira si hay versión nueva (hasta 4 s).
pub fn revisar(con_red: bool) -> Salud {
    let version = env!("CARGO_PKG_VERSION");
    let servicios = vec![
        servicio("wallux.service"),
        servicio("wallux-render.service"),
    ];
    let ritmo = kde::ritmo_render()
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let registros = salida(
        "journalctl",
        &[
            "--user",
            "-u",
            "wallux",
            "-u",
            "wallux-render",
            "-n",
            "15",
            "--no-pager",
            "-o",
            "short",
        ],
    )
    .map(|t| t.lines().map(str::to_owned).collect())
    .unwrap_or_default();
    let publicada = con_red
        .then(|| {
            salida("curl", &["-fsSL", "--max-time", "4", VERSIONES])
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v.get("tag_name")?.as_str().map(str::to_owned))
        })
        .flatten();
    Salud {
        version,
        servicios,
        ritmo,
        registros,
        sin_comprobar: con_red && publicada.is_none(),
        nueva: publicada.filter(|p| es_mas_nueva(p, version)),
    }
}

/// Lo mismo en texto, para la terminal y la ventana.
pub fn en_texto(s: &Salud) -> String {
    use std::fmt::Write as _;
    let mut t = format!("Wallux {}", s.version);
    match (&s.nueva, s.sin_comprobar) {
        (Some(n), _) => {
            let _ = write!(t, " · hay una versión nueva: {n}");
        }
        (None, true) => t.push_str(" · no se pudo mirar si hay versión nueva"),
        (None, false) => {}
    }
    t.push('\n');
    for e in &s.servicios {
        let memoria = e
            .rss_kb
            .map_or(String::new(), |kb| format!(", {:.1} MB", kb_a_mb(kb)));
        let estado = if e.activo { "en marcha" } else { "parado" };
        let _ = writeln!(t, "{}: {estado}{memoria}", e.nombre);
    }
    match s.ritmo.as_ref().and_then(|r| r.as_array()) {
        Some(lista) if !lista.is_empty() => {
            t.push_str("Cuadros de las escenas (cada cuánto sale uno, en ms):\n");
            for p in lista {
                let _ = writeln!(
                    t,
                    "  escritorio {}: {} FPS · p50 {} · p95 {} · p99 {} · {} cuadros",
                    p["escritorio"], p["fps"], p["p50"], p["p95"], p["p99"], p["cuadros"]
                );
            }
        }
        Some(_) => t.push_str("Ninguna escena se está pintando ahora.\n"),
        None => t.push_str("El renderizador no responde (¿está parado?).\n"),
    }
    if !s.registros.is_empty() {
        t.push_str("Últimos registros:\n");
        for l in &s.registros {
            let _ = writeln!(t, "  {l}");
        }
    }
    t
}

fn kb_a_mb(kb: u64) -> f64 {
    #[allow(clippy::cast_precision_loss)] // kilobytes de un proceso: caben de sobra
    let kb = kb as f64;
    kb / 1024.0
}

/// Reinicia el renderizador (como «forzar cierre» de waywallen, pero lo vuelve a arrancar).
pub fn reiniciar_render() -> nucleo::Resultado<()> {
    let ok = Command::new("systemctl")
        .args(["--user", "restart", "wallux-render.service"])
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(nucleo::Error::sistema(
            "no se pudo reiniciar wallux-render (systemctl --user restart wallux-render)",
        ))
    }
}

/// Reinicia plasmashell (lo piden las opciones de los fondos web, que van en su entorno).
pub fn reiniciar_plasma() -> nucleo::Resultado<()> {
    let ok = Command::new("systemctl")
        .args(["--user", "restart", "plasma-plasmashell.service"])
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        Ok(())
    } else {
        Err(nucleo::Error::sistema(
            "no se pudo reiniciar Plasma (systemctl --user restart plasma-plasmashell)",
        ))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_versiones() {
        assert!(es_mas_nueva("v0.4.0", "0.3.0"));
        assert!(es_mas_nueva("0.3.10", "0.3.9"));
        assert!(!es_mas_nueva("v0.3.0", "0.3.0"));
        assert!(!es_mas_nueva("0.2.9", "0.3.0"));
        assert!(es_mas_nueva("1.0", "0.9.9"));
    }

    #[test]
    fn el_texto_dice_lo_que_falta() {
        let s = Salud {
            version: "0.3.0",
            servicios: vec![EstadoServicio {
                nombre: "wallux.service",
                activo: true,
                rss_kb: Some(5120),
            }],
            ritmo: None,
            registros: vec!["linea".into()],
            nueva: Some("v0.4.0".into()),
            sin_comprobar: false,
        };
        let t = en_texto(&s);
        assert!(t.contains("versión nueva: v0.4.0"), "{t}");
        assert!(t.contains("wallux.service: en marcha, 5.0 MB"), "{t}");
        assert!(t.contains("no responde"), "{t}");
        assert!(t.contains("  linea"), "{t}");
    }
}
