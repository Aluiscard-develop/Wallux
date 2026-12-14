//! Lo que se sabe de cada fondo además de su `project.json`: resolución, peso, duración y cómo
//! es su imagen (color, contraste, colorido, detalle). Sirve para ordenar y filtrar el selector
//! como skwd-wall (MIT, de liixini), pero sin abrir procesos: la resolución de las escenas sale
//! de su `scene.json` (suelto o dentro de `scene.pkg`) y la de los vídeos MP4 de sus cajas
//! `tkhd`/`mvhd`, leyendo solo unos KB.
//!
//! Las medidas de la imagen se calculan aquí a partir de píxeles ya reducidos; quien decodifica
//! la vista previa es la interfaz.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::Value;

use crate::we::{Fondo, Tipo};

/// Medidas de un fondo. `ancho`/`alto` a 0 = no se sabe.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Metadatos {
    pub ancho: u32,
    pub alto: u32,
    /// Peso del archivo principal (o de la carpeta en los fondos web), en bytes.
    pub bytes: u64,
    /// Duración en milisegundos (vídeos).
    pub duracion_ms: Option<u64>,
    /// Clave de [`crate::tema::clave_color`].
    pub color: u16,
    /// Desviación de la luz, de 0 a 255: alto = mucho contraste.
    pub contraste: u8,
    /// Colorido (Hasler y Süsstrunk), de 0 a 255.
    pub colorido: u8,
    /// Cuánto cambia la imagen de un píxel al siguiente, de 0 a 255: bajo = minimalista.
    pub detalle: u8,
}

/// Forma de la imagen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Forma {
    Ancha,
    Alta,
    Cuadrada,
}

impl Metadatos {
    /// `None` si no se conoce la resolución.
    pub fn forma(&self) -> Option<Forma> {
        if self.ancho == 0 || self.alto == 0 {
            return None;
        }
        let (a, b) = (u64::from(self.ancho), u64::from(self.alto));
        // Hasta un 10 % de diferencia cuenta como cuadrada.
        Some(if a * 10 > b * 11 {
            Forma::Ancha
        } else if b * 10 > a * 11 {
            Forma::Alta
        } else {
            Forma::Cuadrada
        })
    }

    pub fn pixeles(&self) -> u64 {
        u64::from(self.ancho) * u64::from(self.alto)
    }

    pub fn familia(&self) -> Familia {
        Familia::de_clave(self.color)
    }

    /// Una línea para la caché (`tsv`): los campos en orden, separados por tabuladores.
    pub fn a_linea(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.ancho,
            self.alto,
            self.bytes,
            self.duracion_ms
                .map_or_else(|| "-".to_owned(), |d| d.to_string()),
            self.color,
            self.contraste,
            self.colorido,
            self.detalle
        )
    }

    pub fn de_linea(linea: &str) -> Option<Self> {
        let mut c = linea.split('\t');
        let mut siguiente = || c.next();
        Some(Self {
            ancho: siguiente()?.parse().ok()?,
            alto: siguiente()?.parse().ok()?,
            bytes: siguiente()?.parse().ok()?,
            duracion_ms: match siguiente()? {
                "-" => None,
                d => Some(d.parse().ok()?),
            },
            color: siguiente()?.parse().ok()?,
            contraste: siguiente()?.parse().ok()?,
            colorido: siguiente()?.parse().ok()?,
            detalle: siguiente()?.parse().ok()?,
        })
    }
}

/// Las medidas guardadas por la interfaz (`metadatos.tsv` en la caché de miniaturas: id, marca
/// y [`Metadatos::a_linea`]). Las que faltan se leen del archivo al pedirlas (sin color).
#[derive(Debug, Default, Clone)]
pub struct Cache {
    pub medidas: std::collections::HashMap<String, (u64, Metadatos)>,
}

impl Cache {
    pub fn leer(ruta: &Path) -> Self {
        let medidas = std::fs::read_to_string(ruta)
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
        Self { medidas }
    }

    pub fn de(&self, id: &str) -> Option<Metadatos> {
        self.medidas.get(id).map(|&(_, m)| m)
    }

    /// Las guardadas o, si no hay, las del archivo (resolución, peso, duración; color gris).
    pub fn o_leer(&self, fondo: &Fondo) -> Metadatos {
        self.de(&fondo.id).unwrap_or_else(|| {
            let (ancho, alto, bytes, duracion_ms) = leer_archivo(fondo);
            Metadatos {
                ancho,
                alto,
                bytes,
                duracion_ms,
                color: u16::MAX,
                ..Metadatos::default()
            }
        })
    }

