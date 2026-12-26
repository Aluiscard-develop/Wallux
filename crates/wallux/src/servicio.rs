//! Orquestación síncrona: biblioteca, playlists, reproducción y escritorio.
//! El rotador la llama por cada mensaje y en cada vuelta del temporizador; la CLI y la ventana la
//! usan directamente cuando el rotador no está en marcha.

use kde::{Plasma, Shell};
use std::path::PathBuf;

use nucleo::bloqueo::Pantalla;
use nucleo::estado::{CambioPantalla, Estado, Reproduccion};
use nucleo::propias::{self, Origen, Playlist, Propias};
use nucleo::protocolo::{EstadoRotador, FondoActual, InfoReproduccion, Peticion};
use nucleo::reglas::{self, Accion, Contexto, Leida, Necesita, Reglas};
use nucleo::reproductor::{Azar, Posicion, Reproductor};
use nucleo::rutas::Rutas;
use nucleo::we::{self, Biblioteca, Fondo, Tipo};
use nucleo::{Error, Resultado};

/// Reintento si un cambio programado falla (plasmashell reiniciándose, por ejemplo).
const REINTENTO_S: u64 = 60;

/// Lo más corto que dura un vídeo con «hasta que termine» (un bucle de 2 s no cambia cada 2 s).
const VIDEO_MINIMO_S: u64 = 10;

/// Segundos hasta el próximo cambio tras poner `id`: el intervalo de la playlist o, con
/// [`nucleo::we::Ajustes::al_terminar`], lo que dura el vídeo (más un segundo de la transición).
/// Solo lee la cabecera del MP4 de ese fondo.
pub fn espera_de(biblioteca: &Biblioteca, ajustes: &nucleo::we::Ajustes, id: &str) -> u64 {
    let intervalo = u64::from(ajustes.intervalo_min) * 60;
    if !ajustes.al_terminar {
        return intervalo;
    }
    biblioteca
        .por_id(id)
        .filter(|f| f.tipo == nucleo::we::Tipo::Video)
        .and_then(|f| nucleo::metadatos::leer_archivo(f).3)
        .map_or(intervalo, |ms| (ms.div_ceil(1000) + 1).max(VIDEO_MINIMO_S))
}

/// Si dos destinos (`None` = todas las pantallas) comparten alguna.
fn se_pisan(a: Option<i32>, b: Option<i32>) -> bool {
    a.is_none() || b.is_none() || a == b
}

struct EnCurso {
    playlist: Playlist,
    pantalla: Option<i32>,
    reproductor: Reproductor,
    faltan: usize,
    proximo: u64,
}

pub struct Servicio<S: Shell> {
    rutas: Rutas,
    plasma: Plasma<S>,
    azar: Box<dyn Azar + Send>,
    estado: Estado,
    biblioteca: Biblioteca,
    playlists: Vec<Playlist>,
    /// Una para todas las pantallas, o una por pantalla.
    en_curso: Vec<EnCurso>,
    /// Último fondo que se sabe puesto (para notar cambios hechos a mano).
    ultimo: Option<String>,
    avisos: Vec<String>,
    /// Pantalla de bloqueo, por si sigue al escritorio (`wallux bloqueo --igual`).
    bloqueo: Box<dyn kde::bloqueo::Bloqueo + Send>,
    /// Esquema de colores de Plasma (Estudio y tecla T del selector): «restaurar» lo devuelve.
    colores: Box<dyn kde::colores::Colores + Send>,
    /// Carpeta que lee el tema de SDDM (`nucleo::inicio`); si no existe, el inicio no es nuestro.
    inicio: PathBuf,
    /// `reglas.toml` (para el lugar del sol) y sus reglas activas ya leídas.
    reglas: Reglas,
    leidas: Vec<Leida>,
    /// Las reglas que mandan ahora, por pantalla: su acción ya se hizo y no se repite hasta que
    /// dejen de cumplirse y vuelvan.
    en_regla: Vec<(Option<i32>, String)>,
    /// Comandos al poner un fondo (`comandos.toml`) y los que siguen en marcha, para recogerlos.
    comandos: Vec<String>,
    hijos: Vec<std::process::Child>,
    /// Salvapantallas (`salvapantallas.toml`).
    salvapantallas: nucleo::salvapantallas::Salvapantallas,
    /// Proceso `wallux salvapantallas vigilar` en marcha, con sus minutos.
    salva_hijo: Option<(u32, std::process::Child)>,
    /// Segundo (monótono) desde el que se puede volver a lanzar.
    salva_reintento: u64,
    /// `false` mientras se deshace: lo que pone `deshacer` no es un paso nuevo.
    anotar: bool,
}

impl<S: Shell> Drop for Servicio<S> {
    fn drop(&mut self) {
        if let Some((_, hijo)) = &mut self.salva_hijo {
            let _ = hijo.kill();
            let _ = hijo.wait();
        }
    }
}

impl<S: Shell> Servicio<S> {
    pub fn nuevo(rutas: Rutas, plasma: Plasma<S>, azar: Box<dyn Azar + Send>) -> Self {
        let (estado, aviso) = Estado::cargar(&rutas.archivo_estado());
        let colores = Box::new(kde::colores::ColoresKde::desde_rutas(&rutas));
        let mut servicio = Self {
            rutas,
            plasma,
            azar,
            estado,
            biblioteca: Biblioteca::default(),
            playlists: Vec::new(),
            en_curso: Vec::new(),
            ultimo: None,
            avisos: aviso.map(|e| e.to_string()).into_iter().collect(),
            bloqueo: Box::new(kde::bloqueo::BloqueoKde),
            colores,
            inicio: PathBuf::from(nucleo::inicio::CARPETA),
            reglas: Reglas::default(),
            leidas: Vec::new(),
            en_regla: Vec::new(),
            comandos: Vec::new(),
            hijos: Vec::new(),
            salvapantallas: nucleo::salvapantallas::Salvapantallas::default(),
            salva_hijo: None,
            salva_reintento: 0,
            anotar: true,
        };
        servicio.recargar();
        servicio
    }

