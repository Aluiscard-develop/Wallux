//! Efectos de imagen apilables para el «Estudio» (como los de skwd-wall): brillo, contraste,
//! saturación, tono, calidez, desenfoque, viñeta, grano, pixelado, nitidez, sepia, grises e
//! invertir. Se aplican en orden sobre píxeles RGBA; la imagen la lee y guarda quien llama.
//!
//! Todo es cálculo puro y en un solo pase por efecto (el desenfoque, tres cajas separables), así
//! que una vista previa de 960×540 se rehace al momento al mover un deslizador.

use serde::{Deserialize, Serialize};

/// Un efecto. El valor va de -100 a 100 en los que tienen sentido en los dos lados (brillo,
/// contraste, saturación, calidez, tono en grados ÷ 1,8) y de 0 a 100 en los demás.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Efecto {
    Brillo,
    Contraste,
    Saturacion,
    Tono,
    Calidez,
    Desenfoque,
    Vineta,
    Grano,
    Pixelado,
    Nitidez,
    Sepia,
    Grises,
    Invertir,
}

impl Efecto {
    pub const TODOS: [Efecto; 13] = [
        Efecto::Brillo,
        Efecto::Contraste,
        Efecto::Saturacion,
        Efecto::Tono,
        Efecto::Calidez,
        Efecto::Desenfoque,
        Efecto::Vineta,
        Efecto::Grano,
        Efecto::Pixelado,
        Efecto::Nitidez,
        Efecto::Sepia,
        Efecto::Grises,
        Efecto::Invertir,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            Efecto::Brillo => "Brillo",
            Efecto::Contraste => "Contraste",
            Efecto::Saturacion => "Saturación",
            Efecto::Tono => "Tono",
            Efecto::Calidez => "Calidez",
            Efecto::Desenfoque => "Desenfoque",
            Efecto::Vineta => "Viñeta",
            Efecto::Grano => "Grano",
            Efecto::Pixelado => "Pixelado",
            Efecto::Nitidez => "Nitidez",
            Efecto::Sepia => "Sepia",
            Efecto::Grises => "Blanco y negro",
            Efecto::Invertir => "Invertir",
        }
    }

    /// Si el valor puede ser negativo.
    pub fn con_signo(self) -> bool {
        matches!(
            self,
            Efecto::Brillo
                | Efecto::Contraste
                | Efecto::Saturacion
                | Efecto::Tono
                | Efecto::Calidez
        )
    }

    /// Valor con el que entra al añadirlo.
    pub fn inicial(self) -> i32 {
        match self {
            Efecto::Brillo | Efecto::Contraste | Efecto::Saturacion | Efecto::Calidez => 20,
            Efecto::Tono => 30,
            Efecto::Sepia | Efecto::Grises | Efecto::Invertir => 100,
            _ => 40,
        }
    }
}

/// Un efecto con su valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paso {
    pub efecto: Efecto,
    pub valor: i32,
}

impl Paso {
    pub fn nuevo(efecto: Efecto) -> Self {
        Paso {
            efecto,
            valor: efecto.inicial(),
        }
    }

    fn fuerza(self) -> f32 {
        let min = if self.efecto.con_signo() { -100 } else { 0 };
        // Acotado a -100..=100: cabe en f32 sin pérdida.
        #[allow(clippy::cast_precision_loss)]
        let v = self.valor.clamp(min, 100) as f32 / 100.0;
        v
    }
}

/// Imagen RGBA en memoria (el alfa se deja como está).
pub struct Lienzo<'a> {
    pub ancho: usize,
    pub alto: usize,
    pub pixeles: &'a mut [u8],
}

