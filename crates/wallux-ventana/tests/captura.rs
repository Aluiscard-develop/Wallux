//! Saca una imagen de la sección «Ajustes» de un fondo con el renderizador por software de Slint,
//! sin abrir ventanas. No corre en las pruebas normales:
//! `WALLUX_CAPTURA=/tmp/a.png cargo test -p wallux-ventana --test captura -- --ignored`
//! y `WALLUX_FONDO=<id>` para elegir el fondo (de tu biblioteca real, solo lectura), o
//! `WALLUX_FONDO=pantallas` para la sección «Pantallas», `WALLUX_FONDO=preferencias` para los
//! Ajustes de Wallux (lee la configuración de Plasma, no la cambia), o `WALLUX_FONDO=estudio:<id>`
//! para el estudio de efectos, o `WALLUX_FONDO=bienvenida` para la bienvenida (pregunta a systemd si
//! el rotador arranca con la sesión, sin cambiarlo).

use std::rc::Rc;

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, Rgb8Pixel};

struct Plataforma(Rc<MinimalSoftwareWindow>);

impl Platform for Plataforma {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

/// No toca los atajos de verdad.
struct SinAtajos;

impl kde::atajo::GlobalAccel for SinAtajos {
    fn registrar(&self) -> nucleo::Resultado<()> {
        Ok(())
    }
    fn leer(&self) -> nucleo::Resultado<Vec<i32>> {
        Ok(Vec::new())
    }
    fn poner(&self, teclas: &[i32]) -> nucleo::Resultado<Vec<i32>> {
        Ok(teclas.to_vec())
    }
}

#[test]
#[ignore = "saca una imagen: solo a mano"]
fn captura_de_los_ajustes() {
    struct SinColores;
    impl kde::colores::Colores for SinColores {
        fn actual(&self) -> nucleo::Resultado<Option<String>> {
            Ok(None)
        }
        fn instalar(&self, _: &str, _: &str) -> nucleo::Resultado<()> {
            Ok(())
        }
        fn aplicar(&self, _: &str) -> nucleo::Resultado<()> {
            Ok(())
        }
    }
    let (Ok(salida), Ok(id)) = (
        std::env::var("WALLUX_CAPTURA"),
        std::env::var("WALLUX_FONDO"),
    ) else {
        return;
    };
    let ventana = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Plataforma(ventana.clone()))).unwrap();
    let (ui, _temporizador) = wallux_ventana::montar(wallux_ventana::Opciones {
        rutas: nucleo::rutas::Rutas::desde_entorno(),
        shell: Rc::new(|| Box::new(kde::PlasmaDbus)),
        miniaturas: false,
        sistema: Rc::new(wallux::desinstalar::SistemaReal),
        atajos: Rc::new(SinAtajos),
        // Abrir una sección solo lee la pantalla de bloqueo.
        bloqueo: std::sync::Arc::new(kde::bloqueo::BloqueoKde),
        // Capturar no cambia los colores de Plasma.
        colores: Rc::new(SinColores),
    })
    .unwrap();
    let (ancho, alto) = (1180, if id == "preferencias" { 1900 } else { 760 });
    ventana.set_size(PhysicalSize::new(ancho, alto));
    ui.show().unwrap();
    if id == "pantallas" {
        ui.invoke_abrir_pantallas();
    } else if id == "bienvenida" {
        ui.invoke_ver_bienvenida();
    } else if id == "preferencias" {
        ui.invoke_abrir_preferencias();
    } else if let Some(id) = id.strip_prefix("estudio:") {
        // El estudio con calidez, viñeta y grano ya puestos.
        ui.invoke_abrir_estudio(id.into());
        for efecto in [4, 6, 7] {
            ui.invoke_estudio_anadir(efecto);
        }
    } else {
        ui.invoke_abrir_ajustes(id.into());
    }
    let mut pixeles = vec![Rgb8Pixel::default(); (ancho * alto) as usize];
    ventana.request_redraw();
    ventana.draw_if_needed(|r| {
        r.render(&mut pixeles, ancho as usize);
    });
    let bytes: Vec<u8> = pixeles.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::save_buffer(&salida, &bytes, ancho, alto, image::ColorType::Rgb8).unwrap();
}