    /// Otra pantalla de bloqueo (las pruebas usan un doble).
    #[must_use]
    pub fn con_bloqueo(mut self, bloqueo: Box<dyn kde::bloqueo::Bloqueo + Send>) -> Self {
        self.bloqueo = bloqueo;
        self
    }

    /// Otros colores de Plasma (las pruebas usan un doble).
    #[must_use]
    pub fn con_colores(mut self, colores: Box<dyn kde::colores::Colores + Send>) -> Self {
        self.colores = colores;
        self
    }

    /// Otra carpeta para el inicio de sesión (las pruebas no tocan la del sistema).
    #[must_use]
    pub fn con_inicio(mut self, carpeta: PathBuf) -> Self {
        self.inicio = carpeta;
        self
    }

    /// Cada pantalla con un fondo de Wallux y ese fondo (los que ya no están en la biblioteca se
    /// saltan).
    pub fn pantallas_con_fondo(&self) -> Resultado<Vec<(Pantalla, Fondo)>> {
        Ok(self
            .plasma
            .pantallas_con_fondo()?
            .into_iter()
            .filter_map(|(p, id)| Some((p, self.biblioteca.por_id(&id)?.clone())))
            .collect())
    }

    /// El fondo de bloqueo de cada pantalla: el fijo elegido a mano (`wallux bloqueo <id>
    /// --pantalla N`) o, si no tiene, el de su escritorio. Los que ya no están se saltan.
    pub fn pantallas_para_bloqueo(&self) -> Resultado<Vec<(Pantalla, Fondo)>> {
        let fijos = kde::bloqueo::fijos(&self.rutas.respaldo_bloqueo());
        let pantallas = if fijos.is_empty() {
            self.plasma
                .pantallas_con_fondo()?
                .into_iter()
                .map(|(p, id)| (p, Some(id)))
                .collect()
        } else {
            self.plasma.pantallas()?
        };
        Ok(nucleo::bloqueo::con_fijos(pantallas, &fijos)
            .into_iter()
            .filter_map(|(p, id)| Some((p, self.biblioteca.por_id(&id)?.clone())))
            .collect())
    }

    /// Fija `fondo` en la pantalla de bloqueo de `pantalla` (o la suelta con `None`: vuelve a
    /// seguir a su escritorio) y pone al día la pantalla de bloqueo, que pasa a ir por pantalla.
    /// Devuelve cada pantalla con lo que tiene ahora. Los avisos van a [`Self::tomar_avisos`].
    pub fn bloqueo_en_pantalla(
        &mut self,
        pantalla: i32,
        fondo: Option<&str>,
    ) -> Resultado<Vec<(Pantalla, Fondo)>> {
        if let Some(id) = fondo {
            self.biblioteca
                .por_id(id)
                .ok_or_else(|| Error::usuario(format!("no hay ningún fondo con id «{id}»")))?;
        }
        let existe = self
            .plasma
            .pantallas()?
            .iter()
            .any(|(p, _)| p.numero == pantalla);
        if !existe {
            return Err(Error::usuario(format!(
                "no hay pantalla {pantalla} (mira «wallux pantallas»)"
            )));
        }
        let respaldo = self.rutas.respaldo_bloqueo();
        kde::bloqueo::fijar(&*self.bloqueo, &respaldo, pantalla, fondo)?;
        let pantallas = self.pantallas_para_bloqueo()?;
        let avisos = kde::bloqueo::poner_por_pantalla(&*self.bloqueo, &respaldo, &pantallas)?;
        self.avisos.extend(
            avisos
                .into_iter()
                .map(|a| format!("pantalla de bloqueo: {a}")),
        );
        Ok(pantallas)
    }

    /// Pone en el inicio de sesión el fondo de cada pantalla: la vista previa quieta y, encima, el
    /// vídeo (fondos de vídeo) o el GIF de la vista previa. `Ok(false)` si el inicio de sesión no
    /// es de Wallux. Los avisos van a [`Self::tomar_avisos`].
    pub fn actualizar_inicio(&mut self, pantallas: &[(Pantalla, Fondo)]) -> Resultado<bool> {
        let mut entradas = Vec::with_capacity(pantallas.len());
        for (p, f) in pantallas {
            let video = (f.tipo == Tipo::Video)
                .then(|| f.ruta_archivo())
                .filter(|r| r.is_file());
            if f.vista_previa.is_none() && video.is_none() {
                self.avisos.push(format!(
                    "inicio de sesión: «{}» (pantalla {}) no trae vista previa",
                    f.titulo, p.numero
                ));
                continue;
            }
            entradas.push(nucleo::inicio::Entrada {
                pantalla: p.clone(),
                id: f.id.clone(),
                imagen: f.vista_previa.clone(),
                video,
            });
        }
        let mut avisos = Vec::new();
        let hecho = nucleo::inicio::actualizar(&self.inicio, &entradas, &mut avisos);
        self.avisos
            .extend(avisos.into_iter().map(|a| format!("inicio de sesión: {a}")));
        hecho
    }

