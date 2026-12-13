//! «Estudio» de un fondo en la ventana (como el de skwd-wall): efectos de imagen apilables con
//! vista previa, que se guardan como un fondo nuevo, y el estudio de color, que ajusta la paleta
//! del tema de Plasma sacada del fondo y la guarda por fondo (`nucleo::estudio`).
//!
//! La imagen de partida es un cuadro del vídeo (con `ffmpeg`, a tamaño real) o la vista previa.
//! La vista previa del estudio trabaja a 960 px de ancho como mucho; al guardar se rehace sobre la
//! imagen entera.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use image::RgbaImage;
use image::imageops::FilterType;
use nucleo::efectos::{self, Efecto, Lienzo, Paso};
use nucleo::estudio::Estudio;
use nucleo::rutas::Rutas;
use nucleo::tema::{self, AjustesColor, Paleta, Rgb};
use nucleo::we::{Fondo, Tipo};
use nucleo::{Error, Resultado};
use slint::{Color, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel};

use crate::idioma::{tr, trf};
use crate::interfaz::{ItemEfecto, Ventana};

/// Ancho máximo de la vista previa del estudio.
const MUESTRA: u32 = 960;
/// Lado mayor máximo de la imagen guardada (más no se nota como fondo y pesa).
const MAXIMO: u32 = 3840;
/// Semilla fija del grano: mover otro deslizador no lo hace temblar.
const SEMILLA: u64 = 0x5eed;

pub(crate) struct EnEstudio {
    pub id: String,
    titulo: String,
    fuente: RgbaImage,
    muestra: RgbaImage,
    pub pila: Vec<Paso>,
    pub color: AjustesColor,
}

/// Un cuadro del vídeo a un segundo del inicio, a tamaño real (PNG por la tubería).
fn cuadro_de_video(ruta: &Path) -> Option<RgbaImage> {
    let salida = Command::new("ffmpeg")
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-ss", "1"])
        .args(["-protocol_whitelist", "file", "-i"])
        .arg(ruta)
        .args([
            "-frames:v",
            "1",
            "-f",
            "image2pipe",
            "-vcodec",
            "png",
            "pipe:1",
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    image::load_from_memory(&salida.stdout)
        .ok()
        .map(|i| i.to_rgba8())
}

fn imagen_de(fondo: &Fondo) -> Resultado<RgbaImage> {
    if fondo.tipo == Tipo::Video
        && let Some(i) = cuadro_de_video(&fondo.ruta_archivo())
    {
        return Ok(i);
    }
    let previa = fondo.vista_previa.as_ref().ok_or_else(|| {
        Error::usuario(trf(
            "«{}» no tiene imagen con la que trabajar",
            &[&fondo.titulo],
        ))
    })?;
    image::open(previa)
        .map(|i| i.to_rgba8())
        .map_err(|e| Error::sistema(format!("{}: {e}", previa.display())))
}

fn reducir(i: &RgbaImage, lado: u32) -> RgbaImage {
    if i.width() <= lado && i.height() <= lado {
        return i.clone();
    }
    image::DynamicImage::ImageRgba8(i.clone())
        .resize(lado, lado, FilterType::Triangle)
        .to_rgba8()
}

fn procesar(base: &RgbaImage, pila: &[Paso]) -> RgbaImage {
    let mut salida = base.clone();
    let (ancho, alto) = (salida.width() as usize, salida.height() as usize);
    efectos::aplicar(
        &mut Lienzo {
            ancho,
            alto,
            pixeles: &mut salida,
        },
        pila,
        SEMILLA,
    );
    salida
}

fn a_slint(i: &RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        i.as_raw(),
        i.width(),
        i.height(),
    ))
}

fn color(c: Rgb) -> Color {
    Color::from_rgb_u8(c.0, c.1, c.2)
}

impl EnEstudio {
    pub fn abrir(rutas: &Rutas, fondo: &Fondo) -> Resultado<Self> {
        let fuente = reducir(&imagen_de(fondo)?, MAXIMO);
        let muestra = reducir(&fuente, MUESTRA);
        let guardado = Estudio::leer(&rutas.estudio()).unwrap_or_default();
        Ok(EnEstudio {
            id: fondo.id.clone(),
            titulo: fondo.titulo.clone(),
            fuente,
            muestra,
            pila: guardado.efectos.get(&fondo.id).cloned().unwrap_or_default(),
            color: guardado.colores.get(&fondo.id).copied().unwrap_or_default(),
        })
    }

    fn paleta(&self, resultado: &RgbaImage) -> Paleta {
        let chica = image::DynamicImage::ImageRgba8(resultado.clone())
            .resize(64, 64, FilterType::Triangle)
            .to_rgb8();
        tema::paleta_con(chica.pixels().map(|p| p.0), self.color)
    }

