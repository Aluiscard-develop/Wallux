//! Modo Rebanadas del selector: un abanico de cuñas que salen de un punto en el borde derecho,
//! como rayos; la elegida se abre y ocupa casi toda la izquierda.
//!
//! El selector usa el renderizador por software de Slint, que no gira ni recorta en diagonal, así
//! que el abanico se pinta aquí entero en una imagen: para cada píxel se mira en qué cuña cae
//! (por su ángulo desde el centro del abanico) y se toma el píxel de la imagen de esa tarjeta,
//! recortada para cubrir la cuña. Las posiciones dependen de `foco`, un número con decimales,
//! para que el abanico gire suave al cambiar de tarjeta.

use slint::{Rgba8Pixel, SharedPixelBuffer};

/// Ancho de una cuña lejana, en grados.
const ESTRECHA: f32 = 8.0;
/// Ancho «de pico» de la elegida; abierta del todo ocupa `ESTRECHA + 0,75·(ABIERTA − ESTRECHA)`,
/// unos 70°.
const ABIERTA: f32 = 90.0;
/// Hacia dónde mira el centro de la elegida (0° es hacia la izquierda; positivo, hacia abajo).
const CENTRO: f32 = 5.0;
/// Grosor de la raya oscura entre cuñas, en píxeles.
const RAYA: f32 = 1.6;
/// Cuánto se oscurecen las cuñas que no son la elegida (1 = nada).
const LUZ_ESTRECHA: u32 = 210;

/// Donde nace el abanico, en proporción del ancho y el alto: pegado al borde derecho, a media
/// altura.
pub fn centro(ancho: f32, alto: f32) -> (f32, f32) {
    (ancho - alto * 0.035, alto * 0.5)
}

/// Grados acumulados desde el centro de la elegida hasta la posición `x` (en tarjetas): cerca de
/// la elegida las cuñas son anchas y lejos, estrechas.
fn recorrido(x: f32) -> f32 {
    let u = x.abs();
    let pico = if u < 1.0 { u - u * u / 2.0 } else { 0.5 };
    ESTRECHA * x + (ABIERTA - ESTRECHA) * pico * x.signum()
}

/// Ángulo (grados) de los dos bordes de la tarjeta `indice` con el abanico centrado en `foco`.
pub fn bordes(indice: usize, foco: f32) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)] // índices de tarjeta: muy por debajo de 2^24
    let rel = indice as f32 - foco;
    (CENTRO + recorrido(rel - 0.5), CENTRO + recorrido(rel + 0.5))
}

/// Ángulo de un punto visto desde el centro del abanico: 0° a la izquierda, −90° arriba, 90°
/// abajo; `None` si está a la derecha del centro.
pub fn angulo(punto: (f32, f32), centro: (f32, f32)) -> Option<f32> {
    let dx = centro.0 - punto.0;
    let dy = punto.1 - centro.1;
    (dx > 0.0 || (dx == 0.0 && dy != 0.0)).then(|| dy.atan2(dx).to_degrees())
}

/// La tarjeta cuya cuña contiene el ángulo `a`, si hay alguna.
pub fn tarjeta_en(a: f32, foco: f32, total: usize) -> Option<usize> {
    if !(-90.0..=90.0).contains(&a) || total == 0 {
        return None;
    }
    // Los bordes crecen con el índice: se busca la primera cuña cuyo borde final pasa de `a`.
    let (mut bajo, mut alto) = (0, total);
    while bajo < alto {
        let medio = usize::midpoint(bajo, alto);
        if bordes(medio, foco).1 < a {
            bajo = medio + 1;
        } else {
            alto = medio;
        }
    }
    (bajo < total && bordes(bajo, foco).0 <= a).then_some(bajo)
}