    pub fn texto(&self) -> String {
        use std::fmt::Write as _;
        let mut ids: Vec<&String> = self.medidas.keys().collect();
        ids.sort();
        let mut texto = String::new();
        for id in ids {
            let (marca, m) = self.medidas[id];
            let _ = writeln!(texto, "{id}\t{marca}\t{}", m.a_linea());
        }
        texto
    }
}

/// Familia de color para filtrar, a partir de la clave de color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Familia {
    Rojo,
    Naranja,
    Amarillo,
    Verde,
    Cian,
    Azul,
    Morado,
    Rosa,
    Gris,
}

impl Familia {
    pub const TODAS: [Familia; 9] = [
        Familia::Rojo,
        Familia::Naranja,
        Familia::Amarillo,
        Familia::Verde,
        Familia::Cian,
        Familia::Azul,
        Familia::Morado,
        Familia::Rosa,
        Familia::Gris,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Familia::Rojo => "rojo",
            Familia::Naranja => "naranja",
            Familia::Amarillo => "amarillo",
            Familia::Verde => "verde",
            Familia::Cian => "cian",
            Familia::Azul => "azul",
            Familia::Morado => "morado",
            Familia::Rosa => "rosa",
            Familia::Gris => "gris",
        }
    }

    /// Acepta el nombre en español o en inglés, sin tildes ni mayúsculas.
    pub fn desde_texto(texto: &str) -> Option<Self> {
        Some(match crate::filtro::normalizar(texto).as_str() {
            "rojo" | "red" => Familia::Rojo,
            "naranja" | "orange" => Familia::Naranja,
            "amarillo" | "yellow" => Familia::Amarillo,
            "verde" | "green" => Familia::Verde,
            "cian" | "cyan" | "turquesa" => Familia::Cian,
            "azul" | "blue" => Familia::Azul,
            "morado" | "violeta" | "purple" | "violet" => Familia::Morado,
            "rosa" | "pink" | "magenta" => Familia::Rosa,
            "gris" | "gray" | "grey" | "negro" | "black" | "blanco" | "white" => Familia::Gris,
            _ => return None,
        })
    }

    pub fn de_clave(clave: u16) -> Self {
        match clave {
            0..15 | 345..360 => Familia::Rojo,
            15..45 => Familia::Naranja,
            45..70 => Familia::Amarillo,
            70..165 => Familia::Verde,
            165..195 => Familia::Cian,
            195..255 => Familia::Azul,
            255..290 => Familia::Morado,
            290..345 => Familia::Rosa,
            _ => Familia::Gris,
        }
    }

    #[must_use]
    pub fn mover(actual: Option<Self>, paso: i32) -> Option<Self> {
        let opciones: Vec<Option<Familia>> = std::iter::once(None)
            .chain(Self::TODAS.iter().copied().map(Some))
            .collect();
        let n = i64::try_from(opciones.len()).unwrap_or(1);
        let i = opciones.iter().position(|&o| o == actual).unwrap_or(0);
        let nuevo = (i64::try_from(i).unwrap_or(0) + i64::from(paso)).rem_euclid(n);
        opciones[usize::try_from(nuevo).unwrap_or(0)]
    }
}