/// Aplica la pila en orden. `semilla` fija el grano, para que no tiemble al mover otros
/// deslizadores.
pub fn aplicar(lienzo: &mut Lienzo, pila: &[Paso], semilla: u64) {
    for &paso in pila {
        let f = paso.fuerza();
        if f == 0.0 {
            continue;
        }
        match paso.efecto {
            Efecto::Brillo => por_pixel(lienzo, |c| c.map(|v| v + f * 0.5)),
            Efecto::Contraste => {
                let k = if f >= 0.0 { 1.0 + 2.0 * f } else { 1.0 + f };
                por_pixel(lienzo, |c| c.map(|v| (v - 0.5) * k + 0.5));
            }
            Efecto::Saturacion => por_pixel(lienzo, |c| {
                let l = luma(c);
                c.map(|v| l + (v - l) * (1.0 + f))
            }),
            Efecto::Tono => {
                let (s, co) = (f * std::f32::consts::PI).sin_cos();
                por_pixel(lienzo, |c| girar_tono(c, s, co));
            }
            Efecto::Calidez => por_pixel(lienzo, |[r, g, b]| {
                [r + 0.12 * f, g + 0.03 * f, b - 0.12 * f]
            }),
            Efecto::Sepia => por_pixel(lienzo, |c @ [r, g, b]| {
                let s = [
                    0.393 * r + 0.769 * g + 0.189 * b,
                    0.349 * r + 0.686 * g + 0.168 * b,
                    0.272 * r + 0.534 * g + 0.131 * b,
                ];
                mezclar(c, s, f)
            }),
            Efecto::Grises => por_pixel(lienzo, |c| {
                let l = luma(c);
                mezclar(c, [l, l, l], f)
            }),
            Efecto::Invertir => por_pixel(lienzo, |c| mezclar(c, c.map(|v| 1.0 - v), f)),
            Efecto::Vineta => vineta(lienzo, f),
            Efecto::Grano => grano(lienzo, f, semilla),
            Efecto::Desenfoque => {
                // Hasta un 4 % del lado mayor.
                let radio = radio(lienzo, f, 0.04);
                desenfocar(lienzo, radio);
            }
            Efecto::Nitidez => nitidez(lienzo, f),
            Efecto::Pixelado => {
                let lado = radio(lienzo, f, 0.05).max(1) * 2;
                pixelar(lienzo, lado);
            }
        }
    }
}

fn radio(l: &Lienzo, f: f32, fraccion: f32) -> usize {
    // Positivo y pequeño (unos cientos de píxeles como mucho).
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let r = (l.ancho.max(l.alto) as f32 * fraccion * f).round() as usize;
    r
}

fn luma([r, g, b]: [f32; 3]) -> f32 {
    0.299 * r + 0.587 * g + 0.114 * b
}

fn mezclar(a: [f32; 3], b: [f32; 3], f: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * f,
        a[1] + (b[1] - a[1]) * f,
        a[2] + (b[2] - a[2]) * f,
    ]
}

/// Giro de tono conservando la luz (matriz de Rodrigues sobre el eje gris (1,1,1)/√3).
fn girar_tono([rojo, verde, azul]: [f32; 3], seno: f32, coseno: f32) -> [f32; 3] {
    let tercio = 1.0 / 3.0;
    let raiz = 3.0_f32.sqrt().recip();
    let diagonal = coseno + (1.0 - coseno) * tercio;
    let antes = tercio * (1.0 - coseno) - raiz * seno;
    let despues = tercio * (1.0 - coseno) + raiz * seno;
    [
        diagonal * rojo + antes * verde + despues * azul,
        despues * rojo + diagonal * verde + antes * azul,
        antes * rojo + despues * verde + diagonal * azul,
    ]
}

fn a_byte(v: f32) -> u8 {
    // Acotado a 0..=255 antes de convertir.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let v = (v * 255.0).round().clamp(0.0, 255.0) as u8;
    v
}

fn por_pixel(lienzo: &mut Lienzo, cambio: impl Fn([f32; 3]) -> [f32; 3]) {
    for pixel in lienzo.pixeles.as_chunks_mut::<4>().0 {
        let color = [pixel[0], pixel[1], pixel[2]].map(|v| f32::from(v) / 255.0);
        let [rojo, verde, azul] = cambio(color);
        pixel[0] = a_byte(rojo);
        pixel[1] = a_byte(verde);
        pixel[2] = a_byte(azul);
    }
}

