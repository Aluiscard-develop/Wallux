//! Vista previa animada al dejar el ratón sobre una tarjeta de la biblioteca (idea de skwd-wall):
//! tras una espera corta, la tarjeta reproduce su vídeo o su GIF con [`vivo`]. Al salir se para
//! (el hilo y `ffmpeg` terminan). Solo hay una a la vez.

use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::Ventana;
use crate::vivo::{self, Vivo};

/// Lo que hay que dejar el ratón quieto antes de arrancar, para no lanzar `ffmpeg` al cruzar la
/// rejilla.
const ESPERA: Duration = Duration::from_millis(450);

#[derive(Default)]
struct AlPasar {
    /// Tarjeta con el ratón encima (vacío = ninguna).
    id: String,
    /// Sube con cada entrada o salida; los cuadros de un turno viejo se tiran.
    turno: u64,
    vivo: Option<Vivo>,
    espera: slint::Timer,
}

thread_local! {
    static ESTADO: RefCell<AlPasar> = RefCell::new(AlPasar::default());
}

/// El ratón entra (`dentro`) o sale de la tarjeta `id`. `fuente` es lo que se puede animar de ese
/// fondo (`None` si nada o si está apagado).
pub(crate) fn pasar(ui: &Ventana, id: &str, dentro: bool, fuente: Option<vivo::Fuente>) {
    ESTADO.with(|e| {
        let mut e = e.borrow_mut();
        // Salir de una tarjeta después de haber entrado en otra no para la nueva.
        if !dentro && e.id != id {
            return;
        }
        e.turno += 1;
        e.vivo = None;
        e.espera.stop();
        e.id.clear();
        ui.set_vivo_id("".into());
        let (true, Some(fuente)) = (dentro, fuente) else {
            return;
        };
        id.clone_into(&mut e.id);
        let turno = e.turno;
        let debil = ui.as_weak();
        e.espera
            .start(slint::TimerMode::SingleShot, ESPERA, move || {
                if let Some(ui) = debil.upgrade() {
                    arrancar(&ui, fuente.clone(), turno);
                }
            });
    });
}

/// Para la que haya (al cambiar de sección o de lista).
pub(crate) fn parar(ui: &Ventana) {
    let id = ESTADO.with(|e| e.borrow().id.clone());
    if !id.is_empty() {
        pasar(ui, &id, false, None);
    }
}

fn vigente(turno: u64) -> bool {
    ESTADO.with(|e| e.borrow().turno == turno)
}

fn arrancar(ui: &Ventana, fuente: vivo::Fuente, turno: u64) {
    ESTADO.with(|e| {
        let mut e = e.borrow_mut();
        if e.turno != turno {
            return;
        }
        let id = e.id.clone();
        let debil = ui.as_weak();
        // Si la interfaz no ha pintado el cuadro anterior se salta este, en vez de acumularlos.
        let en_camino = Arc::new(AtomicBool::new(false));
        e.vivo = vivo::arrancar(fuente, move |cuadro| {
            if en_camino.swap(true, Ordering::AcqRel) {
                return true;
            }
            let pixeles = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                cuadro.as_raw(),
                cuadro.width(),
                cuadro.height(),
            );
            let listo = en_camino.clone();
            let debil = debil.clone();
            let id = id.clone();
            slint::invoke_from_event_loop(move || {
                listo.store(false, Ordering::Release);
                if let (true, Some(ui)) = (vigente(turno), debil.upgrade()) {
                    ui.set_vivo_imagen(Image::from_rgba8(pixeles));
                    // La miniatura sigue hasta que llega el primer cuadro.
                    ui.set_vivo_id(id.as_str().into());
                }
            })
            .is_ok()
        });
    });
}
