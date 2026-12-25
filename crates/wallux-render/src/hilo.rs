//! Hilo de pintado: tiene la GPU y las escenas, y pinta cada pantalla a sus FPS solo si la escena
//! se mueve y alguien la está mirando. Si nada se mueve, se queda bloqueado esperando órdenes.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use nucleo::estado::Encaje;
use nucleo::opciones::Opciones;

use crate::audio::Audio;
use crate::dmabuf;
use crate::geometria::Trozo;
use crate::gpu::{EscenaGpu, Gpu, Grande, Lienzo};
use crate::raton::Raton;
use crate::salida::{ANILLO, Plano};
use crate::sonido::Sonidos;

/// Lo que una pantalla pide: qué escena, a qué tamaño, con qué encaje y a cuántos FPS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pedido {
    pub pantalla: i32,
    pub carpeta: PathBuf,
    pub archivo: String,
    pub tam: [u32; 2],
    pub encaje: Encaje,
    pub fps: u32,
    /// Volumen del sonido de la escena, de 0 a 100.
    pub volumen: u32,
    /// Esquina superior izquierda de la pantalla en el escritorio (para situar el ratón).
    pub origen: [i32; 2],
    /// Si el fondo se extiende por varias pantallas, la parte que toca a esta.
    pub trozo: Option<Trozo>,
    /// Ajustes del fondo que cambió la persona (`nucleo::ajustes_fondo`), tal cual el archivo.
    pub propias: String,
}

pub enum Orden {
    Poner {
        id: i64,
        pedido: Pedido,
    },
    Quitar {
        id: i64,
    },
    /// Si alguien (el fondo de Plasma) está recibiendo los cuadros de esa pantalla.
    Mirando {
        id: i64,
        si: bool,
    },
    /// Que la escena de esa pantalla siga pintando pero sin sonido (pausa automática).
    Silencio {
        id: i64,
        si: bool,
    },
    /// Velocidad del reloj de la escena de esa pantalla (1 = normal; cámara lenta en la pausa
    /// automática o la velocidad elegida para el fondo).
    Velocidad {
        id: i64,
        v: f32,
    },
    /// `PipeWire` negoció el formato de la pantalla: `dmabuf` o memoria compartida.
    Modo {
        id: i64,
        dmabuf: bool,
    },
    /// Hay una imagen del anillo libre para el siguiente cuadro.
    Libre {
        id: i64,
    },
    /// Calidad y avanzado (`opciones.toml`): si cambia lo que toca a las escenas, se recargan.
    Calidad(Opciones),
}

/// Lo que el hilo de pintado manda al de `PipeWire` para el escritorio `id`.
pub struct Cuadro {
    pub id: i64,
    pub envio: Envio,
}

pub enum Envio {
    /// Antes del primer cuadro, si la GPU exporta dmabuf: las imágenes del anillo.
    Anillo {
        planos: Vec<Plano>,
        libre: Arc<AtomicI32>,
    },
    /// Un cuadro por memoria compartida.
    Rgba(Vec<u8>),
    /// La imagen `k` del anillo tiene el cuadro nuevo.
    Listo(usize),
    /// Hay cuadro nuevo pero ninguna imagen libre: que `PipeWire` mire si ya devolvieron alguna.
    Pide,
}

/// Imágenes dmabuf de una pantalla.
struct Anillo {
    imagenes: Vec<dmabuf::Imagen>,
    /// Índice de la imagen que `PipeWire` nos deja llenar, o −1.
    libre: Arc<AtomicI32>,
    /// `PipeWire` negoció dmabuf (si no, se sigue por memoria aunque haya anillo).
    activo: bool,
    /// Hay un cuadro en el lienzo que no se pudo entregar por falta de imagen libre.
    atrasado: bool,
}

struct Activa {
    pedido: Pedido,
    escena: EscenaGpu,
    lienzo: Lienzo,
    sonidos: Option<Sonidos>,
    inicio: Instant,
    /// Reloj de la escena: `base` segundos en el instante `desde`, y avanza a `velocidad`.
    base: f32,
    desde: Instant,
    velocidad: f32,
    proximo: Instant,
    mirando: bool,
    silencio: bool,
    anillo: Option<Anillo>,
    /// Con suavizado: se pinta aquí, más grande, y se reduce al lienzo.
    grande: Option<Grande>,
}

impl Activa {
    fn periodo(&self) -> Duration {
        Duration::from_secs_f64(1.0 / f64::from(self.pedido.fps.clamp(1, 240)))
    }

