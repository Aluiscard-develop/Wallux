//! La ventana del gestor. Se abre cuando hace falta y, al cerrarla, no deja nada en memoria; el
//! rotador es otro proceso.

mod abanico;
mod ajustes;
mod bienvenida;
mod escritorio;
mod estudio;
pub mod idioma;
mod medidas;
mod miniaturas;
mod opciones;
mod pasar;
mod perfiles;
mod reglas;
mod selector;
pub mod tema;
mod vigilar;
mod vivo;
mod workshop;

pub use selector::{OpcionesSelector, montar_selector};

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use kde::atajo::{self, GlobalAccel};
use kde::{Plasma, Shell};
use nucleo::estado::{CambioPantalla, Encaje, Volteo};
use nucleo::filtro::Filtro;
use nucleo::propias::{self, Origen, Playlist, Propias};
use nucleo::protocolo::{EstadoRotador, Peticion};
use nucleo::reproductor::Xorshift;
use nucleo::rutas::Rutas;
use nucleo::we::{self, Ajustes, Biblioteca, Orden, Tipo};
use nucleo::{Error, Resultado};
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use wallux::desinstalar::{self, Sistema};
use wallux::{Servicio, cliente, segundos_monotonos, semilla};

use crate::idioma::{tr, trf};

#[allow(unsafe_code, clippy::all, clippy::pedantic)] // código generado por Slint
mod interfaz {
    slint::include_modules!();
}
pub use interfaz::{
    Carta, Etiqueta, ItemPantalla, ItemPerfil, ItemPlaylist, ItemPropiedad, ItemRegla, Selector,
    Tarjeta, Ventana,
};

/// Si la ventana se abrió con un renderizador que deja ver lo de detrás. El de software (el de
/// siempre, el que menos memoria usa) pinta en un búfer sin alfa en Wayland, así que con él la
/// transparencia se guarda pero no se ve hasta volver a abrir Wallux. Lo fija `main` al elegirlo.
static TRANSPARENCIA_VIVA: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// Anota que el renderizador elegido deja ver lo de detrás (lo llama `main`).
pub fn transparencia_viva(si: bool) {
    TRANSPARENCIA_VIVA.store(si, std::sync::atomic::Ordering::Relaxed);
}

/// La opacidad que hay que dar al fondo de la ventana o del selector: la guardada si el
/// renderizador la puede mostrar; si no, opaca.
pub(crate) fn opacidad_visible(preferencias: &nucleo::selector::Preferencias) -> f32 {
    if TRANSPARENCIA_VIVA.load(std::sync::atomic::Ordering::Relaxed) {
        preferencias.opacidad()
    } else {
        1.0
    }
}

/// Crea el acceso a plasmashell. En la ventana real, D-Bus; en las pruebas, un doble.
pub type Fabrica = Rc<dyn Fn() -> Box<dyn Shell>>;

/// `kscreenlockerrc`: el de verdad o, en las pruebas, un doble. Se comparte con el servicio local
/// para que la pantalla de bloqueo que sigue al escritorio use el mismo.
pub type Bloqueos = std::sync::Arc<dyn kde::bloqueo::Bloqueo + Send + Sync>;

pub struct Opciones {
    pub rutas: Rutas,
    pub shell: Fabrica,
    /// Generar miniaturas en segundo plano (las pruebas no lo necesitan).
    pub miniaturas: bool,
    /// Abrir Steam y usar la papelera al desinstalar (las pruebas pasan un doble).
    pub sistema: Rc<dyn Sistema>,
    /// Atajo del selector en kglobalaccel (las pruebas pasan un doble).
    pub atajos: Rc<dyn GlobalAccel>,
    /// Pantalla de bloqueo (las pruebas pasan un doble).
    pub bloqueo: Bloqueos,
    /// Esquema de color de Plasma, para los colores del «Estudio» (las pruebas pasan un doble).
    pub colores: Rc<dyn kde::colores::Colores>,
}

/// Secciones de la ventana fuera de la rejilla de fondos.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seccion {
    /// Biblioteca o una playlist.
    Fondos,
    /// Encaje, FPS y sonido de cada monitor.
    Pantallas,
    /// Ajustes generales de Wallux: atajo, transparencia y pantalla de bloqueo.
    Preferencias,
    /// Buscar en el Workshop de Steam.
    Workshop,
}

struct App {
    /// Copia de `Opciones::miniaturas`, para los fondos que se agregan con la ventana abierta.
    generar_miniaturas: bool,
    rutas: Rutas,
    shell: Fabrica,
    biblioteca: Biblioteca,
    playlists: Vec<Playlist>,
    etiquetas: Vec<String>,
    pantallas: Vec<i32>,
    filtro: Filtro,
    vista: Option<usize>,
    /// Sección abierta que no es la biblioteca ni una playlist.
    seccion: Seccion,
    /// Fondo cuyos ajustes están abiertos (sección «Ajustes»).
    ajustes_de: Option<String>,
    /// Fondo abierto en el «Estudio» (efectos y colores).
    estudio: Option<estudio::EnEstudio>,
    colores: Rc<dyn kde::colores::Colores>,
    /// Vistas previas a tamaño medio para la sección «Pantallas».
    previas: HashMap<String, Image>,
    pantalla: Option<i32>,
    miniaturas: HashMap<String, Image>,
    tarjetas: Rc<VecModel<Tarjeta>>,
    estado: EstadoRotador,
    rotador: bool,
    sistema: Rc<dyn Sistema>,
    atajos: Rc<dyn GlobalAccel>,
    bloqueo: Bloqueos,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn con_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|a| a.borrow_mut().as_mut().map(f))
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default()
}

fn plasma(rutas: &Rutas, shell: &Fabrica) -> Plasma<Box<dyn Shell>> {
    Plasma::nuevo(shell(), rutas.global_del_plugin(), home())
}

/// Atiende una petición sin rotador (sirve para `poner` y `restaurar`). `bloqueo`: si no es el de
/// verdad (pruebas).
fn atender_local(
    rutas: &Rutas,
    shell: &Fabrica,
    bloqueo: Option<&Bloqueos>,
    peticion: Peticion,
) -> Resultado<EstadoRotador> {
    let mut servicio = Servicio::nuevo(
        rutas.clone(),
        plasma(rutas, shell),
        Box::new(Xorshift::nuevo(semilla())),
    );
    if let Some(b) = bloqueo {
        servicio = servicio.con_bloqueo(Box::new(b.clone()));
    }
    servicio.atender(peticion, segundos_monotonos())
}

fn mostrar(ui: &Ventana, resultado: Resultado<String>) {
    match resultado {
        Ok(texto) => {
            ui.set_mensaje(texto.into());
            ui.set_mensaje_error(false);
        }
        Err(e) => {
            ui.set_mensaje(e.to_string().into());
            ui.set_mensaje_error(true);
        }
    }
}

impl App {
    fn nueva(
        rutas: Rutas,
        shell: Fabrica,
        sistema: Rc<dyn Sistema>,
        atajos: Rc<dyn GlobalAccel>,
        bloqueo: Bloqueos,
        colores: Rc<dyn kde::colores::Colores>,
    ) -> Self {
        let mut app = Self {
            generar_miniaturas: false,
            rutas,
            shell,
            biblioteca: Biblioteca::default(),
            playlists: Vec::new(),
            etiquetas: Vec::new(),
            pantallas: Vec::new(),
            filtro: Filtro::default(),
            vista: None,
            seccion: Seccion::Fondos,
            ajustes_de: None,
            estudio: None,
            colores,
            previas: HashMap::new(),
            pantalla: None,
            miniaturas: HashMap::new(),
            tarjetas: Rc::new(VecModel::default()),
            estado: EstadoRotador::default(),
            rotador: false,
            sistema,
            atajos,
            bloqueo,
        };
        app.recargar_biblioteca();
        app
    }

    fn recargar_biblioteca(&mut self) {
        self.biblioteca = nucleo::desinstalar::biblioteca_visible(&self.rutas);
        self.etiquetas = self
            .biblioteca
            .etiquetas()
            .into_iter()
            .map(|(e, _)| e)
            .collect();
    }