/// Medidas de una imagen reducida (`lado`×`lado` o similar, fila a fila): clave de color,
/// contraste, colorido y detalle.
pub fn medir_pixeles(pixeles: &[[u8; 3]], ancho: usize) -> (u16, u8, u8, u8) {
    let color = crate::tema::clave_color(pixeles.iter().copied());
    if pixeles.is_empty() || ancho == 0 {
        return (color, 0, 0, 0);
    }
    // Una muestra reducida: pocos miles de píxeles.
    #[allow(clippy::cast_precision_loss)]
    let n = pixeles.len() as f64;
    let luz =
        |[r, g, b]: [u8; 3]| 0.299 * f64::from(r) + 0.587 * f64::from(g) + 0.114 * f64::from(b);
    let media = pixeles.iter().map(|&p| luz(p)).sum::<f64>() / n;
    let varianza = pixeles
        .iter()
        .map(|&p| (luz(p) - media).powi(2))
        .sum::<f64>()
        / n;
    let contraste = (varianza.sqrt() * 2.0).clamp(0.0, 255.0);

    // Colorido de Hasler y Süsstrunk (2003): rg = R − G, yb = (R + G)/2 − B.
    let (mut srg, mut syb, mut srg2, mut syb2) = (0.0, 0.0, 0.0, 0.0);
    for &[r, g, b] in pixeles {
        let rg = f64::from(r) - f64::from(g);
        let yb = f64::midpoint(f64::from(r), f64::from(g)) - f64::from(b);
        srg += rg;
        syb += yb;
        srg2 += rg * rg;
        syb2 += yb * yb;
    }
    let (mrg, myb) = (srg / n, syb / n);
    let drg = (srg2 / n - mrg * mrg).max(0.0).sqrt();
    let dyb = (syb2 / n - myb * myb).max(0.0).sqrt();
    let colorido = ((drg.hypot(dyb) + 0.3 * mrg.hypot(myb)) * 1.6).clamp(0.0, 255.0);

    // Detalle: diferencia media de luz con el vecino de la derecha y el de abajo.
    let alto = pixeles.len() / ancho;
    let (mut suma, mut cuantos) = (0.0, 0.0);
    for y in 0..alto {
        for x in 0..ancho {
            let aqui = luz(pixeles[y * ancho + x]);
            if x + 1 < ancho {
                suma += (aqui - luz(pixeles[y * ancho + x + 1])).abs();
                cuantos += 1.0;
            }
            if y + 1 < alto {
                suma += (aqui - luz(pixeles[(y + 1) * ancho + x])).abs();
                cuantos += 1.0;
            }
        }
    }
    let detalle = if cuantos > 0.0 {
        (suma / cuantos * 4.0).clamp(0.0, 255.0)
    } else {
        0.0
    };
    // Todo está acotado a 0..=255.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    (
        color,
        contraste.round() as u8,
        colorido.round() as u8,
        detalle.round() as u8,
    )
}

/// Resolución, peso y duración leídos del archivo del fondo (sin decodificar nada).
pub fn leer_archivo(fondo: &Fondo) -> (u32, u32, u64, Option<u64>) {
    let ruta = fondo.ruta_archivo();
    match fondo.tipo {
        Tipo::Video => {
            let bytes = std::fs::metadata(&ruta).map_or(0, |m| m.len());
            let (ancho, alto, duracion) = mp4(&ruta).unwrap_or((0, 0, None));
            (ancho, alto, bytes, duracion)
        }
        Tipo::Scene => {
            let paquete = fondo.carpeta.join("scene.pkg");
            let bytes = std::fs::metadata(&paquete)
                .or_else(|_| std::fs::metadata(&ruta))
                .map_or(0, |m| m.len());
            let (ancho, alto) = escena(&fondo.carpeta, &fondo.archivo).unwrap_or((0, 0));
            (ancho, alto, bytes, None)
        }
        Tipo::Web => (0, 0, peso_carpeta(&fondo.carpeta), None),
    }
}

fn peso_carpeta(carpeta: &Path) -> u64 {
    let Ok(entradas) = std::fs::read_dir(carpeta) else {
        return 0;
    };
    entradas
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => peso_carpeta(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map_or(0, |m| m.len()),
            _ => 0,
        })
        .sum()
}

/// Tamaño de una escena: `general.orthogonalprojection` de su JSON.
pub fn escena(carpeta: &Path, archivo: &str) -> Option<(u32, u32)> {
    let json = match std::fs::read(carpeta.join(archivo)) {
        Ok(datos) => datos,
        Err(_) => archivo_de_paquete(&carpeta.join("scene.pkg"), archivo)?,
    };
    let valor: Value = serde_json::from_slice(&json).ok()?;
    let p = valor.get("general")?.get("orthogonalprojection")?;
    let medida = |k: &str| {
        p.get(k)
            .and_then(Value::as_f64)
            .filter(|v| *v > 0.0 && *v < 100_000.0)
    };
    // Acotado arriba.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Some((medida("width")? as u32, medida("height")? as u32))
}

