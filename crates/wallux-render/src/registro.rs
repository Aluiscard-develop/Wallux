//! Nivel del registro (opción «Registro» de Avanzado). Lo normal son los avisos y errores de
//! siempre; con detalle, además, cargas, tiempos y memoria. Va a la salida de errores, que recoge
//! el diario de systemd (`journalctl --user -u wallux-render`).

use std::sync::atomic::{AtomicBool, Ordering};

use nucleo::opciones::Registro;

static DETALLE: AtomicBool = AtomicBool::new(false);

pub fn poner(nivel: Registro) {
    DETALLE.store(nivel == Registro::Detalle, Ordering::Relaxed);
}

pub fn con_detalle() -> bool {
    DETALLE.load(Ordering::Relaxed)
}

/// Solo con el registro «con detalle».
pub fn detalle(texto: &str) {
    if con_detalle() {
        eprintln!("wallux-render: {texto}");
    }
}
