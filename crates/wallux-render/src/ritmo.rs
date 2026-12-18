//! Ritmo de los cuadros de cada pantalla (idea de waywallen, `renderer list`): cada cuánto sale un
//! cuadro hacia Plasma, en p50/p95/p99. Es el número que importa al hablar de tirones. Se pide por
//! D-Bus (`Ritmo`) y lo enseñan `wallux salud` y la ventana.

use std::collections::{BTreeMap, VecDeque};
use std::sync::Mutex;
use std::time::Instant;

/// Cuántos intervalos se guardan por pantalla (unos 10 s a 60 FPS).
const GUARDADOS: usize = 600;
/// Un hueco más largo es una pausa (escena quieta, nadie mira), no un tirón: no cuenta.
const HUECO_MS: f32 = 2000.0;

#[derive(Default)]
struct Medida {
    ultimo: Option<Instant>,
    intervalos: VecDeque<f32>,
    cuadros: u64,
}

#[derive(Default)]
pub struct Ritmos(Mutex<BTreeMap<i64, Medida>>);

impl Ritmos {
    /// Salió un cuadro del escritorio `id` en `cuando`.
    pub fn apuntar(&self, id: i64, cuando: Instant) {
        let mut todas = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let m = todas.entry(id).or_default();
        m.cuadros += 1;
        if let Some(antes) = m.ultimo.replace(cuando) {
            let ms = cuando.saturating_duration_since(antes).as_secs_f32() * 1000.0;
            if ms < HUECO_MS {
                if m.intervalos.len() == GUARDADOS {
                    m.intervalos.pop_front();
                }
                m.intervalos.push_back(ms);
            }
        }
    }

    /// `[{ "escritorio", "cuadros", "fps", "p50", "p95", "p99" }]`, en milisegundos.
    pub fn informe(&self) -> String {
        let todas = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let lista: Vec<serde_json::Value> = todas
            .iter()
            .map(|(id, m)| {
                let mut v: Vec<f32> = m.intervalos.iter().copied().collect();
                v.sort_by(f32::total_cmp);
                let p50 = percentil(&v, 0.50);
                serde_json::json!({
                    "escritorio": id,
                    "cuadros": m.cuadros,
                    "fps": if p50 > 0.0 { (1000.0 / p50 * 10.0).round() / 10.0 } else { 0.0 },
                    "p50": redondo(p50),
                    "p95": redondo(percentil(&v, 0.95)),
                    "p99": redondo(percentil(&v, 0.99)),
                })
            })
            .collect();
        serde_json::Value::Array(lista).to_string()
    }
}

fn redondo(x: f32) -> f32 {
    (x * 10.0).round() / 10.0
}

/// Percentil `p` (0–1) de una lista ya ordenada; 0 si está vacía.
fn percentil(ordenada: &[f32], p: f32) -> f32 {
    if ordenada.is_empty() {
        return 0.0;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )] // como mucho GUARDADOS elementos
    let i = ((ordenada.len() - 1) as f32 * p).round() as usize;
    ordenada[i.min(ordenada.len() - 1)]
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::time::Duration;

    #[test]
    fn mide_el_ritmo_y_no_cuenta_las_pausas() {
        let r = Ritmos::default();
        let t0 = Instant::now();
        let mut t = t0;
        // 99 cuadros a 16 ms y uno que tarda 50 ms.
        for i in 0..100 {
            r.apuntar(7, t);
            t += Duration::from_millis(if i == 50 { 50 } else { 16 });
        }
        // Una pausa de 5 s no es un tirón.
        r.apuntar(7, t + Duration::from_secs(5));
        let v: serde_json::Value = serde_json::from_str(&r.informe()).unwrap();
        let p = &v[0];
        assert_eq!(p["escritorio"], 7);
        assert_eq!(p["cuadros"], 101);
        assert!((p["p50"].as_f64().unwrap() - 16.0).abs() < 0.2, "{p}");
        assert!((p["p99"].as_f64().unwrap() - 16.0).abs() < 0.2, "{p}");
        assert!((p["fps"].as_f64().unwrap() - 62.5).abs() < 0.2, "{p}");
        assert!(percentil(&[], 0.5).abs() < f32::EPSILON);
    }
}
