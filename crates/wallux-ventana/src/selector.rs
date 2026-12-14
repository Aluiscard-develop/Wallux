//! Selector a pantalla completa (atajo de teclado): carrusel o rejilla de fondos para cambiar el
//! de la pantalla donde está el foco. Busca, filtra por tipo y favoritos, y ordena; lo que
//! recuerda entre usos está en `nucleo::selector`.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::mpsc;

use image::RgbaImage;
use nucleo::etiquetas::Etiquetas;
use nucleo::metadatos::{Familia, Forma as FormaFondo};
use nucleo::propias::{self, Propias};
use nucleo::protocolo::Peticion;
use nucleo::rutas::Rutas;
use nucleo::selector::{self as preferencias, Disposicion, Modo, Preferencias, Vista};
use nucleo::we::{self, Biblioteca, Fondo};
use nucleo::{Error, Resultado};
use slint::{
    ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};
use wallux::cliente;

use crate::abanico;
use crate::idioma::{self, tr, trf};
use crate::interfaz::{Carta, Etiqueta, Selector};
use crate::miniaturas::Forma;
use crate::vivo::{self, Vivo};
use crate::{Fabrica, atender_local, miniaturas, plasma};

/// Tarjetas a cada lado del centro que tienen imagen cargada en el carrusel (el .slint muestra 8).
const ALCANCE: usize = 9;
/// Tiempo quieto en una tarjeta antes de que empiece su vista previa animada.
/// Lo que tarda el abanico de Rebanadas en girar a la elegida, y cada cuánto se pinta.
const GIRO: std::time::Duration = std::time::Duration::from_millis(480);
const CUADRO: std::time::Duration = std::time::Duration::from_millis(16);
const ESPERA_VIVO: std::time::Duration = std::time::Duration::from_millis(350);
/// Lo que dura la animación al poner un fondo (`salida` en el .slint) antes de cerrar.
const DURA_PONER: std::time::Duration = std::time::Duration::from_millis(720);

/// Forma de las tarjetas de cada modo.
fn forma(modo: Modo) -> Forma {
    match modo {
        Modo::Carrusel => Forma::Inclinada,
        Modo::Rejilla => Forma::Cuadrada,
        Modo::Panal => Forma::Hexagono,
        Modo::Triangulos => Forma::Triangulo,
        Modo::Diamantes => Forma::Diamante,
        Modo::Profundidad
        | Modo::Abanico
        | Modo::Rueda
        | Modo::Pila
        | Modo::Rebanadas
        | Modo::Muro
        | Modo::Coleccion
        | Modo::Arena => Forma::Plana,
    }
}

/// Fecha de instalación de un fondo, para el orden «recién instalados».
fn instalado(fondo: &Fondo) -> Option<std::time::SystemTime> {
    std::fs::metadata(&fondo.carpeta)
        .and_then(|m| m.modified())
        .ok()
}

fn semilla() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| u64::from(d.subsec_nanos()) ^ d.as_secs())
}

pub struct OpcionesSelector {
    pub rutas: Rutas,
    pub shell: Fabrica,
    /// `None`: la pantalla donde está el foco (si no se puede saber, todas).
    pub pantalla: Option<i32>,
    pub miniaturas: bool,
    /// Esquema de color de Plasma, para la tecla T (las pruebas pasan un doble).
    pub colores: Rc<dyn kde::colores::Colores>,
}

/// Una lista que se puede recorrer con ↑ ↓: la biblioteca y cada playlist.
struct Lista {
    nombre: String,
    ids: Vec<String>,
}

/// Vista previa del centro: entera para el fondo y recortada en tarjeta inclinada.
struct Grande {
    fondo: Image,
    carta: Image,
}

/// Imagen de tarjeta que falta en caché, en la forma del modo en que se pidió.
struct Pedido {
    id: String,
    previa: PathBuf,
    forma: Forma,
}

/// Lo que hace cada fila de acciones del reverso de la tarjeta.
#[derive(Clone)]
enum AccionReverso {
    CopiarImagen,
    CopiarRuta,
    AbrirCarpeta,
    RegenerarMiniatura,
    /// Añadir a esta playlist propia.
    Anadir(String),
}

struct Estado {
    rutas: Rutas,
    shell: Fabrica,
    colores: Rc<dyn kde::colores::Colores>,
    biblioteca: Biblioteca,
    listas: Vec<Lista>,
    lista: usize,
    /// Los ids de la lista que pasan la vista (búsqueda, tipo, favoritos), en su orden.
    visibles: Vec<String>,
    vista: Vista,
    preferencias: Preferencias,
    /// Tarjetas a cada lado de la elegida con imagen cargada; depende del modo y del tamaño.
    alcance: usize,
    volteada: bool,
    actual: usize,
    pantalla: Option<i32>,
    cartas: Rc<VecModel<Carta>>,
    /// Imágenes de tarjeta cargadas (inclinadas en el carrusel, cuadradas en la rejilla): solo
    /// las cercanas a la elegida, para no tener cientos en memoria.
    imagenes: HashMap<String, Image>,
    /// Ya pedidas al hilo que genera las que faltan en caché.
    pedidas: HashSet<String>,
    generador: Option<mpsc::Sender<Pedido>>,
    grandes: HashMap<String, Grande>,
    /// Medidas de cada fondo para los órdenes y filtros que las usan; se leen y calculan la
    /// primera vez que hace falta.
    medidas: Option<crate::medidas::Medidas>,
    /// Carpetas de fondos para el filtro de carpeta (O), con su nombre.
    carpetas: Vec<(&'static str, PathBuf)>,
    /// Panel de etiquetas: lo escrito y las etiquetas que se muestran.
    texto_etiquetas: String,
    lista_etiquetas: Vec<String>,
    /// Acciones del reverso.
    acciones: Vec<AccionReverso>,
    /// Estantes del modo Colección: nombre y dónde empieza cada uno en `visibles`.
    estantes: Vec<(String, usize)>,
    /// Animación de entrada de la última vez (para que «al azar» no la repita).
    entrada: Option<usize>,
    /// Vista previa animada de la elegida, si hay; la espera antes de arrancarla, y un número
    /// que cambia con cada tarjeta para tirar los cuadros que llegan tarde.
    vivo: Option<Vivo>,
    espera: slint::Timer,
    /// Mira cada pocos segundos si la biblioteca cambió en disco.
    vigilancia: slint::Timer,
    turno: u64,
    ui: slint::Weak<Selector>,
    /// Modo Rebanadas: la elegida «en movimiento» (gira hacia `actual`), el reloj que mueve el
    /// abanico y los píxeles de las imágenes ya leídas (se pinta en `abanico.rs`).
    foco: f32,
    reloj_abanico: slint::Timer,
    pixeles: HashMap<String, SharedPixelBuffer<Rgba8Pixel>>,
    /// Giro en curso: desde dónde y cuándo empezó.
    giro: Option<(f32, std::time::Instant)>,
    /// Ángulos de cada píxel para los tamaños en uso (el de mientras gira y el de reposo).
    mapas: Vec<abanico::Mapa>,
}

thread_local! {
    static SELECTOR: RefCell<Option<Estado>> = const { RefCell::new(None) };
}

fn con_estado<R>(f: impl FnOnce(&mut Estado) -> R) -> Option<R> {
    SELECTOR.with(|e| e.borrow_mut().as_mut().map(f))
}

fn nombre_pantalla(pantalla: Option<i32>) -> String {
    pantalla.map_or_else(
        || tr("Todas las pantallas").to_owned(),
        |p| trf("Pantalla {}", &[&p]),
    )
}

/// Transparencia, insignias, disposición y teclas guardadas.
fn pintar_preferencias(ui: &Selector, preferencias: &Preferencias) {
    ui.set_opacidad(crate::opacidad_visible(preferencias));
    ui.set_insignias(!preferencias.sin_insignias);
    pintar_disposicion(ui, preferencias.disposicion);
    pintar_teclas(ui, &preferencias.teclas);
}

/// Las teclas configuradas; si alguna no es la de fábrica, también la ayuda.
fn pintar_teclas(ui: &Selector, cambios: &std::collections::BTreeMap<String, String>) {
    let en_uso = nucleo::teclas::en_uso(cambios);
    let texto = |c: char| SharedString::from(c.to_string());
    let minusculas: Vec<SharedString> = en_uso.iter().map(|&c| texto(c)).collect();
    let mayusculas: Vec<SharedString> = en_uso
        .iter()
        .map(|&c| texto(nucleo::teclas::mayuscula(c)))
        .collect();
    ui.set_teclas(ModelRc::new(VecModel::from(minusculas)));
    ui.set_teclas_mayus(ModelRc::new(VecModel::from(mayusculas)));
    if !cambios.is_empty() {
        ui.set_ayuda(ayuda_de_teclas(&en_uso).into());
    }
}

/// La ayuda de teclas con las teclas en uso.
pub(crate) fn ayuda_de_teclas(en_uso: &[char; 13]) -> String {
    let mut partes = vec![
        tr("Tab tipo").to_owned(),
        tr("Alt+← → orden").to_owned(),
        tr("Espacio detalles").to_owned(),
    ];
    for (accion, &tecla) in nucleo::teclas::Accion::TODAS.iter().zip(en_uso) {
        let (sola, con_mayus) = accion.descripcion();
        let grande = nucleo::teclas::mayuscula(tecla);
        partes.push(format!("{grande} {}", tr(sola)));
        if let Some(otra) = con_mayus {
            partes.push(trf("Mayús+{} {}", &[&grande, &tr(otra)]));
        }
    }
    let mut texto = tr(
        "← → ↑ ↓ elegir   ·   Ctrl+↑ ↓ lista   ·   Enter: esta pantalla   ·   Mayús+Enter: todas   ·   Esc: cerrar",
    )
    .to_owned();
    for fila in partes.chunks(7) {
        texto.push('\n');
        texto.push_str(&fila.join("   ·   "));
    }
    texto
}

fn pintar_disposicion(ui: &Selector, d: Disposicion) {
    let d = d.acotada();
    ui.set_tamano(f32::from(d.tamano) / 100.0);
    ui.set_altura(f32::from(d.altura) / 100.0);
    ui.set_barra_abajo(d.barra_abajo);
    ui.set_sin_ayuda(d.sin_ayuda);
}

fn leer_disposicion(ui: &Selector) -> Disposicion {
    // Ya acotados a 0,25–1,4 en el selector: caben en u8.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let por_ciento = |v: f32| (v * 100.0).round().clamp(0.0, 255.0) as u8;
    Disposicion {
        tamano: por_ciento(ui.get_tamano()),
        altura: por_ciento(ui.get_altura()),
        barra_abajo: ui.get_barra_abajo(),
        sin_ayuda: ui.get_sin_ayuda(),
    }
    .acotada()
}

fn buffer(rgba: &RgbaImage) -> SharedPixelBuffer<Rgba8Pixel> {
    SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba.as_raw(), rgba.width(), rgba.height())
}

