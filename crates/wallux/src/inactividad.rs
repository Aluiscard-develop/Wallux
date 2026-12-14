//! El proceso del salvapantallas (`wallux salvapantallas vigilar <minutos>`): espera a que pasen
//! esos minutos sin tocar nada y esconde las ventanas («mostrar el escritorio» de KWin) para que
//! se vea el fondo animado; al volver, las devuelve.
//!
//! En Wayland, KWin avisa con el protocolo `ext-idle-notify-v1` (respeta lo que impide el reposo,
//! como un vídeo a pantalla completa). En X11, `GetSessionIdleTime` (en Wayland devuelve siempre 0)
//! se pregunta cada 2 s. Va en un proceso aparte para que el rotador no cargue nada de Wayland.

use std::time::Duration;

use kde::Shell;
use nucleo::salvapantallas::{Paso, Salvapantallas};
use nucleo::{Error, Resultado};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notification_v1::{
    self, ExtIdleNotificationV1,
};
use wayland_protocols::ext::idle_notify::v1::client::ext_idle_notifier_v1::ExtIdleNotifierV1;

#[derive(Default)]
struct Estado {
    /// `Some(true)`: pasó el tiempo; `Some(false)`: el usuario volvió.
    cambio: Option<bool>,
}

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Estado {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Estado {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotifierV1, ()> for Estado {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotifierV1,
        _: <ExtIdleNotifierV1 as wayland_client::Proxy>::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for Estado {
    fn event(
        estado: &mut Self,
        _: &ExtIdleNotificationV1,
        evento: ext_idle_notification_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match evento {
            ext_idle_notification_v1::Event::Idled => estado.cambio = Some(true),
            ext_idle_notification_v1::Event::Resumed => estado.cambio = Some(false),
            _ => {}
        }
    }
}

fn error_wayland(e: impl std::fmt::Display) -> Error {
    Error::sistema(format!("salvapantallas (Wayland): {e}"))
}

/// No vuelve salvo error.
pub fn vigilar<S: Shell>(shell: &S, minutos: u32) -> Resultado<()> {
    if minutos == 0 {
        return Err(Error::usuario(
            "el salvapantallas necesita al menos 1 minuto",
        ));
    }
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        vigilar_wayland(shell, minutos)
    } else {
        vigilar_x11(shell, minutos)
    }
}

fn vigilar_wayland<S: Shell>(shell: &S, minutos: u32) -> Resultado<()> {
    let conexion = Connection::connect_to_env().map_err(error_wayland)?;
    let (globales, mut cola) = registry_queue_init::<Estado>(&conexion).map_err(error_wayland)?;
    let qh = cola.handle();
    let asiento: wl_seat::WlSeat = globales.bind(&qh, 1..=1, ()).map_err(error_wayland)?;
    let avisador: ExtIdleNotifierV1 = globales
        .bind(&qh, 1..=1, ())
        .map_err(|e| error_wayland(format!("el compositor no tiene ext-idle-notify-v1 ({e})")))?;
    let _aviso = avisador.get_idle_notification(minutos.saturating_mul(60_000), &asiento, &qh, ());
    let mut estado = Estado::default();
    loop {
        cola.blocking_dispatch(&mut estado).map_err(error_wayland)?;
        if let Some(si) = estado.cambio.take()
            && let Err(e) = shell.mostrar_escritorio(si)
        {
            eprintln!("salvapantallas: {e}");
        }
    }
}

fn vigilar_x11<S: Shell>(shell: &S, minutos: u32) -> Resultado<()> {
    let ajustes = Salvapantallas { minutos };
    let mut mostrado = false;
    loop {
        if let Some(inactivo) = shell.inactivo_ms() {
            let si = match ajustes.decidir(inactivo, mostrado) {
                Paso::Nada => None,
                Paso::Mostrar => Some(true),
                Paso::Quitar => Some(false),
            };
            if let Some(si) = si {
                match shell.mostrar_escritorio(si) {
                    Ok(()) => mostrado = si,
                    Err(e) => eprintln!("salvapantallas: {e}"),
                }
            }
        }
        std::thread::sleep(Duration::from_secs(if mostrado { 1 } else { 2 }));
    }
}
