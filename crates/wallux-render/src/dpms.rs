//! Qué pantallas están apagadas para ahorrar energía (DPMS), para la pausa automática del fondo
//! («Pantalla apagada»). KWin lo cuenta por Wayland (`org_kde_kwin_dpms`); se escucha en un hilo
//! propio que solo despierta cuando cambia algo. El fondo de Plasma pregunta por D-Bus
//! (`Apagadas`). Fuera de KDE Wayland no hay nada que escuchar y no se apaga ninguna.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{wl_output, wl_registry};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols_plasma::dpms::client::org_kde_kwin_dpms::{self, OrgKdeKwinDpms};
use wayland_protocols_plasma::dpms::client::org_kde_kwin_dpms_manager::OrgKdeKwinDpmsManager;

/// Modo «Off» del protocolo; «Standby» (1) y «Suspend» (2) también cuentan como apagada.
const ENCENDIDA: u32 = 0;

/// Salidas apagadas, por nombre (`DP-2`).
#[derive(Debug, Default)]
pub struct Apagadas(Mutex<BTreeSet<String>>);

impl Apagadas {
    /// Sin noticias de KWin, ninguna cuenta como apagada: mejor un fondo que se mueve de más que
    /// uno parado para siempre.
    fn olvidar(&self) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clear();
    }

    fn poner(&self, nombre: &str, apagada: bool) {
        let mut lista = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if apagada {
            lista.insert(nombre.to_owned());
        } else {
            lista.remove(nombre);
        }
    }

    /// En JSON, para D-Bus.
    pub fn informe(&self) -> String {
        let lista = self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        serde_json::to_string(&*lista).unwrap_or_else(|_| "[]".into())
    }
}

struct Estado {
    apagadas: Arc<Apagadas>,
    /// Por id de la salida: su nombre (llega con `wl_output.name`) y su modo.
    salidas: BTreeMap<u32, (String, u32)>,
}

impl Estado {
    fn avisar(&self, id: u32) {
        if let Some((nombre, modo)) = self.salidas.get(&id)
            && !nombre.is_empty()
        {
            self.apagadas.poner(nombre, *modo != ENCENDIDA);
        }
    }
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

impl Dispatch<wl_output::WlOutput, ()> for Estado {
    fn event(
        estado: &mut Self,
        salida: &wl_output::WlOutput,
        evento: wl_output::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = evento {
            let id = salida.id().protocol_id();
            estado
                .salidas
                .entry(id)
                .or_insert((String::new(), ENCENDIDA))
                .0 = name;
            estado.avisar(id);
        }
    }
}

impl Dispatch<OrgKdeKwinDpmsManager, ()> for Estado {
    fn event(
        _: &mut Self,
        _: &OrgKdeKwinDpmsManager,
        _: <OrgKdeKwinDpmsManager as Proxy>::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<OrgKdeKwinDpms, u32> for Estado {
    fn event(
        estado: &mut Self,
        _: &OrgKdeKwinDpms,
        evento: org_kde_kwin_dpms::Event,
        id: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let org_kde_kwin_dpms::Event::Mode { mode } = evento {
            estado
                .salidas
                .entry(*id)
                .or_insert((String::new(), ENCENDIDA))
                .1 = mode;
            estado.avisar(*id);
        }
    }
}

/// Arranca el hilo que escucha. Error si no hay Wayland o KWin no da el protocolo.
pub fn vigilar(apagadas: Arc<Apagadas>) -> Result<(), String> {
    let conexion = Connection::connect_to_env().map_err(|e| format!("sin Wayland: {e}"))?;
    let (globales, mut cola) =
        registry_queue_init::<Estado>(&conexion).map_err(|e| format!("Wayland: {e}"))?;
    let qh = cola.handle();
    let gestor: OrgKdeKwinDpmsManager = globales
        .bind(&qh, 1..=1, ())
        .map_err(|_| "KWin no da el estado de las pantallas (org_kde_kwin_dpms)".to_owned())?;
    let mut estado = Estado {
        apagadas,
        salidas: BTreeMap::new(),
    };
    // Las salidas que haya al empezar; una pantalla que se conecta después llega al reiniciar el
    // servicio (pasa poco y, mientras, cuenta como encendida).
    let salidas: Vec<wl_output::WlOutput> = globales
        .contents()
        .clone_list()
        .into_iter()
        .filter(|g| g.interface == wl_output::WlOutput::interface().name)
        .map(|g| {
            globales.registry().bind::<wl_output::WlOutput, _, _>(
                g.name,
                g.version.clamp(1, 4),
                &qh,
                (),
            )
        })
        .collect();
    let dpms: Vec<OrgKdeKwinDpms> = salidas
        .iter()
        .map(|s| gestor.get(s, &qh, s.id().protocol_id()))
        .collect();
    cola.roundtrip(&mut estado)
        .map_err(|e| format!("Wayland: {e}"))?;
    std::thread::Builder::new()
        .name("dpms".into())
        .spawn(move || {
            // Vivos mientras dure el hilo: si se sueltan, KWin deja de avisar.
            let _vivos = (salidas, dpms, gestor);
            while cola.blocking_dispatch(&mut estado).is_ok() {}
            estado.apagadas.olvidar();
            eprintln!("wallux-render: se cortó Wayland; las pantallas cuentan como encendidas");
        })
        .map_err(|e| format!("no se pudo crear el hilo: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuenta_las_apagadas_por_nombre() {
        let a = Apagadas::default();
        assert_eq!(a.informe(), "[]");
        a.poner("DP-2", true);
        a.poner("DP-3", false);
        assert_eq!(a.informe(), r#"["DP-2"]"#);
        a.poner("DP-2", false);
        assert_eq!(a.informe(), "[]");
        a.poner("HDMI-1", true);
        a.olvidar();
        assert_eq!(a.informe(), "[]");
    }
}
