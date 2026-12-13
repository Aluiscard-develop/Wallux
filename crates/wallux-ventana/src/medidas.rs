//! Medidas de cada fondo para ordenar y filtrar el selector (`nucleo::metadatos`): resolución,
//! peso y duración del archivo, y color, contraste, colorido y detalle de la vista previa. Abrir
//! cientos de vistas previas cuesta, así que se calculan una vez, en paralelo, y se guardan en
//! la caché con la fecha de la vista previa y del archivo.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use image::imageops::FilterType;
use nucleo::metadatos::{self, Metadatos};
use nucleo::we::Fondo;

/// Lado de la imagen reducida de la que salen las medidas.
const MUESTRA: u32 = 48;

pub struct Medidas {
    ruta: PathBuf,
    /// Por id: la marca de las fechas de la que salió y las medidas.
    medidas: HashMap<String, (u64, Metadatos)>,
}

impl Medidas {
    /// Las guardadas en `ruta` (vacías si no hay archivo o no se lee).
    pub fn leer(ruta: PathBuf) -> Self {
        let medidas = std::fs::read_to_string(&ruta)
            .map(|texto| {
                texto
                    .lines()
                    .filter_map(|linea| {
                        let (id, resto) = linea.split_once('\t')?;
                        let (marca, datos) = resto.split_once('\t')?;
                        Some((
                            id.to_owned(),
                            (marca.parse().ok()?, Metadatos::de_linea(datos)?),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default();
        Medidas { ruta, medidas }
    }

    pub fn de(&self, id: &str) -> Option<Metadatos> {
        self.medidas.get(id).map(|&(_, m)| m)
    }

    /// Calcula las que faltan o cuyos archivos cambiaron, y guarda el archivo si hubo alguna.
    pub fn completar<'a>(&mut self, fondos: impl IntoIterator<Item = &'a Fondo>) {
        let faltan: Vec<(&Fondo, u64)> = fondos
            .into_iter()
            .filter_map(|f| {
                let marca = marca(f);
                let al_dia = self.medidas.get(&f.id).is_some_and(|&(m, _)| m == marca);
                (!al_dia).then_some((f, marca))
            })
            .collect();
        if faltan.is_empty() {
            return;
        }
        let hilos = std::thread::available_parallelism().map_or(2, std::num::NonZero::get);
        let tanda = faltan.len().div_ceil(hilos);
        let nuevas: Vec<(String, u64, Metadatos)> = std::thread::scope(|s| {
            let tareas: Vec<_> = faltan
                .chunks(tanda)
                .map(|parte| {
                    s.spawn(move || {
                        parte
                            .iter()
                            .map(|&(f, marca)| (f.id.clone(), marca, medir(f)))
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
        for (id, marca, m) in nuevas {
            self.medidas.insert(id, (marca, m));
        }
        let mut texto = String::new();
        let mut ids: Vec<&String> = self.medidas.keys().collect();
        ids.sort();
        for id in ids {
            let (marca, m) = self.medidas[id];
            let _ = writeln!(texto, "{id}\t{marca}\t{}", m.a_linea());
        }
        // Es una caché: si no se guarda, se vuelve a calcular la próxima vez.
        let _ = nucleo::escribir_atomico(&self.ruta, texto.as_bytes());
    }

    /// Olvida las de un fondo (por ejemplo al regenerar su miniatura).
    pub fn olvidar(&mut self, id: &str) {
        self.medidas.remove(id);
    }
}

fn fecha(ruta: &Path) -> u64 {
    std::fs::metadata(ruta)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// Cambia si cambia la vista previa o el archivo del fondo.
fn marca(f: &Fondo) -> u64 {
    let previa = f.vista_previa.as_deref().map_or(0, fecha);
    previa
        .wrapping_mul(31)
        .wrapping_add(fecha(&f.ruta_archivo()))
}

pub fn medir(f: &Fondo) -> Metadatos {
    let (ancho, alto, bytes, duracion_ms) = metadatos::leer_archivo(f);
    let mut m = Metadatos {
        ancho,
        alto,
        bytes,
        duracion_ms,
        color: u16::MAX,
        ..Metadatos::default()
    };
    if let Some(imagen) = f.vista_previa.as_deref().and_then(|p| image::open(p).ok()) {
        let pequena = imagen
            .resize_exact(MUESTRA, MUESTRA, FilterType::Triangle)
            .to_rgb8();
        let pixeles: Vec<[u8; 3]> = pequena.pixels().map(|p| p.0).collect();
        (m.color, m.contraste, m.colorido, m.detalle) =
            metadatos::medir_pixeles(&pixeles, MUESTRA as usize);
    }
    m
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
        let ruta = dir.path().join("cache").join("metadatos.tsv");
        let mut medidas = Medidas::leer(ruta.clone());
        assert_eq!(medidas.de("rojo"), None);
        medidas.completar(&fondos);
        let rojo = medidas.de("rojo").unwrap().color;
        let azul = medidas.de("azul").unwrap().color;
        assert!(rojo < azul);
        assert_eq!(medidas.de("sin previa").unwrap().color, u16::MAX);

        let releidas = Medidas::leer(ruta);
        assert_eq!(releidas.de("rojo").map(|m| m.color), Some(rojo));
        assert_eq!(releidas.de("azul").map(|m| m.color), Some(azul));
    }
}