    /// Suena si alguien mira y nadie pidió silencio.
    fn callar(&self) {
        if let Some(s) = &self.sonidos {
            s.pausar(!self.mirando || self.silencio);
        }
    }

    /// Segundos de la escena ahora. A velocidad normal, desde `inicio` (así las partes de un
    /// fondo extendido casan).
    fn segundos(&self) -> f32 {
        if (self.velocidad - 1.0).abs() < f32::EPSILON && self.base == 0.0 {
            return self.inicio.elapsed().as_secs_f32();
        }
        self.base + self.desde.elapsed().as_secs_f32() * self.velocidad
    }

    fn pendiente(&self) -> Option<Instant> {
        (self.mirando && self.escena.animada()).then_some(self.proximo)
    }
}

/// Bucle del hilo. Termina cuando se cierra el canal de órdenes.
pub fn ejecutar(
    ordenes: &mpsc::Receiver<Orden>,
    enviar: &dyn Fn(Cuadro) -> bool,
    assets: &std::path::Path,
    audio: &Arc<Audio>,
    raton: &Arc<Raton>,
) {
    let mut hilo = Hilo {
        gpu: None,
        dmabuf: None,
        activas: BTreeMap::new(),
        enviar,
        assets,
        audio,
        raton,
        calidad: Opciones::default(),
        sin_memoria: BTreeMap::new(),
    };
    loop {
        let quiere = hilo
            .activas
            .values()
            .any(|a| a.mirando && a.escena.usa_audio());
        audio.quiere.store(quiere, Ordering::Relaxed);
        let siguiente = hilo.activas.values().filter_map(Activa::pendiente).min();
        let orden = match siguiente {
            None => match ordenes.recv() {
                Ok(o) => Some(o),
                Err(_) => return,
            },
            Some(cuando) => {
                match ordenes.recv_timeout(cuando.saturating_duration_since(Instant::now())) {
                    Ok(o) => Some(o),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        };
        if let Some(orden) = orden
            && !hilo.atender(orden)
        {
            return;
        }
        if !hilo.pintar_pendientes() {
            return;
        }
        hilo.mirar_memoria();
    }
}

/// Lo de las opciones que cambia cómo se cargan las escenas.
fn de_escena(o: &Opciones) -> impl PartialEq + use<> {
    (o.posprocesado, o.texturas, o.suavizado, o.sin_vram)
}

struct Hilo<'a> {
    gpu: Option<Gpu>,
    /// Si la GPU exporta dmabuf (se mira una vez, al abrirla).
    dmabuf: Option<bool>,
    activas: BTreeMap<i64, Activa>,
    enviar: &'a dyn Fn(Cuadro) -> bool,
    assets: &'a std::path::Path,
    audio: &'a Arc<Audio>,
    raton: &'a Arc<Raton>,
    calidad: Opciones,
    /// Escenas soltadas porque la gráfica se quedó sin memoria («Avanzado»): vuelven al
    /// cambiar de fondo o de calidad.
    sin_memoria: BTreeMap<i64, Pedido>,
}

impl Hilo<'_> {
    /// Si la gráfica se quedó sin memoria, se sueltan todas las escenas en vez de seguir
    /// fallando en cada cuadro.
    fn mirar_memoria(&mut self) {
        let Some(g) = &self.gpu else { return };
        if !g.sin_memoria.swap(false, Ordering::Relaxed) || !self.calidad.sin_vram {
            return;
        }
        eprintln!(
            "wallux-render: la gráfica se quedó sin memoria: escenas en pausa hasta cambiar de \
             fondo o de calidad"
        );
        for (id, a) in std::mem::take(&mut self.activas) {
            self.sin_memoria.insert(id, a.pedido);
        }
    }

    fn cambiar_calidad(&mut self, nueva: Opciones) -> bool {
        let recargar = de_escena(&nueva) != de_escena(&self.calidad);
        self.calidad = nueva;
        if !recargar {
            return true;
        }
        crate::registro::detalle("calidad nueva: se vuelven a cargar las escenas");
        let mut pedidos: Vec<(i64, Pedido)> =
            std::mem::take(&mut self.sin_memoria).into_iter().collect();
        pedidos.extend(self.activas.iter().map(|(id, a)| (*id, a.pedido.clone())));
        for (id, pedido) in pedidos {
            if !self.poner(id, pedido) {
                return false;
            }
        }
        true
    }

    /// Atiende una orden. `false` si el otro hilo ya no escucha.
    fn atender(&mut self, orden: Orden) -> bool {
        match orden {
            Orden::Poner { id, pedido } => return self.poner(id, pedido),
            Orden::Quitar { id } => {
                self.activas.remove(&id);
                self.sin_memoria.remove(&id);
            }
            Orden::Calidad(o) => return self.cambiar_calidad(o),
            Orden::Mirando { id, si } => {
                if let Some(a) = self.activas.get_mut(&id) {
                    a.mirando = si;
                    a.callar();
                    a.proximo = Instant::now();
                }
            }
            Orden::Velocidad { id, v } => {
                if let Some(a) = self.activas.get_mut(&id) {
                    a.base = a.segundos();
                    a.desde = Instant::now();
                    a.velocidad = v;
                }
            }
            Orden::Silencio { id, si } => {
                if let Some(a) = self.activas.get_mut(&id) {
                    a.silencio = si;
                    a.callar();
                }
            }
            Orden::Modo { id, dmabuf } => {
                if let (Some(g), Some(a)) = (&self.gpu, self.activas.get_mut(&id))
                    && let Some(anillo) = &mut a.anillo
                {
                    anillo.activo = dmabuf;
                    eprintln!(
                        "wallux-render: pantalla {}: cuadros por {}",
                        a.pedido.pantalla,
                        if dmabuf {
                            "dmabuf"
                        } else {
                            "memoria compartida"
                        }
                    );
                    // El lienzo tiene el último cuadro: se vuelve a entregar por el camino nuevo.
                    anillo.atrasado = dmabuf;
                    if !dmabuf && let Some(envio) = entregar(g, a) {
                        return (self.enviar)(Cuadro { id, envio });
                    }
                }
            }
            Orden::Libre { id } => {
                if let (Some(g), Some(a)) = (&self.gpu, self.activas.get_mut(&id))
                    && a.anillo.as_ref().is_some_and(|x| x.activo && x.atrasado)
                    && let Some(envio) = entregar(g, a)
                {
                    return (self.enviar)(Cuadro { id, envio });
                }
            }
        }
        true
    }

    /// Lee la escena y la sube a la GPU; si no se puede, lo cuenta y devuelve `None`.
    fn cargar(&mut self, id: i64, pedido: &Pedido) -> Option<(EscenaGpu, Lienzo, Option<Sonidos>)> {
        let empiezo = Instant::now();
        let cargada = match preparar(&mut self.gpu, pedido, self.assets, &self.calidad) {
            Ok(x) => x,
            Err(Fallo::SinMemoria) => {
                eprintln!(
                    "wallux-render: pantalla {}: no cabe en la memoria de la gráfica{}",
                    pedido.pantalla,
                    if self.calidad.sin_vram {
                        " (en pausa; prueba con menos resolución de texturas)"
                    } else {
                        ""
                    }
                );
                if self.calidad.sin_vram {
                    self.sin_memoria.insert(id, pedido.clone());
                }
                return None;
            }
            Err(Fallo::Otro(e)) => {
                eprintln!(
                    "wallux-render: pantalla {}: {}: {e}",
                    pedido.pantalla,
                    pedido.carpeta.display()
                );
                return None;
            }
        };
        crate::registro::detalle(&format!(
            "pantalla {}: {} cargada en {} ms",
            pedido.pantalla,
            pedido.carpeta.display(),
            empiezo.elapsed().as_millis()
        ));
        Some(cargada)
    }

    /// Suavizado por supermuestreo: donde pintar más grande. No en un fondo extendido (sus
    /// trozos tienen que casar).
    fn grande(&self, g: &Gpu, escena: &mut EscenaGpu, pedido: &Pedido) -> Option<Grande> {
        let factor = self.calidad.suavizado.factor();
        if factor <= 1.0 || pedido.trozo.is_some() {
            return None;
        }
        let limite = g.dispositivo.limits().max_texture_dimension_2d;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )] // tamaños de pantalla
        let lado = |l: u32| ((l as f32 * factor).round() as u32).clamp(1, limite);
        escena.con_tam_real(pedido.tam);
        Some(Grande::nuevo(g, [lado(pedido.tam[0]), lado(pedido.tam[1])]))
    }

    fn poner(&mut self, id: i64, pedido: Pedido) -> bool {
        self.activas.remove(&id);
        self.sin_memoria.remove(&id);
        let Some((mut escena, lienzo, sonidos)) = self.cargar(id, &pedido) else {
            return true;
        };
        let Some(g) = &self.gpu else { return true };
        escena.con_audio(Arc::clone(self.audio));
        let mut origen = pedido.origen;
        if let Some(trozo) = pedido.trozo {
            escena.con_trozo(trozo);
            for (o, d) in origen.iter_mut().zip(trozo.desfase) {
                *o -= i32::try_from(d).unwrap_or(0);
            }
        }
        escena.con_raton(Arc::clone(self.raton), origen);
        let grande = self.grande(g, &mut escena, &pedido);
        let usar_dmabuf = *self.dmabuf.get_or_insert_with(|| {
            let si =
                std::env::var("WALLUX_DMABUF").map_or(true, |v| v != "0") && dmabuf::disponible(g);
            eprintln!(
                "wallux-render: dmabuf {}",
                if si { "disponible" } else { "no disponible" }
            );
            si
        });
        let anillo = if usar_dmabuf {
            match crear_anillo(g, pedido.tam) {
                Ok(a) => Some(a),
                Err(e) => {
                    eprintln!("wallux-render: sin dmabuf: {e}");
                    None
                }
            }
        } else {
            None
        };
        if let Some(a) = &anillo {
            let planos = a
                .imagenes
                .iter()
                .filter_map(|i| {
                    Some(Plano {
                        fd: i.fd.try_clone().ok()?,
                        stride: i.stride,
                        offset: i.offset,
                        modificador: i.modificador,
                        tam: i.tam,
                    })
                })
                .collect::<Vec<_>>();
            if planos.len() == a.imagenes.len()
                && !(self.enviar)(Cuadro {
                    id,
                    envio: Envio::Anillo {
                        planos,
                        libre: Arc::clone(&a.libre),
                    },
                })
            {
                return false;
            }
        }
        let ahora = Instant::now();
        // Las partes de un mismo fondo extendido llevan el mismo reloj, para que casen.
        let inicio = self
            .activas
            .values()
            .find(|a| {
                a.pedido.trozo.is_some()
                    && pedido.trozo.is_some()
                    && a.pedido.carpeta == pedido.carpeta
            })
            .map_or(ahora, |a| a.inicio);
        let mut activa = Activa {
            pedido,
            escena,
            lienzo,
            sonidos,
            inicio,
            base: 0.0,
            desde: ahora,
            velocidad: 1.0,
            proximo: ahora,
            mirando: true,
            silencio: false,
            anillo,
            grande,
        };
        // El primer cuadro siempre, aunque la escena no se mueva.
        if let Some(envio) = pintar(g, &mut activa)
            && !(self.enviar)(Cuadro { id, envio })
        {
            return false;
        }
        self.activas.insert(id, activa);
        true
    }

    /// Pinta las pantallas a las que les toca. `false` si el otro hilo ya no escucha.
    fn pintar_pendientes(&mut self) -> bool {
        let Some(g) = &self.gpu else { return true };
        let ahora = Instant::now();
        for (id, a) in &mut self.activas {
            if a.pendiente().is_some_and(|p| p <= ahora) {
                if let Some(envio) = pintar(g, a)
                    && !(self.enviar)(Cuadro { id: *id, envio })
                {
                    return false;
                }
                a.proximo += a.periodo();
                if a.proximo < ahora {
                    // Atrasado (GPU ocupada o equipo suspendido): no se recuperan cuadros perdidos.
                    a.proximo = ahora + a.periodo();
                }
            }
        }
        true
    }
}