/// Saca un archivo de `scene.pkg` leyendo solo la tabla y ese archivo.
fn archivo_de_paquete(paquete: &Path, nombre: &str) -> Option<Vec<u8>> {
    const MAX_TABLA: u32 = 100_000;
    const MAX_ARCHIVO: u32 = 16 << 20;
    let mut f = File::open(paquete).ok()?;
    let u32_le = |f: &mut File| {
        let mut b = [0u8; 4];
        f.read_exact(&mut b).ok().map(|()| u32::from_le_bytes(b))
    };
    let cadena = |f: &mut File| -> Option<String> {
        let mut b = [0u8; 4];
        f.read_exact(&mut b).ok()?;
        let largo = u32::from_le_bytes(b);
        if largo > 4096 {
            return None;
        }
        let mut s = vec![0u8; largo as usize];
        f.read_exact(&mut s).ok()?;
        String::from_utf8(s).ok()
    };
    if !cadena(&mut f)?.starts_with("PKGV") {
        return None;
    }
    let cuantos = u32_le(&mut f)?;
    if cuantos > MAX_TABLA {
        return None;
    }
    let buscado = nombre.trim_start_matches(['/', '\\']).replace('\\', "/");
    let mut encontrado = None;
    for _ in 0..cuantos {
        let n = cadena(&mut f)?;
        let desde = u32_le(&mut f)?;
        let tam = u32_le(&mut f)?;
        if n.trim_start_matches(['/', '\\']).replace('\\', "/") == buscado {
            encontrado = Some((desde, tam));
        }
    }
    let (desde, tam) = encontrado?;
    if tam > MAX_ARCHIVO {
        return None;
    }
    let base = f.stream_position().ok()?;
    f.seek(SeekFrom::Start(base + u64::from(desde))).ok()?;
    let mut datos = vec![0u8; tam as usize];
    f.read_exact(&mut datos).ok()?;
    Some(datos)
}

/// Ancho, alto y duración de un MP4/MOV: la primera pista con tamaño (`tkhd`) y `mvhd`.
/// Códec de la pista de vídeo de un MP4 (`avc1`, `hvc1`, `hev1`, `av01`, `vp09`…): la primera
/// entrada de `stsd` de la pista con `vmhd`. Solo lee las cabeceras.
pub fn codec_mp4(ruta: &Path) -> Option<[u8; 4]> {
    let mut f = File::open(ruta).ok()?;
    let largo = f.metadata().ok()?.len();
    let moov = buscar_caja(&mut f, 0, largo, *b"moov")?;
    let mut pos = moov.0;
    while let Some((inicio, fin)) = buscar_caja(&mut f, pos, moov.1, *b"trak") {
        pos = fin;
        let Some(mdia) = buscar_caja(&mut f, inicio, fin, *b"mdia") else {
            continue;
        };
        let Some(minf) = buscar_caja(&mut f, mdia.0, mdia.1, *b"minf") else {
            continue;
        };
        if buscar_caja(&mut f, minf.0, minf.1, *b"vmhd").is_none() {
            continue;
        }
        let stbl = buscar_caja(&mut f, minf.0, minf.1, *b"stbl")?;
        let stsd = buscar_caja(&mut f, stbl.0, stbl.1, *b"stsd")?;
        // versión y banderas (4) y número de entradas (4); luego la primera entrada: tamaño y tipo.
        f.seek(SeekFrom::Start(stsd.0 + 12)).ok()?;
        let mut tipo = [0u8; 4];
        f.read_exact(&mut tipo).ok()?;
        return Some(tipo);
    }
    None
}

pub fn mp4(ruta: &Path) -> Option<(u32, u32, Option<u64>)> {
    let mut f = File::open(ruta).ok()?;
    let largo = f.metadata().ok()?.len();
    let moov = buscar_caja(&mut f, 0, largo, *b"moov")?;
    let mut duracion = None;
    if let Some((inicio, _)) = buscar_caja(&mut f, moov.0, moov.1, *b"mvhd") {
        duracion = leer_mvhd(&mut f, inicio);
    }
    let mut pos = moov.0;
    while let Some((inicio, fin)) = buscar_caja(&mut f, pos, moov.1, *b"trak") {
        if let Some((t, _)) = buscar_caja(&mut f, inicio, fin, *b"tkhd")
            && let Some((ancho, alto)) = leer_tkhd(&mut f, t)
            && ancho > 0
            && alto > 0
        {
            return Some((ancho, alto, duracion));
        }
        pos = fin;
    }
    Some((0, 0, duracion))
}

