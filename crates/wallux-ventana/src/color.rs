//! Claves para ordenar el selector por color (`Orden::Color`): el tono que domina cada vista
//! previa (`nucleo::tema::clave_color`). Abrir cientos de vistas previas cuesta, así que se
//! calculan una vez, en paralelo, y se guardan en la caché con la fecha de cada vista previa.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use image::imageops::FilterType;
use nucleo::we::Fondo;

/// Lado de la imagen reducida de la que se saca la clave.
const MUESTRA: u32 = 32;

pub struct ClavesColor {
    ruta: PathBuf,
    /// Por id: la fecha de la vista previa de la que salió y la clave.
    claves: HashMap<String, (u64, u16)>,
}

impl ClavesColor {
    /// Las guardadas en `ruta` (vacías si no hay archivo o no se lee).
    pub fn leer(ruta: PathBuf) -> Self {
        let claves = std::fs::read_to_string(&ruta)
            .map(|texto| {
                texto
                    .lines()
                    .filter_map(|linea| {
                        let mut partes = linea.rsplitn(3, '\t');
                        let clave = partes.next()?.parse().ok()?;
                        let marca = partes.next()?.parse().ok()?;
                        Some((partes.next()?.to_owned(), (marca, clave)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        ClavesColor { ruta, claves }
    }

    pub fn clave(&self, id: &str) -> Option<u16> {
        self.claves.get(id).map(|&(_, clave)| clave)
    }

    /// Calcula las que faltan o cuya vista previa cambió, y guarda el archivo si hubo alguna.
    pub fn completar<'a>(&mut self, fondos: impl IntoIterator<Item = &'a Fondo>) {
        let faltan: Vec<(String, PathBuf, u64)> = fondos
            .into_iter()
            .filter_map(|f| {
                let previa = f.vista_previa.clone()?;
                let marca = marca(&previa);
                let al_dia = self.claves.get(&f.id).is_some_and(|&(m, _)| m == marca);
                (!al_dia).then(|| (f.id.clone(), previa, marca))
            })
            .collect();
        if faltan.is_empty() {
            return;
        }
        let hilos = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
        let tanda = faltan.len().div_ceil(hilos);
        let nuevas: Vec<(String, u64, u16)> = std::thread::scope(|s| {
            let tareas: Vec<_> = faltan
                .chunks(tanda)
                .map(|parte| {
                    s.spawn(move || {
                        parte
                            .iter()
                            .filter_map(|(id, previa, marca)| {
                                Some((id.clone(), *marca, de_imagen(previa)?))
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            tareas
                .into_iter()
                .filter_map(|t| t.join().ok())
                .flatten()
                .collect()
        });
        for (id, marca, clave) in nuevas {
            self.claves.insert(id, (marca, clave));
        }
        let mut texto = String::new();
        let mut ids: Vec<&String> = self.claves.keys().collect();
        ids.sort();
        for id in ids {
            let (marca, clave) = self.claves[id];
            let _ = writeln!(texto, "{id}\t{marca}\t{clave}");
        }
        // Es una caché: si no se guarda, se vuelve a calcular la próxima vez.
        let _ = nucleo::escribir_atomico(&self.ruta, texto.as_bytes());
    }
}

fn marca(previa: &Path) -> u64 {
    std::fs::metadata(previa)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn de_imagen(previa: &Path) -> Option<u16> {
    let imagen = image::open(previa)
        .ok()?
        .resize(MUESTRA, MUESTRA, FilterType::Triangle)
        .to_rgb8();
    Some(nucleo::tema::clave_color(imagen.pixels().map(|p| p.0)))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fondo(dir: &Path, id: &str, color: [u8; 3]) -> Fondo {
        let previa = dir.join(format!("{id}.png"));
        image::RgbImage::from_pixel(8, 8, image::Rgb(color))
            .save(&previa)
            .unwrap();
        sin_previa(id, Some(previa))
    }

    fn sin_previa(id: &str, vista_previa: Option<PathBuf>) -> Fondo {
        Fondo {
            id: id.into(),
            titulo: id.into(),
            tipo: nucleo::we::Tipo::Video,
            carpeta: PathBuf::new(),
            archivo: String::new(),
            vista_previa,
            etiquetas: Vec::new(),
        }
    }

    #[test]
    fn calcula_guarda_y_relee() {
        let dir = tempfile::tempdir().unwrap();
        let fondos = [
            fondo(dir.path(), "azul", [30, 60, 210]),
            fondo(dir.path(), "rojo", [210, 30, 30]),
            sin_previa("sin previa", None),
        ];
        let ruta = dir.path().join("cache").join("colores.tsv");
        let mut claves = ClavesColor::leer(ruta.clone());
        assert_eq!(claves.clave("rojo"), None);
        claves.completar(&fondos);
        let rojo = claves.clave("rojo").unwrap();
        let azul = claves.clave("azul").unwrap();
        assert!(rojo < azul);
        assert_eq!(claves.clave("sin previa"), None);

        let releidas = ClavesColor::leer(ruta);
        assert_eq!(releidas.clave("rojo"), Some(rojo));
        assert_eq!(releidas.clave("azul"), Some(azul));
    }
}
