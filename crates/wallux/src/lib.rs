//! Lo que comparten la CLI, el rotador y la ventana.

pub mod bandeja;
pub mod captura;
pub mod cliente;
pub mod desinstalar;
pub mod enlace;
pub mod inactividad;
pub mod json;
pub mod opciones;
pub mod optimizar;
pub mod reglas_cli;
pub mod rotador;
pub mod salud;
pub mod sensores;
pub mod servicio;
pub mod workshop;

pub use servicio::Servicio;

/// El programa `nombre` (`wallux-ventana`, `wallux-bandeja`…) junto a este binario; si no está,
/// el del `PATH`.
pub fn ruta_de(nombre: &str) -> std::path::PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|d| d.join(nombre)))
        .filter(|r| r.exists())
        .unwrap_or_else(|| nombre.into())
}

/// Segundos desde el arranque del proceso: reloj monótono para los temporizadores.
pub fn segundos_monotonos() -> u64 {
    use std::sync::OnceLock;
    use std::time::Instant;
    static INICIO: OnceLock<Instant> = OnceLock::new();
    INICIO.get_or_init(Instant::now).elapsed().as_secs()
}

/// Semilla para barajar: la hora y el pid bastan (no es criptográfico).
pub fn semilla() -> u64 {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    // Solo interesan los bits bajos.
    #[allow(clippy::cast_possible_truncation)]
    let bajos = nanos as u64;
    bajos ^ (u64::from(std::process::id()) << 32)
}