fn crear_anillo(gpu: &Gpu, tam: [u32; 2]) -> Result<Anillo, String> {
    let imagenes = (0..ANILLO)
        .map(|_| dmabuf::crear(gpu, tam))
        .collect::<Result<Vec<_>, _>>()?;
    if imagenes
        .iter()
        .any(|i| i.modificador != imagenes[0].modificador || i.stride != imagenes[0].stride)
    {
        return Err("las imágenes del anillo no son iguales".into());
    }
    Ok(Anillo {
        imagenes,
        libre: Arc::new(AtomicI32::new(-1)),
        activo: false,
        atrasado: false,
    })
}

fn pintar(gpu: &Gpu, a: &mut Activa) -> Option<Envio> {
    // Si Plasma no ha devuelto ninguna imagen del anillo (fondo tapado, pantalla apagada…), no
    // se pinta: cada cuadro sin entregar dejaba su trabajo en la cola de wgpu sin recoger y la
    // memoria subía sin parar. Se recoge lo terminado y se pide una imagen libre.
    if let Some(anillo) = &mut a.anillo
        && anillo.activo
        && anillo.libre.load(Ordering::Acquire) < 0
    {
        anillo.atrasado = true;
        let _ = gpu.dispositivo.poll(wgpu::PollType::Poll);
        return Some(Envio::Pide);
    }
    let t = a.segundos();
    let (destino, tam) = match &a.grande {
        Some(g) => (&g.vista, g.tam),
        None => (&a.lienzo.vista, a.pedido.tam),
    };
    let pintado = a.escena.pintar(gpu, destino, tam, a.pedido.encaje, t);
    if pintado && let Some(g) = &a.grande {
        g.reducir(gpu, &a.lienzo.vista);
    }
    let mut pedidos = false;
    for (nombre, suena) in a.escena.sonidos_pedidos() {
        if let Some(s) = &mut a.sonidos {
            s.pedir(&nombre, suena);
            pedidos = true;
        }
    }
    // Lo que arranca un guion mientras la escena va callada también calla.
    if pedidos && a.silencio {
        a.callar();
    }
    if !pintado {
        return None;
    }
    entregar(gpu, a)
}

