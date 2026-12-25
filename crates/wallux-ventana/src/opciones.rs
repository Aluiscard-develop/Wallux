//! Grupos «Reproducción», «Calidad» y «Avanzado» de Ajustes: las opciones de Wallux al estilo de
//! las de Wallpaper Engine (`wallux::opciones`). Cada cambio se aplica al momento.

use nucleo::ajustes_fondo::{self as af, Tipo};
use nucleo::opciones::Grupo;
use nucleo::{Error, Resultado};
use slint::{ComponentHandle, ModelRc, VecModel};

use crate::ajustes::fila;
use crate::idioma::tr;
use crate::interfaz::{ItemPropiedad, Ventana};
use crate::{App, con_ui, mostrar, plasma};

impl App {
    pub(crate) fn pintar_opciones(&self, ui: &Ventana) -> Resultado<()> {
        let (filas, en_plasma) =
            wallux::opciones::leer(&self.rutas, &plasma(&self.rutas, &self.shell), None)?;
        let valores = wallux::opciones::valores(&filas);
        let de = |grupo: Grupo| -> ModelRc<ItemPropiedad> {
            let lista: Vec<ItemPropiedad> = filas
                .iter()
                .filter(|f| f.opcion.grupo == grupo)
                .filter(|f| af::visible(f.opcion.propiedad.condicion.as_deref(), &valores))
                .map(|f| {
                    let p = &f.opcion.propiedad;
                    fila(
                        p,
                        &f.valor,
                        af::en_texto(&f.valor) != af::en_texto(&p.original),
                    )
                })
                .collect();
            ModelRc::new(VecModel::from(lista))
        };
        ui.set_opciones_reproduccion(de(Grupo::Reproduccion));
        ui.set_opciones_calidad(de(Grupo::Calidad));
        ui.set_opciones_avanzado(de(Grupo::Avanzado));
        ui.set_aviso_opciones(
            if en_plasma {
                ""
            } else {
                tr("Ninguna pantalla usa todavía el fondo «Wallux»: la reproducción y los FPS se guardan cuando lo pongas.")
            }
            .into(),
        );
        Ok(())
    }

    /// `valor` como llega de la interfaz: el índice en un desplegable o el texto escrito.
    fn cambiar_opcion(&self, clave: &str, valor: &str) -> Resultado<String> {
        let o = nucleo::opciones::opcion(clave)
            .ok_or_else(|| Error::usuario(format!("no existe la opción {clave}")))?;
        let texto = match &o.propiedad.tipo {
            Tipo::Desplegable(ops) => valor
                .parse::<usize>()
                .ok()
                .and_then(|i| ops.get(i))
                .map_or_else(|| valor.to_owned(), |(v, _)| v.clone()),
            _ => valor.to_owned(),
        };
        wallux::opciones::cambiar(
            &self.rutas,
            &plasma(&self.rutas, &self.shell),
            None,
            clave,
            &texto,
        )
    }

    fn opcion_original(&self, clave: &str) -> Resultado<String> {
        let o = nucleo::opciones::opcion(clave)
            .ok_or_else(|| Error::usuario(format!("no existe la opción {clave}")))?;
        self.cambiar_opcion(clave, &af::en_texto(&o.propiedad.original))
    }
}

pub(crate) fn conectar_opciones(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_cambiar_opcion(move |clave, valor| {
        c(&|ui, app| {
            let r = app.cambiar_opcion(&clave, &valor);
            let r = r.and_then(|m| app.pintar_opciones(ui).map(|()| m));
            mostrar(ui, r);
        });
    });
    let c = con_ui(ui);
    ui.on_opcion_original(move |clave| {
        c(&|ui, app| {
            let r = app.opcion_original(&clave);
            let r = r.and_then(|m| app.pintar_opciones(ui).map(|()| m));
            mostrar(ui, r);
        });
    });
    let c = con_ui(ui);
    ui.on_opciones_de_fabrica(move || {
        c(&|ui, app| {
            let r = wallux::opciones::de_fabrica(&app.rutas, &plasma(&app.rutas, &app.shell));
            let r = r.and_then(|m| app.pintar_opciones(ui).map(|()| m));
            mostrar(ui, r);
        });
    });
    let debil = ui.as_weak();
    ui.on_reiniciar_plasma(move || {
        let debil = debil.clone();
        std::thread::spawn(move || {
            let r = wallux::salud::reiniciar_plasma().map(|()| tr("Plasma reiniciado.").to_owned());
            let _ = debil.upgrade_in_event_loop(move |ui| mostrar(&ui, r));
        });
    });
}
