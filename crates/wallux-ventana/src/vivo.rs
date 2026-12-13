//! Vista previa animada de la tarjeta elegida en el selector: unos segundos del vídeo (con
//! `ffmpeg`, decodificado y reducido en la gráfica si se puede) o la vista previa si es un GIF
//! animado. Corre en un hilo que se
//! para solo al soltar el [`Vivo`]; los cuadros salen ya del tamaño de la tarjeta grande.

use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use image::imageops::FilterType;
use image::{AnimationDecoder, DynamicImage, RgbaImage};

/// Tamaño de los cuadros: 16:9, como la tarjeta grande (`miniaturas::GRANDE`), y pequeño para
/// que decodificar y pasar cada cuadro cueste poco.
pub const ANCHO: u32 = 640;
pub const ALTO: u32 = 360;
/// Cuadros por segundo del vídeo.
const FPS: u32 = 24;

/// De dónde salen los cuadros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fuente {
    /// Un vídeo: se decodifica con `ffmpeg` en bucle.
    Video(PathBuf),
    /// Un GIF animado (la vista previa de muchas escenas y webs).
    Gif(PathBuf),
}

impl Fuente {
    /// Qué se puede animar de un fondo: su vídeo si lo es, si no la vista previa si es un GIF.
    pub fn de(fondo: &nucleo::we::Fondo) -> Option<Self> {
        if fondo.tipo == nucleo::we::Tipo::Video && !fondo.archivo.is_empty() {
            let ruta = fondo.ruta_archivo();
            if ruta.is_file() {
                return Some(Fuente::Video(ruta));
            }
        }
        let previa = fondo.vista_previa.as_ref()?;
        let es_gif = previa
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("gif"));
        es_gif.then(|| Fuente::Gif(previa.clone()))
    }
}

/// Una vista previa en marcha. Al soltarla, el hilo (y `ffmpeg`, si lo hay) termina.
pub struct Vivo {
    parar: Arc<AtomicBool>,
}

impl Drop for Vivo {
    fn drop(&mut self) {
        self.parar.store(true, Ordering::Relaxed);
    }
}

/// Arranca el hilo. `entregar` recibe cada cuadro (`ANCHO`×`ALTO`) y devuelve `false` para parar.
pub fn arrancar(
    fuente: Fuente,
    mut entregar: impl FnMut(RgbaImage) -> bool + Send + 'static,
) -> Option<Vivo> {
    let parar = Arc::new(AtomicBool::new(false));
    let bandera = parar.clone();
    std::thread::Builder::new()
        .name("vista-previa".into())
        .spawn(move || {
            let mut seguir = |cuadro| !bandera.load(Ordering::Relaxed) && entregar(cuadro);
            match fuente {
                // Sin ffmpeg o con un vídeo que no lee no hay nada que mostrar.
                Fuente::Video(ruta) => video(&ruta, &bandera, &mut seguir),
                Fuente::Gif(ruta) => gif(&ruta, &bandera, &mut seguir),
            }
        })
        .ok()?;
    Some(Vivo { parar })
}

/// Cómo se decodifica el vídeo. La gráfica decodifica y reduce el cuadro (de 4K a 640×360) sin
/// gastar procesador; si no puede, `ffmpeg` lo hace en el procesador como antes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    /// NVDEC (`*_cuvid`): recorta a 16:9 y reduce en la gráfica.
    Nvidia(&'static str),
    /// VA-API (Intel, AMD): reduce en la gráfica y recorta el cuadro ya pequeño.
    Vaapi,
    Procesador,
}

const RENDER_DRI: &str = "/dev/dri/renderD128";

/// Las vías que se probarán, en orden. `WALLUX_VIDEO=cpu` obliga a usar el procesador.
fn vias(ruta: &Path) -> Vec<Via> {
    let mut vias = Vec::new();
    let forzado = std::env::var("WALLUX_VIDEO").unwrap_or_default();
    if forzado != "cpu" {
        let codec = nucleo::metadatos::codec_mp4(ruta);
        let cuvid = match codec.as_ref() {
            Some(b"avc1" | b"avc3") => Some("h264_cuvid"),
            Some(b"hvc1" | b"hev1") => Some("hevc_cuvid"),
            Some(b"av01") => Some("av1_cuvid"),
            Some(b"vp09") => Some("vp9_cuvid"),
            _ => None,
        };
        if let Some(d) = cuvid
            && Path::new("/proc/driver/nvidia/version").exists()
        {
            vias.push(Via::Nvidia(d));
        }
        if Path::new(RENDER_DRI).exists() {
            vias.push(Via::Vaapi);
        }
    }
    vias.push(Via::Procesador);
    vias
}

