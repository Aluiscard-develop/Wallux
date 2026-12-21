//! Modo Rebanadas del selector: un abanico de cuñas que salen de un círculo con el número, en el
//! borde derecho, como rayos; la elegida llena el medio y las vecinas se ven arriba y abajo.
//!
//! El selector usa el renderizador por software de Slint, que no gira ni recorta en diagonal, así
//! que el abanico se pinta aquí entero en una imagen: para cada píxel se mira en qué cuña cae
//! (por su ángulo desde el centro del abanico) y se toma el píxel de la imagen de esa tarjeta
//! puesta a pantalla completa: cada cuña es una ventana a su fondo, y al girar el abanico la ventana
//! se mueve sobre la imagen quieta. Las posiciones dependen de `foco`, un número con decimales, para
//! que el abanico gire suave al cambiar de tarjeta. El ángulo y la distancia de cada píxel al centro
//! no cambian mientras no cambie el tamaño: se calculan una vez ([`Mapa`]).

use slint::{Rgba8Pixel, SharedPixelBuffer};

/// Ancho de una cuña lejana, en grados.
const ESTRECHA: f32 = 8.0;
/// Qué tan rápido se estrechan las cuñas al alejarse de la elegida: con 1,4 la vecina mide
/// algo más de la mitad que la elegida y la siguiente ya casi `ESTRECHA`.
const CURVA: f32 = 1.4;
/// Hacia dónde mira el centro de la elegida (0° es hacia la izquierda; positivo, hacia abajo).
const CENTRO: f32 = 5.0;
/// Grosor de la raya oscura entre cuñas, en píxeles.
const RAYA: f32 = 3.0;
/// Cuánto se oscurecen las cuñas que no son la elegida (1 = nada).
const LUZ_ESTRECHA: u32 = 210;

/// Ancho de la elegida en grados para una pantalla: un poco más que el ángulo con el que se ven
/// las dos esquinas de la izquierda desde el centro, para que la elegida llene el medio y las
/// vecinas se vean arriba y abajo (unos 41° en 16:9; en una pantalla vertical, más abierta).
pub fn abierta(ancho: f32, alto: f32) -> f32 {
    let esquinas = 2.0 * (alto * 0.5).atan2(ancho).to_degrees();
    (esquinas * 1.3).clamp(36.0, 100.0)
}

/// Radio del círculo con el número, donde nacen las cuñas.
pub fn radio(ancho: f32, alto: f32) -> f32 {
    ancho.min(alto) * 0.09
}

/// Donde nace el abanico: en el centro del círculo del número, que toca el borde derecho por
/// dentro (el círculo se ve entero). Lo que queda a la derecha del centro, arriba y abajo, lo
/// cubren las cuñas que siguen girando más allá de los 90°.
pub fn centro(ancho: f32, alto: f32) -> (f32, f32) {
    (ancho - radio(ancho, alto), alto * 0.5)
}

/// Grados acumulados desde el centro de la elegida hasta la posición `x` (en tarjetas): cerca de
/// la elegida las cuñas son anchas y lejos, estrechas. El ancho de una cuña en `x` es
/// `ESTRECHA + extra / (1 + (CURVA·x)²)`; esto es su integral, y `extra` se elige para que la
/// elegida (de −½ a ½) mida `abierta`.
fn recorrido(x: f32, abierta: f32) -> f32 {
    let extra = (abierta - ESTRECHA) * CURVA / (2.0 * (CURVA / 2.0).atan());
    ESTRECHA * x + extra * (CURVA * x).atan() / CURVA
}

/// Ángulo (grados) de los dos bordes de la tarjeta `indice` con el abanico centrado en `foco`.
pub fn bordes(indice: usize, foco: f32, abierta: f32) -> (f32, f32) {
    #[allow(clippy::cast_precision_loss)] // índices de tarjeta: muy por debajo de 2^24
    let rel = indice as f32 - foco;
    (
        CENTRO + recorrido(rel - 0.5, abierta),
        CENTRO + recorrido(rel + 0.5, abierta),
    )
}

/// Ángulo de un punto visto desde el centro del abanico: 0° a la izquierda, −90° arriba, 90°
/// abajo y ±180° a la derecha; `None` en el mismo centro.
pub fn angulo(punto: (f32, f32), centro: (f32, f32)) -> Option<f32> {
    let dx = centro.0 - punto.0;
    let dy = punto.1 - centro.1;
    (dx != 0.0 || dy != 0.0).then(|| dy.atan2(dx).to_degrees())
}

/// La tarjeta cuya cuña contiene el ángulo `a`, si hay alguna.
pub fn tarjeta_en(a: f32, foco: f32, total: usize, abierta: f32) -> Option<usize> {
    if !(-180.0..=180.0).contains(&a) || total == 0 {
        return None;
    }
    // Los bordes crecen con el índice: se busca la primera cuña cuyo borde final pasa de `a`.
    let (mut bajo, mut alto) = (0, total);
    while bajo < alto {
        let medio = usize::midpoint(bajo, alto);
        if bordes(medio, foco, abierta).1 < a {
            bajo = medio + 1;
        } else {
            alto = medio;
        }
    }
    (bajo < total && bordes(bajo, foco, abierta).0 <= a).then_some(bajo)
}

