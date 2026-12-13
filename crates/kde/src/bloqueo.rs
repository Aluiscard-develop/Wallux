//! Fondo de la pantalla de bloqueo (ADR 0005). Qué claves se ponen lo decide `nucleo::bloqueo`;
//! aquí se leen y escriben en `kscreenlockerrc` con `kreadconfig6` y `kwriteconfig6`, y se guarda el
//! respaldo antes del primer cambio. El greeter lee el archivo cada vez que se bloquea.

use std::path::Path;
use std::process::Command;

use nucleo::bloqueo::{self, Clave, RespaldoBloqueo};
use nucleo::we::Fondo;
use nucleo::{Error, Resultado};

/// Lo que Wallux necesita de `kscreenlockerrc`. Las pruebas usan un doble.
pub trait Bloqueo {
    /// Valor de la clave; `None` si no está o está vacía.
    fn leer(&self, clave: &Clave) -> Resultado<Option<String>>;
    /// Escribe `clave.valor`, o borra la clave si es `None`.
    fn escribir(&self, clave: &Clave) -> Resultado<()>;
}

/// Para compartir un mismo `kscreenlockerrc` (o su doble) entre la ventana y su servicio local.
impl<T: Bloqueo + ?Sized> Bloqueo for std::sync::Arc<T> {
    fn leer(&self, clave: &Clave) -> Resultado<Option<String>> {
        (**self).leer(clave)
    }
    fn escribir(&self, clave: &Clave) -> Resultado<()> {
        (**self).escribir(clave)
    }
}

/// Deja de cambiar con el escritorio, sin tocar lo que hay puesto. `Ok(false)` si no era de Wallux.
pub fn dejar_de_seguir(respaldo: &Path) -> Resultado<bool> {
    let Some(mut r) = RespaldoBloqueo::leer(respaldo)? else {
        return Ok(false);
    };
    r.sigue = false;
    r.guardar(respaldo)?;
    Ok(true)
}

/// El escritorio de verdad.
#[derive(Debug, Clone, Copy, Default)]
pub struct BloqueoKde;

const ARCHIVO: &str = "kscreenlockerrc";

fn orden(programa: &str, clave: &Clave) -> Command {
    let mut c = Command::new(programa);
    c.args(["--file", ARCHIVO]);
    for g in &clave.grupos {
        c.args(["--group", g]);
    }
    c.args(["--key", clave.clave]);
    c
}

fn correr(mut c: Command, programa: &str) -> Resultado<String> {
    let salida = c
        .output()
        .map_err(|e| Error::sistema(format!("no se pudo ejecutar {programa}: {e}")))?;
    if !salida.status.success() {
        return Err(Error::sistema(format!(
            "{programa} falló: {}",
            String::from_utf8_lossy(&salida.stderr).trim()
        )));
    }
    Ok(String::from_utf8_lossy(&salida.stdout).into_owned())
}

impl Bloqueo for BloqueoKde {
    fn leer(&self, clave: &Clave) -> Resultado<Option<String>> {
        let texto = correr(orden("kreadconfig6", clave), "kreadconfig6")?;
        let texto = texto.trim_end_matches('\n');
        Ok((!texto.is_empty()).then(|| texto.to_owned()))
    }

    fn escribir(&self, clave: &Clave) -> Resultado<()> {
        let mut c = orden("kwriteconfig6", clave);
        match &clave.valor {
            Some(v) => c.arg(v),
            None => c.arg("--delete"),
        };
        correr(c, "kwriteconfig6").map(drop)
    }
}

/// Pone `fondo` en la pantalla de bloqueo. `sigue`: si a partir de ahora cambia con el escritorio
/// (`None` lo deja como estaba). Antes del primer cambio guarda lo que había.
pub fn poner(
    b: &dyn Bloqueo,
    respaldo: &Path,
    fondo: &Fondo,
    sigue: Option<bool>,
) -> Resultado<()> {
    let claves = bloqueo::claves_para(fondo, &crate::fuente_para(fondo))?;
    let mut r = if let Some(r) = RespaldoBloqueo::leer(respaldo)? {
        r
    } else {
        let [plugin, imagen, vista] = bloqueo::respaldadas();
        RespaldoBloqueo {
            plugin: b.leer(&plugin)?,
            imagen: b.leer(&imagen)?,
            vista: b.leer(&vista)?,
            sigue: false,
        }
    };
    if let Some(s) = sigue {
        r.sigue = s;
    }
    r.guardar(respaldo)?;
    claves.iter().try_for_each(|c| b.escribir(c))
}

/// Si la pantalla de bloqueo sigue al escritorio, le pone `fondo`. `Ok(false)` si no sigue.
pub fn seguir(b: &dyn Bloqueo, respaldo: &Path, fondo: &Fondo) -> Resultado<bool> {
    match RespaldoBloqueo::leer(respaldo)? {
        Some(r) if r.sigue => poner(b, respaldo, fondo, None).map(|()| true),
        _ => Ok(false),
    }
}