fn imagen(rgba: &RgbaImage) -> Image {
    Image::from_rgba8(buffer(rgba))
}

/// Vista previa del centro (primer fotograma): entera para el fondo y en tarjeta inclinada.
fn grande(ruta: &PathBuf) -> Option<Grande> {
    let original = image::open(ruta).ok()?;
    let carta = imagen(&miniaturas::inclinar(&original, miniaturas::GRANDE));
    Some(Grande {
        fondo: imagen(&original.to_rgba8()),
        carta,
    })
}

impl Estado {
    fn ids(&self) -> &[String] {
        &self.visibles
    }

    fn modo(&self) -> Modo {
        self.preferencias.modo
    }

    /// Lo organizado con L (tamaño, altura, barra y ayuda) se guarda al salir de organizar.
    fn guardar_disposicion(&mut self, ui: &Selector) {
        self.preferencias.disposicion = leer_disposicion(ui);
        self.guardar_preferencias(ui);
    }

    fn guardar_preferencias(&self, ui: &Selector) {
        if let Err(error) = self.preferencias.guardar(&self.rutas.selector()) {
            ui.set_mensaje(error.to_string().into());
        }
    }

    fn previa(&self, id: &str) -> Option<PathBuf> {
        self.biblioteca.por_id(id)?.vista_previa.clone()
    }

    fn carta(&self, indice: usize, id: &str) -> Option<Carta> {
        let f = self.biblioteca.por_id(id)?;
        let grupo = self
            .estantes
            .iter()
            .rposition(|&(_, inicio)| inicio <= indice)
            .unwrap_or(0);
        let inicio = self.estantes.get(grupo).map_or(0, |&(_, i)| i);
        Some(Carta {
            grupo: i32::try_from(grupo).unwrap_or(0),
            en_grupo: i32::try_from(indice - inicio).unwrap_or(0),
            id: id.into(),
            titulo: f.titulo.as_str().into(),
            tipo: tr(f.tipo.nombre()).into(),
            insignia: insignia(f).into(),
            favorito: self.preferencias.es_favorito(id),
            miniatura: self.imagenes.get(id).cloned().unwrap_or_default(),
        })
    }

    fn pintar_lista(&self, ui: &Selector) {
        let cartas: Vec<Carta> = self
            .ids()
            .iter()
            .enumerate()
            .filter_map(|(i, id)| self.carta(i, id))
            .collect();
        self.cartas.set_vec(cartas);
        let grupos: Vec<slint::SharedString> = self
            .estantes
            .iter()
            .map(|(nombre, _)| {
                if nombre.is_empty() {
                    tr("Sin etiqueta").into()
                } else {
                    nombre.as_str().into()
                }
            })
            .collect();
        ui.set_grupos(ModelRc::new(VecModel::from(grupos)));
        ui.set_curva(i32::try_from(self.preferencias.curva.indice()).unwrap_or(0));
        ui.set_lista(self.listas[self.lista].nombre.as_str().into());
        ui.set_modo(i32::try_from(self.modo().indice()).unwrap_or(0));
        let tipo = tr(self.vista.tipo.map_or("todos", |t| t.nombre()));
        let mut filtros = trf(
            "{}  ·  Tipo: {}  ·  Orden: {}",
            &[
                &tr(self.modo().nombre()),
                &tipo,
                &tr(self.vista.orden.nombre()),
            ],
        );
        if self.vista.solo_favoritos {
            filtros.push_str(tr("  ·  ★ solo favoritos"));
        }
        if let Some(forma) = self.vista.forma {
            filtros.push_str(&trf("  ·  Forma: {}", &[&tr(nombre_forma(forma))]));
        }
        if let Some(familia) = self.vista.familia {
            filtros.push_str(&trf("  ·  Color: {}", &[&tr(familia.nombre())]));
        }
        if let Some(carpeta) = &self.vista.carpeta
            && let Some((nombre, _)) = self.carpetas.iter().find(|(_, c)| c == carpeta)
        {
            filtros.push_str(&trf("  ·  Carpeta: {}", &[&tr(nombre)]));
        }
        if let Some(perfil) = &self.vista.perfil {
            filtros.push_str(&trf("  ·  Perfil: {}", &[&perfil.nombre]));
        }
        if !self.vista.etiquetas.is_empty() {
            let union = if self.vista.todas_las_etiquetas {
                " + "
            } else {
                " | "
            };
            filtros.push_str(&trf(
                "  ·  Etiquetas: {}",
                &[&self.vista.etiquetas.join(union)],
            ));
        }
        ui.set_filtros(filtros.into());
        self.pintar_actual(ui);
    }