/// Busca una caja hija entre `desde` y `hasta`; devuelve dónde empieza su contenido y dónde
/// acaba.
fn buscar_caja(f: &mut File, desde: u64, hasta: u64, tipo: [u8; 4]) -> Option<(u64, u64)> {
    let mut pos = desde;
    while pos + 8 <= hasta {
        f.seek(SeekFrom::Start(pos)).ok()?;
        let mut cabeza = [0u8; 8];
        f.read_exact(&mut cabeza).ok()?;
        let mut tam = u64::from(u32::from_be_bytes([
            cabeza[0], cabeza[1], cabeza[2], cabeza[3],
        ]));
        let mut cabecera = 8;
        if tam == 1 {
            let mut grande = [0u8; 8];
            f.read_exact(&mut grande).ok()?;
            tam = u64::from_be_bytes(grande);
            cabecera = 16;
        } else if tam == 0 {
            tam = hasta - pos;
        }
        if tam < cabecera {
            return None;
        }
        if cabeza[4..8] == tipo {
            return Some((pos + cabecera, (pos + tam).min(hasta)));
        }
        pos += tam;
    }
    None
}

fn leer_mvhd(f: &mut File, inicio: u64) -> Option<u64> {
    f.seek(SeekFrom::Start(inicio)).ok()?;
    let mut version = [0u8; 4];
    f.read_exact(&mut version).ok()?;
    let (escala, duracion) = if version[0] == 1 {
        let mut b = [0u8; 28];
        f.read_exact(&mut b).ok()?;
        let escala = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let duracion = u64::from_be_bytes(b[20..28].try_into().ok()?);
        (escala, duracion)
    } else {
        let mut b = [0u8; 16];
        f.read_exact(&mut b).ok()?;
        let escala = u32::from_be_bytes(b[8..12].try_into().ok()?);
        let duracion = u64::from(u32::from_be_bytes(b[12..16].try_into().ok()?));
        (escala, duracion)
    };
    (escala > 0).then(|| duracion.saturating_mul(1000) / u64::from(escala))
}