/// Ángulo y distancia al centro del abanico de cada píxel, para un tamaño. En el mismo
/// centro, ángulo `NAN`.
pub struct Mapa {
    ancho: u32,
    alto: u32,
    abierta: f32,
    radio: f32,
    angulos: Vec<f32>,
    distancias: Vec<f32>,
}

impl Mapa {
    pub fn nuevo(ancho: u32, alto: u32) -> Self {
        #[allow(clippy::cast_precision_loss)] // tamaños de pantalla
        let nace = centro(ancho as f32, alto as f32);
        let total = (ancho * alto) as usize;
        let (mut angulos, mut distancias) = (Vec::with_capacity(total), Vec::with_capacity(total));
        for y in 0..alto {
            for x in 0..ancho {
                #[allow(clippy::cast_precision_loss)]
                let punto = (x as f32 + 0.5, y as f32 + 0.5);
                angulos.push(angulo(punto, nace).unwrap_or(f32::NAN));
                distancias.push((punto.0 - nace.0).hypot(punto.1 - nace.1));
            }
        }
        #[allow(clippy::cast_precision_loss)]
        let (anchof, altof) = (ancho as f32, alto as f32);
        Self {
            ancho,
            alto,
            abierta: abierta(anchof, altof),
            radio: radio(anchof, altof),
            angulos,
            distancias,
        }
    }

    pub fn tamano(&self) -> (u32, u32) {
        (self.ancho, self.alto)
    }
}

/// Una cuña lista para pintar: sus bordes, su imagen y cómo se pone a pantalla completa.
struct Cuna<'a> {
    a: f32,
    b: f32,
    imagen: Option<&'a SharedPixelBuffer<Rgba8Pixel>>,
    // Píxel de la imagen = punto · escala + desplazamiento (cubre la pantalla sin deformar).
    escala: f32,
    desplazamiento: (f32, f32),
    elegida: bool,
}

/// Mezcla `p` con la raya oscura según `cuanto` (0 nada, 1 todo raya).
fn con_raya(p: Rgba8Pixel, cuanto: f32) -> Rgba8Pixel {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 0..=255
    let mezcla =
        |v: u8, r: u8| (f32::from(v) * (1.0 - cuanto) + f32::from(r) * cuanto).round() as u8;
    Rgba8Pixel::new(mezcla(p.r, 8), mezcla(p.g, 9), mezcla(p.b, 13), 255)
}