    /// Texto del reverso de la tarjeta elegida.
    fn detalles(&self) -> String {
        let Some(f) = self
            .ids()
            .get(self.actual)
            .and_then(|id| self.biblioteca.por_id(id))
        else {
            return String::new();
        };
        let procedencia = match nucleo::desinstalar::procedencia(&self.rutas, f) {
            nucleo::desinstalar::Procedencia::Workshop => "Steam Workshop",
            nucleo::desinstalar::Procedencia::Propio => tr("Proyecto propio"),
            nucleo::desinstalar::Procedencia::Incluido => tr("Incluido con Wallpaper Engine"),
        };
        let etiquetas = if f.etiquetas.is_empty() {
            tr("sin etiquetas").to_owned()
        } else {
            f.etiquetas.join(", ")
        };
        let favorito = if self.preferencias.es_favorito(&f.id) {
            tr("\n★ Favorito")
        } else {
            ""
        };
        let mut texto = trf(
            "Tipo: {}\nEtiquetas: {}\nOrigen: {}\nId: {}\nCarpeta: {}",
            &[
                &tr(f.tipo.nombre()),
                &etiquetas,
                &procedencia,
                &f.id,
                &f.carpeta.display(),
            ],
        );
        let m = self
            .medidas
            .as_ref()
            .and_then(|m| m.de(&f.id))
            .unwrap_or_else(|| crate::medidas::medir(f));
        if m.ancho > 0 {
            texto.push_str(&trf("\nResolución: {}×{}", &[&m.ancho, &m.alto]));
        }
        if m.bytes > 0 {
            texto.push_str(&trf("\nTamaño: {}", &[&peso(m.bytes)]));
        }
        if let Some(ms) = m.duracion_ms {
            texto.push_str(&trf("\nDuración: {}", &[&duracion(ms)]));
        }
        if let Some(fecha) = instalado(f).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        {
            texto.push_str(&trf("\nModificado: {}", &[&fecha_legible(fecha.as_secs())]));
        }
        let veces = self.preferencias.veces(&f.id);
        texto.push_str(&trf("\nPuesto desde Wallux: {} veces", &[&veces]));
        texto.push_str(favorito);
        texto
    }

    fn pintar_actual(&self, ui: &Selector) {
        ui.set_actual(i32::try_from(self.actual).unwrap_or(0));
        ui.set_volteada(self.volteada);
        ui.set_detalles(if self.volteada {
            self.detalles().into()
        } else {
            "".into()
        });
        let textos: Vec<slint::SharedString> = if self.volteada {
            self.acciones
                .iter()
                .map(|a| Self::texto_accion(a).into())
                .collect()
        } else {
            Vec::new()
        };
        ui.set_acciones(ModelRc::new(VecModel::from(textos)));
        let g = self
            .ids()
            .get(self.actual)
            .and_then(|id| self.grandes.get(id));
        ui.set_fondo(g.map(|g| g.fondo.clone()).unwrap_or_default());
        ui.set_carta_grande(g.map(|g| g.carta.clone()).unwrap_or_default());
    }

    fn rango(&self) -> std::ops::Range<usize> {
        let desde = self.actual.saturating_sub(self.alcance);
        let hasta = (self.actual + self.alcance + 1).min(self.ids().len());
        desde..hasta
    }

    fn cerca(&self, id: &str) -> Option<usize> {
        self.rango().find(|&i| self.ids()[i] == id)
    }

    fn poner_imagen(&mut self, fila: usize, id: String, img: Image) {
        if let Some(mut c) = self.cartas.row_data(fila) {
            c.miniatura = img.clone();
            self.cartas.set_row_data(fila, c);
        }
        self.pixeles.remove(&id);
        self.imagenes.insert(id, img);
        self.pedir_abanico();
    }