// Coordenadas de píxel: caben de sobra en f32.
#[allow(clippy::cast_precision_loss)]
fn vineta(lienzo: &mut Lienzo, fuerza: f32) {
    let (ancho, alto) = (lienzo.ancho as f32, lienzo.alto as f32);
    let columnas = lienzo.ancho;
    for (i, pixel) in lienzo.pixeles.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let x = (i % columnas) as f32 / ancho - 0.5;
        let y = (i / columnas) as f32 / alto - 0.5;
        let lejos = (x * x + y * y).sqrt() / 0.707;
        let oscuro = 1.0 - fuerza * (lejos * lejos).min(1.0) * 0.9;
        for v in &mut pixel[..3] {
            *v = a_byte(f32::from(*v) / 255.0 * oscuro);
        }
    }
}

fn grano(l: &mut Lienzo, f: f32, semilla: u64) {
    let mut x = semilla | 1;
    for p in l.pixeles.as_chunks_mut::<4>().0 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        // Los 16 bits bajos en -0.5..0.5.
        let n = f32::from((x & 0xffff) as u16) / 65535.0 - 0.5;
        for v in &mut p[..3] {
            *v = a_byte(f32::from(*v) / 255.0 + n * f * 0.35);
        }
    }
}

/// Media de una caja de `2r+1` en una dirección, con los bordes repetidos. `paso` es la
/// distancia en bytes entre vecinos y `n` cuántos hay en la fila o columna.
fn caja(datos: &[u8], salida: &mut [u8], inicio: usize, paso: usize, n: usize, r: usize) {
    let tam = 2 * r + 1;
    // Tamaño de caja pequeño: cabe en u32.
    #[allow(clippy::cast_possible_truncation)]
    let div = tam as u32;
    for canal in 0..3 {
        let en = |i: isize| {
            // Fuera de la fila se repite el borde.
            #[allow(clippy::cast_sign_loss, clippy::cast_possible_wrap)]
            let i = i.clamp(0, n as isize - 1) as usize;
            u32::from(datos[inicio + i * paso + canal])
        };
        #[allow(clippy::cast_possible_wrap)]
        let r = r as isize;
        let mut suma: u32 = (-r..=r).map(en).sum();
        for i in 0..n {
            // Media de bytes: cabe en u8.
            #[allow(clippy::cast_possible_truncation)]
            {
                salida[inicio + i * paso + canal] = (suma / div) as u8;
            }
            #[allow(clippy::cast_possible_wrap)]
            let i = i as isize;
            suma = suma + en(i + r + 1) - en(i - r);
        }
    }
}

/// Tres pasadas de caja en cada dirección: casi un desenfoque gaussiano.
fn desenfocar(l: &mut Lienzo, radio: usize) {
    if radio == 0 {
        return;
    }
    let r = (radio / 2).max(1);
    let fila = l.ancho * 4;
    let mut otro = l.pixeles.to_vec();
    for _ in 0..3 {
        for y in 0..l.alto {
            caja(l.pixeles, &mut otro, y * fila, 4, l.ancho, r);
        }
        for x in 0..l.ancho {
            caja(&otro, l.pixeles, x * 4, fila, l.alto, r);
        }
    }
}

fn nitidez(l: &mut Lienzo, f: f32) {
    let original = l.pixeles.to_vec();
    let r = radio(l, 0.5, 0.004).max(1);
    desenfocar(l, r * 2);
    for (i, (p, &o)) in l.pixeles.iter_mut().zip(&original).enumerate() {
        if i % 4 == 3 {
            *p = o;
            continue;
        }
        let (borroso, nitido) = (f32::from(*p), f32::from(o));
        *p = a_byte((nitido + (nitido - borroso) * f * 2.0) / 255.0);
    }
}

