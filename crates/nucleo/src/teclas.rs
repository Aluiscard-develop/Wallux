//! Teclas configurables del selector (idea de skwd-wall). Cada acción tiene una tecla de un
//! carácter; con Mayús hace la variante (por ejemplo F favorito, Mayús+F solo favoritos). Las
//! flechas, Enter, Esc, Tab, Espacio y Ctrl/Alt+… no se cambian. Se guardan en `selector.toml`
//! solo las que difieren de la de fábrica.

use std::collections::BTreeMap;

use crate::{Error, Resultado};

/// Acciones del selector con tecla propia, en el orden en que la interfaz las lee.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    Azar,
    Favorito,
    Colores,
    Modo,
    Animacion,
    Curva,
    Forma,
    Color,
    Carpeta,
    Perfil,
    Etiquetas,
    Buscar,
    Organizar,
}

impl Accion {
    pub const TODAS: [Accion; 13] = [
        Accion::Azar,
        Accion::Favorito,
        Accion::Colores,
        Accion::Modo,
        Accion::Animacion,
        Accion::Curva,
        Accion::Forma,
        Accion::Color,
        Accion::Carpeta,
        Accion::Perfil,
        Accion::Etiquetas,
        Accion::Buscar,
        Accion::Organizar,
    ];

    /// Nombre en `selector.toml`.
    pub fn clave(self) -> &'static str {
        match self {
            Accion::Azar => "azar",
            Accion::Favorito => "favorito",
            Accion::Colores => "colores",
            Accion::Modo => "modo",
            Accion::Animacion => "animacion",
            Accion::Curva => "curva",
            Accion::Forma => "forma",
            Accion::Color => "color",
            Accion::Carpeta => "carpeta",
            Accion::Perfil => "perfil",
            Accion::Etiquetas => "etiquetas",
            Accion::Buscar => "buscar",
            Accion::Organizar => "organizar",
        }
    }

    pub fn de_fabrica(self) -> char {
        match self {
            Accion::Azar => 'r',
            Accion::Favorito => 'f',
            Accion::Colores => 't',
            Accion::Modo => 'm',
            Accion::Animacion => 'a',
            Accion::Curva => 'k',
            Accion::Forma => 's',
            Accion::Color => 'c',
            Accion::Carpeta => 'o',
            Accion::Perfil => 'p',
            Accion::Etiquetas => 'e',
            Accion::Buscar => '/',
            Accion::Organizar => 'l',
        }
    }

    /// Qué hace, y con Mayús (si hace otra cosa).
    pub fn descripcion(self) -> (&'static str, Option<&'static str>) {
        match self {
            Accion::Azar => ("azar", None),
            Accion::Favorito => ("favorito", Some("solo favoritos")),
            Accion::Colores => ("colores", Some("colores claros")),
            Accion::Modo => ("modo", Some("modo anterior")),
            Accion::Animacion => ("animación al abrir", Some("animación al poner")),
            Accion::Curva => ("curva", Some("curva anterior")),
            Accion::Forma => ("forma", Some("forma anterior")),
            Accion::Color => ("color", Some("color anterior")),
            Accion::Carpeta => ("carpeta", Some("carpeta anterior")),
            Accion::Perfil => ("perfil", Some("perfil anterior")),
            Accion::Etiquetas => ("etiquetas", None),
            Accion::Buscar => ("buscar", None),
            Accion::Organizar => ("organizar", None),
        }
    }
}

/// Teclas que el selector usa para otra cosa y no se pueden asignar (en «organizar», 0, B y H;
/// el resto son de la búsqueda y la navegación).
const RESERVADAS: [char; 5] = [' ', '0', 'b', 'h', '+'];

/// Las teclas en uso, en el orden de [`Accion::TODAS`]. `cambios` tiene solo las distintas de la
/// de fábrica (clave → tecla); las que no sirven se ignoran.
pub fn en_uso(cambios: &BTreeMap<String, String>) -> [char; 13] {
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
        assert!(cambiar(&mut c, Accion::Modo, "0").is_err(), "reservada");
        assert!(cambiar(&mut c, Accion::Modo, "mm").is_err());
        assert!(cambiar(&mut c, Accion::Modo, "").is_err());
        assert_eq!(cambiar(&mut c, Accion::Azar, "r").unwrap(), 'r');
        assert!(c.is_empty(), "la de fábrica no se guarda");
        c.insert("modo".into(), "no vale".into());
        assert_eq!(en_uso(&c)[3], 'm', "lo que no sirve se ignora");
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