    /// Relee las playlists; devuelve el aviso si alguna no se pudo leer.
    fn recargar_playlists(&mut self) -> Option<String> {
        let mut aviso = None;
        let de_we = we::leer_playlists(&self.rutas.config_we()).unwrap_or_else(|e| {
            aviso = Some(e.to_string());
            Vec::new()
        });
        let mias = Propias::leer(&self.rutas.playlists_propias()).unwrap_or_else(|e| {
            aviso = Some(e.to_string());
            Propias::default()
        });
        let anterior = self
            .vista
            .and_then(|i| self.playlists.get(i))
            .map(|p| (p.nombre.clone(), p.origen));
        self.playlists = propias::todas(&de_we, &mias);
        if self.playlists.iter().any(|p| p.filtro.is_some()) {
            let cache = nucleo::metadatos::Cache::leer(&self.rutas.cache_metadatos());
            propias::resolver_filtros(&mut self.playlists, &self.biblioteca, |f| {
                Some(cache.o_leer(f))
            });
        }
        self.vista = anterior.and_then(|(n, o)| {
            self.playlists
                .iter()
                .position(|p| p.nombre == n && p.origen == o)
        });
        aviso
    }

    fn ids_visibles(&self) -> Vec<String> {
        let fondos: Vec<&we::Fondo> = match self.vista.and_then(|i| self.playlists.get(i)) {
            Some(p) => self.biblioteca.resolver(&p.ids).0,
            None => self.biblioteca.fondos().iter().collect(),
        };
        self.filtro
            .aplicar(fondos)
            .into_iter()
            .map(|f| f.id.clone())
            .collect()
    }

    fn tarjeta(&self, id: &str) -> Option<Tarjeta> {
        let f = self.biblioteca.por_id(id)?;
        Some(Tarjeta {
            id: id.into(),
            titulo: f.titulo.as_str().into(),
            tipo: tr(f.tipo.nombre()).into(),
            etiquetas: f.etiquetas.join(", ").into(),
            miniatura: self.miniaturas.get(id).cloned().unwrap_or_default(),
            actual: self.estado.fondo.as_ref().is_some_and(|a| a.id == id),
        })
    }

    fn pintar(&self, ui: &Ventana) {
        let tarjetas: Vec<Tarjeta> = self
            .ids_visibles()
            .iter()
            .filter_map(|id| self.tarjeta(id))
            .collect();
        self.tarjetas.set_vec(tarjetas);
        ui.set_total(i32::try_from(self.biblioteca.len()).unwrap_or(i32::MAX));
        let items: Vec<ItemPlaylist> = self
            .playlists
            .iter()
            .map(|p| {
                let (hay, faltan) = self.biblioteca.resolver(&p.ids);
                let origen = if p.origen == Origen::We {
                    "WE"
                } else {
                    tr("propia")
                };
                let mut detalle = trf(
                    if hay.len() == 1 {
                        "{} · {} fondo · {} min"
                    } else {
                        "{} · {} fondos · {} min"
                    },
                    &[&origen, &hay.len(), &p.ajustes.intervalo_min],
                );
                match faltan.len() {
                    0 => {}
                    1 => detalle.push_str(&trf(" · {} falta", &[&1])),
                    n => detalle.push_str(&trf(" · {} faltan", &[&n])),
                }
                ItemPlaylist {
                    nombre: p.nombre.as_str().into(),
                    detalle: detalle.into(),
                    propia: p.origen == Origen::Propia,
                    sonando: self.estado.suena(&p.nombre, p.origen),
                }
            })
            .collect();
        ui.set_playlists(ModelRc::new(VecModel::from(items)));
        let propias: Vec<SharedString> = self
            .playlists
            .iter()
            .filter(|p| p.origen == Origen::Propia)
            .map(|p| p.nombre.as_str().into())
            .collect();
        ui.set_propias(ModelRc::new(VecModel::from(propias)));

        let vista = self.vista.and_then(|i| self.playlists.get(i));
        let numero = if self.ajustes_de.is_some() {
            -3
        } else if self.estudio.is_some() {
            -6
        } else if self.seccion == Seccion::Pantallas {
            -2
        } else if self.seccion == Seccion::Preferencias {
            -4
        } else if self.seccion == Seccion::Workshop {
            -7
        } else {
            vista.map_or(-1, |_| i32::try_from(self.vista.unwrap_or(0)).unwrap_or(-1))
        };
        if numero != ui.get_vista() {
            // Las tarjetas que se van no avisan de que el ratón salió.
            pasar::parar(ui);
        }
        ui.set_vista(numero);
        ui.set_vista_faltan(vista.map_or(0, |p| contar(self.biblioteca.resolver(&p.ids).1.len())));
        if let Some(p) = vista {
            ui.set_vista_titulo(p.nombre.as_str().into());
            let origen = match (p.origen, p.ajustada) {
                (Origen::We, false) => tr("Playlist de Wallpaper Engine"),
                (Origen::We, true) => {
                    tr("Playlist de Wallpaper Engine (tiempo ajustado en Wallux)")
                }
                (Origen::Propia, _) => tr("Playlist propia"),
            };
            ui.set_vista_detalle(
                trf(
                    "{} · cada {} min · {}",
                    &[
                        &origen,
                        &p.ajustes.intervalo_min,
                        &tr(p.ajustes.orden.nombre()),
                    ],
                )
                .into(),
            );
            ui.set_vista_propia(p.origen == Origen::Propia);
            ui.set_vista_filtro(p.filtro.clone().unwrap_or_default().into());
            ui.set_vista_ajustada(p.ajustada);
            ui.set_vista_sonando(self.estado.suena(&p.nombre, p.origen));
            ui.set_vista_intervalo(i32::try_from(p.ajustes.intervalo_min).unwrap_or(30));
            ui.set_vista_orden(i32::from(p.ajustes.orden == Orden::Secuencial));
            ui.set_vista_al_terminar(p.ajustes.al_terminar);
        } else {
            ui.set_vista_titulo(tr("Biblioteca").into());
            ui.set_vista_detalle(tr("Todos los fondos instalados de Wallpaper Engine").into());
            ui.set_vista_propia(false);
            ui.set_vista_ajustada(false);
            ui.set_vista_sonando(false);
        }
        self.pintar_estado(ui);
    }

    fn pintar_estado(&self, ui: &Ventana) {
        ui.set_rotador_activo(self.rotador);
        ui.set_reproduciendo(self.estado.reproduccion.is_some());
        ui.set_hay_respaldo(self.estado.hay_respaldo);
        ui.set_puede_deshacer(self.estado.puede_deshacer);
        let titulo = self
            .estado
            .fondo
            .as_ref()
            .map_or_else(|| tr("Sin fondo conocido").to_owned(), |f| f.titulo.clone());
        ui.set_estado_titulo(titulo.into());
        let detalle = match (&self.estado.reproduccion, self.rotador) {
            (Some(r), _) => trf(
                "{} · {}/{} · siguiente en {} min {} s",
                &[
                    &r.nombre,
                    &r.lugar,
                    &r.total,
                    &(r.segundos_restantes / 60),
                    &format!("{:02}", r.segundos_restantes % 60),
                ],
            ),
            (None, true) => tr("Rotador en marcha, sin playlist").to_owned(),
            (None, false) => tr("Rotador parado: las playlists no avanzan").to_owned(),
        };
        ui.set_estado_detalle(detalle.into());
        let seleccion = ui.get_seleccion();
        let titulo = self
            .biblioteca
            .por_id(&seleccion)
            .map_or_else(String::new, |f| {
                format!("{} · {} · {}", f.titulo, tr(f.tipo.nombre()), f.id)
            });
        ui.set_seleccion_titulo(titulo.into());
    }

    /// Marca la tarjeta del fondo actual sin rehacer el modelo.
    fn marcar_actual(&self) {
        let actual = self.estado.fondo.as_ref().map(|f| f.id.as_str());
        for i in 0..self.tarjetas.row_count() {
            if let Some(mut t) = self.tarjetas.row_data(i) {
                let es = Some(t.id.as_str()) == actual;
                if t.actual != es {
                    t.actual = es;
                    self.tarjetas.set_row_data(i, t);
                }
            }
        }
    }

