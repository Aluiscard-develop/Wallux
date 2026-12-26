//! Bienvenida de la primera vez: dónde están los fondos de Wallpaper Engine, el atajo del selector
//! y si el rotador arranca con la sesión (P-08). Sale hasta que se pulsa «Empezar»; en «Ajustes»
//! se puede volver a ver.

use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;

use nucleo::rutas::Rutas;
use nucleo::{Error, Resultado};
use slint::ComponentHandle;

use crate::idioma::{tr, trf};
use crate::interfaz::Ventana;
use crate::{App, biblioteca_cambiada, con_ui, mostrar};

/// Existe cuando ya se pulsó «Empezar».
const ARCHIVO: &str = "bienvenida";

pub(crate) fn vista(rutas: &Rutas) -> bool {
    rutas.config.join(ARCHIVO).exists()
}

/// Lo que enseña la bienvenida, leído de nuevo cada vez que se abre.
pub(crate) fn pintar(ui: &Ventana, app: &App) {
    // Si no, el atajo solo se lee al abrir «Pantallas» o «Ajustes» y aquí saldría vacío.
    app.pintar_atajo(ui);
    ui.set_bienvenida_steam(app.rutas.steam.display().to_string().into());
    ui.set_bienvenida_steam_ok(app.rutas.wallpaper_engine().is_dir());
    ui.set_bienvenida_fondos(i32::try_from(app.biblioteca.len()).unwrap_or(i32::MAX));
    let con_sesion = app.sistema.rotador_con_sesion();
    ui.set_bienvenida_rotador_sabido(con_sesion.is_some());
    ui.set_bienvenida_rotador(con_sesion.unwrap_or(false));
}

/// Usa la biblioteca de Steam que contiene `carpeta` (vale una de dentro): la guarda en
/// `config.toml` y el rotador vuelve a arrancar para leerla. Devuelve el mensaje.
fn usar_steam(app: &mut App, carpeta: &Path) -> Resultado<String> {
    let raiz = nucleo::steam::biblioteca_de(carpeta).ok_or_else(|| {
        Error::usuario(trf(
            "En {} no está Wallpaper Engine (falta steamapps/common/wallpaper_engine).",
            &[&carpeta.display()],
        ))
    })?;
    nucleo::rutas::guardar_steam(&app.rutas.config.join("config.toml"), &raiz)?;
    app.rutas.steam = raiz;
    app.sistema.reiniciar_rotador()?;
    Ok(trf(
        "Biblioteca de Steam guardada: {}.",
        &[&app.rutas.steam.display()],
    ))
}

pub(crate) fn conectar(ui: &Ventana) {
    let c = con_ui(ui);
    let debil = ui.as_weak();
    ui.on_bienvenida_elegir_steam(move || {
        let cambiada = Rc::new(Cell::new(false));
        let marca = cambiada.clone();
        c(&|ui, app| {
            let elegida = match app
                .sistema
                .elegir_carpeta(tr("Carpeta de tu biblioteca de Steam"))
            {
                Ok(Some(c)) => c,
                Ok(None) => return,
                Err(e) => return mostrar(ui, Err(e)),
            };
            let r = usar_steam(app, &elegida);
            marca.set(r.is_ok());
            mostrar(ui, r);
        });
        if cambiada.get()
            && let Some(ui) = debil.upgrade()
        {
            biblioteca_cambiada(&ui);
            crate::con_app(|app| pintar(&ui, app));
        }
    });
    let c = con_ui(ui);
    ui.on_bienvenida_rotador_con_sesion(move |si| {
        c(&|ui, app| {
            let r = app.sistema.poner_rotador_con_sesion(si).map(|()| {
                tr(if si {
                    "El rotador arranca con la sesión."
                } else {
                    "El rotador ya no arranca con la sesión."
                })
                .to_owned()
            });
            app.consultar();
            app.pintar_estado(ui);
            pintar(ui, app);
            mostrar(ui, r);
        });
    });
    let c = con_ui(ui);
    ui.on_bienvenida_terminar(move || {
        c(&|ui, app| {
            let r = nucleo::escribir_atomico(&app.rutas.config.join(ARCHIVO), b"1\n");
            ui.set_bienvenida(false);
            ui.set_mensaje("".into());
            if let Err(e) = r {
                mostrar(ui, Err(e));
            }
        });
    });
    let c = con_ui(ui);
    ui.on_ver_bienvenida(move || {
        c(&|ui, app| {
            pintar(ui, app);
            ui.set_mensaje("".into());
            ui.set_bienvenida(true);
        });
    });
}
