//! Etiquetas que pone el usuario a cualquier fondo (también a los del Workshop), guardadas en
//! `etiquetas.toml` de la configuración de Wallux. Nunca se escriben en `project.json`: se suman
//! a las de Wallpaper Engine al leer la biblioteca.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::filtro::normalizar;
use crate::we::{Biblioteca, Fondo};
use crate::{Error, Resultado, escribir_atomico};

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Etiquetas {
    /// Por id de fondo.
    #[serde(default)]
    pub fondos: BTreeMap<String, BTreeSet<String>>,
}

impl Etiquetas {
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
            .map_err(|e| Error::sistema(format!("no se pudieron escribir las etiquetas: {e}")))?;
        escribir_atomico(ruta, texto.as_bytes())
    }

    /// Añade una etiqueta (sin espacios sobrantes) a los fondos dados. Devuelve si cambió algo.
    pub fn anadir<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>, etiqueta: &str) -> bool {
        let etiqueta = etiqueta.split_whitespace().collect::<Vec<_>>().join(" ");
        if etiqueta.is_empty() {
            return false;
        }
        let mut cambio = false;
        for id in ids {
            let lista = self.fondos.entry(id.to_owned()).or_default();
            if !lista.iter().any(|e| normalizar(e) == normalizar(&etiqueta)) {
                lista.insert(etiqueta.clone());
                cambio = true;
            }
        }
        cambio
    }

    /// Quita una etiqueta propia de un fondo (sin distinguir mayúsculas ni tildes).
    pub fn quitar(&mut self, id: &str, etiqueta: &str) -> bool {
        let Some(lista) = self.fondos.get_mut(id) else {
            return false;
        };
        let antes = lista.len();
        lista.retain(|e| normalizar(e) != normalizar(etiqueta));
        let cambio = antes != lista.len();
        if lista.is_empty() {
            self.fondos.remove(id);
        }
        cambio
    }

    pub fn de(&self, id: &str) -> impl Iterator<Item = &String> {
        self.fondos.get(id).into_iter().flatten()
    }

    /// Las etiquetas del fondo con las propias añadidas (sin repetir).
    pub fn sumar(&self, fondo: &mut Fondo) {
        for e in self.de(&fondo.id) {
            if !fondo
                .etiquetas
                .iter()
                .any(|f| normalizar(f) == normalizar(e))
            {
                fondo.etiquetas.push(e.clone());
            }
        }
    }

    /// La biblioteca con las etiquetas propias sumadas.
    #[must_use]
    pub fn aplicar(&self, biblioteca: Biblioteca) -> Biblioteca {
        if self.fondos.is_empty() {
            return biblioteca;
        }
        let mut fondos = biblioteca.fondos().to_vec();
        for f in &mut fondos {
            self.sumar(f);
        }
        Biblioteca::nueva(fondos)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::we::Tipo;
    use std::path::PathBuf;

    fn fondo(id: &str, etiquetas: &[&str]) -> Fondo {
        Fondo {
            id: id.into(),
            titulo: id.into(),
            tipo: Tipo::Scene,
            carpeta: PathBuf::from("/w"),
            archivo: "x".into(),
            vista_previa: None,
            etiquetas: etiquetas.iter().map(|&e| e.to_owned()).collect(),
        }
    }

    #[test]
    fn anade_quita_suma_y_guarda() {
        let mut e = Etiquetas::default();
        assert!(e.anadir(["1", "2"], "  Ciudad   de noche "));
        assert!(!e.anadir(["1"], "ciudad DE noche"));
        assert!(!e.anadir(["1"], "   "));
        assert!(e.anadir(["1"], "Anime"));
        let b = e.aplicar(Biblioteca::nueva(vec![
            fondo("1", &["anime"]),
            fondo("2", &[]),
        ]));
        assert_eq!(
            b.por_id("1").unwrap().etiquetas,
            ["anime", "Ciudad de noche"]
        );
        assert_eq!(b.por_id("2").unwrap().etiquetas, ["Ciudad de noche"]);
        assert!(e.quitar("2", "ciudad de noche"));
        assert!(!e.quitar("2", "x"));
        assert!(!e.fondos.contains_key("2"));

        let dir = std::env::temp_dir().join(format!("wallux-etiquetas-{}", std::process::id()));
        let ruta = dir.join("etiquetas.toml");
        assert_eq!(Etiquetas::leer(&ruta).unwrap(), Etiquetas::default());
        e.guardar(&ruta).unwrap();
        assert_eq!(Etiquetas::leer(&ruta).unwrap(), e);
        let _ = std::fs::remove_dir_all(dir);
    }
}
