//! Salvapantallas (idea de Lively y Wallpaper Engine): tras unos minutos sin tocar el equipo,
//! se esconden las ventanas («mostrar el escritorio» de KWin) y queda el fondo animado a la
//! vista; al volver (ratón o teclado) las ventanas vuelven como estaban. Plasma 6 no tiene
//! salvapantallas propio; el bloqueo y el apagado de pantalla siguen igual, después.
//!
//! `salvapantallas.toml`:
//!
//! ```toml
//! minutos = 5   # 0 o sin archivo: apagado
//! ```
//!
//! Este módulo solo decide; quien pregunta la inactividad y esconde las ventanas es el rotador.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::{Error, Resultado, escribir_atomico};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Salvapantallas {
    #[serde(default)]
    pub minutos: u32,
}

/// Lo que hay que hacer ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    Nada,
    /// Esconder las ventanas.
    Mostrar,
    /// El usuario volvió: devolverlas.
    Quitar,
}

/// Menos de esto sin tocar nada es que el usuario acaba de volver.
pub const VUELTA_MS: u64 = 1500;

impl Salvapantallas {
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

    pub fn activo(self) -> bool {
        self.minutos > 0
    }

    /// Con `inactivo_ms` sin tocar nada y `mostrado` si ya está puesto.
    pub fn decidir(self, inactivo_ms: u64, mostrado: bool) -> Paso {
        if mostrado {
            return if inactivo_ms < VUELTA_MS {
                Paso::Quitar
            } else {
                Paso::Nada
            };
        }
        if self.activo() && inactivo_ms >= u64::from(self.minutos) * 60_000 {
            Paso::Mostrar
        } else {
            Paso::Nada
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn aparece_tras_los_minutos_y_se_va_al_volver() {
        let s = Salvapantallas { minutos: 5 };
        assert_eq!(s.decidir(299_000, false), Paso::Nada);
        assert_eq!(s.decidir(300_000, false), Paso::Mostrar);
        assert_eq!(s.decidir(400_000, true), Paso::Nada);
        assert_eq!(s.decidir(200, true), Paso::Quitar);
        // Apagado no aparece nunca, pero si quedó puesto se quita al volver.
        let apagado = Salvapantallas::default();
        assert_eq!(apagado.decidir(u64::MAX, false), Paso::Nada);
        assert_eq!(apagado.decidir(0, true), Paso::Quitar);
    }

    #[test]
    fn se_guarda_y_se_lee() {
        let dir = std::env::temp_dir().join(format!("wallux-salva-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("salvapantallas.toml");
        assert_eq!(
            Salvapantallas::leer(&ruta).unwrap(),
            Salvapantallas::default()
        );
        Salvapantallas { minutos: 3 }.guardar(&ruta).unwrap();
        assert_eq!(Salvapantallas::leer(&ruta).unwrap().minutos, 3);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
