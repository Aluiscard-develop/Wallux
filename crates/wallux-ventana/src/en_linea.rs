//! Sección «Wallhaven» (ADR 0006): buscar fondos en wallhaven.cc y agregarlos a la biblioteca.
//!
//! La red va por [`wallhaven::Red`] (`curl` en la ventana real). Buscar, bajar miniaturas y agregar
//! se hacen en un hilo para no congelar la ventana; las pruebas, que no tienen bucle de eventos
//! que reparta el trabajo de otros hilos, lo hacen en el momento (`App::generar_miniaturas`).

use std::rc::Rc;
use std::sync::Arc;

use nucleo::protocolo::Peticion;
use nucleo::rutas::Rutas;
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use wallhaven::{Busqueda, Fondo, Orden, Pagina, Red};
use wallux::cliente;

use crate::idioma::{tr, trf};
use crate::interfaz::{TarjetaWallhaven, Ventana};
use crate::{cargar_miniaturas, con_app, mostrar};

/// Lo que la sección recuerda mientras la ventana está abierta.
pub(crate) struct EnLinea {
    pub red: Arc<dyn Red>,
    busqueda: Busqueda,
    pagina: Option<Pagina>,
    fondos: Vec<Fondo>,
    tarjetas: Rc<VecModel<TarjetaWallhaven>>,
    /// Sube con cada búsqueda nueva: lo que llegue de una anterior se descarta.
    generacion: u64,
    /// Ya se buscó una vez: abrir la sección la primera vez trae los populares; las siguientes,
    /// deja lo que había.
    buscado: bool,
}

impl EnLinea {
    pub fn nueva(red: Arc<dyn Red>) -> Self {
        Self {
            red,
            busqueda: Busqueda::default(),
            pagina: None,
            fondos: Vec::new(),
            tarjetas: Rc::new(VecModel::default()),
            generacion: 0,
            buscado: false,
        }
    }
}

/// Hace `trabajo` en un hilo y luego `luego` en el de la interfaz; o las dos cosas ahora mismo si
/// `en_hilo` es falso (pruebas). Nunca se llama desde dentro de `con_app`.
fn trabajar<T: Send + 'static>(
    en_hilo: bool,
    nombre: &str,
    trabajo: impl FnOnce() -> T + Send + 'static,
    luego: impl FnOnce(T) + Send + 'static,
) {
    if !en_hilo {
        luego(trabajo());
        return;
    }
    let _ = std::thread::Builder::new()
        .name(nombre.into())
        .spawn(move || {
            let t = trabajo();
            let _ = slint::invoke_from_event_loop(move || luego(t));
        });
}

/// Si un fondo de Wallhaven ya está en la biblioteca (mismo título, que lleva el id).
fn agregado(app: &crate::App, fondo: &Fondo) -> bool {
    let titulo = fondo.titulo();
    app.biblioteca.fondos().iter().any(|f| f.titulo == titulo)
}

fn tarjeta(app: &crate::App, fondo: &Fondo) -> TarjetaWallhaven {
    TarjetaWallhaven {
        id: fondo.id.as_str().into(),
        titulo: fondo.titulo().into(),
        detalle: if fondo.categoria.is_empty() {
            fondo.resolucion.as_str().into()
        } else {
            format!("{} · {}", fondo.resolucion, tr(categoria(&fondo.categoria))).into()
        },
        miniatura: Image::default(),
        agregado: agregado(app, fondo),
        bajando: false,
    }
}

fn categoria(c: &str) -> &'static str {
    match c {
        "anime" => "Anime",
        "people" => "Personas",
        _ => "General",
    }
}

/// Cambia una tarjeta por su id.
fn con_tarjeta(tarjetas: &VecModel<TarjetaWallhaven>, id: &str, f: impl Fn(&mut TarjetaWallhaven)) {
    for i in 0..tarjetas.row_count() {
        if let Some(mut t) = tarjetas.row_data(i)
            && t.id == id
        {
            f(&mut t);
            tarjetas.set_row_data(i, t);
        }
    }
}