    /// Píxeles de una imagen de Slint, leídos una vez.
    fn pixeles_de(&mut self, clave: &str, img: &Image) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
        if let Some(p) = self.pixeles.get(clave) {
            return Some(p.clone());
        }
        let p = img.to_rgba8()?;
        self.pixeles.insert(clave.to_owned(), p.clone());
        Some(p)
    }

    /// Pinta el abanico del modo Rebanadas con la elegida en `foco`. `rapido`: a media
    /// resolución, para los cuadros mientras gira.
    fn pintar_abanico(&mut self, ui: &Selector, rapido: bool) {
        if self.modo() != Modo::Rebanadas {
            return;
        }
        let tam = ui.window().size();
        if tam.width == 0 || tam.height == 0 {
            return;
        }
        // Hasta 1920 de ancho; mientras gira, la mitad (cada cuadro se pinta en la CPU).
        let tope = if rapido { 960 } else { 1920 };
        let factor = (f64::from(tope) / f64::from(tam.width)).min(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // ≤ tamaño de pantalla
        let (ancho, alto) = (
            (f64::from(tam.width) * factor).round().max(1.0) as u32,
            (f64::from(tam.height) * factor).round().max(1.0) as u32,
        );
        let total = self.ids().len();
        let rango = self.rango();
        let mut fuentes: HashMap<usize, SharedPixelBuffer<Rgba8Pixel>> = HashMap::new();
        for i in rango {
            let id = self.ids()[i].clone();
            let grande = (i == self.actual)
                .then(|| self.grandes.get(&id).map(|g| g.fondo.clone()))
                .flatten();
            let p = match grande {
                Some(g) => self.pixeles_de(&format!("{id}#grande"), &g),
                None => match self.imagenes.get(&id).cloned() {
                    Some(img) => self.pixeles_de(&id, &img),
                    None => None,
                },
            };
            if let Some(p) = p {
                fuentes.insert(i, p);
            }
        }
        // Que la caché no crezca: solo lo que se ve.
        if self.pixeles.len() > 64 {
            self.pixeles.clear();
        }
        let mapa = if let Some(k) = self.mapas.iter().position(|m| m.tamano() == (ancho, alto)) {
            k
        } else {
            if self.mapas.len() >= 2 {
                self.mapas.remove(0);
            }
            self.mapas.push(abanico::Mapa::nuevo(ancho, alto));
            self.mapas.len() - 1
        };
        let buffer = abanico::pintar(&self.mapas[mapa], self.foco, self.actual, total, |i| {
            fuentes.get(&i)
        });
        ui.set_abanico(Image::from_rgba8(buffer));
        // El círculo dice qué fondo ocupa la cuña grande ahora, también a medio giro.
        #[allow(clippy::cast_possible_truncation)] // índice de tarjeta
        ui.set_numero_abanico(self.foco.round() as i32);
    }

    /// Repinta el abanico dentro de un momento (juntando las imágenes que llegan seguidas).
    fn pedir_abanico(&mut self) {
        if self.modo() != Modo::Rebanadas || self.reloj_abanico.running() {
            return;
        }
        let ui = self.ui.clone();
        self.reloj_abanico.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(30),
            move || {
                if let Some(ui) = ui.upgrade() {
                    con_estado(|e| e.pintar_abanico(&ui, false));
                }
            },
        );
    }

    /// Gira el abanico hasta la elegida: en `GIRO`, acelerando y frenando, sin importar cuántas
    /// tarjetas salte. Si se pulsa otra vez a medio giro, sigue desde donde va.
    fn girar_abanico(&mut self, ui: &Selector) {
        if self.modo() != Modo::Rebanadas {
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let objetivo = self.actual as f32;
        if (self.foco - objetivo).abs() < 0.001 || !self.miniaturas() {
            self.foco = objetivo;
            self.giro = None;
            self.reloj_abanico.stop();
            self.pintar_abanico(ui, false);
            return;
        }
        self.giro = Some((self.foco, std::time::Instant::now()));
        if self.reloj_abanico.running() && self.reloj_abanico.interval() == CUADRO {
            return;
        }
        let debil = ui.as_weak();
        self.reloj_abanico
            .start(slint::TimerMode::Repeated, CUADRO, move || {
                let Some(ui) = debil.upgrade() else { return };
                con_estado(|e| e.paso_de_giro(&ui));
            });
    }

    fn paso_de_giro(&mut self, ui: &Selector) {
        let Some((desde, inicio)) = self.giro else {
            self.reloj_abanico.stop();
            return;
        };
        #[allow(clippy::cast_precision_loss)]
        let objetivo = self.actual as f32;
        let t = (inicio.elapsed().as_secs_f32() / GIRO.as_secs_f32()).min(1.0);
        // Acelera y frena (cúbica de entrada y salida).
        let suave = if t < 0.5 {
            4.0 * t * t * t
        } else {
            1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
        };
        self.foco = desde + (objetivo - desde) * suave;
        if t >= 1.0 {
            self.giro = None;
            self.reloj_abanico.stop();
            self.pintar_abanico(ui, false);
        } else {
            self.pintar_abanico(ui, true);
        }
    }

    /// Clic en el abanico (en proporción del ancho y el alto): va a la cuña que tocó.
    fn tocar_abanico(&mut self, ui: &Selector, fx: f32, fy: f32) {
        let tam = ui.window().size();
        #[allow(clippy::cast_precision_loss)]
        let (ancho, alto) = (tam.width as f32, tam.height as f32);
        let punto = (fx * ancho, fy * alto);
        let Some(grados) = abanico::angulo(punto, abanico::centro(ancho, alto)) else {
            return;
        };
        let abierta = abanico::abierta(ancho, alto);
        if let Some(i) = abanico::tarjeta_en(grados, self.foco, self.ids().len(), abierta) {
            self.ir_a(ui, i);
        }
    }

    /// Cuántas tarjetas a cada lado se cargan: en la rejilla, las de las filas a la vista y una
    /// fila más por arriba y por abajo.
    fn medir(&mut self, ui: &Selector) {
        self.alcance = if self.modo().es_cuadricula() {
            let columnas = usize::try_from(ui.get_columnas().max(1)).unwrap_or(1);
            let filas = usize::try_from(ui.get_filas().max(1)).unwrap_or(1);
            columnas * (filas + 1)
        } else {
            ALCANCE
        };
    }

    /// Imagen de la tarjeta elegida y de las cercanas: de la caché si están, si no se piden al
    /// hilo generador. Se sueltan las que se alejaron.
    fn precargar(&mut self) {
        let cercanas: Vec<String> = self.ids()[self.rango()].to_vec();
        let desde = self.rango().start;

        let lejanas: Vec<String> = self
            .imagenes
            .keys()
            .filter(|id| !cercanas.contains(id))
            .cloned()
            .collect();
        for id in lejanas {
            self.imagenes.remove(&id);
            if let Some(fila) = self.ids().iter().position(|i| *i == id)
                && let Some(mut c) = self.cartas.row_data(fila)
            {
                c.miniatura = Image::default();
                self.cartas.set_row_data(fila, c);
            }
        }

        let forma = forma(self.modo());
        let cache = forma.cache(&self.rutas.miniaturas());
        for (fila, id) in (desde..).zip(cercanas) {
            if self.imagenes.contains_key(&id) {
                continue;
            }
            let Some(previa) = self.previa(&id) else {
                continue;
            };
            if let Some(rgba) = miniaturas::en_cache(&cache, &id, &previa) {
                self.poner_imagen(fila, id, imagen(&rgba));
            } else if let Some(generador) = &self.generador
                && self.pedidas.insert(id.clone())
            {
                let _ = generador.send(Pedido { id, previa, forma });
            }
        }

        if let Some(id) = self.ids().get(self.actual).cloned()
            && !self.grandes.contains_key(&id)
            && let Some(g) = self.previa(&id).as_ref().and_then(grande)
        {
            // Cada una ocupa hasta 4 MB: se guardan solo las últimas vistas.
            if self.grandes.len() >= 6 {
                self.grandes.clear();
            }
            self.grandes.insert(id, g);
        }
    }

    fn mover(&mut self, ui: &Selector, paso: i32) {
        let total = self.ids().len();
        if total == 0 {
            return;
        }
        let nuevo = i64::try_from(self.actual).unwrap_or(0) + i64::from(paso);
        self.ir_a(
            ui,
            usize::try_from(nuevo.clamp(0, i64::try_from(total - 1).unwrap_or(0))).unwrap_or(0),
        );
    }

    fn ir_a(&mut self, ui: &Selector, indice: usize) {
        self.actual = indice;
        self.volteada = false;
        self.medir(ui);
        self.precargar();
        self.pintar_actual(ui);
        self.preparar_vivo(ui);
        self.girar_abanico(ui);
    }

    /// La ventana ya tiene su tamaño (o cambió): en la rejilla y el panal caben otras tantas.
    fn remedir(&mut self, ui: &Selector) {
        self.medir(ui);
        self.precargar();
        self.pedir_abanico();
    }

    /// Para la vista previa animada de la anterior y, si la elegida se queda un rato, arranca la
    /// suya.
    fn preparar_vivo(&mut self, ui: &Selector) {
        self.vivo = None;
        self.turno += 1;
        ui.set_hay_vivo(false);
        self.espera.stop();
        // En Rebanadas el abanico (pintado en Rust) tapa casi todo el fondo: animarlo solo
        // gastaría CPU (el renderizador por software repinta la pantalla entera en cada cuadro).
        if self.modo() == Modo::Rebanadas {
            return;
        }
        let Some(fuente) = self
            .ids()
            .get(self.actual)
            .and_then(|id| self.biblioteca.por_id(id))
            .and_then(vivo::Fuente::de)
        else {
            return;
        };
        if !self.miniaturas() {
            return;
        }
        let turno = self.turno;
        self.espera
            .start(slint::TimerMode::SingleShot, ESPERA_VIVO, move || {
                con_estado(|e| e.arrancar_vivo(fuente.clone(), turno));
            });
    }

    /// Con las miniaturas apagadas (pruebas) tampoco hay vista previa animada.
    fn miniaturas(&self) -> bool {
        self.generador.is_some()
    }

    fn arrancar_vivo(&mut self, fuente: vivo::Fuente, turno: u64) {
        if turno != self.turno {
            return;
        }
        let inclinar = self.modo() == Modo::Carrusel;
        let debil = self.ui.clone();
        // Si la interfaz no ha pintado el cuadro anterior se salta este, en vez de acumularlos.
        let en_camino = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.vivo = vivo::arrancar(fuente, move |cuadro| {
            use std::sync::atomic::Ordering;
            if en_camino.swap(true, Ordering::AcqRel) {
                return true;
            }
            let carta = inclinar.then(|| {
                let mut c = cuadro.clone();
                miniaturas::recortar_inclinada(&mut c);
                buffer(&c)
            });
            let plano = buffer(&cuadro);
            let listo = en_camino.clone();
            let debil = debil.clone();
            slint::invoke_from_event_loop(move || {
                listo.store(false, Ordering::Release);
                let vigente = con_estado(|e| e.turno == turno).unwrap_or(false);
                if let (true, Some(ui)) = (vigente, debil.upgrade()) {
                    let plano = Image::from_rgba8(plano);
                    ui.set_vivo_carta(carta.map_or_else(|| plano.clone(), Image::from_rgba8));
                    ui.set_vivo(plano);
                    ui.set_hay_vivo(true);
                }
            })
            .is_ok()
        });
    }

    /// Vuelve a calcular qué fondos se ven, quedándose en el elegido si sigue a la vista.
    fn recalcular(&mut self, ui: &Selector) {
        let elegido = self.ids().get(self.actual).cloned();
        self.visibles = visibles(
            &self.vista,
            &self.listas[self.lista].ids,
            &self.biblioteca,
            &self.preferencias,
            &mut self.medidas,
            &self.rutas,
        );
        self.agrupar();
        self.actual = elegido
            .as_ref()
            .and_then(|id| self.visibles.iter().position(|v| v == id))
            .unwrap_or(0);
        self.volteada = false;
        self.pintar_lista(ui);
        self.medir(ui);
        self.precargar();
        self.pintar_actual(ui);
        // Si la elegida sigue siendo la misma (p. ej. la biblioteca cambió por otro lado), su
        // vista previa sigue: no se relanza ffmpeg.
        let sigue = elegido.as_ref() == self.ids().get(self.actual)
            && (self.vivo.is_some() || self.espera.running())
            && self.modo() != Modo::Rebanadas;
        if !sigue {
            self.preparar_vivo(ui);
        }
        #[allow(clippy::cast_precision_loss)]
        let foco = self.actual as f32;
        self.foco = foco;
        self.pintar_abanico(ui, false);
    }

    /// En el modo Colección ordena los visibles por estantes; en los demás no hay estantes.
    fn agrupar(&mut self) {
        if self.modo() == Modo::Coleccion {
            let (ids, estantes) = preferencias::agrupar(&self.visibles, &self.biblioteca);
            self.visibles = ids;
            self.estantes = estantes;
        } else {
            self.estantes.clear();
        }
    }

    /// Como `agrupar`, sin perder el fondo elegido.
    fn agrupar_quedandose(&mut self) {
        let elegido = self.visibles.get(self.actual).cloned();
        self.agrupar();
        self.actual = elegido
            .and_then(|id| self.visibles.iter().position(|v| *v == id))
            .unwrap_or(0);
    }

    /// Salta al primer fondo del estante anterior o siguiente (modo Colección); en los demás
    /// modos, cambia de lista.
    fn mover_grupo(&mut self, ui: &Selector, paso: i32) {
        if self.estantes.is_empty() {
            self.cambiar_lista(ui, paso);
            return;
        }
        let actual = self
            .estantes
            .iter()
            .rposition(|&(_, inicio)| inicio <= self.actual)
            .unwrap_or(0);
        let ultimo = self.estantes.len() - 1;
        let destino = usize::try_from(
            (i64::try_from(actual).unwrap_or(0) + i64::from(paso))
                .clamp(0, i64::try_from(ultimo).unwrap_or(0)),
        )
        .unwrap_or(0);
        let inicio = self.estantes[destino].1;
        self.ir_a(ui, inicio);
    }

    fn cambiar_curva(&mut self, ui: &Selector, paso: i32) {
        self.preferencias.curva = self.preferencias.curva.mover(paso);
        self.guardar_preferencias(ui);
        ui.set_curva(i32::try_from(self.preferencias.curva.indice()).unwrap_or(0));
        ui.set_mensaje(
            trf(
                "Curva de la cuadrícula: {}",
                &[&tr(self.preferencias.curva.nombre())],
            )
            .into(),
        );
    }

    /// Repite la animación de entrada de las tarjetas con el estilo que toque.
    fn entrar(&mut self, ui: &Selector) {
        let estilo = self.preferencias.entrada.elegir(self.entrada, semilla());
        self.entrada = Some(estilo);
        ui.set_estilo_entrada(i32::try_from(estilo).unwrap_or(0));
        ui.invoke_entrar();
    }

    fn cambiar_entrada(&mut self, ui: &Selector, paso: i32) {
        self.preferencias.entrada = self.preferencias.entrada.mover(paso);
        self.guardar_preferencias(ui);
        ui.set_mensaje(
            trf(
                "Animación al abrir: {}",
                &[&tr(self.preferencias.entrada.nombre())],
            )
            .into(),
        );
        self.entrar(ui);
    }

    fn cambiar_al_poner(&mut self, ui: &Selector, paso: i32) {
        self.preferencias.al_poner = self.preferencias.al_poner.mover(paso);
        self.guardar_preferencias(ui);
        ui.set_mensaje(
            trf(
                "Animación al poner: {}",
                &[&tr(self.preferencias.al_poner.nombre())],
            )
            .into(),
        );
    }

    fn cambiar_lista(&mut self, ui: &Selector, paso: i32) {
        let n = i32::try_from(self.listas.len()).unwrap_or(1);
        let i = (i32::try_from(self.lista).unwrap_or(0) + paso).rem_euclid(n);
        self.lista = usize::try_from(i).unwrap_or(0);
        self.visibles.clear();
        self.recalcular(ui);
        self.entrar(ui);
    }

    fn azar(&mut self, ui: &Selector) {
        let i = preferencias::otro_al_azar(self.ids().len(), self.actual, semilla());
        self.ir_a(ui, i);
    }

    fn favorito(&mut self, ui: &Selector) {
        let Some(id) = self.ids().get(self.actual).cloned() else {
            return;
        };
        let marcado = self.preferencias.alternar_favorito(&id);
        self.guardar_preferencias(ui);
        if self.vista.solo_favoritos && !marcado {
            self.recalcular(ui);
            return;
        }
        if let Some(mut c) = self.cartas.row_data(self.actual) {
            c.favorito = marcado;
            self.cartas.set_row_data(self.actual, c);
        }
        self.pintar_actual(ui);
    }

    fn solo_favoritos(&mut self, ui: &Selector) {
        self.vista.solo_favoritos = !self.vista.solo_favoritos;
        self.recalcular(ui);
    }

    fn cambiar_tipo(&mut self, ui: &Selector, paso: i32) {
        self.vista.tipo = preferencias::mover_tipo(self.vista.tipo, paso);
        self.recalcular(ui);
    }

    fn cambiar_orden(&mut self, ui: &Selector, paso: i32) {
        self.vista.orden = self.vista.orden.mover(paso);
        self.preferencias.orden = self.vista.orden;
        self.guardar_preferencias(ui);
        self.recalcular(ui);
    }

    fn cambiar_modo(&mut self, ui: &Selector, paso: i32) {
        self.preferencias.modo = self.modo().mover(paso);
        self.guardar_preferencias(ui);
        // Las imágenes cargadas son de otra forma.
        self.imagenes.clear();
        self.pedidas.clear();
        self.recalcular(ui);
        self.entrar(ui);
    }

    fn voltear(&mut self, ui: &Selector) {
        self.volteada = !self.volteada && !self.ids().is_empty();
        if self.volteada {
            self.acciones = acciones(&self.rutas);
            ui.set_accion(0);
        }
        self.pintar_actual(ui);
    }

    fn texto_accion(accion: &AccionReverso) -> String {
        match accion {
            AccionReverso::CopiarImagen => tr("Copiar imagen").into(),
            AccionReverso::CopiarRuta => tr("Copiar ruta").into(),
            AccionReverso::AbrirCarpeta => tr("Abrir la carpeta").into(),
            AccionReverso::RegenerarMiniatura => tr("Regenerar miniatura").into(),
            AccionReverso::Anadir(nombre) => trf("Añadir a «{}»", &[nombre]),
        }
    }

    fn accionar(&mut self, ui: &Selector, indice: i32) {
        let Some(accion) = usize::try_from(indice)
            .ok()
            .and_then(|i| self.acciones.get(i))
            .cloned()
        else {
            return;
        };
        let Some(f) = self
            .ids()
            .get(self.actual)
            .and_then(|id| self.biblioteca.por_id(id))
            .cloned()
        else {
            return;
        };
        let resultado: Resultado<String> = match accion {
            AccionReverso::CopiarImagen => match &f.vista_previa {
                Some(previa) => {
                    crate::escritorio::copiar_imagen(previa).map(|()| tr("Imagen copiada").into())
                }
                None => Err(Error::usuario(tr("este fondo no tiene vista previa"))),
            },
            AccionReverso::CopiarRuta => {
                crate::escritorio::copiar_texto(&f.ruta_archivo().to_string_lossy())
                    .map(|()| tr("Ruta copiada").into())
            }
            AccionReverso::AbrirCarpeta => {
                crate::escritorio::abrir_carpeta(&f.carpeta).map(|()| String::new())
            }
            AccionReverso::RegenerarMiniatura => {
                miniaturas::olvidar(&self.rutas.miniaturas(), &f.id);
                if let Some(m) = &mut self.medidas {
                    m.olvidar(&f.id);
                }
                self.imagenes.remove(&f.id);
                self.grandes.remove(&f.id);
                self.precargar();
                Ok(tr("Miniatura regenerada").into())
            }
            AccionReverso::Anadir(nombre) => {
                let ruta = self.rutas.playlists_propias();
                Propias::leer(&ruta)
                    .and_then(|mut p| {
                        let n = p.anadir(&nombre, std::slice::from_ref(&f.id))?;
                        p.guardar(&ruta)?;
                        Ok(n)
                    })
                    .map(|n| {
                        if n == 0 {
                            trf("Ya estaba en «{}»", &[&nombre])
                        } else {
                            trf("Añadido a «{}»", &[&nombre])
                        }
                    })
            }
        };
        match resultado {
            Ok(mensaje) => ui.set_mensaje(mensaje.into()),
            Err(error) => ui.set_mensaje(error.to_string().into()),
        }
    }

    fn cambiar_forma(&mut self, ui: &Selector, paso: i32) {
        const FORMAS: [Option<FormaFondo>; 4] = [
            None,
            Some(FormaFondo::Ancha),
            Some(FormaFondo::Alta),
            Some(FormaFondo::Cuadrada),
        ];
        self.vista.forma = rotar(&FORMAS, &self.vista.forma, paso);
        self.recalcular(ui);
    }

    fn cambiar_color(&mut self, ui: &Selector, paso: i32) {
        self.vista.familia = Familia::mover(self.vista.familia, paso);
        self.recalcular(ui);
    }

    fn cambiar_carpeta(&mut self, ui: &Selector, paso: i32) {
        let opciones: Vec<Option<PathBuf>> = std::iter::once(None)
            .chain(self.carpetas.iter().map(|(_, c)| Some(c.clone())))
            .collect();
        self.vista.carpeta = rotar(&opciones, &self.vista.carpeta, paso);
        self.recalcular(ui);
    }

    fn cambiar_perfil(&mut self, ui: &Selector, paso: i32) {
        if self.preferencias.perfiles.is_empty() {
            ui.set_mensaje(tr("No hay perfiles: créalos en la ventana, sección Ajustes").into());
            return;
        }
        self.preferencias.cambiar_perfil(paso);
        self.vista.perfil = self.preferencias.perfil().cloned();
        self.guardar_preferencias(ui);
        self.recalcular(ui);
    }

    /// Abre el panel de etiquetas con todas las de la biblioteca.
    fn abrir_etiquetas(&mut self, ui: &Selector) {
        self.texto_etiquetas.clear();
        ui.set_etiqueta_actual(0);
        self.pintar_etiquetas(ui);
    }

    fn filtrar_etiquetas(&mut self, ui: &Selector, texto: &str) {
        texto.clone_into(&mut self.texto_etiquetas);
        ui.set_etiqueta_actual(0);
        self.pintar_etiquetas(ui);
    }

    fn pintar_etiquetas(&mut self, ui: &Selector) {
        let buscado = nucleo::filtro::normalizar(self.texto_etiquetas.trim());
        let propias = Etiquetas::leer(&self.rutas.etiquetas()).unwrap_or_default();
        let elegido = self.ids().get(self.actual).cloned().unwrap_or_default();
        let normal = |e: &str| nucleo::filtro::normalizar(e);
        let lista: Vec<(String, usize)> = self
            .biblioteca
            .etiquetas()
            .into_iter()
            .filter(|(e, _)| normal(e).contains(&buscado))
            .collect();
        self.lista_etiquetas = lista.iter().map(|(e, _)| e.clone()).collect();
        let filas: Vec<Etiqueta> = lista
            .into_iter()
            .map(|(nombre, cuenta)| Etiqueta {
                elegida: self
                    .vista
                    .etiquetas
                    .iter()
                    .any(|v| normal(v) == normal(&nombre)),
                propia: propias.de(&elegido).any(|p| normal(p) == normal(&nombre)),
                cuenta: i32::try_from(cuenta).unwrap_or(i32::MAX),
                nombre: nombre.into(),
            })
            .collect();
        ui.set_etiquetas(ModelRc::new(VecModel::from(filas)));
        ui.set_todas_etiquetas(self.vista.todas_las_etiquetas);
    }

    fn alternar_etiqueta(&mut self, ui: &Selector, indice: i32) {
        let Some(nombre) = usize::try_from(indice)
            .ok()
            .and_then(|i| self.lista_etiquetas.get(i))
            .cloned()
        else {
            return;
        };
        let normal = nucleo::filtro::normalizar(&nombre);
        let antes = self.vista.etiquetas.len();
        self.vista
            .etiquetas
            .retain(|e| nucleo::filtro::normalizar(e) != normal);
        if antes == self.vista.etiquetas.len() {
            self.vista.etiquetas.push(nombre);
        }
        self.recalcular(ui);
        self.pintar_etiquetas(ui);
    }

    fn cambiar_coincidencia(&mut self, ui: &Selector) {
        self.vista.todas_las_etiquetas = !self.vista.todas_las_etiquetas;
        self.recalcular(ui);
        self.pintar_etiquetas(ui);
    }

    /// Añade una etiqueta propia al elegido o a todos los de la vista.
    fn anadir_etiqueta(&mut self, ui: &Selector, texto: &str, todos: bool) {
        let ids: Vec<String> = if todos {
            self.ids().to_vec()
        } else {
            self.ids().get(self.actual).cloned().into_iter().collect()
        };
        if ids.is_empty() {
            return;
        }
        let ruta = self.rutas.etiquetas();
        let resultado = Etiquetas::leer(&ruta).and_then(|mut e| {
            if e.anadir(ids.iter().map(String::as_str), texto) {
                e.guardar(&ruta)?;
            }
            Ok(())
        });
        match resultado {
            Ok(()) => {
                ui.set_mensaje(
                    trf(
                        "Etiqueta «{}» añadida a {} fondo(s)",
                        &[&texto.trim(), &ids.len()],
                    )
                    .into(),
                );
                self.recargar_biblioteca(ui);
            }
            Err(error) => ui.set_mensaje(error.to_string().into()),
        }
        self.texto_etiquetas.clear();
        self.pintar_etiquetas(ui);
    }

    fn quitar_etiqueta(&mut self, ui: &Selector, indice: i32) {
        let (Some(nombre), Some(id)) = (
            usize::try_from(indice)
                .ok()
                .and_then(|i| self.lista_etiquetas.get(i))
                .cloned(),
            self.ids().get(self.actual).cloned(),
        ) else {
            return;
        };
        let ruta = self.rutas.etiquetas();
        let resultado = Etiquetas::leer(&ruta).and_then(|mut e| {
            let cambio = e.quitar(&id, &nombre);
            if cambio {
                e.guardar(&ruta)?;
            }
            Ok(cambio)
        });
        match resultado {
            Ok(true) => {
                ui.set_mensaje(trf("Etiqueta «{}» quitada", &[&nombre]).into());
                self.recargar_biblioteca(ui);
            }
            Ok(false) => ui.set_mensaje(
                tr("Solo se pueden quitar las etiquetas propias (✎) del fondo elegido").into(),
            ),
            Err(error) => ui.set_mensaje(error.to_string().into()),
        }
        self.pintar_etiquetas(ui);
    }

    /// Vuelve a leer la biblioteca y las playlists (fondos nuevos, etiquetas cambiadas).
    fn recargar_biblioteca(&mut self, ui: &Selector) {
        self.biblioteca = nucleo::desinstalar::biblioteca_visible(&self.rutas);
        let nombre = self.listas[self.lista].nombre.clone();
        self.listas = listas(&self.rutas, &self.biblioteca);
        self.lista = self
            .listas
            .iter()
            .position(|l| l.nombre == nombre)
            .unwrap_or(0);
        self.recalcular(ui);
    }

    fn buscar(&mut self, ui: &Selector, texto: &str) {
        texto.clone_into(&mut self.vista.texto);
        self.recalcular(ui);
    }

    /// Pone los colores del fondo elegido como esquema de Plasma.
    fn tema(&mut self, ui: &Selector, oscuro: bool) {
        let Some(fondo) = self
            .ids()
            .get(self.actual)
            .and_then(|id| self.biblioteca.por_id(id))
        else {
            return;
        };
        let mensaje = match crate::tema::poner(&self.rutas, self.colores.as_ref(), fondo, oscuro) {
            Ok(_) => trf(
                "Colores de «{}» puestos ({}). «wallux tema --quitar» devuelve los de antes.",
                &[&fondo.titulo, &tr(if oscuro { "oscuro" } else { "claro" })],
            ),
            Err(error) => error.to_string(),
        };
        ui.set_mensaje(mensaje.into());
    }

    /// Anota el fondo recién puesto para el orden «usados hace poco».
    fn anotar_puesto(&mut self) {
        if let Some(id) = self.ids().get(self.actual).cloned() {
            self.preferencias.anotar_reciente(&id);
            let _ = self.preferencias.guardar(&self.rutas.selector());
        }
    }

    fn poner(&self, todas: bool) -> Resultado<()> {
        let fondo = self
            .ids()
            .get(self.actual)
            .cloned()
            .ok_or_else(|| Error::usuario(tr("no hay ningún fondo elegido")))?;
        let peticion = Peticion::Poner {
            fondo,
            pantalla: if todas { None } else { self.pantalla },
        };
        if cliente::pedir(&self.rutas.socket(), peticion.clone())?.is_none() {
            atender_local(&self.rutas, &self.shell, None, peticion)?;
        }
        Ok(())
    }
}