    /// Pregunta al rotador; `false` si no está en marcha.
    fn consultar(&mut self) -> bool {
        match cliente::pedir(&self.rutas.socket(), Peticion::Estado) {
            Ok(Some(estado)) => {
                self.estado = estado;
                self.rotador = true;
            }
            _ => self.rotador = false,
        }
        self.rotador
    }

    /// Envía una petición al rotador; sin rotador, `poner` y `restaurar` se hacen aquí mismo.
    fn pedir(&mut self, peticion: Peticion) -> Resultado<()> {
        if let Some(estado) = cliente::pedir(&self.rutas.socket(), peticion.clone())? {
            self.estado = estado;
            self.rotador = true;
            return Ok(());
        }
        self.rotador = false;
        if !matches!(
            peticion,
            Peticion::Poner { .. }
                | Peticion::Restaurar
                | Peticion::Ajustar { .. }
                | Peticion::Motor { .. }
                | Peticion::Fijar { .. }
                | Peticion::Deshacer { .. }
        ) {
            return Err(Error::usuario(tr(
                "el rotador no está en marcha: pulsa «Iniciar rotador»",
            )));
        }
        self.estado = atender_local(&self.rutas, &self.shell, Some(&self.bloqueo), peticion)?;
        Ok(())
    }

    /// Qué hay en la pantalla de bloqueo (al abrir «Pantallas» o al cambiarla).
    fn pintar_bloqueo(&self, ui: &Ventana) {
        let estado = kde::bloqueo::describir(&self.bloqueo, &self.rutas.respaldo_bloqueo());
        let (texto, igual, nuestra) = match estado {
            // Ya lo dice el interruptor.
            Ok((_, Some(true))) => ("", true, true),
            Ok((_, Some(false))) => (tr("Un fondo puesto con Wallux"), false, true),
            Ok((_, None)) => (tr("La de KDE (Wallux no la ha tocado)"), false, false),
            Err(_) => (tr("No se pudo leer"), false, false),
        };
        ui.set_bloqueo_estado(texto.into());
        ui.set_bloqueo_igual(igual);
        ui.set_bloqueo_nuestra(nuestra);
    }

    /// Pone un fondo en la pantalla de bloqueo; `igual`: que siga a la pantalla principal.
    /// Pone `id` en la pantalla de bloqueo: en todas, o solo en `pantalla` (las demás siguen con
    /// el fondo de su escritorio).
    fn poner_en_bloqueo(&self, id: &str, igual: bool, pantalla: Option<i32>) -> Resultado<String> {
        let fondo = self
            .biblioteca
            .por_id(id)
            .ok_or_else(|| Error::usuario(format!("no hay ningún fondo con id «{id}»")))?;
        if let Some(n) = pantalla {
            let mut servicio = Servicio::nuevo(
                self.rutas.clone(),
                plasma(&self.rutas, &self.shell),
                Box::new(Xorshift::nuevo(1)),
            )
            .con_bloqueo(Box::new(self.bloqueo.clone()));
            servicio.bloqueo_en_pantalla(n, Some(id))?;
            let avisos = servicio.tomar_avisos();
            let mut texto = trf(
                "Bloqueo de la pantalla {}: «{}»; las demás llevan el fondo de su escritorio.",
                &[&n, &fondo.titulo],
            );
            if let Some(a) = avisos.first() {
                texto.push_str(" (");
                texto.push_str(a);
                texto.push(')');
            }
            return Ok(texto);
        }
        kde::bloqueo::poner(
            &self.bloqueo,
            &self.rutas.respaldo_bloqueo(),
            fondo,
            Some(igual),
        )?;
        Ok(trf(
            "Pantalla de bloqueo: «{}». Se verá la próxima vez que bloquees.",
            &[&fondo.titulo],
        ))
    }

    /// Id del fondo de Wallux en la pantalla principal (la 0).
    fn fondo_principal(&self) -> Resultado<String> {
        plasma(&self.rutas, &self.shell)
            .escritorios()?
            .iter()
            .find(|e| e.pantalla == 0 && kde::es_nuestro(&e.plugin))
            .and_then(kde::id_de)
            .filter(|id| self.biblioteca.por_id(id).is_some())
            .ok_or_else(|| Error::usuario(tr("la pantalla principal no tiene un fondo de Wallux")))
    }

    fn editar_propias(
        &mut self,
        cambio: impl FnOnce(&mut Propias) -> Resultado<()>,
    ) -> Resultado<()> {
        let ruta = self.rutas.playlists_propias();
        let mut propias = Propias::leer(&ruta)?;
        cambio(&mut propias)?;
        propias.guardar(&ruta)?;
        let _ = cliente::pedir(&self.rutas.socket(), Peticion::Recargar);
        self.recargar_playlists();
        Ok(())
    }

    /// Lee de KDE el atajo actual del selector (solo al abrir «Pantallas» o al cambiarlo).
    fn pintar_atajo(&self, ui: &Ventana) {
        let texto = match atajo::actual(&*self.atajos) {
            Ok(Some(t)) => atajo::describir(t),
            Ok(None) | Err(_) => String::new(),
        };
        ui.set_atajo(texto.as_str().into());
        ui.set_atajo_escrito(texto.into());
    }

    fn vista_playlist(&self) -> Resultado<(String, Origen)> {
        self.vista
            .and_then(|i| self.playlists.get(i))
            .map(|p| (p.nombre.clone(), p.origen))
            .ok_or_else(|| Error::usuario(tr("elige antes una playlist")))
    }

    fn vista_propia(&self) -> Resultado<String> {
        self.vista
            .and_then(|i| self.playlists.get(i))
            .filter(|p| p.origen == Origen::Propia)
            .map(|p| p.nombre.clone())
            .ok_or_else(|| Error::usuario(tr("elige antes una playlist propia")))
    }
}

/// Genera las miniaturas en un hilo y las va pasando a la interfaz.
fn cargar_miniaturas(ui: &Ventana, pendientes: Vec<(String, PathBuf)>, cache: PathBuf) {
    let debil = ui.as_weak();
    let _ = std::thread::Builder::new()
        .name("miniaturas".into())
        .spawn(move || {
            for (id, previa) in pendientes {
                let Some(rgba) = miniaturas::miniatura(&cache, &id, &previa) else {
                    continue;
                };
                let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                );
                let debil = debil.clone();
                let enviado = slint::invoke_from_event_loop(move || {
                    if debil.upgrade().is_none() {
                        return;
                    }
                    let imagen = Image::from_rgba8(buffer);
                    con_app(|app| {
                        for i in 0..app.tarjetas.row_count() {
                            if let Some(mut t) = app.tarjetas.row_data(i)
                                && t.id == id.as_str()
                            {
                                t.miniatura = imagen.clone();
                                app.tarjetas.set_row_data(i, t);
                            }
                        }
                        app.miniaturas.insert(id, imagen);
                    });
                });
                if enviado.is_err() {
                    return;
                }
            }
        });
}

/// La biblioteca cambió en disco: se relee, se repinta y se generan las miniaturas nuevas.
fn biblioteca_cambiada(ui: &Ventana) {
    let pendientes = con_app(|app| {
        app.recargar_biblioteca();
        let mut etiquetas: Vec<SharedString> = vec![tr("Todas las etiquetas").into()];
        etiquetas.extend(
            app.biblioteca
                .etiquetas()
                .into_iter()
                .map(|(e, n)| SharedString::from(format!("{e} ({n})"))),
        );
        ui.set_etiquetas(ModelRc::new(VecModel::from(etiquetas)));
        app.pintar(ui);
        if !app.generar_miniaturas {
            return Vec::new();
        }
        app.biblioteca
            .fondos()
            .iter()
            .filter(|f| !app.miniaturas.contains_key(&f.id))
            .filter_map(|f| f.vista_previa.clone().map(|p| (f.id.clone(), p)))
            .collect::<Vec<_>>()
    });
    if let Some(pendientes) = pendientes.filter(|p| !p.is_empty()) {
        let cache = con_app(|app| app.rutas.miniaturas());
        if let Some(cache) = cache {
            cargar_miniaturas(ui, pendientes, cache);
        }
    }
}