    /// Si la pantalla de bloqueo o el inicio de sesión llevan el fondo de cada pantalla, los pone
    /// al día con lo que hay ahora en el escritorio. Solo avisa si falla: el fondo ya está puesto.
    fn al_dia_por_pantalla(&mut self) {
        let respaldo = self.rutas.respaldo_bloqueo();
        let bloqueo = kde::bloqueo::por_pantalla(&respaldo);
        if !bloqueo && !nucleo::inicio::activo(&self.inicio) {
            return;
        }
        let pantallas = match self.pantallas_con_fondo() {
            Ok(p) => p,
            Err(e) => {
                self.avisos.push(format!("fondo de cada pantalla: {e}"));
                return;
            }
        };
        if bloqueo {
            let para_bloqueo = match self.pantallas_para_bloqueo() {
                Ok(p) => p,
                Err(e) => {
                    self.avisos.push(format!("pantalla de bloqueo: {e}"));
                    pantallas.clone()
                }
            };
            match kde::bloqueo::seguir_pantallas(&*self.bloqueo, &respaldo, &para_bloqueo) {
                Ok(avisos) => self.avisos.extend(
                    avisos
                        .into_iter()
                        .flatten()
                        .map(|a| format!("pantalla de bloqueo: {a}")),
                ),
                Err(e) => self.avisos.push(format!("pantalla de bloqueo: {e}")),
            }
        }
        if let Err(e) = self.actualizar_inicio(&pantallas) {
            self.avisos.push(format!("inicio de sesión: {e}"));
        }
    }

    /// Avisos no fatales acumulados (archivo dañado, playlists ilegibles…); se vacían al leerlos.
    pub fn tomar_avisos(&mut self) -> Vec<String> {
        std::mem::take(&mut self.avisos)
    }

    pub fn biblioteca(&self) -> &Biblioteca {
        &self.biblioteca
    }

    pub fn playlists(&self) -> &[Playlist] {
        &self.playlists
    }

    pub fn rutas(&self) -> &Rutas {
        &self.rutas
    }

    /// Relee biblioteca y playlists. Un fallo de lectura deja la lista vacía y un aviso.
    pub fn recargar(&mut self) {
        self.biblioteca = nucleo::desinstalar::biblioteca_visible(&self.rutas);
        let de_we = we::leer_playlists(&self.rutas.config_we()).unwrap_or_else(|e| {
            self.avisos.push(e.to_string());
            Vec::new()
        });
        let mias = Propias::leer(&self.rutas.playlists_propias()).unwrap_or_else(|e| {
            self.avisos.push(e.to_string());
            Propias::default()
        });
        self.playlists = propias::todas(&de_we, &mias);
        resolver_filtros(&mut self.playlists, &self.biblioteca, &self.rutas);
        let (archivo, leidas) = match Reglas::leer(&self.rutas.reglas()).and_then(|r| {
            let leidas = r.leidas()?;
            Ok((r, leidas))
        }) {
            Ok(r) => r,
            Err(e) => {
                self.avisos.push(e.to_string());
                (Reglas::default(), Vec::new())
            }
        };
        self.reglas = archivo;
        self.leidas = leidas;
        self.comandos = nucleo::comandos::Comandos::leer(&self.rutas.comandos())
            .unwrap_or_else(|e| {
                self.avisos.push(e.to_string());
                nucleo::comandos::Comandos::default()
            })
            .al_poner;
        self.salvapantallas =
            nucleo::salvapantallas::Salvapantallas::leer(&self.rutas.salvapantallas())
                .unwrap_or_else(|e| {
                    self.avisos.push(e.to_string());
                    nucleo::salvapantallas::Salvapantallas::default()
                });
    }

