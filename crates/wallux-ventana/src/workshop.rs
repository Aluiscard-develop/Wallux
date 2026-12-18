//! Vista «Workshop» (-7): buscar fondos del Workshop de Steam sin cuenta y abrir su página en
//! Steam para suscribirse (idea de waywallen). La red y las imágenes van en otro hilo; lo
//! suscrito sale solo en la biblioteca cuando Steam lo descarga (`vigilar`).

use std::rc::Rc;

use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use wallux::workshop::{self, Articulo, Busqueda, Orden};

use crate::idioma::{tr, trf};
use crate::interfaz::ItemWorkshop;
use crate::{Ventana, miniaturas};

fn tipo(a: &Articulo) -> &'static str {
    match a.tipo.as_str() {
        "escena" => tr("Escena"),
        "video" => tr("Vídeo"),
        "web" => tr("Web"),
        _ => "?",
    }
}

fn detalle(a: &Articulo) -> String {
    trf(
        "{} · {} · {} suscripciones",
        &[
            &tipo(a),
            &workshop::tamano(a.bytes),
            &workshop::miles(a.suscripciones),
        ],
    )
}

fn item(a: &Articulo) -> ItemWorkshop {
    ItemWorkshop {
        id: a.id.as_str().into(),
        titulo: a.titulo.as_str().into(),
        detalle: detalle(a).into(),
        instalado: a.instalado,
        imagen: Image::default(),
    }
}

/// Busca en otro hilo; luego descarga las vistas previas una a una.
pub fn buscar(ui: &Ventana, rutas: nucleo::rutas::Rutas, b: Busqueda) {
    cargar(ui, rutas, move |r| {
        let a = workshop::buscar(r, &b)?;
        let aviso = if a.is_empty() {
            tr("No se encontró nada.").to_owned()
        } else {
            trf(
                "{} fondos. «Suscribirse» abre su página en Steam; al descargarse sale solo \
                 en la Biblioteca.",
                &[&a.len()],
            )
        };
        Ok((a, aviso))
    });
}

/// Los fondos de una playlist que no están instalados, con sus datos del Workshop. Los que Steam
/// ya no da (borrados o privados) se nombran en el aviso.
pub fn faltan(ui: &Ventana, rutas: nucleo::rutas::Rutas, ids: Vec<String>) {
    cargar(ui, rutas, move |r| {
        let numeros: Vec<String> = ids.iter().filter(|i| workshop::es_id(i)).cloned().collect();
        let a = workshop::detalles(r, &numeros)?;
        let perdidos: Vec<&String> = ids
            .iter()
            .filter(|i| !a.iter().any(|x| x.id == **i))
            .collect();
        let mut aviso = trf(
            "{} fondos de la playlist no están instalados. «Suscribirse» los descarga con Steam.",
            &[&a.len()],
        );
        if !perdidos.is_empty() {
            let lista: Vec<&str> = perdidos.iter().map(|s| s.as_str()).collect();
            aviso.push(' ');
            aviso.push_str(&trf(
                "Ya no están en el Workshop (borrados o privados): {}.",
                &[&lista.join(", ")],
            ));
        }
        Ok((a, aviso))
    });
}

type Trabajo =
    dyn FnOnce(&nucleo::rutas::Rutas) -> nucleo::Resultado<(Vec<Articulo>, String)> + Send;

fn cargar(
    ui: &Ventana,
    rutas: nucleo::rutas::Rutas,
    trabajo: impl FnOnce(&nucleo::rutas::Rutas) -> nucleo::Resultado<(Vec<Articulo>, String)>
    + Send
    + 'static,
) {
    let trabajo: Box<Trabajo> = Box::new(trabajo);
    ui.set_ws_buscando(true);
    ui.set_ws_aviso(tr("Buscando en el Workshop…").into());
    let debil = ui.as_weak();
    let _ = std::thread::Builder::new()
        .name("workshop".into())
        .spawn(move || {
            let (articulos, aviso) =
                trabajo(&rutas).unwrap_or_else(|e| (Vec::new(), e.to_string()));
            // `Image` no se puede mandar entre hilos: las filas se arman ya en la ventana.
            let para_filas = articulos.clone();
            let enviado = debil.upgrade_in_event_loop(move |ui| {
                let items: Vec<ItemWorkshop> = para_filas.iter().map(item).collect();
                ui.set_ws_resultados(ModelRc::new(Rc::new(VecModel::from(items))));
                ui.set_ws_aviso(aviso.into());
                ui.set_ws_buscando(false);
            });
            if enviado.is_err() {
                return;
            }
            let previas = workshop::cache_previas(&rutas);
            let miniaturas_dir = previas.join("miniaturas");
            for a in articulos {
                let Some(archivo) = workshop::descargar_previa(&previas, &a) else {
                    continue;
                };
                let Some(rgba) = miniaturas::miniatura(&miniaturas_dir, &a.id, &archivo) else {
                    continue;
                };
                let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                );
                let id = a.id;
                let enviado = debil.upgrade_in_event_loop(move |ui| {
                    let lista = ui.get_ws_resultados();
                    for i in 0..lista.row_count() {
                        if let Some(mut f) = lista.row_data(i)
                            && f.id == id.as_str()
                        {
                            f.imagen = Image::from_rgba8(buffer.clone());
                            lista.set_row_data(i, f);
                        }
                    }
                });
                if enviado.is_err() {
                    return;
                }
            }
        });
}

/// La búsqueda que piden los controles de la vista.
pub fn busqueda(texto: &str, tipo: i32, orden: i32, pagina: i32) -> Busqueda {
    let tipo = match tipo {
        1 => Some("escena"),
        2 => Some("video"),
        3 => Some("web"),
        _ => None,
    };
    Busqueda {
        texto: texto.to_owned(),
        tipo: tipo.map(str::to_owned),
        orden: Orden::desde_indice(usize::try_from(orden).unwrap_or(0)),
        pagina: u32::try_from(pagina).unwrap_or(1).max(1),
        todo_publico: false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_controles_arman_la_busqueda() {
        let b = busqueda("mar", 2, 3, 0);
        assert_eq!(b.tipo.as_deref(), Some("video"));
        assert_eq!(b.orden, Orden::Suscritos);
        assert_eq!(b.pagina, 1);
        assert!(busqueda("", 0, 0, 4).tipo.is_none());
    }
}