fn iniciar_rotador() -> Resultado<String> {
    let systemd = std::process::Command::new("systemctl")
        .args(["--user", "start", "wallux.service"])
        .stderr(std::process::Stdio::null())
        .status();
    if systemd.is_ok_and(|s| s.success()) {
        return Ok(tr("Rotador iniciado con systemd.").into());
    }
    let junto = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(|p| p.join("wallux")));
    let programa = junto
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("wallux"));
    std::process::Command::new(programa)
        .arg("rotador")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map_err(|e| Error::sistema(trf("no se pudo lanzar el rotador: {}", &[&e])))?;
    std::thread::sleep(Duration::from_millis(300));
    Ok(tr("Rotador iniciado (sin systemd: se parará al cerrar la sesión).").into())
}

/// Envoltorio para los callbacks: da la ventana y el estado de la app, si siguen vivos.
type Accion<'a> = &'a dyn Fn(&Ventana, &mut App);

/// Un número de elementos para la interfaz.
fn contar(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn con_ui(ui: &Ventana) -> impl Fn(Accion) + Clone + 'static {
    let debil = ui.as_weak();
    move |f: Accion| {
        if let Some(ui) = debil.upgrade() {
            con_app(|app| f(&ui, app));
        }
    }
}

/// Vista previa (primer fotograma) reducida, con su proporción, para la sección «Pantallas».
fn previa_media(ruta: &std::path::Path) -> Option<Image> {
    let rgba = image::open(ruta).ok()?.thumbnail(480, 480).to_rgba8();
    Some(Image::from_rgba8(
        SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            rgba.as_raw(),
            rgba.width(),
            rgba.height(),
        ),
    ))
}

impl App {
    /// Lee las pantallas con un fondo nuestro y las pinta en la sección «Pantallas».
    fn pintar_pantallas(&mut self, ui: &Ventana) -> Resultado<()> {
        let escritorios: Vec<_> = plasma(&self.rutas, &self.shell)
            .escritorios()?
            .into_iter()
            .filter(|e| kde::es_nuestro(&e.plugin))
            .collect();
        let mut items = Vec::new();
        for e in &escritorios {
            let a = e.ajustes.unwrap_or_default();
            let id = kde::id_de(e);
            let fondo = id.as_ref().and_then(|id| self.biblioteca.por_id(id));
            if let Some(f) = fondo
                && !self.previas.contains_key(&f.id)
                && let Some(img) = f.vista_previa.as_deref().and_then(previa_media)
            {
                self.previas.insert(f.id.clone(), img);
            }
            let (ancho, alto) = e.tamano.unwrap_or((16, 9));
            #[allow(clippy::cast_precision_loss)] // tamaños de pantalla
            let proporcion = alto as f32 / ancho.max(1) as f32;
            let detalle = e.tamano.map_or_else(String::new, |(an, al)| {
                format!(
                    "{an} × {al} · {}",
                    tr(if al > an { "vertical" } else { "horizontal" })
                )
            });
            items.push(ItemPantalla {
                pantalla: e.pantalla,
                titulo: trf("Pantalla {}", &[&e.pantalla]).into(),
                detalle: detalle.into(),
                fondo: fondo
                    .map_or_else(|| id.clone().unwrap_or_default(), |f| f.titulo.clone())
                    .into(),
                vista_previa: fondo
                    .and_then(|f| self.previas.get(&f.id).cloned())
                    .unwrap_or_default(),
                proporcion,
                encaje: i32::try_from(a.encaje.modo()).unwrap_or(0),
                fps: i32::try_from(a.fps).unwrap_or(15),
                silencio: a.silencio,
                volumen: i32::try_from(a.volumen).unwrap_or(100),
                fijada: self.estado.fijadas.contains(&e.pantalla),
                giro: i32::from(a.giro / 90),
                voltear: match a.voltear {
                    Volteo::No => 0,
                    Volteo::H => 1,
                    Volteo::V => 2,
                    Volteo::Hv => 3,
                },
            });
        }
        ui.set_extendido(
            escritorios
                .iter()
                .any(|e| e.ajustes.is_some_and(|a| a.extender)),
        );
        ui.set_lista_pantallas(ModelRc::new(VecModel::from(items)));
        Ok(())
    }
}

/// Guarda la transparencia (en %) para la ventana y el selector y la aplica si se puede ver ya.
fn cambiar_transparencia(ui: &Ventana, rutas: &Rutas, valor: i32) -> Resultado<String> {
    let ruta = rutas.selector();
    let mut preferencias = nucleo::selector::Preferencias::leer(&ruta)?;
    let tope = nucleo::selector::MAX_TRANSPARENCIA;
    preferencias.transparencia = u8::try_from(valor.clamp(0, i32::from(tope))).unwrap_or(tope);
    preferencias.guardar(&ruta)?;
    ui.set_transparencia(i32::from(preferencias.transparencia));
    ui.set_opacidad(opacidad_visible(&preferencias));
    Ok(
        if preferencias.transparencia == 0
            || TRANSPARENCIA_VIVA.load(std::sync::atomic::Ordering::Relaxed)
        {
            String::new()
        } else {
            tr("Vuelve a abrir Wallux para ver la transparencia.").to_owned()
        },
    )
}

/// «Igual que la pantalla principal» y «Volver a la de antes» de la sección «Pantallas».
fn conectar_bloqueo(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_bloqueo_seguir(move |si| {
        c(&|ui, app| {
            let r = if si {
                app.fondo_principal()
                    .and_then(|id| app.poner_en_bloqueo(&id, true, None))
            } else {
                kde::bloqueo::dejar_de_seguir(&app.rutas.respaldo_bloqueo()).map(|_| {
                    tr("La pantalla de bloqueo se queda con el fondo que tiene.").to_owned()
                })
            };
            app.pintar_bloqueo(ui);
            mostrar(ui, r);
        });
    });
    let c = con_ui(ui);
    ui.on_quitar_bloqueo(move || {
        c(&|ui, app| {
            let r = kde::bloqueo::quitar(&app.bloqueo, &app.rutas.respaldo_bloqueo())
                .map(|_| tr("Pantalla de bloqueo como estaba antes de Wallux.").to_owned());
            app.pintar_bloqueo(ui);
            mostrar(ui, r);
        });
    });
}

/// «Estudio» de un fondo: efectos de imagen y colores del tema.
fn conectar_estudio(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_abrir_estudio(move |id| {
        c(&|ui, app| {
            let r = app
                .biblioteca
                .por_id(&id)
                .cloned()
                .ok_or_else(|| Error::usuario(tr("elige antes un fondo")))
                .and_then(|f| estudio::EnEstudio::abrir(&app.rutas, &f));
            match r {
                Ok(e) => {
                    e.pintar(ui);
                    app.estudio = Some(e);
                    ui.set_mensaje("".into());
                    app.pintar(ui);
                }
                Err(e) => mostrar(ui, Err(e)),
            }
        });
    });
    let c = con_ui(ui);
    ui.on_cerrar_estudio(move || {
        c(&|ui, app| {
            if let Some(e) = &app.estudio {
                let _ = e.guardar_receta(&app.rutas);
            }
            app.estudio = None;
            ui.set_mensaje("".into());
            app.pintar(ui);
        });
    });
    let c = con_ui(ui);
    ui.on_estudio_anadir(move |i| {
        c(&|ui, app| {
            if let Some(e) = &mut app.estudio {
                e.anadir(i);
                e.pintar(ui);
            }
        });
    });
    let c = con_ui(ui);
    ui.on_estudio_editar(move |i, valor, mover, quitar| {
        c(&|ui, app| {
            if let Some(e) = &mut app.estudio {
                e.editar(i, valor, mover, quitar);
                e.pintar(ui);
            }
        });
    });
    let c = con_ui(ui);
    ui.on_estudio_color(move || {
        c(&|ui, app| {
            if let Some(e) = &mut app.estudio {
                e.ajustar_color(
                    ui.get_estudio_tono(),
                    ui.get_estudio_saturacion(),
                    ui.get_estudio_contraste(),
                    ui.get_estudio_calidez(),
                    ui.get_estudio_claro(),
                );
                e.pintar(ui);
            }
        });
    });
    let c = con_ui(ui);
    ui.on_estudio_guardar(move |nombre| {
        c(&|ui, app| {
            let Some(e) = &app.estudio else {
                return;
            };
            let r = e.guardar_como_fondo(&app.rutas, &nombre);
            if r.is_ok() {
                app.recargar_biblioteca();
                let _ = cliente::pedir(&app.rutas.socket(), Peticion::Recargar);
            }
            mostrar(
                ui,
                r.map(|f| trf("Guardado como fondo nuevo: «{}».", &[&f.titulo])),
            );
        });
    });
    let c = con_ui(ui);
    ui.on_estudio_aplicar_colores(move || {
        c(&|ui, app| {
            let Some(e) = &app.estudio else {
                return;
            };
            let r = e.aplicar_colores(&app.rutas, app.colores.as_ref());
            mostrar(
                ui,
                r.map(|n| trf("Colores puestos en Plasma (esquema {}). «Restaurar escritorio» los devuelve.", &[&n])),
            );
        });
    });
}