    /// Deja en marcha (o para) el proceso del salvapantallas según `salvapantallas.toml`: uno
    /// solo, con los minutos de ahora. Si terminó por su cuenta, se relanza como mucho una vez por
    /// minuto.
    pub fn salvapantallas(&mut self, ahora: u64) {
        let quiere = self.salvapantallas.minutos;
        if let Some((minutos, hijo)) = &mut self.salva_hijo {
            let vivo = matches!(hijo.try_wait(), Ok(None));
            if vivo && *minutos == quiere {
                return;
            }
            if vivo {
                let _ = hijo.kill();
            }
            let _ = hijo.wait();
            self.salva_hijo = None;
        }
        if quiere == 0 || ahora < self.salva_reintento {
            return;
        }
        self.salva_reintento = ahora + 60;
        let Ok(yo) = std::env::current_exe() else {
            return;
        };
        match std::process::Command::new(yo)
            .args(["salvapantallas", "vigilar", &quiere.to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .spawn()
        {
            Ok(hijo) => self.salva_hijo = Some((quiere, hijo)),
            Err(e) => self
                .avisos
                .push(format!("no se pudo lanzar el salvapantallas: {e}")),
        }
    }

    /// Lanza los comandos de `comandos.toml` para el fondo recién puesto, sin esperarlos. Los
    /// que ya terminaron se recogen aquí y en cada vuelta del rotador.
    fn lanzar_comandos(&mut self, fondo: &Fondo, pantalla: Option<i32>) {
        /// Tope de comandos a la vez: si se cuelgan, no se acumulan sin fin.
        const TOPE: usize = 16;
        self.recoger_comandos();
        // Solo si algún comando lo pide: los colores los guarda la ventana en metadatos.tsv.
        let color = nucleo::comandos::usa_color(&self.comandos)
            .then(|| {
                nucleo::metadatos::Cache::leer(&self.rutas.cache_metadatos())
                    .de(&fondo.id)
                    .map(|m| m.color)
            })
            .flatten();
        for plantilla in &self.comandos {
            if self.hijos.len() >= TOPE {
                self.avisos
                    .push("demasiados comandos sin terminar: no se lanzan más".to_owned());
                break;
            }
            let comando = nucleo::comandos::armar_con_color(plantilla, fondo, pantalla, color);
            match std::process::Command::new("sh")
                .arg("-c")
                .arg(&comando)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .spawn()
            {
                Ok(hijo) => self.hijos.push(hijo),
                Err(e) => self
                    .avisos
                    .push(format!("no se pudo lanzar «{plantilla}»: {e}")),
            }
        }
    }

    /// Recoge los comandos que ya terminaron (para que no queden zombis).
    pub fn recoger_comandos(&mut self) {
        self.hijos.retain_mut(|h| matches!(h.try_wait(), Ok(None)));
    }

    /// Qué sensores piden las reglas (`None`: no hay reglas y no hace falta mirar nada).
    pub fn necesita_reglas(&self) -> Option<Necesita> {
        (!self.leidas.is_empty()).then(|| reglas::necesita(&self.leidas))
    }

    /// Mira las reglas con lo que se sabe ahora (`contexto`; las pantallas las cuenta el
    /// servicio si hacen falta) y hace la acción de las que acaban de empezar a cumplirse.
    /// Devuelve sus nombres.
    pub fn aplicar_reglas(&mut self, mut contexto: Contexto, ahora: u64) -> Resultado<Vec<String>> {
        let Some(necesita) = self.necesita_reglas() else {
            self.en_regla.clear();
            return Ok(Vec::new());
        };
        if necesita.pantallas {
            let mut pantallas: Vec<i32> = self
                .plasma
                .escritorios()?
                .iter()
                .map(|e| e.pantalla)
                .collect();
            pantallas.sort_unstable();
            pantallas.dedup();
            contexto.pantallas = u32::try_from(pantallas.len()).unwrap_or(0);
        }
        if necesita.escritorio {
            contexto.escritorio = self.plasma.escritorio_virtual().unwrap_or(0);
        }
        let sol = self.reglas.sol(&contexto);
        let elegidas: Vec<Leida> = reglas::elegir(&self.leidas, &contexto, sol)
            .into_iter()
            .cloned()
            .collect();
        let antes = std::mem::replace(
            &mut self.en_regla,
            elegidas
                .iter()
                .map(|r| (r.pantalla, r.nombre.clone()))
                .collect(),
        );
        let mut hechas = Vec::new();
        let mut resultado = Ok(());
        for r in elegidas {
            if antes.contains(&(r.pantalla, r.nombre.clone())) {
                continue;
            }
            match self.accion_de_regla(&r.accion, r.pantalla, ahora) {
                Ok(()) => hechas.push(r.nombre),
                Err(e) => {
                    // Se reintenta en la próxima vuelta.
                    self.en_regla
                        .retain(|(p, n)| !(*p == r.pantalla && *n == r.nombre));
                    resultado = Err(Error::usuario(format!("regla «{}»: {e}", r.nombre)));
                }
            }
        }
        resultado.map(|()| hechas)
    }

    fn accion_de_regla(
        &mut self,
        accion: &Accion,
        pantalla: Option<i32>,
        ahora: u64,
    ) -> Resultado<()> {
        match accion {
            Accion::Playlist(nombre) => {
                // Si ya suena ahí (por ejemplo al reiniciar el rotador), no se cambia el fondo.
                let suena = self
                    .en_curso
                    .iter()
                    .any(|e| e.playlist.nombre == *nombre && e.pantalla == pantalla);
                if suena {
                    return Ok(());
                }
                self.reproducir(nombre, None, pantalla, ahora)
            }
            Accion::Fondo(id) => {
                if pantalla.is_none() && self.ultimo.as_deref() == Some(id) {
                    return Ok(());
                }
                self.detener_en(pantalla)?;
                self.poner(id, pantalla, ahora)
            }
            Accion::Azar => {
                let fondos = self.biblioteca.fondos();
                if fondos.is_empty() {
                    return Err(Error::usuario("no hay fondos instalados"));
                }
                let id = fondos[self.azar.indice(fondos.len())].id.clone();
                self.detener_en(pantalla)?;
                self.poner(&id, pantalla, ahora)
            }
            Accion::Detener => self.detener_en(pantalla),
            Accion::Pausar | Accion::Reanudar => self.ajustar(
                pantalla,
                &CambioPantalla {
                    pausa: Some(*accion == Accion::Pausar),
                    ..CambioPantalla::default()
                },
            ),
        }
    }

    fn fijar(&mut self, pantalla: i32, fijar: bool) -> Resultado<()> {
        if fijar {
            let hay: Vec<i32> = self
                .plasma
                .escritorios()?
                .iter()
                .map(|e| e.pantalla)
                .filter(|p| *p >= 0)
                .collect();
            if !hay.contains(&pantalla) {
                return Err(Error::usuario(format!(
                    "no encuentro la pantalla {pantalla}"
                )));
            }
            self.estado.fijadas.insert(pantalla);
        } else {
            self.estado.fijadas.remove(&pantalla);
        }
        self.guardar()
    }

    /// Para las playlists que usan esa pantalla (`None`: todas).
    fn detener_en(&mut self, pantalla: Option<i32>) -> Resultado<()> {
        let antes = self.en_curso.len();
        self.en_curso.retain(|e| !se_pisan(e.pantalla, pantalla));
        if self.en_curso.len() == antes {
            return Ok(());
        }
        self.guardar_posicion()
    }

    /// Si cambió el intervalo (o «hasta que termine») de una playlist en curso, el próximo cambio se recalcula desde el
    /// último: con un intervalo más corto que lo ya esperado, cambia en la siguiente vuelta.
    /// El orden nuevo se usa al volver a reproducirla (no se baraja a mitad de vuelta).
    fn actualizar_intervalo(&mut self, ahora: u64) {
        for e in &mut self.en_curso {
            let Some(nueva) = self
                .playlists
                .iter()
                .find(|p| p.nombre == e.playlist.nombre && p.origen == e.playlist.origen)
            else {
                continue;
            };
            if e.playlist.ajustes.intervalo_min == nueva.ajustes.intervalo_min
                && e.playlist.ajustes.al_terminar == nueva.ajustes.al_terminar
            {
                continue;
            }
            let actual = e.reproductor.actual().unwrap_or_default().to_owned();
            let antes_s = espera_de(&self.biblioteca, &e.playlist.ajustes, &actual);
            let ahora_s = espera_de(&self.biblioteca, &nueva.ajustes, &actual);
            let ultimo_cambio = e.proximo.saturating_sub(antes_s);
            e.proximo = (ultimo_cambio + ahora_s).max(ahora);
            e.playlist.ajustes.intervalo_min = nueva.ajustes.intervalo_min;
            e.playlist.ajustes.al_terminar = nueva.ajustes.al_terminar;
        }
    }

    /// Si a una playlist en curso le añadiste o quitaste fondos (o se instaló o desinstaló alguno),
    /// sigue con la lista nueva desde donde iba, sin cambiar el fondo ni la hora del próximo.
    fn actualizar_fondos(&mut self, ahora: u64) {
        let viejos = std::mem::take(&mut self.en_curso);
        for e in viejos {
            let (hay, _) = self.biblioteca.resolver(
                propias::buscar(&self.playlists, &e.playlist.nombre, Some(e.playlist.origen))
                    .map(|p| p.ids.as_slice())
                    .unwrap_or_default(),
            );
            let ids: Vec<&str> = hay.iter().map(|f| f.id.as_str()).collect();
            if ids
                == e.reproductor
                    .ids()
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>()
            {
                self.en_curso.push(e);
                continue;
            }
            match self.preparar(
                &e.playlist.nombre,
                Some(e.playlist.origen),
                e.pantalla,
                e.reproductor.posicion().clone(),
                ahora,
            ) {
                Ok(nueva) => self.en_curso.push(EnCurso {
                    proximo: e.proximo,
                    ..nueva
                }),
                // Sin fondos instalados: sigue con lo que tenía hasta que se pare.
                Err(_) => self.en_curso.push(e),
            }
        }
    }

    /// Retoma las playlists que sonaban antes de reiniciar, sin cambiar el fondo ahora.
    pub fn reanudar(&mut self, ahora: u64) -> Resultado<()> {
        let guardadas: Vec<Reproduccion> = (self.estado.reproduccion.iter())
            .chain(&self.estado.otras)
            .cloned()
            .collect();
        let mut resultado = Ok(());
        for r in guardadas {
            match self.preparar(&r.nombre, Some(r.origen), r.pantalla, r.posicion, ahora) {
                Ok(e) => self.en_curso.push(e),
                Err(e) => resultado = Err(e),
            }
        }
        if resultado.is_err() {
            self.guardar_posicion()?;
        }
        self.ultimo = self
            .en_curso
            .first()
            .and_then(|e| e.reproductor.actual().map(str::to_owned));
        resultado
    }

    pub fn atender(&mut self, peticion: Peticion, ahora: u64) -> Resultado<EstadoRotador> {
        match peticion {
            Peticion::Estado => {}
            Peticion::Poner { fondo, pantalla } => self.poner(&fondo, pantalla, ahora)?,
            Peticion::Ajustar { pantalla, cambio } => self.ajustar(pantalla, &cambio)?,
            Peticion::Motor { pantalla, motor } => self.motor(pantalla, motor)?,
            Peticion::Reproducir {
                playlist,
                origen,
                pantalla,
            } => {
                self.reproducir(&playlist, origen, pantalla, ahora)?;
            }
            Peticion::Siguiente => self.mover(ahora, |_| true, |r, azar| r.siguiente(azar))?,
            Peticion::Anterior => self.mover(ahora, |_| true, |r, azar| r.anterior(azar))?,
            Peticion::IrA { fondo } => {
                self.requiere_en_curso()?;
                let esta = |e: &EnCurso| e.reproductor.ids().contains(&fondo);
                if !self.en_curso.iter().any(esta) {
                    let nombres: Vec<&str> = self
                        .en_curso
                        .iter()
                        .map(|e| e.playlist.nombre.as_str())
                        .collect();
                    return Err(Error::usuario(format!(
                        "el fondo {fondo} no está en la playlist «{}»",
                        nombres.join("» ni en «")
                    )));
                }
                self.mover(ahora, esta, |r, _| {
                    r.ir_a(&fondo);
                    fondo.clone()
                })?;
            }
            Peticion::Detener => self.detener()?,
            Peticion::Restaurar => self.restaurar()?,
            Peticion::Fijar { pantalla, fijar } => self.fijar(pantalla, fijar)?,
            Peticion::Deshacer { pantalla } => self.deshacer(pantalla, ahora)?,
            Peticion::Recargar => {
                self.recargar();
                self.actualizar_intervalo(ahora);
                self.actualizar_fondos(ahora);
            }
        }
        Ok(self.estado_actual(ahora))
    }

    /// Segundos hasta el próximo cambio programado.
    pub fn espera(&self, ahora: u64) -> Option<u64> {
        self.en_curso
            .iter()
            .map(|e| e.proximo.saturating_sub(ahora))
            .min()
    }

    /// Cambia de fondo si toca. Devuelve el error del intento, si lo hubo.
    pub fn tick(&mut self, ahora: u64) -> Resultado<()> {
        if self.espera(ahora) != Some(0) {
            return Ok(());
        }
        let resultado = self.mover(ahora, |e| e.proximo <= ahora, |r, azar| r.siguiente(azar));
        if resultado.is_err() {
            for e in &mut self.en_curso {
                e.proximo = e.proximo.max(ahora + REINTENTO_S);
            }
        }
        resultado
    }

    /// Mira qué fondo hay puesto; si alguien lo cambió a mano, cada playlist sigue desde ahí.
    pub fn comprobar_externo(&mut self) -> Resultado<()> {
        let escritorios = self.plasma.escritorios()?;
        let puesto = |pantalla: Option<i32>| {
            escritorios
                .iter()
                .filter(|e| kde::es_nuestro(&e.plugin) && pantalla.is_none_or(|p| e.pantalla == p))
                .find_map(kde::id_de)
        };
        let mut cambio = false;
        for e in &mut self.en_curso {
            if let Some(id) = puesto(e.pantalla)
                && e.reproductor.actual() != Some(id.as_str())
            {
                e.reproductor.marcar_externo(&id);
                cambio = true;
            }
        }
        if let Some(id) = puesto(self.en_curso.first().and_then(|e| e.pantalla)) {
            self.ultimo = Some(id);
        }
        if cambio {
            self.guardar_posicion()?;
            self.al_dia_por_pantalla();
        }
        Ok(())
    }

    pub fn estado_actual(&self, ahora: u64) -> EstadoRotador {
        let fondo = self.ultimo.as_deref().map(|id| FondoActual {
            id: id.to_owned(),
            titulo: self
                .biblioteca
                .por_id(id)
                .map_or_else(|| id.to_owned(), |f| f.titulo.clone()),
        });
        let mut infos = self.en_curso.iter().map(|e| InfoReproduccion {
            nombre: e.playlist.nombre.clone(),
            origen: e.playlist.origen,
            pantalla: e.pantalla,
            lugar: e.reproductor.lugar().unwrap_or(0),
            total: e.reproductor.ids().len(),
            faltan: e.faltan,
            intervalo_min: e.playlist.ajustes.intervalo_min,
            orden: e.playlist.ajustes.orden,
            segundos_restantes: e.proximo.saturating_sub(ahora),
        });
        EstadoRotador {
            fondo,
            reproduccion: infos.next(),
            otras: infos.collect(),
            hay_respaldo: self.estado.respaldo.is_some() || self.rutas.respaldo_tema().is_file(),
            fijadas: self.estado.fijadas.iter().copied().collect(),
            puede_deshacer: !self.estado.historial.es_vacio(),
        }
    }

    /// Lee del escritorio qué fondo hay (para `estado` sin rotador).
    pub fn leer_fondo_puesto(&mut self) -> Resultado<()> {
        let escritorios = self.plasma.escritorios()?;
        self.ultimo = escritorios
            .iter()
            .filter(|e| kde::es_nuestro(&e.plugin))
            .find_map(kde::id_de);
        Ok(())
    }

    // --- interno ---------------------------------------------------------------------------

    fn fondo(&self, id: &str) -> Resultado<Fondo> {
        self.biblioteca
            .por_id(id)
            .cloned()
            .ok_or_else(|| Error::usuario(format!("no encuentro el fondo {id} (¿está instalado?)")))
    }

    fn requiere_en_curso(&self) -> Resultado<()> {
        if self.en_curso.is_empty() {
            return Err(Error::usuario(
                "no se está reproduciendo ninguna playlist (usa: wallux reproducir <playlist>)",
            ));
        }
        Ok(())
    }

    /// Guarda el fondo de cada pantalla antes del primer cambio, para poder volver a ella.
    fn respaldar(&mut self) -> Resultado<()> {
        if self.estado.respaldo.is_none() {
            let escritorios = self.plasma.escritorios()?;
            self.estado.respaldo = Some(escritorios);
            self.guardar()?;
        }
        Ok(())
    }

    /// Pasa las pantallas al motor pedido con el mismo fondo; `restaurar` devuelve el plugin.
    fn motor(&mut self, pantalla: Option<i32>, motor: kde::Motor) -> Resultado<()> {
        let destinos = self.plasma.destinos(pantalla)?;
        self.respaldar()?;
        self.plasma.cambiar_motor(motor, &destinos)?;
        Ok(())
    }

    fn ajustar(&mut self, pantalla: Option<i32>, cambio: &CambioPantalla) -> Resultado<()> {
        cambio.validar()?;
        if cambio.vacio() {
            return Err(Error::usuario("no se indicó ningún ajuste que cambiar"));
        }
        let destinos = self.plasma.destinos(pantalla)?;
        self.respaldar()?;
        // Un respaldo de antes de que existieran los ajustes no los tiene: se completan con los de
        // ahora, que aún no se han tocado, para que «restaurar» también los devuelva.
        if let Some(respaldo) = self.estado.respaldo.as_mut()
            && respaldo.iter().any(|e| e.ajustes.is_none())
        {
            for e in respaldo.iter_mut().filter(|e| e.ajustes.is_none()) {
                e.ajustes = destinos
                    .iter()
                    .find(|d| d.id == e.id)
                    .and_then(|d| d.ajustes);
            }
            self.guardar()?;
        }
        // «Extender» solo tiene sentido en todas las pantallas a la vez.
        let destinos = if cambio.extender.is_some() && pantalla.is_some() {
            self.plasma.destinos(None)?
        } else {
            destinos
        };
        self.plasma.ajustar(cambio, &destinos)
    }

    fn aplicar(&mut self, id: &str, pantalla: Option<i32>) -> Resultado<()> {
        let fondo = self.fondo(id)?;
        let mut destinos = self.plasma.destinos_para_poner(pantalla)?;
        // Lo que va a todas se salta las fijadas; pedirla por su número sí la cambia.
        if pantalla.is_none() && !self.estado.fijadas.is_empty() {
            destinos.retain(|e| !self.estado.fijadas.contains(&e.pantalla));
            if destinos.is_empty() {
                return Err(Error::usuario(
                    "todas las pantallas están fijadas (suéltalas con: wallux soltar <pantalla>)",
                ));
            }
        }
        self.respaldar()?;
        let antes: Vec<(i32, String)> = (destinos.iter())
            .filter_map(|e| Some((e.pantalla, kde::id_de(e)?)))
            .collect();
        self.plasma.poner(&fondo, &destinos)?;
        if self.anotar
            && self.estado.historial.anotar(unix_ahora(), &fondo.id, antes)
            && let Err(e) = self.guardar()
        {
            self.avisos.push(format!("historial: {e}"));
        }
        // La pantalla de bloqueo sigue a la principal. Si falla, el fondo ya está puesto.
        let principal = pantalla.unwrap_or(0) == 0 && destinos.iter().any(|e| e.pantalla == 0);
        if principal
            && let Err(e) =
                kde::bloqueo::seguir(&*self.bloqueo, &self.rutas.respaldo_bloqueo(), &fondo)
        {
            self.avisos.push(format!("pantalla de bloqueo: {e}"));
        }
        self.al_dia_por_pantalla();
        if !self.comandos.is_empty() {
            self.lanzar_comandos(&fondo, pantalla);
        }
        self.ultimo = Some(fondo.id);
        Ok(())
    }

    /// Saca el último paso del historial y devuelve cada pantalla a lo que tenía. Se trata como un
    /// fondo puesto a mano: la playlist que suene sigue desde ahí.
    fn deshacer(&mut self, pantalla: Option<i32>, ahora: u64) -> Resultado<()> {
        let paso = self.estado.historial.deshacer(pantalla).ok_or_else(|| {
            Error::usuario(match pantalla {
                Some(p) => format!("no hay ningún cambio de fondo que deshacer en la pantalla {p}"),
                None => "no hay ningún cambio de fondo que deshacer".to_owned(),
            })
        })?;
        self.guardar()?;
        self.anotar = false;
        let resultado = (paso.antes.iter()).try_for_each(|(p, id)| self.poner(id, Some(*p), ahora));
        self.anotar = true;
        resultado
    }

    fn poner(&mut self, id: &str, pantalla: Option<i32>, ahora: u64) -> Resultado<()> {
        self.aplicar(id, pantalla)?;
        // Con un fondo distinto en cada pantalla ya no hay nada que extender.
        if pantalla.is_some() {
            self.extender(false)?;
        }
        let mut cambio = false;
        for e in &mut self.en_curso {
            if se_pisan(e.pantalla, pantalla) {
                e.reproductor.marcar_externo(id);
                e.proximo = ahora + espera_de(&self.biblioteca, &e.playlist.ajustes, id);
                cambio = true;
            }
        }
        if cambio {
            self.guardar_posicion()?;
        }
        Ok(())
    }

    /// Extiende el fondo por todas las pantallas, o deja de hacerlo. Si ya está así, no hace nada.
    fn extender(&mut self, si: bool) -> Resultado<()> {
        let distinto = (self.plasma.destinos(None)?.iter())
            .any(|e| e.ajustes.is_some_and(|a| a.extender != si));
        if !distinto {
            return Ok(());
        }
        self.ajustar(
            None,
            &CambioPantalla {
                extender: Some(si),
                ..CambioPantalla::default()
            },
        )
    }

    fn preparar(
        &mut self,
        nombre: &str,
        origen: Option<Origen>,
        pantalla: Option<i32>,
        posicion: Posicion,
        ahora: u64,
    ) -> Resultado<EnCurso> {
        let playlist = propias::buscar(&self.playlists, nombre, origen)?.clone();
        let (hay, faltan) = self.biblioteca.resolver(&playlist.ids);
        let ids: Vec<String> = hay.iter().map(|f| f.id.clone()).collect();
        let faltan = faltan.len();
        let reproductor =
            Reproductor::nuevo(&ids, playlist.ajustes.orden, posicion).ok_or_else(|| {
                Error::usuario(format!("la playlist «{nombre}» no tiene fondos instalados"))
            })?;
        let proximo = ahora + u64::from(playlist.ajustes.intervalo_min) * 60;
        Ok(EnCurso {
            playlist,
            pantalla,
            reproductor,
            faltan,
            proximo,
        })
    }

    fn reproducir(
        &mut self,
        nombre: &str,
        origen: Option<Origen>,
        pantalla: Option<i32>,
        ahora: u64,
    ) -> Resultado<()> {
        let playlist = propias::buscar(&self.playlists, nombre, origen)?;
        let extendida = playlist.extender;
        let pantalla = if extendida {
            None
        } else {
            pantalla.or(playlist.pantalla)
        };
        self.plasma.destinos_para_poner(pantalla)?;
        let nueva = self.preparar(nombre, origen, pantalla, Posicion::default(), ahora)?;
        // La nueva sustituye a las que usan su pantalla; las de otras pantallas siguen.
        let (pisadas, siguen): (Vec<_>, Vec<_>) = std::mem::take(&mut self.en_curso)
            .into_iter()
            .partition(|e| se_pisan(e.pantalla, pantalla));
        let venia_extendida = pisadas.iter().any(|e| e.playlist.extender);
        self.en_curso = siguen;
        self.en_curso.push(nueva);
        let n = self.en_curso.len() - 1;
        let mut resultado = self.mover_una(n, ahora, |r, azar| r.siguiente(azar));
        // Un «extender» puesto a mano se respeta en las playlists que no dicen nada.
        if resultado.is_ok() && (extendida || pantalla.is_some() || venia_extendida) {
            resultado = self.extender(extendida);
        }
        if resultado.is_err() {
            self.en_curso.pop();
            self.en_curso.extend(pisadas);
        }
        self.guardar_posicion()?;
        resultado
    }

    /// Mueve las playlists en curso que cumplan `cuales`.
    fn mover(
        &mut self,
        ahora: u64,
        cuales: impl Fn(&EnCurso) -> bool,
        paso: impl Fn(&mut Reproductor, &mut dyn Azar) -> String,
    ) -> Resultado<()> {
        self.requiere_en_curso()?;
        let mut resultado = Ok(());
        // Al revés, para que el «último fondo» sea el de la primera.
        for i in (0..self.en_curso.len()).rev() {
            if cuales(&self.en_curso[i])
                && let Err(e) = self.mover_una(i, ahora, &paso)
            {
                resultado = Err(e);
            }
        }
        self.guardar_posicion()?;
        resultado
    }

    fn mover_una(
        &mut self,
        i: usize,
        ahora: u64,
        paso: impl Fn(&mut Reproductor, &mut dyn Azar) -> String,
    ) -> Resultado<()> {
        let e = &mut self.en_curso[i];
        let id = paso(&mut e.reproductor, &mut *self.azar);
        e.proximo = ahora + espera_de(&self.biblioteca, &e.playlist.ajustes, &id);
        let pantalla = e.pantalla;
        self.aplicar(&id, pantalla)
    }

    fn guardar_posicion(&mut self) -> Resultado<()> {
        let mut todas = self.en_curso.iter().map(|e| Reproduccion {
            nombre: e.playlist.nombre.clone(),
            origen: e.playlist.origen,
            pantalla: e.pantalla,
            posicion: e.reproductor.posicion().clone(),
        });
        self.estado.reproduccion = todas.next();
        self.estado.otras = todas.collect();
        self.guardar()
    }

    fn detener(&mut self) -> Resultado<()> {
        self.en_curso.clear();
        self.estado.reproduccion = None;
        self.estado.otras.clear();
        self.guardar()
    }

    fn restaurar(&mut self) -> Resultado<()> {
        self.detener()?;
        // Los colores del Estudio o de la tecla T también son un cambio al escritorio.
        let colores = kde::colores::quitar(&*self.colores, &self.rutas.respaldo_tema())?;
        let Some(respaldo) = self.estado.respaldo.clone() else {
            if colores.is_some() {
                return Ok(());
            }
            return Err(Error::usuario(
                "no hay nada que restaurar: el gestor no ha cambiado el fondo",
            ));
        };
        self.plasma.restaurar(&respaldo)?;
        self.estado.respaldo = None;
        self.ultimo = respaldo
            .iter()
            .filter(|e| kde::es_nuestro(&e.plugin))
            .find_map(kde::id_de);
        self.guardar()
    }

    fn guardar(&self) -> Resultado<()> {
        self.estado.guardar(&self.rutas.archivo_estado())
    }
}

/// Segundos desde 1970, solo para enseñar cuándo fue cada paso del historial.
fn unix_ahora() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Llena las playlists filtradas. La caché de medidas solo se lee si alguna playlist es filtrada.
pub fn resolver_filtros(playlists: &mut [Playlist], biblioteca: &we::Biblioteca, rutas: &Rutas) {
    if playlists.iter().all(|p| p.filtro.is_none()) {
        return;
    }
    let cache = nucleo::metadatos::Cache::leer(&rutas.cache_metadatos());
    propias::resolver_filtros(playlists, biblioteca, |f| Some(cache.o_leer(f)));
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use nucleo::we::{Ajustes, Fondo, Tipo};

    fn caja(tipo: [u8; 4], contenido: &[u8]) -> Vec<u8> {
        let mut v = u32::try_from(contenido.len() + 8)
            .unwrap()
            .to_be_bytes()
            .to_vec();
        v.extend_from_slice(&tipo);
        v.extend_from_slice(contenido);
        v
    }

    #[test]
    fn hasta_que_termine_usa_lo_que_dura_el_video() {
        let dir = std::env::temp_dir().join(format!("wallux-espera-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // moov > mvhd con escala 1000 y 42 500 ms.
        let mut mvhd = vec![0u8; 12];
        mvhd.extend_from_slice(&1000u32.to_be_bytes());
        mvhd.extend_from_slice(&42_500u32.to_be_bytes());
        mvhd.extend_from_slice(&[0u8; 80]);
        std::fs::write(dir.join("v.mp4"), caja(*b"moov", &caja(*b"mvhd", &mvhd))).unwrap();
        let fondo = |id: &str, tipo| Fondo {
            id: id.into(),
            titulo: id.into(),
            tipo,
            carpeta: dir.clone(),
            archivo: "v.mp4".into(),
            vista_previa: None,
            etiquetas: Vec::new(),
        };
        let b = Biblioteca::nueva(vec![fondo("v", Tipo::Video), fondo("e", Tipo::Scene)]);
        let mut a = Ajustes {
            intervalo_min: 5,
            ..Ajustes::default()
        };
        assert_eq!(espera_de(&b, &a, "v"), 300);
        a.al_terminar = true;
        assert_eq!(espera_de(&b, &a, "v"), 44);
        // Una escena, o un fondo que no está, sigue con el intervalo.
        assert_eq!(espera_de(&b, &a, "e"), 300);
        assert_eq!(espera_de(&b, &a, "x"), 300);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
