//! Teclas configurables del selector (idea de skwd-wall). Solo las acciones principales tienen
//! tecla; lo demás (orden, curva, animaciones, perfil, disposición) se elige en «Ajustes» y los
//! filtros de forma, color y etiqueta se escriben en la búsqueda. Cada acción tiene una tecla de
//! un carácter; con Mayús hace la variante (por ejemplo F favorito, Mayús+F solo favoritos). Las
//! flechas, Enter, Esc, Tab, Espacio y Ctrl+… no se cambian. Se guardan en `selector.toml` solo
//! las que difieren de la de fábrica (las de acciones que ya no existen se ignoran).

use std::collections::BTreeMap;

use crate::{Error, Resultado};

/// Acciones del selector con tecla propia, en el orden en que la interfaz las lee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    Azar,
    Favorito,
    Modo,
    Buscar,
}

impl Accion {
    pub const TODAS: [Accion; 4] = [Accion::Azar, Accion::Favorito, Accion::Modo, Accion::Buscar];

    /// Nombre en `selector.toml`.
    pub fn clave(self) -> &'static str {
        match self {
            Accion::Azar => "azar",
            Accion::Favorito => "favorito",
            Accion::Modo => "modo",
            Accion::Buscar => "buscar",
        }
    }

    pub fn de_fabrica(self) -> char {
        match self {
            Accion::Azar => 'r',
            Accion::Favorito => 'f',
            Accion::Modo => 'm',
            Accion::Buscar => '/',
        }
    }

    /// Qué hace, y con Mayús (si hace otra cosa).
    pub fn descripcion(self) -> (&'static str, Option<&'static str>) {
        match self {
            Accion::Azar => ("azar", None),
            Accion::Favorito => ("favorito", Some("solo favoritos")),
            Accion::Modo => ("modo", Some("modo anterior")),
            Accion::Buscar => ("buscar", None),
        }
    }
}

/// Teclas que el selector usa para otra cosa y no se pueden asignar (Espacio voltea la tarjeta).
const RESERVADAS: [char; 1] = [' '];

/// Las teclas en uso, en el orden de [`Accion::TODAS`]. `cambios` tiene solo las distintas de la
/// de fábrica (clave → tecla); las que no sirven se ignoran.
pub fn en_uso(cambios: &BTreeMap<String, String>) -> [char; 4] {
    Accion::TODAS.map(|a| {
        cambios
            .get(a.clave())
            .and_then(|t| una(t).ok())
            .unwrap_or(a.de_fabrica())
    })
}

/// La tecla de un texto: un solo carácter, en minúscula.
pub fn una(texto: &str) -> Resultado<char> {
    let mut letras = texto.trim().chars();
    match (letras.next(), letras.next()) {
        (Some(c), None) if !c.is_control() => Ok(c.to_lowercase().next().unwrap_or(c)),
        _ => Err(Error::usuario(format!(
            "«{texto}» no es una tecla: escribe un solo carácter"
        ))),
    }
}

/// Cambia la tecla de `accion` en `cambios`, comprobando que no choque con otra.
pub fn cambiar(
    cambios: &mut BTreeMap<String, String>,
    accion: Accion,
    texto: &str,
) -> Resultado<char> {
    let tecla = una(texto)?;
    if RESERVADAS.contains(&tecla) {
        return Err(Error::usuario(format!(
            "«{tecla}» ya la usa el selector para otra cosa"
        )));
    }
    let actuales = en_uso(cambios);
    if let Some(otra) = Accion::TODAS
        .iter()
        .zip(actuales)
        .find(|(a, t)| **a != accion && *t == tecla)
        .map(|(a, _)| *a)
    {
        return Err(Error::usuario(format!(
            "«{tecla}» ya es la tecla de «{}»",
            otra.descripcion().0
        )));
    }
    if tecla == accion.de_fabrica() {
        cambios.remove(accion.clave());
    } else {
        cambios.insert(accion.clave().to_owned(), tecla.to_string());
    }
    Ok(tecla)
}

/// Con Mayús: la mayúscula de la tecla (o la misma si no tiene).
pub fn mayuscula(tecla: char) -> char {
    let mut m = tecla.to_uppercase();
    match (m.next(), m.next()) {
        (Some(c), None) => c,
        _ => tecla,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cambia_sin_chocar_y_vuelve_a_fabrica() {
        let mut c = BTreeMap::new();
        assert_eq!(en_uso(&c)[0], 'r');
        assert_eq!(cambiar(&mut c, Accion::Azar, "Z").unwrap(), 'z');
        assert_eq!(en_uso(&c)[0], 'z');
        assert!(
            cambiar(&mut c, Accion::Modo, "f").is_err(),
            "f es de favorito"
        );
        assert!(
            cambiar(&mut c, Accion::Modo, "z").is_err(),
            "z ya es de azar"
        );
        assert!(cambiar(&mut c, Accion::Modo, " ").is_err(), "reservada");
        assert!(cambiar(&mut c, Accion::Modo, "mm").is_err());
        assert!(cambiar(&mut c, Accion::Modo, "").is_err());
        assert_eq!(cambiar(&mut c, Accion::Azar, "r").unwrap(), 'r');
        assert!(c.is_empty(), "la de fábrica no se guarda");
        c.insert("modo".into(), "no vale".into());
        assert_eq!(en_uso(&c)[2], 'm', "lo que no sirve se ignora");
        c.insert("curva".into(), "k".into());
        assert_eq!(
            en_uso(&c).len(),
            4,
            "las acciones que ya no existen se ignoran"
        );
        assert_eq!(mayuscula('ñ'), 'Ñ');
        assert_eq!(mayuscula('/'), '/');
    }

    #[test]
    fn de_fabrica_sin_repetir() {
        let mut vistas = std::collections::HashSet::new();
        for a in Accion::TODAS {
            assert!(vistas.insert(a.de_fabrica()), "{a:?}");
            assert!(!RESERVADAS.contains(&a.de_fabrica()));
        }
    }
}