/// Hilo que genera las imágenes de tarjeta que faltan en caché, en el orden en que se piden.
/// La biblioteca y luego cada playlist (de Wallpaper Engine y propias) con los fondos que hay.
fn listas(rutas: &Rutas, biblioteca: &Biblioteca) -> Vec<Lista> {
    let mut listas = vec![Lista {
        nombre: tr("Biblioteca").into(),
        ids: biblioteca.fondos().iter().map(|f| f.id.clone()).collect(),
    }];
    let de_we = we::leer_playlists(&rutas.config_we()).unwrap_or_default();
    let mias = Propias::leer(&rutas.playlists_propias()).unwrap_or_default();
    let mut todas = propias::todas(&de_we, &mias);
    if todas.iter().any(|p| p.filtro.is_some()) {
        let cache = nucleo::metadatos::Cache::leer(&rutas.cache_metadatos());
        propias::resolver_filtros(&mut todas, biblioteca, |f| Some(cache.o_leer(f)));
    }
    for p in todas {
        let ids = biblioteca
            .resolver(&p.ids)
            .0
            .iter()
            .map(|f| f.id.clone())
            .collect();
        listas.push(Lista {
            nombre: format!("{} ({})", p.nombre, tr(p.origen.nombre())),
            ids,
        });
    }
    listas
}