/// Lado par más cercano por arriba (los formatos 4:2:0 lo piden).
fn par(v: f64) -> u32 {
    // Tamaños de vídeo: caben de sobra en u32.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let v = v.ceil() as u32;
    v + v % 2
}

/// Par más cercano por abajo (para recortar sin pasarse).
fn par_abajo(v: f64) -> u32 {
    // Recortes de vídeo: caben de sobra en u32 y no son negativos.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let v = v.max(0.0).floor() as u32;
    v - v % 2
}

/// La orden de `ffmpeg` para esa vía. `tam` es el del vídeo (hace falta para las de la gráfica).
fn orden(ruta: &Path, via: Via, tam: (u32, u32)) -> Command {
    let mut c = Command::new("ffmpeg");
    c.args(["-nostdin", "-hide_banner", "-loglevel", "error", "-re"]);
    let (vw, vh) = (f64::from(tam.0), f64::from(tam.1));
    let filtro = match via {
        Via::Nvidia(decodificador) => {
            // Recorte a 16:9 en píxeles del vídeo: arriba, abajo, izquierda, derecha.
            let (arriba, lado) = if vw * f64::from(ALTO) > vh * f64::from(ANCHO) {
                (
                    0,
                    par_abajo((vw - vh * f64::from(ANCHO) / f64::from(ALTO)) / 2.0),
                )
            } else {
                (
                    par_abajo((vh - vw * f64::from(ALTO) / f64::from(ANCHO)) / 2.0),
                    0,
                )
            };
            c.args(["-hwaccel", "cuda", "-c:v", decodificador]);
            c.args(["-crop", &format!("{arriba}x{arriba}x{lado}x{lado}")]);
            c.args(["-resize", &format!("{ANCHO}x{ALTO}")]);
            format!("fps={FPS}")
        }
        Via::Vaapi => {
            let escala = (f64::from(ANCHO) / vw).max(f64::from(ALTO) / vh);
            let (sw, sh) = (par(vw * escala).max(ANCHO), par(vh * escala).max(ALTO));
            c.args(["-hwaccel", "vaapi", "-hwaccel_device", RENDER_DRI]);
            c.args(["-hwaccel_output_format", "vaapi"]);
            format!(
                "scale_vaapi=w={sw}:h={sh},hwdownload,format=nv12,crop={ANCHO}:{ALTO},fps={FPS}"
            )
        }
        Via::Procesador => format!(
            "scale={ANCHO}:{ALTO}:force_original_aspect_ratio=increase,crop={ANCHO}:{ALTO},fps={FPS}"
        ),
    };
    // El vídeo viene del fondo: si trae una lista que apunta a la red, ffmpeg no la sigue.
    c.args(["-protocol_whitelist", "file", "-stream_loop", "-1", "-i"]);
    c.arg(ruta);
    c.args([
        "-an", "-vf", &filtro, "-pix_fmt", "rgba", "-f", "rawvideo", "pipe:1",
    ]);
    c.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    c
}

/// Decodifica el vídeo en bucle al ritmo real, por la gráfica si se puede: si una vía no da ni
/// el primer cuadro, prueba la siguiente.
fn video(ruta: &Path, parar: &AtomicBool, seguir: &mut impl FnMut(RgbaImage) -> bool) {
    video_por(ruta, &vias(ruta), parar, seguir);
}