/// Fijar una pantalla: lo que va a todas no la cambia.
fn conectar_fijar(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_fijar_pantalla(move |pantalla, fijar| {
        c(&|ui, app| {
            let r = app.pedir(Peticion::Fijar { pantalla, fijar });
            let r = r.and_then(|()| app.pintar_pantallas(ui));
            mostrar(
                ui,
                r.map(|()| {
                    if fijar {
                        trf("Pantalla {} fijada.", &[&pantalla])
                    } else {
                        trf("Pantalla {} suelta.", &[&pantalla])
                    }
                }),
            );
        });
    });
}

/// Mezclador de Pantallas: solo silencio y volumen.
fn conectar_mezclador(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_mezclar(move |pantalla, silencio, volumen| {
        c(&|ui, app| {
            let cambio = CambioPantalla {
                silencio: Some(silencio),
                // -1: el volumen no cambia.
                volumen: u32::try_from(volumen).ok(),
                ..CambioPantalla::default()
            };
            let r = app.pedir(Peticion::Ajustar {
                pantalla: (pantalla >= 0).then_some(pantalla),
                cambio,
            });
            let r = r.and_then(|()| app.pintar_pantallas(ui));
            app.pintar_estado(ui);
            // Sin mensaje si salió bien: el mezclador ya lo muestra.
            mostrar(ui, r.map(|()| String::new()));
        });
    });
}

/// Girar y voltear el fondo de una pantalla (de waywallen).
fn conectar_orientacion(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_orientar_pantalla(move |pantalla, giro, volteo| {
        c(&|ui, app| {
            let cambio = CambioPantalla {
                giro: u16::try_from(giro.clamp(0, 3) * 90).ok(),
                voltear: Some(match volteo {
                    1 => Volteo::H,
                    2 => Volteo::V,
                    3 => Volteo::Hv,
                    _ => Volteo::No,
                }),
                ..CambioPantalla::default()
            };
            let r = app.pedir(Peticion::Ajustar {
                pantalla: Some(pantalla),
                cambio,
            });
            let r = r.and_then(|()| app.pintar_pantallas(ui));
            mostrar(ui, r.map(|()| trf("Pantalla {} ajustada.", &[&pantalla])));
        });
    });
}

fn conectar_pantallas(ui: &Ventana) {
    conectar_mezclador(ui);
    conectar_orientacion(ui);
    conectar_bloqueo(ui);
    let c = con_ui(ui);
    ui.on_abrir_pantallas(move || {
        c(&|ui, app| {
            app.seccion = Seccion::Pantallas;
            app.ajustes_de = None;
            ui.set_vista(-2);
            ui.set_mensaje("".into());
            if let Err(e) = app.pintar_pantallas(ui) {
                mostrar(ui, Err(e));
            }
        });
    });
    let c = con_ui(ui);
    ui.on_abrir_preferencias(move || {
        c(&|ui, app| {
            app.seccion = Seccion::Preferencias;
            app.ajustes_de = None;
            ui.set_vista(-4);
            ui.set_mensaje("".into());
            app.pintar_atajo(ui);
            app.pintar_bloqueo(ui);
            if let Err(e) = app.pintar_opciones(ui) {
                mostrar(ui, Err(e));
            }
        });
    });
    let c = con_ui(ui);
    ui.on_cambiar_atajo(move |texto| {
        c(&|ui, app| {
            let r = atajo::interpretar(&texto)
                .and_then(|t| atajo::cambiar(&*app.atajos, Some(t)).map(|()| t))
                .map(|t| trf("El selector se abre con {}.", &[&atajo::describir(t)]));
            app.pintar_atajo(ui);
            mostrar(ui, r);
        });
    });
    let c = con_ui(ui);
    ui.on_cambiar_transparencia(move |valor| {
        c(&|ui, app| mostrar(ui, cambiar_transparencia(ui, &app.rutas, valor)));
    });
    conectar_perfiles(ui);
    let c = con_ui(ui);
    ui.on_quitar_atajo(move || {
        c(&|ui, app| {
            let r = atajo::cambiar(&*app.atajos, None)
                .map(|()| tr("El selector ya no tiene atajo.").to_owned());
            app.pintar_atajo(ui);
            mostrar(ui, r);
        });
    });
    let c = con_ui(ui);
    ui.on_ajustar_pantalla(move |pantalla, encaje, fps, silencio, volumen| {
        c(&|ui, app| {
            let cambio = CambioPantalla {
                encaje: Some(Encaje::desde_modo(i64::from(encaje))),
                fps: u32::try_from(fps).ok(),
                silencio: Some(silencio),
                volumen: u32::try_from(volumen).ok(),
                ..CambioPantalla::default()
            };
            let r = app.pedir(Peticion::Ajustar {
                pantalla: Some(pantalla),
                cambio,
            });
            let r = r.and_then(|()| app.pintar_pantallas(ui));
            app.pintar_estado(ui);
            mostrar(ui, r.map(|()| trf("Pantalla {} ajustada.", &[&pantalla])));
        });
    });
    let c = con_ui(ui);
    ui.on_extender(move |si| {
        c(&|ui, app| {
            let cambio = CambioPantalla {
                extender: Some(si),
                ..CambioPantalla::default()
            };
            let r = app
                .pedir(Peticion::Ajustar {
                    pantalla: None,
                    cambio,
                })
                .and_then(|()| app.pintar_pantallas(ui));
            app.pintar_estado(ui);
            let texto = tr(if si {
                "Extendido: pon un fondo en «Todas las pantallas» para que cruce los monitores."
            } else {
                "Cada pantalla vuelve a dibujar su fondo entero."
            });
            mostrar(ui, r.map(|()| texto.into()));
        });
    });
}