/// Rectángulo (x0, y0, x1, y1) que ocupa la cuña entre los ángulos `a` y `b` dentro de la
/// pantalla, para recortar la imagen de modo que la cubra.
fn caja(desde: f32, hasta: f32, nace: (f32, f32), alto: f32) -> (f32, f32, f32, f32) {
    let mut puntos = vec![nace];
    // Dónde sale de la pantalla un rayo desde el centro con ese ángulo.
    let salida = |grados: f32| {
        let (seno, coseno) = grados.to_radians().sin_cos();
        let (dx, dy) = (-coseno, seno);
        let mut largo = f32::INFINITY;
        if dx < 0.0 {
            largo = largo.min(-nace.0 / dx);
        }
        if dy < 0.0 {
            largo = largo.min(-nace.1 / dy);
        } else if dy > 0.0 {
            largo = largo.min((alto - nace.1) / dy);
        }
        (nace.0 + dx * largo, nace.1 + dy * largo)
    };
    let (desde, hasta) = (desde.clamp(-90.0, 90.0), hasta.clamp(-90.0, 90.0));
    puntos.push(salida(desde));
    puntos.push(salida(hasta));
    // Las esquinas de la izquierda que quedan dentro de la cuña.
    for esquina in [(0.0, 0.0), (0.0, alto)] {
        if let Some(e) = angulo(esquina, nace)
            && (desde..=hasta).contains(&e)
        {
            puntos.push(esquina);
        }
    }
    let x0 = puntos.iter().map(|p| p.0).fold(f32::INFINITY, f32::min);
    let x1 = puntos.iter().map(|p| p.0).fold(f32::NEG_INFINITY, f32::max);
    let y0 = puntos.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let y1 = puntos.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
    (x0, y0, x1.max(x0 + 1.0), y1.max(y0 + 1.0))
}

/// Una cuña lista para pintar: sus bordes, su imagen y cómo se recorta.
struct Cuna<'a> {
    a: f32,
    b: f32,
    imagen: Option<&'a SharedPixelBuffer<Rgba8Pixel>>,
    // Píxel de la imagen = (punto − origen) · escala + desplazamiento.
    origen: (f32, f32),
    escala: f32,
    desplazamiento: (f32, f32),
    elegida: bool,
}

