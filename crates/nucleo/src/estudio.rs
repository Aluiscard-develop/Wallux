//! Lo que se guarda del «Estudio» por fondo (`estudio.toml`): su pila de efectos y sus ajustes
//! de color. Los fondos de Wallpaper Engine no se tocan: los efectos se guardan como un fondo
//! nuevo y aquí solo queda la receta para volver a abrirla.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::efectos::Paso;
use crate::tema::AjustesColor;
use crate::{Error, Resultado, escribir_atomico};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Estudio {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub efectos: BTreeMap<String, Vec<Paso>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub colores: BTreeMap<String, AjustesColor>,
}

impl Estudio {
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
            .map_err(|e| Error::sistema(format!("no se pudo escribir el estudio: {e}")))?;
        escribir_atomico(ruta, texto.as_bytes())
    }

    /// Guarda la pila de un fondo (vacía: la olvida).
    pub fn poner_efectos(&mut self, id: &str, pila: &[Paso]) {
        if pila.is_empty() {
            self.efectos.remove(id);
        } else {
            self.efectos.insert(id.to_owned(), pila.to_vec());
        }
    }

    /// Guarda los ajustes de color de un fondo (los de serie: los olvida).
    pub fn poner_color(&mut self, id: &str, ajustes: AjustesColor) {
        if ajustes == AjustesColor::default() {
            self.colores.remove(id);
        } else {
            self.colores.insert(id.to_owned(), ajustes);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::efectos::Efecto;

    #[test]
    fn ida_y_vuelta() {
        let dir = std::env::temp_dir().join(format!("wallux-estudio-{}", std::process::id()));
        let ruta = dir.join("estudio.toml");
        assert_eq!(Estudio::leer(&ruta).unwrap(), Estudio::default());
        let mut e = Estudio::default();
        e.poner_efectos(
            "123",
            &[Paso::nuevo(Efecto::Vineta), Paso::nuevo(Efecto::Sepia)],
        );
        e.poner_color(
            "123",
            AjustesColor {
                tono: 40,
                claro: true,
                ..AjustesColor::default()
            },
        );
        e.poner_color("456", AjustesColor::default());
        e.guardar(&ruta).unwrap();
        let texto = std::fs::read_to_string(&ruta).unwrap();
        assert!(texto.contains("efecto = \"vineta\""), "{texto}");
        assert_eq!(Estudio::leer(&ruta).unwrap(), e);
        e.poner_efectos("123", &[]);
        assert!(e.efectos.is_empty() && !e.colores.contains_key("456"));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