/// Si la vista necesita las medidas de los fondos (orden o filtro por color, resolución, forma…).
fn usa_medidas(vista: &Vista) -> bool {
    vista.orden.usa_metadatos()
        || vista.forma.is_some()
        || vista.familia.is_some()
        || vista
            .texto
            .split_whitespace()
            .any(|t| nucleo::filtro::Condicion::leer(t.trim_start_matches('-')).is_some())
}

/// Los ids de `ids` que pasan la vista, en su orden. Si hacen falta medidas, las lee (o calcula
/// y guarda) antes para los fondos de la lista.
fn visibles(
    vista: &Vista,
    ids: &[String],
    biblioteca: &Biblioteca,
    preferencias: &Preferencias,
    medidas: &mut Option<crate::medidas::Medidas>,
    rutas: &Rutas,
) -> Vec<String> {
    if !usa_medidas(vista) {
        return vista.aplicar(ids, biblioteca, preferencias, instalado);
    }
    let medidas =
        medidas.get_or_insert_with(|| crate::medidas::Medidas::leer(rutas.cache_metadatos()));
    medidas.completar(ids.iter().filter_map(|id| biblioteca.por_id(id)));
    let medidas = &*medidas;
    vista.aplicar_con(ids, biblioteca, preferencias, instalado, |f| {
        medidas.de(&f.id)
    })
}

