//! Ver si la biblioteca cambió mientras la ventana o el selector están abiertos (un fondo nuevo
//! del Workshop, uno agregado, etiquetas o fondos ocultos), para que aparezca solo, como la
//! vigilancia de carpetas de skwd-wall. En vez de un hilo con inotify se mira, en el temporizador
//! que ya existe, la fecha de cada carpeta de fondos (cambia al crear o borrar una subcarpeta) y
//! de los archivos de Wallux que cambian la biblioteca: unas pocas llamadas a `stat`.

use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use nucleo::rutas::Rutas;

/// Lo que se mira y la última huella.
pub struct Vigilante {
    rutas: Vec<PathBuf>,
    huella: u128,
}

impl Vigilante {
    pub fn nuevo(rutas: &Rutas) -> Self {
        let mut lista = rutas.carpetas_de_fondos();
        lista.push(rutas.etiquetas());
        lista.push(rutas.ocultos());
        let huella = huella(&lista);
        Self {
            rutas: lista,
            huella,
        }
    }

    /// Si algo cambió desde la última vez.
    pub fn cambio(&mut self) -> bool {
        let nueva = huella(&self.rutas);
        let distinta = nueva != self.huella;
        self.huella = nueva;
        distinta
    }
}

fn huella(rutas: &[PathBuf]) -> u128 {
    rutas.iter().fold(0u128, |acc, ruta| {
        let fecha = std::fs::metadata(ruta)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos());
        acc.wrapping_mul(1_000_003).wrapping_add(fecha)
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nota_una_carpeta_nueva() {
        let dir = tempfile::tempdir().unwrap();
        let rutas = Rutas {
            steam: dir.path().join("steam"),
            config: dir.path().join("config"),
            estado: dir.path().join("estado"),
            cache: dir.path().join("cache"),
            datos: dir.path().join("datos"),
            runtime: dir.path().join("run"),
            config_usuario: dir.path().join("xdg"),
        };
        let workshop = rutas.carpetas_de_fondos()[0].clone();
        std::fs::create_dir_all(&workshop).unwrap();
        let mut v = Vigilante::nuevo(&rutas);
        assert!(!v.cambio());
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::create_dir(workshop.join("123")).unwrap();
        assert!(v.cambio());
        assert!(!v.cambio());
        std::fs::create_dir_all(&rutas.config).unwrap();
        std::fs::write(rutas.etiquetas(), "").unwrap();
        assert!(v.cambio());
    }
}