fn video_por(
    ruta: &Path,
    vias: &[Via],
    parar: &AtomicBool,
    seguir: &mut impl FnMut(RgbaImage) -> bool,
) {
    let tam = nucleo::metadatos::mp4(ruta)
        .map(|(w, h, _)| (w, h))
        .filter(|&(w, h)| w > 0 && h > 0);
    let tam_cuadro = (ANCHO * ALTO * 4) as usize;
    for &via in vias {
        let Some(tam) = tam.or((via == Via::Procesador).then_some((ANCHO, ALTO))) else {
            continue;
        };
        let Ok(mut proceso) = orden(ruta, via, tam).spawn() else {
            return;
        };
        let mut primero = true;
        if let Some(mut salida) = proceso.stdout.take() {
            loop {
                let mut datos = vec![0; tam_cuadro];
                if salida.read_exact(&mut datos).is_err() || parar.load(Ordering::Relaxed) {
                    break;
                }
                primero = false;
                let Some(cuadro) = RgbaImage::from_raw(ANCHO, ALTO, datos) else {
                    break;
                };
                if !seguir(cuadro) {
                    break;
                }
            }
        }
        let _ = proceso.kill();
        let _ = proceso.wait();
        if !primero || parar.load(Ordering::Relaxed) {
            return;
        }
    }
}

/// Reproduce un GIF en bucle con sus tiempos. Se vuelve a leer en cada vuelta para no tener
/// todos los cuadros en memoria; si solo tiene uno, no hace nada.
fn gif(ruta: &Path, parar: &AtomicBool, seguir: &mut impl FnMut(RgbaImage) -> bool) {
    loop {
        let Ok(archivo) = std::fs::File::open(ruta) else {
            return;
        };
        let Ok(decodificador) = image::codecs::gif::GifDecoder::new(BufReader::new(archivo)) else {
            return;
        };
        let mut cuadros = 0_u32;
        for cuadro in decodificador.into_frames() {
            let Ok(cuadro) = cuadro else {
                break;
            };
            let (num, den) = cuadro.delay().numer_denom_ms();
            // Los navegadores suben a 100 ms los retrasos menores de 20 ms; aquí igual.
            let ms = num.checked_div(den).unwrap_or(100);
            let espera = Duration::from_millis(u64::from(if ms < 20 { 100 } else { ms }));
            let imagen = DynamicImage::ImageRgba8(cuadro.into_buffer())
                .resize_to_fill(ANCHO, ALTO, FilterType::Triangle)
                .to_rgba8();
            cuadros += 1;
            if !seguir(imagen) || !dormir(espera, parar) {
                return;
            }
        }
        if cuadros <= 1 {
            return;
        }
    }
}

