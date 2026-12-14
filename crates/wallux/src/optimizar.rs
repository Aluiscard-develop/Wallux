//! Optimizar imágenes al agregarlas (idea de skwd-wall): reducir a un lado máximo y guardar en
//! JPEG, o en PNG si tienen transparencia. Solo se cambia si se redujo o si ocupa menos; los GIF
//! no se tocan. Lo usan `wallux agregar` y la ventana; el rotador no.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, GenericImageView, ImageFormat};
use nucleo::Resultado;
use nucleo::agregar::Optimizar;
use nucleo::rutas::Rutas;
use nucleo::we::Fondo;

/// Agrega `origen` a los fondos de Wallux optimizando la imagen según `agregar.toml`.
pub fn agregar(
    rutas: &Rutas,
    origen: &std::path::Path,
    titulo: Option<&str>,
    etiquetas: &[String],
) -> Resultado<Fondo> {
    let ajustes = Optimizar::leer(&rutas.agregar())?;
    nucleo::agregar::agregar_con(
        origen,
        &rutas.fondos_agregados(),
        titulo,
        etiquetas,
        &|datos, ext| imagen(datos, ext, &ajustes),
    )
}

/// La imagen optimizada y su extensión, o `None` para dejarla como está.
#[must_use]
pub fn imagen(datos: &[u8], ext: &str, ajustes: &Optimizar) -> Option<(Vec<u8>, String)> {
    if !ajustes.activo || ext == "gif" {
        return None;
    }
    let original = image::load_from_memory(datos).ok()?;
    let (ancho, alto) = original.dimensions();
    let lado = ajustes.lado_maximo.max(1);
    let reducir = ancho.max(alto) > lado;
    let imagen = if reducir {
        original.resize(lado, lado, FilterType::CatmullRom)
    } else {
        original
    };
    let (salida, ext_nueva) = if transparente(&imagen) {
        (png(&imagen)?, "png")
    } else {
        let mut jpeg = Vec::new();
        JpegEncoder::new_with_quality(&mut jpeg, ajustes.calidad.clamp(1, 100))
            .encode_image(&imagen.to_rgb8())
            .ok()?;
        // Un PNG plano (degradados, dibujos) puede ocupar menos que su JPEG: si el JPEG pesa más
        // que el original, se prueba también en PNG y se queda el más chico.
        if reducir && ext == "png" && jpeg.len() > datos.len() {
            match png(&imagen) {
                Some(p) if p.len() < jpeg.len() => (p, "png"),
                _ => (jpeg, "jpg"),
            }
        } else {
            (jpeg, "jpg")
        }
    };
    (reducir || salida.len() < datos.len()).then(|| (salida, ext_nueva.to_owned()))
}

fn png(imagen: &DynamicImage) -> Option<Vec<u8>> {
    let mut salida = Vec::new();
    imagen
        .write_to(&mut Cursor::new(&mut salida), ImageFormat::Png)
        .ok()?;
    Some(salida)
}

/// Si algún píxel no es opaco.
fn transparente(imagen: &DynamicImage) -> bool {
    imagen.color().has_alpha() && imagen.to_rgba8().pixels().any(|p| p.0[3] < 255)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    fn degradado(ancho: u32, alto: u32) -> DynamicImage {
        // Truncar es lo que se quiere: un degradado de 0 a 255.
        #[allow(clippy::cast_possible_truncation)]
        let imagen = RgbImage::from_fn(ancho, alto, |x, y| {
            Rgb([(x * 255 / ancho) as u8, (y * 255 / alto) as u8, 128])
        });
        DynamicImage::ImageRgb8(imagen)
    }

    #[test]
    fn reduce_y_pasa_a_jpeg() {
        let datos = png(&degradado(400, 200)).unwrap();
        let ajustes = Optimizar {
            lado_maximo: 100,
            ..Optimizar::default()
        };
        let (salida, ext) = imagen(&datos, "png", &ajustes).unwrap();
        assert_eq!(ext, "jpg");
        let leida = image::load_from_memory(&salida).unwrap();
        assert_eq!(leida.dimensions(), (100, 50));
    }

    #[test]
    fn un_png_plano_reducido_no_crece() {
        let plano = DynamicImage::ImageRgb8(RgbImage::from_pixel(800, 400, Rgb([30, 60, 90])));
        let datos = png(&plano).unwrap();
        let ajustes = Optimizar {
            lado_maximo: 400,
            ..Optimizar::default()
        };
        let (salida, _) = imagen(&datos, "png", &ajustes).unwrap();
        assert!(
            salida.len() <= datos.len(),
            "{} > {}",
            salida.len(),
            datos.len()
        );
    }

    #[test]
    fn transparente_sigue_en_png() {
        let imagen_rgba = RgbaImage::from_fn(300, 300, |x, _| {
            Rgba([200, 10, 10, u8::try_from(x % 256).unwrap_or(0)])
        });
        let datos = png(&DynamicImage::ImageRgba8(imagen_rgba)).unwrap();
        let ajustes = Optimizar {
            lado_maximo: 150,
            ..Optimizar::default()
        };
        let (salida, ext) = imagen(&datos, "png", &ajustes).unwrap();
        assert_eq!(ext, "png");
        assert_eq!(
            image::load_from_memory(&salida).unwrap().dimensions(),
            (150, 150)
        );
    }

    #[test]
    fn deja_lo_que_no_mejora() {
        let datos = png(&degradado(64, 64)).unwrap();
        let apagado = Optimizar {
            activo: false,
            ..Optimizar::default()
        };
        assert!(imagen(&datos, "png", &apagado).is_none());
        assert!(imagen(&datos, "gif", &Optimizar::default()).is_none());
        assert!(imagen(b"no es imagen", "png", &Optimizar::default()).is_none());
        // Un JPEG pequeño ya hecho no crece al volver a guardarlo.
        let (jpeg, _) = imagen(&datos, "png", &Optimizar::default()).unwrap_or_default();
        if !jpeg.is_empty() {
            let otra = imagen(&jpeg, "jpg", &Optimizar::default());
            assert!(otra.is_none_or(|(s, _)| s.len() < jpeg.len()));
        }
    }
}
