//! `wallux captura`: guarda como imagen el fondo que tiene una pantalla ahora (idea de
//! linux-wallpaperengine, `--screenshot`).
//!
//! Cada tipo con lo que mejor lo pinta: las escenas, con `wallux-render captura` (el mismo motor
//! que las pone); los vídeos, un cuadro con `ffmpeg`; las páginas web, con un Chromium sin
//! ventana si hay uno instalado y, si no, su vista previa.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nucleo::we::{Fondo, Tipo};
use nucleo::{Error, Resultado};

/// Navegadores que saben hacer una captura sin ventana, en orden de preferencia.
const NAVEGADORES: [&str; 4] = [
    "chromium",
    "chromium-browser",
    "google-chrome-stable",
    "brave",
];

/// Si `programa` está en el `PATH`.
pub fn hay(programa: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(programa).is_file()))
}

/// Carpeta de imágenes del usuario (`xdg-user-dir PICTURES`; si no, `~/Pictures`).
pub fn carpeta_imagenes() -> PathBuf {
    let de_xdg = Command::new("xdg-user-dir")
        .arg("PICTURES")
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|s| String::from_utf8_lossy(&s.stdout).trim().to_owned())
        .filter(|s| !s.is_empty() && Path::new(s).is_dir());
    de_xdg.map_or_else(
        || {
            std::env::var_os("HOME")
                .map_or_else(|| PathBuf::from("."), PathBuf::from)
                .join("Pictures")
        },
        PathBuf::from,
    )
}

/// Nombre por defecto: `wallux-<id>-<segundos>.png`.
pub fn nombre_por_defecto(fondo: &Fondo) -> String {
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("wallux-{}-{ahora}.png", nucleo::agregar::slug(&fondo.id))
}

fn correr(mut orden: Command, que: &str) -> Resultado<()> {
    let salida = orden
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .output()
        .map_err(|e| Error::sistema(format!("no se pudo ejecutar {que}: {e}")))?;
    if salida.status.success() {
        Ok(())
    } else {
        Err(Error::sistema(format!(
            "{que} falló: {}",
            String::from_utf8_lossy(&salida.stderr).trim()
        )))
    }
}

/// Las órdenes para capturar `fondo` a `tam` en `salida`, por tipo. La primera que exista es la
/// que se usa; vacía si solo queda copiar la vista previa.
pub fn ordenes(fondo: &Fondo, tam: [u32; 2], salida: &Path) -> Vec<(String, Vec<String>)> {
    let [ancho, alto] = tam;
    let salida = salida.to_string_lossy().into_owned();
    let archivo = fondo.ruta_archivo().to_string_lossy().into_owned();
    match fondo.tipo {
        Tipo::Scene => vec![(
            "wallux-render".into(),
            vec![
                "captura".into(),
                fondo.carpeta.to_string_lossy().into_owned(),
                salida,
                "--ancho".into(),
                ancho.to_string(),
                "--alto".into(),
                alto.to_string(),
                "--encaje".into(),
                "recortar".into(),
                "--segundos".into(),
                "2".into(),
            ],
        )],
        Tipo::Video => vec![(
            "ffmpeg".into(),
            vec![
                "-y".into(),
                "-loglevel".into(),
                "error".into(),
                "-ss".into(),
                "1".into(),
                "-i".into(),
                archivo,
                "-frames:v".into(),
                "1".into(),
                "-vf".into(),
                format!(
                    "scale={ancho}:{alto}:force_original_aspect_ratio=increase,crop={ancho}:{alto}"
                ),
                salida,
            ],
        )],
        Tipo::Web => NAVEGADORES
            .iter()
            .map(|n| {
                (
                    (*n).to_owned(),
                    vec![
                        "--headless".into(),
                        "--hide-scrollbars".into(),
                        "--allow-file-access-from-files".into(),
                        // Sin ventana no hay gráfica: WebGL por software, o los fondos que la
                        // usan (Wallux ASCII) solo dicen que hace falta.
                        "--use-angle=swiftshader".into(),
                        "--enable-unsafe-swiftshader".into(),
                        "--virtual-time-budget=3000".into(),
                        format!("--window-size={ancho},{alto}"),
                        format!("--screenshot={salida}"),
                        format!("file://{archivo}"),
                    ],
                )
            })
            .collect(),
    }
}