/// Saca el cuadro del lienzo: a una imagen libre del anillo (dmabuf) o a la CPU (memoria).
fn entregar(gpu: &Gpu, a: &mut Activa) -> Option<Envio> {
    if let Some(anillo) = &mut a.anillo
        && anillo.activo
    {
        let k = anillo.libre.swap(-1, Ordering::AcqRel);
        let Some(imagen) = usize::try_from(k).ok().and_then(|k| anillo.imagenes.get(k)) else {
            anillo.atrasado = true;
            // El cuadro ya se pintó: que wgpu suelte lo que terminó aunque no se entregue.
            let _ = gpu.dispositivo.poll(wgpu::PollType::Poll);
            return Some(Envio::Pide);
        };
        anillo.atrasado = false;
        dmabuf::copiar(gpu, &a.lienzo.textura, imagen);
        return usize::try_from(k).ok().map(Envio::Listo);
    }
    match a.lienzo.leer(gpu) {
        Ok(rgba) => Some(Envio::Rgba(rgba)),
        Err(e) => {
            eprintln!("wallux-render: {e}");
            None
        }
    }
}

enum Fallo {
    SinMemoria,
    Otro(String),
}

impl From<String> for Fallo {
    fn from(e: String) -> Self {
        Fallo::Otro(e)
    }
}