/// Devuelve lo que había antes de Wallux. `Ok(false)` si no había nada que devolver.
pub fn quitar(b: &dyn Bloqueo, respaldo: &Path) -> Resultado<bool> {
    let Some(r) = RespaldoBloqueo::leer(respaldo)? else {
        return Ok(false);
    };
    bloqueo::claves_para_quitar(&r)
        .iter()
        .try_for_each(|c| b.escribir(c))?;
    RespaldoBloqueo::borrar(respaldo)?;
    Ok(true)
}

/// Qué hay en la pantalla de bloqueo: el plugin y, si es de Wallux, si sigue al escritorio.
pub fn describir(b: &dyn Bloqueo, respaldo: &Path) -> Resultado<(Option<String>, Option<bool>)> {
    let [plugin, ..] = bloqueo::respaldadas();
    let r = RespaldoBloqueo::leer(respaldo)?;
    Ok((b.leer(&plugin)?, r.map(|r| r.sigue)))
}

#[cfg(test)]
mod pruebas {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use nucleo::we::Tipo;

    use super::*;

    /// `kscreenlockerrc` en memoria: «grupos/clave» → valor.
    #[derive(Default)]
    struct Doble(RefCell<BTreeMap<String, String>>);

    fn ruta(c: &Clave) -> String {
        format!("{}/{}", c.grupos.join("/"), c.clave)
    }

    impl Bloqueo for Doble {
        fn leer(&self, clave: &Clave) -> Resultado<Option<String>> {
            Ok(self.0.borrow().get(&ruta(clave)).cloned())
        }
        fn escribir(&self, clave: &Clave) -> Resultado<()> {
            let mut m = self.0.borrow_mut();
            match &clave.valor {
                Some(v) => m.insert(ruta(clave), v.clone()),
                None => m.remove(&ruta(clave)),
            };
            Ok(())
        }
    }

    fn fondo(tipo: Tipo) -> Fondo {
        Fondo {
            id: "7".into(),
            titulo: "Siete".into(),
            tipo,
            carpeta: PathBuf::from("/w/7"),
            archivo: "v.mp4".into(),
            vista_previa: Some(PathBuf::from("/w/7/preview.gif")),
            etiquetas: Vec::new(),
        }
    }

    const PLUGIN: &str = "Greeter/WallpaperPlugin";
    const IMAGEN: &str = "Greeter/Wallpaper/org.kde.image/General/Image";

    #[test]
    fn poner_respalda_una_vez_y_quitar_lo_deja_como_estaba() {
        let dir = tempfile::tempdir().unwrap();
        let respaldo = dir.path().join("bloqueo.toml");
        let d = Doble::default();
        d.0.borrow_mut()
            .insert(IMAGEN.into(), "file:///mio.png".into());
        let antes = d.0.borrow().clone();

        poner(&d, &respaldo, &fondo(Tipo::Video), Some(true)).unwrap();
        assert_eq!(
            d.0.borrow().get(PLUGIN).map(String::as_str),
            Some(bloqueo::PLUGIN_WALLUX)
        );
        poner(&d, &respaldo, &fondo(Tipo::Scene), None).unwrap();
        assert_eq!(
            d.0.borrow().get(IMAGEN).map(String::as_str),
            Some("file:///w/7/preview.gif")
        );
        let r = RespaldoBloqueo::leer(&respaldo).unwrap().unwrap();
        assert_eq!(
            r.imagen.as_deref(),
            Some("file:///mio.png"),
            "el de antes del primero"
        );
        assert!(r.sigue, "None no cambia si sigue");

        assert!(quitar(&d, &respaldo).unwrap());
        assert_eq!(*d.0.borrow(), antes);
        assert!(!quitar(&d, &respaldo).unwrap());
    }

    #[test]
    fn seguir_solo_si_se_pidio() {
        let dir = tempfile::tempdir().unwrap();
        let respaldo = dir.path().join("bloqueo.toml");
        let d = Doble::default();
        assert!(!seguir(&d, &respaldo, &fondo(Tipo::Video)).unwrap());
        assert!(d.0.borrow().is_empty(), "sin respaldo no se toca nada");

        poner(&d, &respaldo, &fondo(Tipo::Video), Some(false)).unwrap();
        assert!(!seguir(&d, &respaldo, &fondo(Tipo::Scene)).unwrap());
        assert_eq!(
            d.0.borrow().get(PLUGIN).map(String::as_str),
            Some(bloqueo::PLUGIN_WALLUX)
        );

        poner(&d, &respaldo, &fondo(Tipo::Video), Some(true)).unwrap();
        assert!(seguir(&d, &respaldo, &fondo(Tipo::Scene)).unwrap());
        assert_eq!(
            d.0.borrow().get(PLUGIN).map(String::as_str),
            Some(bloqueo::PLUGIN_IMAGEN)
        );
        assert_eq!(
            describir(&d, &respaldo).unwrap(),
            (Some(bloqueo::PLUGIN_IMAGEN.into()), Some(true))
        );
        assert!(dejar_de_seguir(&respaldo).unwrap());
        assert_eq!(describir(&d, &respaldo).unwrap().1, Some(false));
        assert!(!seguir(&d, &respaldo, &fondo(Tipo::Video)).unwrap());
        quitar(&d, &respaldo).unwrap();
        assert!(!dejar_de_seguir(&respaldo).unwrap());
    }
}