/// Insignia corta del tipo, como en skwd-wall.
fn insignia(f: &Fondo) -> &'static str {
    match f.tipo {
        we::Tipo::Scene => "WE",
        we::Tipo::Video => "VID",
        we::Tipo::Web if f.id.starts_with("wallux-") => "IMG",
        we::Tipo::Web => "WEB",
    }
}

fn nombre_forma(forma: FormaFondo) -> &'static str {
    match forma {
        FormaFondo::Ancha => "ancha",
        FormaFondo::Alta => "alta",
        FormaFondo::Cuadrada => "cuadrada",
    }
}

/// El siguiente de `opciones` (o el anterior), dando la vuelta.
fn rotar<T: Clone + PartialEq>(opciones: &[T], actual: &T, paso: i32) -> T {
    let n = i64::try_from(opciones.len()).unwrap_or(1);
    let i = opciones.iter().position(|o| o == actual).unwrap_or(0);
    let nuevo = (i64::try_from(i).unwrap_or(0) + i64::from(paso)).rem_euclid(n);
    opciones[usize::try_from(nuevo).unwrap_or(0)].clone()
}

/// Carpetas de fondos con nombre, para el filtro de carpeta.
fn carpetas(rutas: &Rutas) -> Vec<(&'static str, PathBuf)> {
    const NOMBRES: [&str; 4] = [
        "Steam Workshop",
        "Mis proyectos",
        "Incluidos con Wallpaper Engine",
        "Agregados con Wallux",
    ];
    NOMBRES
        .into_iter()
        .zip(rutas.carpetas_de_fondos())
        .collect()
}

/// Acciones del reverso: copiar, abrir, regenerar y una por cada playlist propia.
fn acciones(rutas: &Rutas) -> Vec<AccionReverso> {
    let mut lista = vec![
        AccionReverso::CopiarImagen,
        AccionReverso::CopiarRuta,
        AccionReverso::AbrirCarpeta,
        AccionReverso::RegenerarMiniatura,
    ];
    let propias = Propias::leer(&rutas.playlists_propias()).unwrap_or_default();
    lista.extend(
        propias
            .playlists
            .iter()
            .map(|p| AccionReverso::Anadir(p.nombre.clone())),
    );
    lista
}

/// «1,5 MB».
fn peso(bytes: u64) -> String {
    const UNIDADES: [&str; 4] = ["B", "KB", "MB", "GB"];
    // Solo para mostrar.
    #[allow(clippy::cast_precision_loss)]
    let mut valor = bytes as f64;
    let mut unidad = 0;
    while valor >= 1024.0 && unidad + 1 < UNIDADES.len() {
        valor /= 1024.0;
        unidad += 1;
    }
    if unidad == 0 {
        format!("{bytes} B")
    } else {
        format!("{valor:.1} {}", UNIDADES[unidad]).replace('.', ",")
    }
}

/// «1:05» o «1:02:03».
fn duracion(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Fecha (UTC) de unos segundos desde 1970, como «2026-12-13».
fn fecha_legible(segundos: u64) -> String {
    // Días civiles desde la época (algoritmo de Howard Hinnant).
    let dias = i64::try_from(segundos / 86_400).unwrap_or(0);
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let dia = doy - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let ano = yoe + era * 400 + i64::from(mes <= 2);
    format!("{ano:04}-{mes:02}-{dia:02}")
}

fn generador(cache: PathBuf) -> Option<mpsc::Sender<Pedido>> {
    let (enviar, recibir) = mpsc::channel::<Pedido>();
    std::thread::Builder::new()
        .name("miniaturas".into())
        .spawn(move || {
            for Pedido { id, previa, forma } in recibir {
                let generada = miniaturas::con_forma(&cache, forma, &id, &previa);
                let Some(rgba) = generada else {
                    continue;
                };
                let buffer = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                );
                let enviado = slint::invoke_from_event_loop(move || {
                    con_estado(|e| {
                        e.pedidas.remove(&id);
                        // Si entretanto se cambió de modo, la imagen ya no sirve.
                        if self::forma(e.modo()) == forma
                            && let Some(fila) = e.cerca(&id)
                        {
                            e.poner_imagen(fila, id, Image::from_rgba8(buffer));
                        }
                    });
                });
                if enviado.is_err() {
                    return;
                }
            }
        })
        .ok()?;
    Some(enviar)
}