pub(crate) fn conectar(ui: &Ventana) {
    let debil = ui.as_weak();
    ui.on_abrir_wallhaven(move || {
        let Some(ui) = debil.upgrade() else { return };
        let primera = con_app(|app| {
            app.seccion = crate::Seccion::Wallhaven;
            app.ajustes_de = None;
            ui.set_vista(-5);
            ui.set_mensaje("".into());
            ui.set_wallhaven_tarjetas(ModelRc::from(app.en_linea.tarjetas.clone()));
            !std::mem::replace(&mut app.en_linea.buscado, true)
        });
        // La primera vez trae los populares, para que la sección no se abra vacía.
        if primera == Some(true) {
            buscar(&ui, String::new(), 0);
        }
    });
    let debil = ui.as_weak();
    ui.on_buscar_wallhaven(move |texto, orden| {
        if let Some(ui) = debil.upgrade() {
            con_app(|app| app.en_linea.buscado = true);
            buscar(&ui, texto.to_string(), orden);
        }
    });
    let debil = ui.as_weak();
    ui.on_mas_wallhaven(move || {
        if let Some(ui) = debil.upgrade() {
            lanzar(&ui, false);
        }
    });
    let debil = ui.as_weak();
    ui.on_agregar_wallhaven(move |id| {
        if let Some(ui) = debil.upgrade() {
            agregar(&ui, &id);
        }
    });
}

fn buscar(ui: &Ventana, texto: String, orden: i32) {
    con_app(|app| {
        app.en_linea.busqueda = Busqueda {
            texto,
            orden: Orden::de_indice(orden),
            pagina: 1,
            semilla: None,
        };
        app.en_linea.pagina = None;
    });
    lanzar(ui, true);
}

/// Pide la búsqueda guardada (`nueva`) o la página siguiente.
fn lanzar(ui: &Ventana, nueva: bool) {
    let Some((red, busqueda, generacion, en_hilo)) = con_app(|app| {
        let l = &mut app.en_linea;
        if nueva {
            l.generacion += 1;
            l.fondos.clear();
            l.tarjetas.set_vec(Vec::new());
        } else if let Some(p) = &l.pagina {
            l.busqueda = l.busqueda.siguiente(p);
        }
        (
            l.red.clone(),
            l.busqueda.clone(),
            l.generacion,
            app.generar_miniaturas,
        )
    }) else {
        return;
    };
    ui.set_wallhaven_buscando(true);
    ui.set_wallhaven_error(false);
    ui.set_wallhaven_estado(tr("Buscando en Wallhaven…").into());
    let debil = ui.as_weak();
    trabajar(
        en_hilo,
        "wallhaven",
        move || wallhaven::buscar(&*red, &busqueda),
        move |r| {
            if let Some(ui) = debil.upgrade() {
                recibir(&ui, generacion, en_hilo, r);
            }
        },
    );
}

fn recibir(ui: &Ventana, generacion: u64, en_hilo: bool, r: wallhaven::Resultado<Pagina>) {
    let nuevos = con_app(|app| {
        if app.en_linea.generacion != generacion {
            return None;
        }
        ui.set_wallhaven_buscando(false);
        let pagina = match r {
            Ok(p) => p,
            Err(e) => {
                ui.set_wallhaven_error(true);
                ui.set_wallhaven_estado(e.to_string().into());
                return None;
            }
        };
        let tarjetas: Vec<TarjetaWallhaven> =
            pagina.fondos.iter().map(|f| tarjeta(app, f)).collect();
        for t in tarjetas {
            app.en_linea.tarjetas.push(t);
        }
        app.en_linea.fondos.extend(pagina.fondos.iter().cloned());
        let vistos = app.en_linea.fondos.len();
        ui.set_wallhaven_hay_mas(pagina.hay_mas());
        ui.set_wallhaven_estado(
            if vistos == 0 {
                tr("Nada en Wallhaven con esa búsqueda.").to_owned()
            } else {
                trf("{} de {} fondos", &[&vistos, &pagina.total])
            }
            .into(),
        );
        let nuevos = pagina.fondos.clone();
        app.en_linea.pagina = Some(pagina);
        Some((nuevos, app.en_linea.red.clone()))
    })
    .flatten();
    if let Some((fondos, red)) = nuevos
        && en_hilo
    {
        bajar_miniaturas(ui, generacion, fondos, red);
    }
}

