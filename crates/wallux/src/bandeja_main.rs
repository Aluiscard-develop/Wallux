//! `wallux-bandeja`: el icono de Wallux en la bandeja del sistema (ver `wallux::bandeja`).

use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().len() > 1 {
        eprintln!("uso: wallux-bandeja (sin argumentos)");
        return ExitCode::from(2);
    }
    match wallux::bandeja::ejecutar(nucleo::rutas::Rutas::desde_entorno()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("wallux-bandeja: {e}");
            ExitCode::from(3)
        }
    }
}