fn pixelar(l: &mut Lienzo, lado: usize) {
    if lado < 2 {
        return;
    }
    let fila = l.ancho * 4;
    for by in (0..l.alto).step_by(lado) {
        for bx in (0..l.ancho).step_by(lado) {
            let (x1, y1) = ((bx + lado).min(l.ancho), (by + lado).min(l.alto));
            let mut suma = [0u64; 3];
            for y in by..y1 {
                for x in bx..x1 {
                    for (c, s) in suma.iter_mut().enumerate() {
                        *s += u64::from(l.pixeles[y * fila + x * 4 + c]);
                    }
                }
            }
            let n = ((x1 - bx) * (y1 - by)) as u64;
            for y in by..y1 {
                for x in bx..x1 {
                    for (c, s) in suma.iter().enumerate() {
                        // Media de bytes: cabe en u8.
                        #[allow(clippy::cast_possible_truncation)]
                        {
                            l.pixeles[y * fila + x * 4 + c] = (s / n) as u8;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn imagen(w: usize, h: usize) -> Vec<u8> {
        let mut v = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                // Gradiente con un cuadro blanco en medio.
                let blanco = (w / 3..2 * w / 3).contains(&x) && (h / 3..2 * h / 3).contains(&y);
                let g = if blanco {
                    255
                } else {
                    u8::try_from(x * 200 / w).unwrap()
                };
                v.extend_from_slice(&[g, 60, 120, 255]);
            }
        }
        v
    }

    fn con(pila: &[Paso]) -> Vec<u8> {
        let mut p = imagen(60, 30);
        aplicar(
            &mut Lienzo {
                ancho: 60,
                alto: 30,
                pixeles: &mut p,
            },
            pila,
            7,
        );
        p
    }

    fn paso(efecto: Efecto, valor: i32) -> Paso {
        Paso { efecto, valor }
    }

    #[test]
    fn cada_efecto_hace_lo_suyo() {
        let base = imagen(60, 30);
        let px = |v: &[u8], x: usize, y: usize| {
            let i = (y * 60 + x) * 4;
            [v[i], v[i + 1], v[i + 2], v[i + 3]]
        };
        // Sin valor, nada cambia; el alfa nunca.
        assert_eq!(con(&[paso(Efecto::Brillo, 0)]), base);
        assert!(px(&con(&[paso(Efecto::Brillo, 50)]), 5, 5)[1] > 60);
        assert!(px(&con(&[paso(Efecto::Brillo, -50)]), 5, 5)[1] < 60);
        let gris = px(&con(&[paso(Efecto::Grises, 100)]), 5, 5);
        assert!(gris[0] == gris[1] && gris[1] == gris[2] && gris[3] == 255);
        assert_eq!(px(&con(&[paso(Efecto::Invertir, 100)]), 5, 5)[1], 195);
        let calido = px(&con(&[paso(Efecto::Calidez, 100)]), 5, 5);
        assert!(calido[2] < 120);
        // El tono gira pero conserva más o menos la luz.
        let girado = px(&con(&[paso(Efecto::Tono, 66)]), 5, 5);
        assert_ne!(&girado[..3], &px(&base, 5, 5)[..3]);
        // El desenfoque suaviza el borde del cuadro blanco.
        let borroso = con(&[paso(Efecto::Desenfoque, 100)]);
        assert!(px(&borroso, 19, 15)[0] > px(&base, 19, 15)[0]);
        assert!(px(&borroso, 20, 15)[0] < 255);
        // La viñeta oscurece las esquinas y deja el centro.
        let v = con(&[paso(Efecto::Vineta, 100)]);
        assert!(px(&v, 0, 0)[1] < 20 && px(&v, 30, 15)[1] >= 59);
        // Pixelado: un bloque de un solo color.
        let p = con(&[paso(Efecto::Pixelado, 100)]);
        assert_eq!(px(&p, 0, 0), px(&p, 1, 1));
        // El grano depende de la semilla y no del orden de los deslizadores.
        assert_eq!(
            con(&[paso(Efecto::Grano, 50)]),
            con(&[paso(Efecto::Grano, 50)])
        );
        assert_ne!(con(&[paso(Efecto::Grano, 50)]), base);
        // Nitidez: el borde se marca más.
        let n = con(&[paso(Efecto::Nitidez, 100)]);
        assert!(px(&n, 19, 15)[0] <= px(&base, 19, 15)[0]);
        // En pila, el orden importa.
        assert_ne!(
            con(&[paso(Efecto::Grises, 100), paso(Efecto::Calidez, 100)]),
            con(&[paso(Efecto::Calidez, 100), paso(Efecto::Grises, 100)])
        );
        assert_eq!(Paso::nuevo(Efecto::Sepia).valor, 100);
        assert!(Efecto::TODOS.iter().all(|e| !e.nombre().is_empty()));
    }
}