/// Pinta el abanico de `ancho`×`alto`. `imagen(i)` da la imagen de la tarjeta `i` (o nada, y
/// queda oscura). Fuera del abanico, transparente.
pub fn pintar<'a>(
    ancho: u32,
    alto: u32,
    foco: f32,
    actual: usize,
    total: usize,
    imagen: impl Fn(usize) -> Option<&'a SharedPixelBuffer<Rgba8Pixel>>,
) -> SharedPixelBuffer<Rgba8Pixel> {
    let mut salida = SharedPixelBuffer::<Rgba8Pixel>::new(ancho, alto);
    #[allow(clippy::cast_precision_loss)] // tamaños de pantalla
    let (anchof, altof) = (ancho as f32, alto as f32);
    let nace = centro(anchof, altof);
    // Solo las cuñas que se ven: de −90° a 90°.
    let mut cunas: Vec<(usize, Cuna)> = Vec::new();
    for i in 0..total {
        let (desde, hasta) = bordes(i, foco);
        if hasta < -90.0 || desde > 90.0 {
            continue;
        }
        let (x0, y0, x1, y1) = caja(desde, hasta, nace, altof);
        let img = imagen(i);
        let (escala, desplazamiento) = img.map_or((1.0, (0.0, 0.0)), |img| {
            #[allow(clippy::cast_precision_loss)]
            let (iw, ih) = (img.width() as f32, img.height() as f32);
            // Cubrir la caja sin deformar: sobra por un lado y se centra.
            let escala = (iw / (x1 - x0)).min(ih / (y1 - y0));
            let sobra = (
                (iw - (x1 - x0) * escala) / 2.0,
                (ih - (y1 - y0) * escala) / 2.0,
            );
            (escala, sobra)
        });
        cunas.push((
            i,
            Cuna {
                a: desde,
                b: hasta,
                imagen: img,
                origen: (x0, y0),
                escala,
                desplazamiento,
                elegida: i == actual,
            },
        ));
    }
    if cunas.is_empty() {
        return salida;
    }
    let pixeles = salida.make_mut_slice();
    let mut ultima = 0;
    for y in 0..alto {
        #[allow(clippy::cast_precision_loss)]
        let py = y as f32 + 0.5;
        for x in 0..ancho {
            #[allow(clippy::cast_precision_loss)]
            let px = x as f32 + 0.5;
            let Some(ang) = angulo((px, py), nace) else {
                continue;
            };
            // La cuña del píxel de al lado casi siempre es la misma o la vecina.
            let k = if (cunas[ultima].1.a..cunas[ultima].1.b).contains(&ang) {
                ultima
            } else if let Some(k) = cunas.iter().position(|(_, q)| (q.a..q.b).contains(&ang)) {
                k
            } else {
                continue;
            };
            ultima = k;
            let q = &cunas[k].1;
            let distancia = (px - nace.0).hypot(py - nace.1);
            let borde = (ang - q.a).min(q.b - ang).to_radians() * distancia;
            let indice = (y * ancho + x) as usize;
            if borde < RAYA {
                pixeles[indice] = Rgba8Pixel::new(8, 9, 13, 255);
                continue;
            }
            let Some(img) = q.imagen else {
                pixeles[indice] = Rgba8Pixel::new(28, 32, 41, 255);
                continue;
            };
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            // dentro de la imagen
            let (ix, iy) = (
                (((px - q.origen.0) * q.escala + q.desplazamiento.0).max(0.0) as u32)
                    .min(img.width() - 1),
                (((py - q.origen.1) * q.escala + q.desplazamiento.1).max(0.0) as u32)
                    .min(img.height() - 1),
            );
            let mut p = img.as_slice()[(iy * img.width() + ix) as usize];
            if q.elegida {
                p.a = 255;
            } else {
                #[allow(clippy::cast_possible_truncation)] // ≤ 255
                let luz = |v: u8| (u32::from(v) * LUZ_ESTRECHA / 255) as u8;
                p = Rgba8Pixel::new(luz(p.r), luz(p.g), luz(p.b), 255);
            }
            pixeles[indice] = p;
        }
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_elegida_es_la_mas_ancha_y_las_cunas_no_se_pisan() {
        let ancho = |i: usize, foco: f32| {
            let (a, b) = bordes(i, foco);
            b - a
        };
        let elegida = ancho(5, 5.0);
        assert!((65.0..75.0).contains(&elegida), "{elegida}");
        assert!((ancho(9, 5.0) - ESTRECHA).abs() < 0.01);
        for i in 0..10 {
            assert!((bordes(i, 5.0).1 - bordes(i + 1, 5.0).0).abs() < 1e-3);
        }
        // Las anteriores van arriba (ángulo negativo), las siguientes abajo.
        assert!(bordes(4, 5.0).1 < CENTRO && bordes(6, 5.0).0 > CENTRO);
        // A medio camino, las dos se reparten lo abierto.
        assert!((ancho(5, 5.5) - ancho(6, 5.5)).abs() < 0.01);
    }

    #[test]
    fn un_punto_cae_en_su_tarjeta() {
        let c = centro(1920.0, 1080.0);
        // A la izquierda, a la altura del centro: la elegida.
        let a = angulo((100.0, 540.0), c).unwrap();
        assert_eq!(tarjeta_en(a, 3.0, 20), Some(3));
        // Arriba del todo: una anterior; abajo, una siguiente.
        let arriba = angulo((1800.0, 5.0), c).unwrap();
        assert!(tarjeta_en(arriba, 3.0, 20).is_none_or(|i| i < 3));
        let abajo = angulo((1500.0, 1075.0), c).unwrap();
        assert!(tarjeta_en(abajo, 3.0, 20).unwrap() > 3);
        // A la derecha del centro no hay nada.
        assert_eq!(angulo((1919.0, 540.0), c), None);
        assert_eq!(tarjeta_en(a, 3.0, 0), None);
    }

    #[test]
    fn pinta_cada_cuna_con_su_imagen() {
        let lisa = |r: u8| {
            let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(40, 30);
            for p in b.make_mut_slice() {
                *p = Rgba8Pixel::new(r, 0, 0, 255);
            }
            b
        };
        let imagenes: Vec<_> = (0..6).map(|i| lisa(100 + i * 20)).collect();
        let salida = pintar(320, 180, 2.0, 2, 6, |i| imagenes.get(i));
        let px = |x: u32, y: u32| salida.as_slice()[(y * 320 + x) as usize];
        // La elegida (2) a la izquierda, sin oscurecer.
        assert_eq!(px(20, 95).r, 140);
        // A la derecha del centro, transparente.
        assert_eq!(px(318, 90).a, 0);
        // Una cuña de abajo trae la imagen de una siguiente, oscurecida.
        let abajo = px(250, 178);
        assert!(abajo.a == 255 && abajo.r < 200);
    }
}