pub fn montar_selector(opciones: OpcionesSelector) -> Result<Selector, slint::PlatformError> {
    let OpcionesSelector {
        rutas,
        shell,
        pantalla,
        miniaturas: con_miniaturas,
        colores,
    } = opciones;
    let ui = Selector::new()?;
    idioma::aplicar_a_slint();
    let plasma = plasma(&rutas, &shell);
    let pantalla = pantalla.or_else(|| plasma.pantalla_activa());
    let biblioteca = nucleo::desinstalar::biblioteca_visible(&rutas);

    let listas = listas(&rutas, &biblioteca);

    // Se empieza en el fondo que ya tiene la pantalla.
    let puesto = plasma.escritorios().ok().and_then(|lista| {
        lista
            .iter()
            .filter(|e| kde::es_nuestro(&e.plugin) && pantalla.is_none_or(|p| e.pantalla == p))
            .find_map(kde::id_de)
    });
    let preferencias = Preferencias::leer(&rutas.selector()).unwrap_or_default();
    pintar_preferencias(&ui, &preferencias);
    let vista = Vista {
        orden: preferencias.orden,
        perfil: preferencias.perfil().cloned(),
        ..Vista::default()
    };
    let mut medidas = None;
    let visibles = visibles(
        &vista,
        &listas[0].ids,
        &biblioteca,
        &preferencias,
        &mut medidas,
        &rutas,
    );
    let actual = puesto
        .and_then(|id| visibles.iter().position(|i| *i == id))
        .unwrap_or(0);

    ui.set_pantalla(nombre_pantalla(pantalla).into());
    let mut estado = Estado {
        rutas: rutas.clone(),
        shell,
        colores,
        biblioteca,
        listas,
        lista: 0,
        visibles,
        vista,
        preferencias,
        alcance: ALCANCE,
        volteada: false,
        actual,
        pantalla,
        cartas: Rc::new(VecModel::default()),
        imagenes: HashMap::new(),
        pedidas: HashSet::new(),
        generador: if con_miniaturas {
            generador(rutas.miniaturas())
        } else {
            None
        },
        grandes: HashMap::new(),
        medidas,
        carpetas: carpetas(&rutas),
        texto_etiquetas: String::new(),
        lista_etiquetas: Vec::new(),
        acciones: Vec::new(),
        estantes: Vec::new(),
        entrada: None,
        vivo: None,
        espera: slint::Timer::default(),
        vigilancia: slint::Timer::default(),
        turno: 0,
        ui: ui.as_weak(),
        #[allow(clippy::cast_precision_loss)]
        foco: actual as f32,
        reloj_abanico: slint::Timer::default(),
        pixeles: HashMap::new(),
        giro: None,
        mapas: Vec::new(),
    };
    ui.set_cartas(ModelRc::from(estado.cartas.clone()));
    estado.agrupar_quedandose();
    estado.pintar_lista(&ui);
    estado.medir(&ui);
    estado.precargar();
    estado.pintar_actual(&ui);
    estado.entrar(&ui);
    estado.preparar_vivo(&ui);
    estado.pedir_abanico();
    vigilar(&estado, &ui);
    SELECTOR.with(|s| *s.borrow_mut() = Some(estado));

    conectar(&ui);
    Ok(ui)
}

/// Cada 3 s mira si la biblioteca cambió en disco y, si es así, la relee.
fn vigilar(estado: &Estado, ui: &Selector) {
    let mut vigilante = crate::vigilar::Vigilante::nuevo(&estado.rutas);
    let debil = ui.as_weak();
    estado.vigilancia.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_secs(3),
        move || {
            if vigilante.cambio()
                && let Some(ui) = debil.upgrade()
            {
                con_estado(|e| e.recargar_biblioteca(&ui));
            }
        },
    );
}

fn conectar(ui: &Selector) {
    let debil = ui.as_weak();
    ui.on_mover(move |paso| {
        if let Some(ui) = debil.upgrade() {
            con_estado(|e| e.mover(&ui, paso));
        }
    });
    let debil = ui.as_weak();
    ui.on_cambiar_lista(move |paso| {
        if let Some(ui) = debil.upgrade() {
            con_estado(|e| e.cambiar_lista(&ui, paso));
        }
    });
    conectar_vista(ui);
    let debil = ui.as_weak();
    ui.on_poner(move |todas| {
        let Some(ui) = debil.upgrade() else {
            return;
        };
        match con_estado(|e| e.poner(todas)) {
            Some(Ok(())) => {
                let estilo = con_estado(|e| {
                    e.anotar_puesto();
                    e.preferencias.al_poner.elegir(semilla())
                })
                .flatten();
                // Sin animación propia se cierra ya y se ve solo la transición del escritorio.
                let Some(estilo) = estilo else {
                    con_estado(|e| e.vivo = None);
                    let _ = ui.hide();
                    let _ = slint::quit_event_loop();
                    return;
                };
                // La animación y luego se cierra; la vista previa animada sigue mientras tanto.
                ui.set_estilo_poner(i32::try_from(estilo).unwrap_or(0));
                ui.invoke_animar_poner();
                let debil = ui.as_weak();
                slint::Timer::single_shot(DURA_PONER, move || {
                    if let Some(ui) = debil.upgrade() {
                        let _ = ui.hide();
                    }
                    con_estado(|e| e.vivo = None);
                    let _ = slint::quit_event_loop();
                });
            }
            Some(Err(error)) => ui.set_mensaje(error.to_string().into()),
            None => {}
        }
    });
    let debil = ui.as_weak();
    ui.on_cerrar(move || {
        if let Some(ui) = debil.upgrade() {
            let _ = ui.hide();
        }
        let _ = slint::quit_event_loop();
    });
}

/// Une un callback sin argumentos del .slint con un método del estado.
macro_rules! unir {
    ($ui:expr, $on:ident, $metodo:ident) => {{
        let debil = $ui.as_weak();
        $ui.$on(move || {
            if let Some(ui) = debil.upgrade() {
                con_estado(|e| e.$metodo(&ui));
            }
        });
    }};
    ($ui:expr, $on:ident, $metodo:ident, $tipo:ty) => {{
        let debil = $ui.as_weak();
        $ui.$on(move |valor: $tipo| {
            if let Some(ui) = debil.upgrade() {
                con_estado(|e| e.$metodo(&ui, valor));
            }
        });
    }};
}

/// Teclas que cambian qué se ve: azar, favoritos, tipo, orden, modo, detalles y búsqueda.
fn conectar_vista(ui: &Selector) {
    unir!(ui, on_azar, azar);
    unir!(ui, on_favorito, favorito);
    unir!(ui, on_solo_favoritos, solo_favoritos);
    unir!(ui, on_voltear, voltear);
    unir!(ui, on_cambiar_tipo, cambiar_tipo, i32);
    unir!(ui, on_cambiar_orden, cambiar_orden, i32);
    unir!(ui, on_cambiar_modo, cambiar_modo, i32);
    unir!(ui, on_tema, tema, bool);
    unir!(ui, on_medir, remedir);
    let debil = ui.as_weak();
    ui.on_tocar_abanico(move |x, y| {
        if let Some(ui) = debil.upgrade() {
            con_estado(|e| e.tocar_abanico(&ui, x, y));
        }
    });
    unir!(ui, on_cambiar_entrada, cambiar_entrada, i32);
    unir!(ui, on_cambiar_al_poner, cambiar_al_poner, i32);
    unir!(ui, on_cambiar_forma, cambiar_forma, i32);
    unir!(ui, on_mover_grupo, mover_grupo, i32);
    unir!(ui, on_cambiar_curva, cambiar_curva, i32);
    unir!(ui, on_guardar_disposicion, guardar_disposicion);
    unir!(ui, on_cambiar_color, cambiar_color, i32);
    unir!(ui, on_cambiar_carpeta, cambiar_carpeta, i32);
    unir!(ui, on_cambiar_perfil, cambiar_perfil, i32);
    unir!(ui, on_accionar, accionar, i32);
    unir!(ui, on_abrir_etiquetas, abrir_etiquetas);
    unir!(ui, on_alternar_etiqueta, alternar_etiqueta, i32);
    unir!(ui, on_cambiar_coincidencia, cambiar_coincidencia);
    unir!(ui, on_quitar_etiqueta, quitar_etiqueta, i32);
    let debil = ui.as_weak();
    ui.on_filtrar_etiquetas(move |texto| {
        if let Some(ui) = debil.upgrade() {
            con_estado(|e| e.filtrar_etiquetas(&ui, &texto));
        }
    });
    let debil = ui.as_weak();
    ui.on_anadir_etiqueta(move |texto, todos| {
        if let Some(ui) = debil.upgrade() {
            con_estado(|e| e.anadir_etiqueta(&ui, &texto, todos));
        }
    });
    let debil = ui.as_weak();
    ui.on_buscar(move |texto| {
        if let Some(ui) = debil.upgrade() {
            con_estado(|e| e.buscar(&ui, &texto));
        }
    });
}