/// Lee una miniatura con límites (viene de internet).
fn decodificar(bytes: &[u8]) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let mut lector = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limites = image::Limits::default();
    limites.max_image_width = Some(2048);
    limites.max_image_height = Some(2048);
    lector.limits(limites);
    let rgba = lector.decode().ok()?.thumbnail(360, 360).to_rgba8();
    Some(SharedPixelBuffer::clone_from_slice(
        rgba.as_raw(),
        rgba.width(),
        rgba.height(),
    ))
}

fn bajar_miniaturas(ui: &Ventana, generacion: u64, fondos: Vec<Fondo>, red: Arc<dyn Red>) {
    let debil = ui.as_weak();
    let _ = std::thread::Builder::new()
        .name("wallhaven-miniaturas".into())
        .spawn(move || {
            for fondo in fondos {
                let Some(buffer) = wallhaven::bajar_miniatura(&*red, &fondo)
                    .ok()
                    .and_then(|b| decodificar(&b))
                else {
                    continue;
                };
                let debil = debil.clone();
                let enviado = slint::invoke_from_event_loop(move || {
                    if debil.upgrade().is_none() {
                        return;
                    }
                    let imagen = Image::from_rgba8(buffer);
                    con_app(|app| {
                        if app.en_linea.generacion == generacion {
                            con_tarjeta(&app.en_linea.tarjetas, &fondo.id, |t| {
                                t.miniatura = imagen.clone();
                            });
                        }
                    });
                });
                if enviado.is_err() {
                    return;
                }
            }
        });
}

/// Baja la imagen y la agrega a la biblioteca como un fondo propio con la etiqueta «Wallhaven».
fn bajar_y_agregar(
    red: &dyn Red,
    rutas: &Rutas,
    fondo: &Fondo,
) -> nucleo::Resultado<nucleo::we::Fondo> {
    let carpeta = rutas.cache_wallhaven();
    let ruta = wallhaven::bajar_imagen(red, fondo, &carpeta)
        .map_err(|e| nucleo::Error::usuario(e.to_string()))?;
    let r = nucleo::agregar::agregar(
        &ruta,
        &rutas.fondos_agregados(),
        Some(&fondo.titulo()),
        &["Wallhaven".to_owned()],
    );
    let _ = std::fs::remove_file(&ruta);
    r
}

fn agregar(ui: &Ventana, id: &str) {
    let Some(Some((red, rutas, fondo, en_hilo))) = con_app(|app| {
        let fondo = app.en_linea.fondos.iter().find(|f| f.id == id)?.clone();
        con_tarjeta(&app.en_linea.tarjetas, id, |t| t.bajando = true);
        Some((
            app.en_linea.red.clone(),
            app.rutas.clone(),
            fondo,
            app.generar_miniaturas,
        ))
    }) else {
        return;
    };
    ui.set_mensaje(trf("Bajando «{}»…", &[&fondo.titulo()]).into());
    ui.set_mensaje_error(false);
    let debil = ui.as_weak();
    let id = fondo.id.clone();
    trabajar(
        en_hilo,
        "wallhaven-agregar",
        move || bajar_y_agregar(&*red, &rutas, &fondo),
        move |r| {
            let Some(ui) = debil.upgrade() else { return };
            con_app(|app| {
                let ok = r.is_ok();
                con_tarjeta(&app.en_linea.tarjetas, &id, |t| {
                    t.bajando = false;
                    t.agregado = ok;
                });
                let r = r.map(|nuevo| {
                    let _ = cliente::pedir(&app.rutas.socket(), Peticion::Recargar);
                    app.recargar_biblioteca();
                    app.pintar(&ui);
                    if app.generar_miniaturas
                        && let Some(previa) = nuevo.vista_previa.clone()
                    {
                        cargar_miniaturas(
                            &ui,
                            vec![(nuevo.id.clone(), previa)],
                            app.rutas.miniaturas(),
                        );
                    }
                    trf(
                        "«{}» agregado a la biblioteca con la etiqueta «Wallhaven».",
                        &[&nuevo.titulo],
                    )
                });
                mostrar(&ui, r);
            });
        },
    );
}