    /// Rehace la vista previa con la pila y la paleta con sus ajustes.
    pub fn pintar(&self, ui: &Ventana) {
        let resultado = procesar(&self.muestra, &self.pila);
        ui.set_estudio_titulo(self.titulo.as_str().into());
        ui.set_estudio_imagen(a_slint(&resultado));
        let filas: Vec<ItemEfecto> = self
            .pila
            .iter()
            .map(|p| ItemEfecto {
                nombre: tr(p.efecto.nombre()).into(),
                valor: p.valor,
                minimo: if p.efecto.con_signo() { -100 } else { 0 },
            })
            .collect();
        ui.set_estudio_pila(ModelRc::new(VecModel::from(filas)));
        let p = self.paleta(&resultado);
        let colores: Vec<Color> = [
            p.acento,
            p.ventana,
            p.vista,
            p.boton,
            p.texto,
            p.texto_tenue,
        ]
        .into_iter()
        .map(color)
        .collect();
        ui.set_estudio_paleta(ModelRc::new(VecModel::from(colores)));
        ui.set_estudio_tono(self.color.tono);
        ui.set_estudio_saturacion(self.color.saturacion);
        ui.set_estudio_contraste(self.color.contraste);
        ui.set_estudio_calidez(self.color.calidez);
        ui.set_estudio_claro(self.color.claro);
    }

    pub fn anadir(&mut self, indice: i32) {
        if let Some(&e) = usize::try_from(indice)
            .ok()
            .and_then(|i| Efecto::TODOS.get(i))
        {
            self.pila.push(Paso::nuevo(e));
        }
    }

    /// Cambia el valor de un paso, lo mueve (`mover` ±1) o lo quita (`mover` 0 y `quitar`).
    pub fn editar(&mut self, i: i32, valor: i32, mover: i32, quitar: bool) {
        let Some(i) = usize::try_from(i).ok().filter(|&i| i < self.pila.len()) else {
            return;
        };
        if quitar {
            self.pila.remove(i);
            return;
        }
        self.pila[i].valor = valor;
        let destino = i.checked_add_signed(isize::try_from(mover).unwrap_or(0));
        if let Some(d) = destino.filter(|&d| d < self.pila.len() && d != i) {
            self.pila.swap(i, d);
        }
    }

    pub fn ajustar_color(
        &mut self,
        tono: i32,
        saturacion: i32,
        contraste: i32,
        calidez: i32,
        claro: bool,
    ) {
        self.color = AjustesColor {
            tono,
            saturacion,
            contraste,
            calidez,
            claro,
        };
    }

    /// Guarda la receta (pila y color) para volver a abrirla.
    pub fn guardar_receta(&self, rutas: &Rutas) -> Resultado<()> {
        let ruta = rutas.estudio();
        let mut e = Estudio::leer(&ruta)?;
        e.poner_efectos(&self.id, &self.pila);
        e.poner_color(&self.id, self.color);
        e.guardar(&ruta)
    }

    /// Aplica la pila a la imagen entera y la agrega como fondo nuevo. Devuelve su id.
    pub fn guardar_como_fondo(&self, rutas: &Rutas, nombre: &str) -> Resultado<Fondo> {
        if self.pila.is_empty() {
            return Err(Error::usuario(tr("añade antes algún efecto")));
        }
        let imagen = procesar(&self.fuente, &self.pila);
        let nombre = nombre.trim();
        let titulo = if nombre.is_empty() {
            trf("{} (estudio)", &[&self.titulo])
        } else {
            nombre.to_owned()
        };
        let temporal: PathBuf = std::env::temp_dir().join(format!(
            "wallux-estudio-{}-{}.png",
            std::process::id(),
            nucleo::agregar::slug(&titulo)
        ));
        image::DynamicImage::ImageRgba8(imagen)
            .to_rgb8()
            .save(&temporal)
            .map_err(|e| Error::sistema(format!("{}: {e}", temporal.display())))?;
        let r = nucleo::agregar::agregar(
            &temporal,
            &rutas.fondos_agregados(),
            Some(&titulo),
            &["Estudio".to_owned()],
        );
        let _ = std::fs::remove_file(&temporal);
        self.guardar_receta(rutas)?;
        r
    }

    /// La paleta ajustada como esquema de color de Plasma.
    pub fn aplicar_colores(
        &self,
        rutas: &Rutas,
        colores: &dyn kde::colores::Colores,
    ) -> Resultado<String> {
        let resultado = procesar(&self.muestra, &self.pila);
        let paleta = self.paleta(&resultado);
        self.guardar_receta(rutas)?;
        kde::colores::poner(colores, &rutas.respaldo_tema(), &paleta)
    }
}

/// Nombres de los efectos para el desplegable de «Añadir».
pub(crate) fn nombres() -> ModelRc<SharedString> {
    let v: Vec<SharedString> = Efecto::TODOS
        .iter()
        .map(|e| tr(e.nombre()).into())
        .collect();
    ModelRc::new(VecModel::from(v))
}
