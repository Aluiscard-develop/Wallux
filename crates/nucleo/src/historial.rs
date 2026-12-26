//! Historial de cambios de fondo, para deshacer el último (`wallux deshacer`).
//!
//! Cada vez que el rotador pone un fondo anota, por pantalla, el que había antes. Un fondo puesto
//! en todas las pantallas a la vez es un solo paso: deshacerlo devuelve cada pantalla al suyo.
//! Se guarda dentro de `estado.json`, así que sobrevive a reiniciar el rotador.

use serde::{Deserialize, Serialize};

/// Pasos que se recuerdan. Cada uno ocupa unas decenas de bytes.
pub const MAX_PASOS: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paso {
    /// Segundos desde 1970 (para enseñarlo; no se usa para decidir).
    pub cuando: u64,
    /// El fondo que se puso.
    pub fondo: String,
    /// (pantalla, fondo que tenía antes). Solo las pantallas que cambiaron de verdad.
    pub antes: Vec<(i32, String)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Historial {
    pasos: Vec<Paso>,
}

impl Historial {
    pub fn es_vacio(&self) -> bool {
        self.pasos.is_empty()
    }

    /// El más reciente primero.
    pub fn pasos(&self) -> impl Iterator<Item = &Paso> {
        self.pasos.iter().rev()
    }

    /// Anota un cambio. Las pantallas que ya tenían ese fondo no cuentan; si no cambió ninguna,
    /// no se anota nada (poner dos veces el mismo fondo no deja un paso que no hace nada).
    pub fn anotar(
        &mut self,
        cuando: u64,
        fondo: &str,
        antes: impl IntoIterator<Item = (i32, String)>,
    ) -> bool {
        let antes: Vec<(i32, String)> = antes
            .into_iter()
            .filter(|(_, id)| !id.is_empty() && id != fondo)
            .collect();
        if antes.is_empty() {
            return false;
        }
        self.pasos.push(Paso {
            cuando,
            fondo: fondo.to_owned(),
            antes,
        });
        let sobran = self.pasos.len().saturating_sub(MAX_PASOS);
        self.pasos.drain(..sobran);
        true
    }

    /// Saca el último paso que tocó esa pantalla (`None` = el último de todos). Con una pantalla,
    /// de un paso que cambió varias solo se devuelve esa y el resto del paso se queda.
    pub fn deshacer(&mut self, pantalla: Option<i32>) -> Option<Paso> {
        let Some(p) = pantalla else {
            return self.pasos.pop();
        };
        let i = self
            .pasos
            .iter()
            .rposition(|paso| paso.antes.iter().any(|(n, _)| *n == p))?;
        let paso = &mut self.pasos[i];
        if paso.antes.len() == 1 {
            return Some(self.pasos.remove(i));
        }
        let j = paso.antes.iter().position(|(n, _)| *n == p)?;
        let suelta = paso.antes.remove(j);
        Some(Paso {
            cuando: paso.cuando,
            fondo: paso.fondo.clone(),
            antes: vec![suelta],
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn h(pasos: &[(&str, &[(i32, &str)])]) -> Historial {
        let mut h = Historial::default();
        for (i, (fondo, antes)) in pasos.iter().enumerate() {
            h.anotar(
                i as u64,
                fondo,
                antes.iter().map(|(p, id)| (*p, (*id).to_owned())),
            );
        }
        h
    }

    #[test]
    fn deshace_en_orden_inverso() {
        let mut h = h(&[("b", &[(0, "a")]), ("c", &[(0, "b")])]);
        assert_eq!(h.deshacer(None).unwrap().antes, [(0, "b".to_owned())]);
        assert_eq!(h.deshacer(None).unwrap().antes, [(0, "a".to_owned())]);
        assert_eq!(h.deshacer(None), None);
    }

    #[test]
    fn no_anota_lo_que_no_cambia() {
        let mut h = Historial::default();
        assert!(!h.anotar(1, "a", [(0, "a".to_owned())]), "ya estaba puesto");
        assert!(
            !h.anotar(1, "a", [(0, String::new())]),
            "no se sabe qué había"
        );
        assert!(h.anotar(1, "a", [(0, "a".to_owned()), (1, "x".to_owned())]));
        assert_eq!(h.pasos().next().unwrap().antes, [(1, "x".to_owned())]);
    }

    #[test]
    fn por_pantalla_separa_un_paso_de_todas() {
        let mut h = h(&[("z", &[(0, "a"), (1, "b")]), ("y", &[(1, "z")])]);
        // La pantalla 0 no estaba en el último paso: deshace su parte del anterior.
        let p = h.deshacer(Some(0)).unwrap();
        assert_eq!(
            (p.fondo.as_str(), p.antes),
            ("z", vec![(0, "a".to_owned())])
        );
        let p = h.deshacer(Some(1)).unwrap();
        assert_eq!(p.antes, [(1, "z".to_owned())]);
        let p = h.deshacer(Some(1)).unwrap();
        assert_eq!(
            p.antes,
            [(1, "b".to_owned())],
            "lo que quedó del paso de todas"
        );
        assert!(h.es_vacio());
        assert_eq!(h.deshacer(Some(3)), None);
    }

    #[test]
    fn recuerda_como_mucho_max_pasos() {
        let mut h = Historial::default();
        for i in 0..(MAX_PASOS as u64 + 7) {
            h.anotar(i, &format!("f{}", i + 1), [(0, format!("f{i}"))]);
        }
        assert_eq!(h.pasos().count(), MAX_PASOS);
        assert_eq!(h.pasos().last().unwrap().fondo, "f8");
    }

    #[test]
    fn se_guarda_como_lista() {
        let h = h(&[("b", &[(0, "a")])]);
        let json = serde_json::to_string(&h).unwrap();
        assert_eq!(json, r#"[{"cuando":0,"fondo":"b","antes":[[0,"a"]]}]"#);
        assert_eq!(serde_json::from_str::<Historial>(&json).unwrap(), h);
    }
}