/// Perfiles de biblioteca e insignias (Ajustes).
fn conectar_perfiles(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_crear_perfil(
        move |nombre, workshop, propios, incluidos, agregados, etiquetas| {
            c(&|ui, app| {
                let carpetas = [workshop, propios, incluidos, agregados];
                mostrar(
                    ui,
                    perfiles::crear(&app.rutas, &nombre, carpetas, &etiquetas),
                );
                perfiles::pintar(ui, &app.rutas);
            });
        },
    );
    let c = con_ui(ui);
    ui.on_borrar_perfil(move |nombre| {
        c(&|ui, app| {
            mostrar(ui, perfiles::borrar(&app.rutas, &nombre));
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_crear_regla(move |nombre, cuando, hacer| {
        c(&|ui, app| {
            mostrar(ui, reglas::crear(&app.rutas, &nombre, &cuando, &hacer));
            reglas::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_activar_regla(move |nombre, si| {
        c(&|ui, app| {
            mostrar(ui, reglas::activar(&app.rutas, &nombre, si));
            reglas::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_borrar_regla(move |nombre| {
        c(&|ui, app| {
            mostrar(ui, reglas::borrar(&app.rutas, &nombre));
            reglas::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_guardar_lugar(move |texto| {
        c(&|ui, app| {
            mostrar(ui, reglas::lugar(&app.rutas, &texto));
            reglas::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_anadir_comando(move |comando| {
        c(&|ui, app| {
            mostrar(ui, reglas::anadir_comando(&app.rutas, &comando));
            reglas::pintar_comandos(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_quitar_comando(move |n| {
        c(&|ui, app| {
            let n = usize::try_from(n).unwrap_or(0);
            mostrar(ui, reglas::quitar_comando(&app.rutas, n));
            reglas::pintar_comandos(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_cambiar_insignias(move |si| {
        c(&|ui, app| {
            mostrar(ui, perfiles::insignias(&app.rutas, si));
            perfiles::pintar(ui, &app.rutas);
        });
    });
}

/// Grupo «Estado» de Ajustes (`wallux salud`): mira en otro hilo, porque llama a systemctl,
/// journalctl y a la red (hasta 4 s).
fn conectar_salud(ui: &Ventana) {
    let debil = ui.as_weak();
    ui.on_comprobar_salud(move || {
        let Some(ui) = debil.upgrade() else { return };
        ui.set_salud_mirando(true);
        let debil = ui.as_weak();
        std::thread::spawn(move || {
            let texto = wallux::salud::en_texto(&wallux::salud::revisar(true));
            let _ = debil.upgrade_in_event_loop(move |ui| {
                ui.set_salud(texto.into());
                ui.set_salud_mirando(false);
            });
        });
    });
    let debil = ui.as_weak();
    ui.on_reiniciar_render(move || {
        let debil = debil.clone();
        std::thread::spawn(move || {
            let r = wallux::salud::reiniciar_render()
                .map(|()| tr("Renderizador reiniciado.").to_owned());
            let _ = debil.upgrade_in_event_loop(move |ui| mostrar(&ui, r));
        });
    });
}

/// Ajustes del selector y de la biblioteca: disposición, imágenes nuevas y vista al pasar.
fn conectar_ajustes_selector(ui: &Ventana) {
    let debil = ui.as_weak();
    ui.on_buscar_ajuste(move |texto| {
        if let Some(ui) = debil.upgrade() {
            perfiles::buscar(&ui, &texto);
        }
    });
    let c = con_ui(ui);
    ui.on_cambiar_tecla(move |i, texto| {
        c(&|ui, app| {
            mostrar(ui, perfiles::cambiar_tecla(&app.rutas, Some((i, &texto))));
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_teclas_de_fabrica(move || {
        c(&|ui, app| {
            mostrar(ui, perfiles::cambiar_tecla(&app.rutas, None));
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_cambiar_disposicion(move |tamano, altura, abajo, ayuda| {
        c(&|ui, app| {
            mostrar(
                ui,
                perfiles::disposicion(&app.rutas, tamano, altura, abajo, ayuda),
            );
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_alternar_modo(move |indice, usar| {
        c(&|ui, app| {
            mostrar(ui, perfiles::alternar_modo(&app.rutas, indice, usar));
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_cambiar_opcion_selector(move |que, valor| {
        c(&|ui, app| {
            mostrar(ui, perfiles::opcion(&app.rutas, que, valor));
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_cambiar_optimizar(move |activo, lado| {
        c(&|ui, app| {
            mostrar(ui, perfiles::optimizar(&app.rutas, activo, lado));
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_cambiar_previa_al_pasar(move |si| {
        c(&|ui, app| {
            if !si {
                pasar::parar(ui);
            }
            mostrar(ui, perfiles::previa_al_pasar(&app.rutas, si));
            perfiles::pintar(ui, &app.rutas);
        });
    });
    let c = con_ui(ui);
    ui.on_pasar_por(move |id, dentro| {
        c(&|ui, app| {
            // Sin miniaturas (pruebas) tampoco se lanza ffmpeg.
            let fuente = (dentro && ui.get_previa_al_pasar() && app.generar_miniaturas)
                .then(|| app.biblioteca.por_id(&id).and_then(vivo::Fuente::de))
                .flatten();
            pasar::pasar(ui, &id, dentro, fuente);
        });
    });
}

fn conectar(ui: &Ventana) {
    conectar_ajustes_selector(ui);
    conectar_filtros(ui);
    conectar_reproduccion(ui);
    conectar_playlists(ui);
    conectar_filtro_playlist(ui);
    conectar_desinstalar(ui);
    conectar_agregar(ui);
    conectar_pantallas(ui);
    conectar_fijar(ui);
    conectar_estudio(ui);
    ajustes::conectar_ajustes(ui);
    bienvenida::conectar(ui);
    opciones::conectar_opciones(ui);
    conectar_salud(ui);
    conectar_workshop(ui);
}

/// «Agregar fondo…» copia lo elegido a la carpeta de Wallux; «Workshop» abre Steam para
/// suscribirse (Steam lo descarga y sale al volver a abrir la ventana).
fn conectar_agregar(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_agregar_fondo(move || {
        c(&|ui, app| {
            let ruta = match app.sistema.elegir_fondo() {
                Ok(Some(ruta)) => ruta,
                Ok(None) => return,
                Err(e) => return mostrar(ui, Err(e)),
            };
            let r = wallux::optimizar::agregar(&app.rutas, &ruta, None, &[]);
            let r = r.map(|fondo| {
                let _ = cliente::pedir(&app.rutas.socket(), Peticion::Recargar);
                app.recargar_biblioteca();
                app.vista = None;
                app.seccion = Seccion::Fondos;
                app.ajustes_de = None;
                ui.set_seleccion(fondo.id.as_str().into());
                app.pintar(ui);
                if app.generar_miniaturas
                    && let Some(previa) = fondo.vista_previa.clone()
                {
                    cargar_miniaturas(ui, vec![(fondo.id.clone(), previa)], app.rutas.miniaturas());
                }
                trf(
                    "«{}» agregado a la biblioteca. Pulsa «Poner» para usarlo.",
                    &[&fondo.titulo],
                )
            });
            mostrar(ui, r);
        });
    });
}

/// Vista «Workshop»: buscar, ver lo que falta de una playlist y suscribirse.
fn conectar_workshop(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_abrir_workshop_steam(move || {
        c(&|ui, app| {
            let r = app.sistema.abrir(desinstalar::WORKSHOP).map(|()| {
                "Workshop abierto en Steam: lo que suscribas se descarga y sale aquí al volver a \
                 abrir Wallux."
                    .to_owned()
            });
            mostrar(ui, r);
        });
    });
    let c = con_ui(ui);
    ui.on_abrir_workshop(move || {
        c(&|ui, app| {
            app.seccion = Seccion::Workshop;
            app.ajustes_de = None;
            app.estudio = None;
            ui.set_mensaje("".into());
            app.pintar(ui);
            // No busca solo: la red se toca cuando se pulsa «Buscar».
            if ui.get_ws_resultados().row_count() == 0 && !ui.get_ws_buscando() {
                ui.set_ws_aviso(
                    tr(
                        "Escribe qué buscas, o pulsa «Buscar» con la caja vacía para ver lo más \
                        popular. No hace falta cuenta de Steam.",
                    )
                    .into(),
                );
            }
        });
    });
    let c = con_ui(ui);
    ui.on_ver_faltan(move || {
        c(&|ui, app| {
            let Some(p) = app.vista.and_then(|i| app.playlists.get(i)) else {
                return;
            };
            let faltan: Vec<String> = app
                .biblioteca
                .resolver(&p.ids)
                .1
                .into_iter()
                .map(str::to_owned)
                .collect();
            app.seccion = Seccion::Workshop;
            app.ajustes_de = None;
            app.estudio = None;
            ui.set_mensaje("".into());
            app.pintar(ui);
            workshop::faltan(ui, app.rutas.clone(), faltan);
        });
    });
    let c = con_ui(ui);
    ui.on_buscar_workshop(move |texto, tipo, orden, pagina| {
        c(&|ui, app| {
            workshop::buscar(
                ui,
                app.rutas.clone(),
                workshop::busqueda(&texto, tipo, orden, pagina),
            );
        });
    });
    let debil = ui.as_weak();
    ui.on_suscribir_workshop(move |id| {
        let ui_mensaje = wallux::workshop::abrir_en_steam(&id).map(|()| {
            tr(
                "Página abierta en Steam: pulsa «Suscribirse» allí. Al descargarse sale sola en la \
                Biblioteca.",
            )
            .to_owned()
        });
        if let Some(ui) = debil.upgrade() {
            mostrar(&ui, ui_mensaje);
        }
    });
}

fn conectar_desinstalar(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_desinstalar(move |id| {
        c(&|ui, app| {
            let r = plasma(&app.rutas, &app.shell)
                .fondos_puestos()
                .and_then(|puestos| {
                    desinstalar::desinstalar(&app.rutas, &id, &puestos, true, &*app.sistema)
                })
                .map(|hecho| hecho.mensaje());
            if r.is_ok() {
                let _ = cliente::pedir(&app.rutas.socket(), Peticion::Recargar);
                app.recargar_biblioteca();
                ui.set_seleccion("".into());
                app.pintar(ui);
            }
            mostrar(ui, r);
        });
    });
}

fn conectar_filtros(ui: &Ventana) {
    let con_ui = con_ui(ui);

    let c = con_ui.clone();
    ui.on_buscar(move |texto| {
        c(&|ui, app| {
            app.filtro.texto = texto.to_string();
            app.pintar(ui);
        });
    });
    let c = con_ui.clone();
    ui.on_filtrar_tipo(move |i| {
        c(&|ui, app| {
            app.filtro.tipos = usize::try_from(i - 1)
                .ok()
                .and_then(|i| Tipo::TODOS.get(i))
                .copied()
                .into_iter()
                .collect();
            app.pintar(ui);
        });
    });
    let c = con_ui.clone();
    ui.on_filtrar_etiqueta(move |i| {
        c(&|ui, app| {
            app.filtro.etiquetas = usize::try_from(i - 1)
                .ok()
                .and_then(|i| app.etiquetas.get(i))
                .cloned()
                .into_iter()
                .collect();
            app.pintar(ui);
        });
    });
    let c = con_ui.clone();
    ui.on_elegir_pantalla(move |i| {
        c(&|_, app| {
            app.pantalla = usize::try_from(i - 1)
                .ok()
                .and_then(|i| app.pantallas.get(i))
                .copied();
        });
    });
    let c = con_ui.clone();
    ui.on_abrir_vista(move |i| {
        c(&|ui, app| {
            app.vista = usize::try_from(i).ok();
            app.seccion = Seccion::Fondos;
            app.ajustes_de = None;
            ui.set_mensaje("".into());
            ui.set_mensaje_error(false);
            app.pintar(ui);
            // Un fondo elegido que no está en la vista nueva no debe dejar «Poner» a la vista.
            let elegido = ui.get_seleccion();
            if !elegido.is_empty() && !app.tarjetas.iter().any(|t| t.id == elegido) {
                ui.set_seleccion("".into());
                ui.set_confirmar_desinstalar(false);
            }
        });
    });
}

fn conectar_reproduccion(ui: &Ventana) {
    let con_ui = con_ui(ui);
    let c = con_ui.clone();
    ui.on_poner_en_bloqueo(move |id| {
        c(&|ui, app| {
            let pantalla = app.pantalla;
            let r = app.poner_en_bloqueo(&id, false, pantalla);
            app.pintar_bloqueo(ui);
            mostrar(ui, r);
        });
    });
    let c = con_ui.clone();
    ui.on_poner(move |id| {
        c(&|ui, app| {
            let pantalla = app.pantalla;
            let r = app.pedir(Peticion::Poner {
                fondo: id.to_string(),
                pantalla,
            });
            app.marcar_actual();
            app.pintar_estado(ui);
            mostrar(ui, r.map(|()| tr("Fondo puesto.").into()));
        });
    });
    let c = con_ui.clone();
    ui.on_reproducir(move || {
        c(&|ui, app| {
            let Some(p) = app.vista.and_then(|i| app.playlists.get(i)).cloned() else {
                return;
            };
            let peticion = Peticion::Reproducir {
                playlist: p.nombre.clone(),
                origen: Some(p.origen),
                pantalla: app.pantalla,
            };
            let r = app.pedir(peticion);
            app.pintar(ui);
            let pantalla = app.pantalla;
            mostrar(
                ui,
                r.map(|()| match pantalla {
                    Some(n) => trf("Reproduciendo «{}» en la pantalla {}.", &[&p.nombre, &n]),
                    None => trf("Reproduciendo «{}».", &[&p.nombre]),
                }),
            );
        });
    });
    for (registrar, peticion, texto) in [
        (
            Ventana::on_siguiente as fn(&Ventana, _),
            Peticion::Siguiente,
            "",
        ),
        (
            Ventana::on_anterior as fn(&Ventana, _),
            Peticion::Anterior,
            "",
        ),
        (
            Ventana::on_detener as fn(&Ventana, _),
            Peticion::Detener,
            "Playlist detenida; el fondo se queda.",
        ),
        (
            Ventana::on_restaurar as fn(&Ventana, _),
            Peticion::Restaurar,
            "Escritorio restaurado como estaba.",
        ),
        (
            Ventana::on_deshacer as fn(&Ventana, _),
            Peticion::Deshacer { pantalla: None },
            "Vuelto al fondo de antes.",
        ),
    ] {
        let c = con_ui.clone();
        registrar(ui, move || {
            c(&|ui, app| {
                let mut r = app.pedir(peticion.clone());
                // La pantalla de bloqueo va aparte del fondo, como en `wallux restaurar`.
                if peticion == Peticion::Restaurar {
                    r = r.and(
                        kde::bloqueo::quitar(&app.bloqueo, &app.rutas.respaldo_bloqueo()).map(drop),
                    );
                }
                app.pintar(ui);
                mostrar(ui, r.map(|()| texto.to_owned()));
            });
        });
    }
    let c = con_ui.clone();
    ui.on_iniciar_rotador(move || {
        c(&|ui, app| {
            let r = iniciar_rotador();
            app.consultar();
            app.pintar_estado(ui);
            mostrar(ui, r);
        });
    });
}

/// Playlist propia filtrada: el filtro se guarda y se llena sola.
fn conectar_filtro_playlist(ui: &Ventana) {
    let c = con_ui(ui);
    ui.on_filtrar_playlist(move |filtro| {
        c(&|ui, app| {
            let r = app.vista_propia().and_then(|nombre| {
                let filtro = filtro.trim().to_owned();
                app.editar_propias(|p| p.filtrar(&nombre, Some(&filtro)))?;
                let n = app
                    .playlists
                    .iter()
                    .find(|p| p.origen == Origen::Propia && p.nombre == nombre)
                    .map_or(0, |p| p.ids.len());
                Ok(if filtro.is_empty() {
                    tr("La playlist vuelve a ser manual.").to_owned()
                } else {
                    trf(
                        if n == 1 {
                            "Playlist filtrada: {} fondo."
                        } else {
                            "Playlist filtrada: {} fondos."
                        },
                        &[&n],
                    )
                })
            });
            app.pintar(ui);
            mostrar(ui, r);
        });
    });
}

fn conectar_playlists(ui: &Ventana) {
    let con_ui = con_ui(ui);
    let c = con_ui.clone();
    ui.on_crear_playlist(move |nombre| {
        c(&|ui, app| {
            let nombre = nombre.trim().to_owned();
            let r = app.editar_propias(|p| p.crear(&nombre));
            if r.is_ok() {
                app.vista = app
                    .playlists
                    .iter()
                    .position(|p| p.origen == Origen::Propia && p.nombre == nombre);
            }
            app.pintar(ui);
            mostrar(
                ui,
                r.map(|()| {
                    trf(
                        "Playlist «{}» creada: añade fondos desde la biblioteca.",
                        &[&nombre],
                    )
                }),
            );
        });
    });
    let c = con_ui.clone();
    ui.on_renombrar_playlist(move |nuevo| {
        c(&|ui, app| {
            let r = app.vista_propia().and_then(|viejo| {
                let nuevo = nuevo.trim().to_owned();
                app.editar_propias(|p| p.renombrar(&viejo, &nuevo))?;
                app.vista = app
                    .playlists
                    .iter()
                    .position(|p| p.origen == Origen::Propia && p.nombre == nuevo);
                Ok(tr("Playlist renombrada.").to_owned())
            });
            app.pintar(ui);
            mostrar(ui, r);
        });
    });
    let c = con_ui.clone();
    ui.on_borrar_playlist(move || {
        c(&|ui, app| {
            let r = app.vista_propia().and_then(|nombre| {
                app.editar_propias(|p| p.borrar(&nombre))?;
                app.vista = None;
                Ok(trf("Playlist «{}» borrada.", &[&nombre]))
            });
            app.pintar(ui);
            mostrar(ui, r);
        });
    });
    let c = con_ui.clone();
    ui.on_ajustar_playlist(move |intervalo, orden, al_terminar| {
        c(&|ui, app| {
            let ajustes = Ajustes {
                intervalo_min: u32::try_from(intervalo).unwrap_or(30),
                orden: if orden == 1 {
                    Orden::Secuencial
                } else {
                    Orden::Aleatorio
                },
                al_terminar,
            };
            let r = app.vista_playlist().and_then(|(nombre, origen)| {
                app.editar_propias(|p| match origen {
                    Origen::We => p.ajustar_we(&nombre, ajustes),
                    Origen::Propia => p.ajustar(&nombre, ajustes),
                })
            });
            app.pintar(ui);
            mostrar(ui, r.map(|()| tr("Ajustes guardados.").into()));
        });
    });
    let c = con_ui.clone();
    ui.on_intervalo_original(move || {
        c(&|ui, app| {
            let r = app.vista_playlist().and_then(|(nombre, _)| {
                app.editar_propias(|p| {
                    p.olvidar_we(&nombre);
                    Ok(())
                })
            });
            app.pintar(ui);
            mostrar(
                ui,
                r.map(|()| tr("Vuelve a usar el tiempo de Wallpaper Engine.").into()),
            );
        });
    });
    conectar_fondos_de_playlist(ui);
}

fn conectar_fondos_de_playlist(ui: &Ventana) {
    let con_ui = con_ui(ui);
    let c = con_ui.clone();
    ui.on_anadir_a(move |indice, id| {
        c(&|ui, app| {
            let propias: Vec<String> = app
                .playlists
                .iter()
                .filter(|p| p.origen == Origen::Propia)
                .map(|p| p.nombre.clone())
                .collect();
            let r = usize::try_from(indice)
                .ok()
                .and_then(|i| propias.get(i))
                .ok_or_else(|| Error::usuario(tr("elige la playlist de destino")))
                .and_then(|nombre| {
                    let mut nuevos = 0;
                    app.editar_propias(|p| {
                        nuevos = p.anadir(nombre, &[id.to_string()])?;
                        Ok(())
                    })?;
                    Ok(if nuevos == 0 {
                        trf("Ya estaba en «{}».", &[&nombre])
                    } else {
                        trf("Añadido a «{}».", &[&nombre])
                    })
                });
            app.pintar(ui);
            mostrar(ui, r);
        });
    });
    let c = con_ui;
    ui.on_quitar(move |id| {
        c(&|ui, app| {
            let r = app
                .vista_propia()
                .and_then(|nombre| app.editar_propias(|p| p.quitar(&nombre, &id)));
            ui.set_seleccion("".into());
            app.pintar(ui);
            mostrar(ui, r.map(|()| tr("Quitado de la playlist.").into()));
        });
    });
}

const SIN_FONDOS: &str = "No encuentro fondos de Wallpaper Engine en {}. Indica tu carpeta de Steam en ~/.config/wallux/config.toml (steam = \"…\").";

/// El fondo puesto y las playlists en marcha: si cambian, hay que repintar la lista.
fn que_suena(estado: &EstadoRotador) -> (Option<String>, Vec<String>) {
    (
        estado.fondo.as_ref().map(|f| f.id.clone()),
        estado.reproducciones().map(|r| r.nombre.clone()).collect(),
    )
}

/// Crea la ventana con sus datos y callbacks. El temporizador devuelto refresca el estado del
/// rotador; hay que mantenerlo vivo mientras la ventana esté abierta.
/// Transparencia guardada (compartida con el selector) y la opacidad que se puede mostrar.
fn pintar_apariencia(ui: &Ventana, rutas: &Rutas) {
    let apariencia = nucleo::selector::Preferencias::leer(&rutas.selector()).unwrap_or_default();
    ui.set_transparencia(i32::from(
        apariencia
            .transparencia
            .min(nucleo::selector::MAX_TRANSPARENCIA),
    ));
    ui.set_opacidad(opacidad_visible(&apariencia));
    perfiles::pintar(ui, rutas);
    reglas::pintar(ui, rutas);
}

/// Pantallas conocidas y etiquetas de la biblioteca, para los desplegables.
fn pintar_listas(ui: &Ventana, app: &mut App, rutas: &Rutas, shell: &Fabrica) {
    app.pantallas = plasma(rutas, shell)
        .escritorios()
        .map(|lista| {
            lista
                .iter()
                .filter(|e| e.pantalla >= 0)
                .map(|e| e.pantalla)
                .collect()
        })
        .unwrap_or_default();
    let mut nombres_pantallas: Vec<SharedString> = vec![tr("Todas las pantallas").into()];
    nombres_pantallas.extend(
        app.pantallas
            .iter()
            .map(|p| SharedString::from(trf("Pantalla {}", &[p]))),
    );
    ui.set_pantallas(ModelRc::new(VecModel::from(nombres_pantallas)));
    let mut etiquetas: Vec<SharedString> = vec![tr("Todas las etiquetas").into()];
    etiquetas.extend(
        app.biblioteca
            .etiquetas()
            .into_iter()
            .map(|(e, n)| SharedString::from(format!("{e} ({n})"))),
    );
    ui.set_etiquetas(ModelRc::new(VecModel::from(etiquetas)));
}

pub fn montar(opciones: Opciones) -> Result<(Ventana, slint::Timer), slint::PlatformError> {
    let Opciones {
        rutas,
        shell,
        miniaturas: con_miniaturas,
        sistema,
        atajos,
        bloqueo,
        colores,
    } = opciones;
    let ui = Ventana::new()?;
    idioma::aplicar_a_slint();
    let mut app = App::nueva(
        rutas.clone(),
        shell.clone(),
        sistema,
        atajos,
        bloqueo,
        colores,
    );
    app.generar_miniaturas = con_miniaturas;
    let aviso = app.recargar_playlists();
    app.consultar();
    if !app.rotador {
        let mut servicio = Servicio::nuevo(
            rutas.clone(),
            plasma(&rutas, &shell),
            Box::new(Xorshift::nuevo(1)),
        );
        if servicio.leer_fondo_puesto().is_ok() {
            app.estado = servicio.estado_actual(0);
        }
    }
    pintar_listas(&ui, &mut app, &rutas, &shell);
    ui.set_tarjetas(ModelRc::from(app.tarjetas.clone()));
    pintar_apariencia(&ui, &rutas);
    ui.set_estudio_efectos(estudio::nombres());
    app.pintar(&ui);
    if !bienvenida::vista(&rutas) {
        bienvenida::pintar(&ui, &app);
        ui.set_bienvenida(true);
    }
    if let Some(aviso) = aviso {
        mostrar(&ui, Err(Error::usuario(aviso)));
    } else if app.biblioteca.is_empty() {
        mostrar(
            &ui,
            Err(Error::usuario(trf(SIN_FONDOS, &[&rutas.steam.display()]))),
        );
    }
    let pendientes: Vec<(String, PathBuf)> = app
        .biblioteca
        .fondos()
        .iter()
        .filter_map(|f| f.vista_previa.clone().map(|p| (f.id.clone(), p)))
        .collect();
    APP.with(|a| *a.borrow_mut() = Some(app));
    conectar(&ui);
    if con_miniaturas {
        cargar_miniaturas(&ui, pendientes, rutas.miniaturas());
    }

    // Estado del rotador cada 2 s mientras la ventana está abierta (una petición por el socket),
    // y de paso si la biblioteca cambió (fondos nuevos o borrados, etiquetas).
    let temporizador = slint::Timer::default();
    let debil = ui.as_weak();
    let mut vigilante = vigilar::Vigilante::nuevo(&rutas);
    temporizador.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(2),
        move || {
            if let Some(ui) = debil.upgrade() {
                if vigilante.cambio() {
                    biblioteca_cambiada(&ui);
                }
                con_app(|app| {
                    let antes = que_suena(&app.estado);
                    if app.consultar() {
                        let ahora = que_suena(&app.estado);
                        if antes != ahora {
                            app.marcar_actual();
                            app.pintar(&ui);
                            return;
                        }
                    }
                    app.pintar_estado(&ui);
                });
            }
        },
    );
    Ok((ui, temporizador))
}