/// Pinta el abanico del tamaño del `mapa`. `imagen(i)` da la imagen de la tarjeta `i` (o nada,
/// y queda oscura). Fuera del abanico, transparente.
pub fn pintar<'a>(
    mapa: &Mapa,
    foco: f32,
    actual: usize,
    total: usize,
    imagen: impl Fn(usize) -> Option<&'a SharedPixelBuffer<Rgba8Pixel>>,
) -> SharedPixelBuffer<Rgba8Pixel> {
    let (ancho, alto) = mapa.tamano();
    let mut salida = SharedPixelBuffer::<Rgba8Pixel>::new(ancho, alto);
    #[allow(clippy::cast_precision_loss)] // tamaños de pantalla
    let (anchof, altof) = (ancho as f32, alto as f32);
    // Solo las cuñas que se ven: de −180° a 180°.
    let mut cunas: Vec<Cuna> = Vec::new();
    for i in 0..total {
        let (desde, hasta) = bordes(i, foco, mapa.abierta);
        if hasta < -180.0 || desde > 180.0 {
            continue;
        }
        let img = imagen(i);
        let (escala, desplazamiento) = img.map_or((1.0, (0.0, 0.0)), |img| {
            #[allow(clippy::cast_precision_loss)]
            let (iw, ih) = (img.width() as f32, img.height() as f32);
            let escala = (iw / anchof).min(ih / altof);
            (
                escala,
                ((iw - anchof * escala) / 2.0, (ih - altof * escala) / 2.0),
            )
        });
        cunas.push(Cuna {
            a: desde,
            b: hasta,
            imagen: img,
            escala,
            desplazamiento,
            elegida: i == actual,
        });
    }
    if cunas.is_empty() {
        return salida;
    }
    let pixeles = salida.make_mut_slice();
    let mut ultima = 0;
    for (indice, (&ang, &distancia)) in mapa.angulos.iter().zip(&mapa.distancias).enumerate() {
        // Dentro del círculo del número no se pinta (lo dibuja la interfaz); alrededor, una raya.
        if distancia < mapa.radio + RAYA {
            if distancia >= mapa.radio {
                pixeles[indice] = Rgba8Pixel::new(8, 9, 13, 255);
            }
            continue;
        }
        // `NAN` (el mismo centro) no está en ningún rango: no se pinta.
        let cual = if (cunas[ultima].a..cunas[ultima].b).contains(&ang) {
            ultima
        } else if let Some(otra) = cunas.iter().position(|q| (q.a..q.b).contains(&ang)) {
            otra
        } else {
            continue;
        };
        ultima = cual;
        let q = &cunas[cual];
        // Distancia al borde más cercano de la cuña, en píxeles: la raya, con el borde suavizado.
        let borde = (ang - q.a).min(q.b - ang).to_radians() * distancia;
        let raya = (RAYA + 0.5 - borde).clamp(0.0, 1.0);
        if raya >= 1.0 {
            pixeles[indice] = Rgba8Pixel::new(8, 9, 13, 255);
            continue;
        }
        let p = match q.imagen {
            None => Rgba8Pixel::new(28, 32, 41, 255),
            Some(img) => {
                let columna = indice % ancho as usize;
                let fila = indice / ancho as usize;
                #[allow(clippy::cast_precision_loss)] // dentro de la pantalla
                let (px, py) = (columna as f32 + 0.5, fila as f32 + 0.5);
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // dentro
                let (ix, iy) = (
                    ((px * q.escala + q.desplazamiento.0).max(0.0) as u32).min(img.width() - 1),
                    ((py * q.escala + q.desplazamiento.1).max(0.0) as u32).min(img.height() - 1),
                );
                let p = img.as_slice()[(iy * img.width() + ix) as usize];
                if q.elegida {
                    Rgba8Pixel::new(p.r, p.g, p.b, 255)
                } else {
                    #[allow(clippy::cast_possible_truncation)] // ≤ 255
                    let luz = |v: u8| (u32::from(v) * LUZ_ESTRECHA / 255) as u8;
                    Rgba8Pixel::new(luz(p.r), luz(p.g), luz(p.b), 255)
                }
            }
        };
        pixeles[indice] = if raya > 0.0 { con_raya(p, raya) } else { p };
    }
    salida
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_elegida_es_la_mas_ancha_y_las_cunas_no_se_pisan() {
        let abre = abierta(1920.0, 1080.0);
        assert!((38.0..44.0).contains(&abre), "{abre}");
        // En vertical se abre más.
        assert!(abierta(1080.0, 1920.0) > 80.0);
        let ancho = |i: usize, foco: f32| {
            let (a, b) = bordes(i, foco, abre);
            b - a
        };
        assert!((ancho(5, 5.0) - abre).abs() < 0.01);
        // La vecina, ancha pero menos; la lejana, casi `ESTRECHA`.
        let vecina = ancho(6, 5.0);
        assert!(vecina > 2.0 * ESTRECHA && vecina < abre, "{vecina}");
        assert!((ancho(12, 5.0) - ESTRECHA).abs() < 1.0);
        for i in 0..10 {
            assert!((bordes(i, 5.0, abre).1 - bordes(i + 1, 5.0, abre).0).abs() < 1e-3);
        }
        // Las anteriores van arriba (ángulo negativo), las siguientes abajo.
        assert!(bordes(4, 5.0, abre).1 < CENTRO && bordes(6, 5.0, abre).0 > CENTRO);
        // A medio camino, las dos se reparten lo abierto.
        assert!((ancho(5, 5.5) - ancho(6, 5.5)).abs() < 0.01);
    }

    #[test]
    fn un_punto_cae_en_su_tarjeta() {
        let c = centro(1920.0, 1080.0);
        let abre = abierta(1920.0, 1080.0);
        // A la izquierda, a la altura del centro: la elegida.
        let a = angulo((100.0, 540.0), c).unwrap();
        assert_eq!(tarjeta_en(a, 3.0, 20, abre), Some(3));
        // Arriba del todo: una anterior; abajo, una siguiente.
        let arriba = angulo((1800.0, 5.0), c).unwrap();
        assert!(tarjeta_en(arriba, 3.0, 20, abre).is_none_or(|i| i < 3));
        let abajo = angulo((1500.0, 1075.0), c).unwrap();
        assert!(tarjeta_en(abajo, 3.0, 20, abre).unwrap() > 3);
        // A la derecha del centro, arriba, sigue el abanico si hay tarjetas de sobra.
        let derecha = angulo((1915.0, 5.0), c).unwrap();
        assert!(derecha < -90.0);
        assert!(tarjeta_en(derecha, 15.0, 30, abre).is_some_and(|i| i < 15));
        assert_eq!(angulo(c, c), None);
        assert_eq!(tarjeta_en(a, 3.0, 0, abre), None);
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
        let salida = pintar(&Mapa::nuevo(320, 180), 2.0, 2, 6, |i| imagenes.get(i));
        let px = |x: u32, y: u32| salida.as_slice()[(y * 320 + x) as usize];
        // La elegida (2) a la izquierda, sin oscurecer.
        assert_eq!(px(20, 95).r, 140);
        // El abanico llega hasta el círculo del número, que queda vacío para la interfaz.
        assert_eq!(px(250, 110).a, 255);
        assert_eq!(px(304, 90).a, 0);
        // Una cuña de abajo trae la imagen de una siguiente, oscurecida.
        let abajo = px(250, 178);
        assert!(abajo.a == 255 && abajo.r < 200);
    }
}