fn preparar(
    gpu: &mut Option<Gpu>,
    pedido: &Pedido,
    assets: &std::path::Path,
    calidad: &Opciones,
) -> Result<(EscenaGpu, Lienzo, Option<Sonidos>), Fallo> {
    let propias = serde_json::from_str::<serde_json::Value>(&pedido.propias)
        .ok()
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    let fuente = escena::archivos::Fuente::abrir(&pedido.carpeta, Some(assets))
        .map_err(|e| e.to_string())?
        .con_propiedades(propias);
    let escena = escena::escena::cargar(&fuente, &pedido.archivo).map_err(|e| e.to_string())?;
    if !escena.omitido.is_empty() {
        let lista: Vec<String> = escena
            .omitido
            .iter()
            .map(|(que, n)| format!("{que} ×{n}"))
            .collect();
        eprintln!(
            "wallux-render: pantalla {}: aún no se pinta: {}",
            pedido.pantalla,
            lista.join(", ")
        );
    }
    if gpu.is_none() {
        let nueva = Gpu::nueva().map_err(|e| e.to_string())?;
        eprintln!("wallux-render: GPU {}", nueva.nombre);
        *gpu = Some(nueva);
    }
    let g = gpu.as_ref().ok_or_else(|| "sin GPU".to_owned())?;
    g.reduccion.set(calidad.texturas.reduccion());
    g.posprocesado.set(calidad.posprocesado);
    #[allow(clippy::cast_precision_loss)] // de 0 a 100
    let volumen = pedido.volumen as f32 / 100.0;
    let sonidos = Sonidos::nuevos(&fuente, &escena.sonidos, volumen);
    let alcance = g
        .dispositivo
        .push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let escena = EscenaGpu::subir_a(g, escena, pedido.fps);
    // Termina las subidas ya: así wgpu suelta sus copias intermedias y la escena anterior.
    g.cola.submit([]);
    let _ = g.dispositivo.poll(wgpu::PollType::wait_indefinitely());
    if pollster::block_on(alcance.pop()).is_some() {
        return Err(Fallo::SinMemoria);
    }
    let lienzo = Lienzo::nuevo(g, pedido.tam);
    Ok((escena, lienzo, sonidos))
}