fn leer_tkhd(f: &mut File, inicio: u64) -> Option<(u32, u32)> {
    f.seek(SeekFrom::Start(inicio)).ok()?;
    let mut version = [0u8; 4];
    f.read_exact(&mut version).ok()?;
    // Tras versión y banderas: fechas, pista, reservado, duración (más largos en la v1), y luego
    // 52 bytes fijos hasta el ancho y el alto en 16.16.
    let saltar = if version[0] == 1 { 32 } else { 20 } + 52;
    f.seek(SeekFrom::Current(saltar)).ok()?;
    let mut b = [0u8; 8];
    f.read_exact(&mut b).ok()?;
    let ancho = u32::from_be_bytes(b[0..4].try_into().ok()?) >> 16;
    let alto = u32::from_be_bytes(b[4..8].try_into().ok()?) >> 16;
    Some((ancho, alto))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn caja(tipo: [u8; 4], contenido: &[u8]) -> Vec<u8> {
        let mut v = u32::try_from(contenido.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        v.extend_from_slice(&tipo);
        v.extend_from_slice(contenido);
        v
    }

    fn mp4_falso(ancho: u32, alto: u32, escala: u32, duracion: u32) -> Vec<u8> {
        let mut mvhd = vec![0u8; 4 + 8];
        mvhd.extend_from_slice(&escala.to_be_bytes());
        mvhd.extend_from_slice(&duracion.to_be_bytes());
        mvhd.extend_from_slice(&[0u8; 80]);
        let mut tkhd = vec![0u8; 4 + 20 + 52];
        tkhd.extend_from_slice(&(ancho << 16).to_be_bytes());
        tkhd.extend_from_slice(&(alto << 16).to_be_bytes());
        // Una pista de audio (sin tamaño) antes de la de vídeo.
        let audio = caja(*b"trak", &caja(*b"tkhd", &[0u8; 4 + 20 + 52 + 8]));
        let mut stsd = vec![0, 0, 0, 0, 0, 0, 0, 1];
        stsd.extend(caja(*b"hvc1", &[0u8; 8]));
        let stbl = caja(*b"stbl", &caja(*b"stsd", &stsd));
        let mut minf = caja(*b"vmhd", &[0u8; 12]);
        minf.extend(stbl);
        let mut video = caja(*b"tkhd", &tkhd);
        video.extend(caja(*b"mdia", &caja(*b"minf", &minf)));
        let video = caja(*b"trak", &video);
        let mut moov = caja(*b"mvhd", &mvhd);
        moov.extend(audio);
        moov.extend(video);
        let mut todo = caja(*b"ftyp", b"isom0000");
        todo.extend(caja(*b"free", &[0u8; 10]));
        todo.extend(caja(*b"moov", &moov));
        todo
    }

    #[test]
    fn lee_tamano_y_duracion_de_un_mp4() {
        let dir = std::env::temp_dir().join(format!("wallux-mp4-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ruta = dir.join("v.mp4");
        std::fs::write(&ruta, mp4_falso(3840, 2160, 600, 18_000)).unwrap();
        assert_eq!(mp4(&ruta), Some((3840, 2160, Some(30_000))));
        assert_eq!(codec_mp4(&ruta), Some(*b"hvc1"));
        std::fs::write(&ruta, b"no es un mp4").unwrap();
        assert_eq!(mp4(&ruta), None);
        assert_eq!(codec_mp4(&ruta), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn lee_la_escena_suelta_y_dentro_del_paquete() {
        let dir = std::env::temp_dir().join(format!("wallux-pkg-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("suelta")).unwrap();
        std::fs::create_dir_all(dir.join("paquete")).unwrap();
        let json = br#"{"general":{"orthogonalprojection":{"width":2560,"height":1440}}}"#;
        std::fs::write(dir.join("suelta/scene.json"), json).unwrap();
        assert_eq!(
            escena(&dir.join("suelta"), "scene.json"),
            Some((2560, 1440))
        );

        let mut pkg = Vec::new();
        let cadena = |v: &mut Vec<u8>, s: &str| {
            v.extend_from_slice(&u32::try_from(s.len()).unwrap().to_le_bytes());
            v.extend_from_slice(s.as_bytes());
        };
        cadena(&mut pkg, "PKGV0019");
        pkg.extend_from_slice(&2u32.to_le_bytes());
        cadena(&mut pkg, "otro.bin");
        pkg.extend_from_slice(&0u32.to_le_bytes());
        pkg.extend_from_slice(&3u32.to_le_bytes());
        cadena(&mut pkg, "scene.json");
        pkg.extend_from_slice(&3u32.to_le_bytes());
        pkg.extend_from_slice(&u32::try_from(json.len()).unwrap().to_le_bytes());
        pkg.extend_from_slice(b"xyz");
        pkg.extend_from_slice(json);
        std::fs::write(dir.join("paquete/scene.pkg"), pkg).unwrap();
        assert_eq!(
            escena(&dir.join("paquete"), "scene.json"),
            Some((2560, 1440))
        );
        assert_eq!(escena(&dir.join("paquete"), "nada.json"), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn mide_contraste_colorido_y_detalle() {
        let gris = vec![[128, 128, 128]; 64];
        let (_, contraste, colorido, detalle) = medir_pixeles(&gris, 8);
        assert_eq!((contraste, colorido, detalle), (0, 0, 0));

        let ajedrez: Vec<[u8; 3]> = (0..64)
            .map(|i| {
                if (i % 8 + i / 8) % 2 == 0 {
                    [0; 3]
                } else {
                    [255; 3]
                }
            })
            .collect();
        let (_, contraste, colorido, detalle) = medir_pixeles(&ajedrez, 8);
        assert!(contraste > 200 && detalle == 255 && colorido == 0);

        let mitades: Vec<[u8; 3]> = (0..64)
            .map(|i| if i % 8 < 4 { [255, 0, 0] } else { [0, 0, 255] })
            .collect();
        let (_, _, colorido, detalle) = medir_pixeles(&mitades, 8);
        assert!(colorido > 150 && detalle < 60);
    }

    #[test]
    fn forma_familia_y_linea() {
        let m = Metadatos {
            ancho: 1080,
            alto: 1920,
            bytes: 10,
            duracion_ms: Some(1500),
            color: 220,
            contraste: 1,
            colorido: 2,
            detalle: 3,
        };
        assert_eq!(m.forma(), Some(Forma::Alta));
        assert_eq!(m.familia(), Familia::Azul);
        assert_eq!(Metadatos::de_linea(&m.a_linea()), Some(m));
        let sin = Metadatos::default();
        assert_eq!(sin.forma(), None);
        assert_eq!(Metadatos::de_linea(&sin.a_linea()), Some(sin));
        assert_eq!(Familia::de_clave(430), Familia::Gris);
        assert_eq!(Familia::desde_texto("Púrpura"), None);
        assert_eq!(Familia::desde_texto("BLUE"), Some(Familia::Azul));
        assert_eq!(Familia::mover(None, -1), Some(Familia::Gris));
    }
}