/// Espera a trozos para que soltar el [`Vivo`] se note enseguida. `false` si hay que parar.
fn dormir(tiempo: Duration, parar: &AtomicBool) -> bool {
    let paso = Duration::from_millis(20);
    let mut falta = tiempo;
    while !falta.is_zero() {
        if parar.load(Ordering::Relaxed) {
            return false;
        }
        let ahora = falta.min(paso);
        std::thread::sleep(ahora);
        falta -= ahora;
    }
    !parar.load(Ordering::Relaxed)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn texto(c: &Command) -> String {
        c.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn ordenes_por_la_grafica() {
        let ruta = Path::new("/v.mp4");
        // 4K ancho: NVDEC recorta los lados hasta 16:9… que ya lo es; un 21:9, sí.
        let nv = texto(&orden(ruta, Via::Nvidia("hevc_cuvid"), (3840, 2160)));
        assert!(
            nv.contains("-c:v hevc_cuvid -crop 0x0x0x0 -resize 640x360"),
            "{nv}"
        );
        let ancho = texto(&orden(ruta, Via::Nvidia("h264_cuvid"), (2560, 1080)));
        assert!(ancho.contains("-crop 0x0x320x320"), "{ancho}");
        // Vertical (su pantalla 1): recorta arriba y abajo.
        let alto = texto(&orden(ruta, Via::Nvidia("h264_cuvid"), (1080, 1920)));
        assert!(alto.contains("-crop 656x656x0x0"), "{alto}");
        let va = texto(&orden(ruta, Via::Vaapi, (1080, 1920)));
        assert!(
            va.contains("scale_vaapi=w=640:h=1138,hwdownload,format=nv12,crop=640:360"),
            "{va}"
        );
        let cpu = texto(&orden(ruta, Via::Procesador, (1, 1)));
        assert!(cpu.contains("force_original_aspect_ratio=increase") && !cpu.contains("hwaccel"));
        assert!(cpu.contains("-protocol_whitelist file"));
    }

    #[test]
    fn si_la_grafica_no_puede_sigue_con_el_procesador() {
        if Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("v.mp4");
        let hecho = Command::new("ffmpeg")
            .args(["-loglevel", "error", "-f", "lavfi", "-i"])
            .args([
                "testsrc=size=320x240:rate=24",
                "-t",
                "1",
                "-pix_fmt",
                "yuv420p",
            ])
            .arg(&ruta)
            .status()
            .unwrap();
        assert!(hecho.success());
        let parar = AtomicBool::new(false);
        let mut cuadros = 0;
        // Aquí no hay NVIDIA: la primera vía no da cuadros y se usa el procesador.
        video_por(
            &ruta,
            &[Via::Nvidia("h264_cuvid"), Via::Procesador],
            &parar,
            &mut |c| {
                assert_eq!(c.dimensions(), (ANCHO, ALTO));
                cuadros += 1;
                cuadros < 3
            },
        );
        assert_eq!(cuadros, 3);
    }
    use std::sync::mpsc;

    fn fondo(dir: &Path, tipo: nucleo::we::Tipo, archivo: &str, previa: &str) -> nucleo::we::Fondo {
        nucleo::we::Fondo {
            id: "1".into(),
            titulo: "t".into(),
            tipo,
            carpeta: dir.to_path_buf(),
            archivo: archivo.into(),
            vista_previa: Some(dir.join(previa)),
            etiquetas: vec![],
        }
    }

    #[test]
    fn elige_la_fuente() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("v.mp4"), b"x").unwrap();
        let video = fondo(dir.path(), nucleo::we::Tipo::Video, "v.mp4", "p.gif");
        assert_eq!(
            Fuente::de(&video),
            Some(Fuente::Video(dir.path().join("v.mp4")))
        );
        let escena = fondo(dir.path(), nucleo::we::Tipo::Scene, "scene.pkg", "p.GIF");
        assert_eq!(
            Fuente::de(&escena),
            Some(Fuente::Gif(dir.path().join("p.GIF")))
        );
        let quieta = fondo(dir.path(), nucleo::we::Tipo::Web, "index.html", "p.jpg");
        assert_eq!(Fuente::de(&quieta), None);
        // Un vídeo que falta usa la vista previa.
        let sin = fondo(dir.path(), nucleo::we::Tipo::Video, "no.mp4", "p.gif");
        assert_eq!(
            Fuente::de(&sin),
            Some(Fuente::Gif(dir.path().join("p.gif")))
        );
    }

    #[test]
    fn reproduce_un_gif_animado_y_para_al_soltarlo() {
        use image::codecs::gif::GifEncoder;
        use image::{Delay, Frame, Rgba};
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("p.gif");
        {
            let mut enc = GifEncoder::new(std::fs::File::create(&ruta).unwrap());
            for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                let img = RgbaImage::from_pixel(32, 18, Rgba(color));
                enc.encode_frame(Frame::from_parts(
                    img,
                    0,
                    0,
                    Delay::from_numer_denom_ms(30, 1),
                ))
                .unwrap();
            }
        }
        let (tx, rx) = mpsc::channel();
        let vivo = arrancar(Fuente::Gif(ruta), move |c| tx.send(c).is_ok()).unwrap();
        let a = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let b = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let c = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(a.dimensions(), (ANCHO, ALTO));
        assert!(a.get_pixel(5, 5)[0] > 200 && b.get_pixel(5, 5)[2] > 200);
        assert_eq!(a, c, "da la vuelta");
        drop(vivo);
        std::thread::sleep(Duration::from_millis(200));
        while rx.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(200));
        assert!(rx.try_recv().is_err(), "dejó de mandar cuadros");
    }

    #[test]
    fn un_gif_quieto_no_anima() {
        let dir = tempfile::tempdir().unwrap();
        let ruta = dir.path().join("p.gif");
        RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]))
            .save(&ruta)
            .unwrap();
        let (tx, rx) = mpsc::channel();
        let _vivo = arrancar(Fuente::Gif(ruta), move |c| tx.send(c).is_ok()).unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
        assert!(rx.recv_timeout(Duration::from_millis(400)).is_err());
    }
}