/// Guarda la captura de `fondo` en `salida` (PNG). Devuelve la ruta final: con la vista previa,
/// la extensión puede cambiar.
pub fn capturar(fondo: &Fondo, tam: [u32; 2], salida: &Path) -> Resultado<PathBuf> {
    capturar_con(fondo, tam, salida, &hay)
}

/// Como [`capturar`], con otra forma de saber qué programas hay (las pruebas).
pub fn capturar_con(
    fondo: &Fondo,
    tam: [u32; 2],
    salida: &Path,
    hay: &dyn Fn(&str) -> bool,
) -> Resultado<PathBuf> {
    if let Some(carpeta) = salida.parent().filter(|c| !c.as_os_str().is_empty()) {
        std::fs::create_dir_all(carpeta).map_err(|e| Error::io(carpeta, &e))?;
    }
    for (programa, args) in ordenes(fondo, tam, salida) {
        if !hay(&programa) {
            continue;
        }
        let mut orden = Command::new(&programa);
        orden.args(&args);
        correr(orden, &programa)?;
        return Ok(salida.to_path_buf());
    }
    // Sin el programa que hace falta: la vista previa, tal cual.
    let previa = fondo.vista_previa.as_ref().ok_or_else(|| {
        Error::usuario(format!(
            "no puedo capturar «{}»: falta {} y no tiene vista previa",
            fondo.titulo,
            match fondo.tipo {
                Tipo::Scene => "wallux-render",
                Tipo::Video => "ffmpeg",
                Tipo::Web => "Chromium",
            }
        ))
    })?;
    let ext = previa.extension().unwrap_or_default();
    let destino = salida.with_extension(ext);
    std::fs::copy(previa, &destino).map_err(|e| Error::io(previa, &e))?;
    Ok(destino)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn fondo(tipo: Tipo) -> Fondo {
        Fondo {
            id: "123".into(),
            titulo: "Prueba".into(),
            tipo,
            carpeta: PathBuf::from("/b/123"),
            archivo: "scene.pkg".into(),
            vista_previa: None,
            etiquetas: vec![],
        }
    }

    #[test]
    fn cada_tipo_con_su_programa() {
        let salida = Path::new("/tmp/x.png");
        let escena = ordenes(&fondo(Tipo::Scene), [1920, 1080], salida);
        assert_eq!(escena[0].0, "wallux-render");
        assert_eq!(escena[0].1[1], "/b/123");
        let video = ordenes(&fondo(Tipo::Video), [1080, 1920], salida);
        assert_eq!(video[0].0, "ffmpeg");
        assert!(video[0].1.iter().any(|a| a.contains("crop=1080:1920")));
        let web = ordenes(&fondo(Tipo::Web), [800, 600], salida);
        assert_eq!(web.len(), NAVEGADORES.len());
        assert!(web[0].1.contains(&"--window-size=800,600".to_owned()));
        assert!(nombre_por_defecto(&fondo(Tipo::Web)).starts_with("wallux-123-"));
    }

    #[test]
    fn sin_programa_copia_la_vista_previa() {
        let dir = tempfile::tempdir().unwrap();
        let previa = dir.path().join("preview.jpg");
        std::fs::write(&previa, b"JPG").unwrap();
        let mut f = fondo(Tipo::Web);
        let salida = dir.path().join("sub/captura.png");
        let nada = |_: &str| false;
        assert!(capturar_con(&f, [800, 600], &salida, &nada).is_err());
        f.vista_previa = Some(previa);
        let hecho = capturar_con(&f, [800, 600], &salida, &nada).unwrap();
        assert_eq!(hecho, dir.path().join("sub/captura.jpg"));
        assert_eq!(std::fs::read(hecho).unwrap(), b"JPG");
    }
}
