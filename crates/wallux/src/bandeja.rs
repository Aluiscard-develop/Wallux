//! `wallux-bandeja` (o `wallux bandeja`): icono en la bandeja de Plasma (`StatusNotifierItem`)
//! con un menú para abrir Wallux y mover la playlist.
//!
//! Es un binario aparte del rotador: enlazar `ksni` en `wallux` le subía ~0,9 MB de RSS aunque no
//! lo usara. El hilo de `ksni` solo recoge
//! clics y los manda por un canal, y el bucle principal hace el trabajo lanzando los mismos
//! comandos que la CLI (`wallux siguiente`, `wallux-ventana --selector`…). Así la bandeja no
//! duplica la lógica y lo que hace es exactamente lo que harías en la terminal. El estado sale del
//! socket del rotador cada [`REFRESCO`].

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::time::Duration;

use ksni::blocking::TrayMethods;
use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{MenuItem, ToolTip};
use nucleo::protocolo::{EstadoRotador, Peticion};
use nucleo::rutas::Rutas;
use nucleo::{Error, Resultado};

use crate::cliente;

pub const REFRESCO: Duration = Duration::from_secs(5);
/// El archivo de XDG Autostart (lo lee Plasma al iniciar la sesión).
pub const ARRANQUE: &str = "wallux-bandeja.desktop";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Orden {
    Abrir,
    Selector,
    Pantallas,
    Siguiente,
    Anterior,
    Pausa,
    Arranque(bool),
    Salir,
}

/// Qué programa lanza cada orden: la ventana o este mismo binario.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Programa {
    Ventana,
    Wallux,
}

impl Orden {
    /// El comando que la cumple. `None`: se resuelve sin lanzar nada (arranque y salir).
    pub fn comando(self) -> Option<(Programa, &'static [&'static str])> {
        Some(match self {
            Orden::Abrir => (Programa::Ventana, &[]),
            Orden::Selector => (Programa::Ventana, &["--selector"]),
            Orden::Pantallas => (Programa::Ventana, &["--pantallas"]),
            Orden::Siguiente => (Programa::Wallux, &["siguiente"]),
            Orden::Anterior => (Programa::Wallux, &["anterior"]),
            Orden::Pausa => (Programa::Wallux, &["pausa"]),
            Orden::Arranque(_) | Orden::Salir => return None,
        })
    }
}

/// `None`: el rotador no está en marcha.
pub fn linea(estado: Option<&EstadoRotador>) -> String {
    let Some(estado) = estado else {
        return "El rotador no está en marcha".to_owned();
    };
    let mut partes = vec![];
    if let Some(f) = &estado.fondo {
        partes.push(f.titulo.clone());
    }
    match estado.reproducciones().count() {
        0 => partes.push("sin playlist".to_owned()),
        1 => {
            let r = estado.reproducciones().next().expect("hay una");
            partes.push(format!("{} {}/{}", r.nombre, r.lugar, r.total));
        }
        n => partes.push(format!("{n} playlists")),
    }
    partes.join(" · ")
}

pub struct Bandeja {
    /// `None`: el rotador no está en marcha.
    pub estado: Option<EstadoRotador>,
    pub arranque: bool,
    pub error: String,
    envio: Sender<Orden>,
}

impl Bandeja {
    pub fn new(envio: Sender<Orden>) -> Self {
        Bandeja {
            estado: None,
            arranque: false,
            error: String::new(),
            envio,
        }
    }

    fn mandar(&self, orden: Orden) {
        let _ = self.envio.send(orden);
    }

    fn hay_playlist(&self) -> bool {
        self.estado
            .as_ref()
            .is_some_and(|e| e.reproducciones().next().is_some())
    }
}

fn entrada(texto: &str, icono: &str, activa: bool, orden: Option<Orden>) -> MenuItem<Bandeja> {
    StandardItem {
        label: texto.to_owned(),
        icon_name: icono.to_owned(),
        enabled: activa,
        activate: Box::new(move |b: &mut Bandeja| {
            if let Some(o) = orden {
                b.mandar(o);
            }
        }),
        ..Default::default()
    }
    .into()
}

impl ksni::Tray for Bandeja {
    fn id(&self) -> String {
        "wallux".into()
    }

    fn title(&self) -> String {
        "Wallux".into()
    }

    fn icon_name(&self) -> String {
        "wallux".into()
    }

    fn category(&self) -> ksni::Category {
        ksni::Category::ApplicationStatus
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            title: "Wallux".into(),
            description: linea(self.estado.as_ref()),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        self.mandar(Orden::Abrir);
    }

    /// Rueda hacia abajo: el fondo siguiente; hacia arriba, el anterior.
    fn scroll(&mut self, delta: i32, orientation: ksni::Orientation) {
        if orientation == ksni::Orientation::Vertical && delta != 0 && self.hay_playlist() {
            self.mandar(if delta < 0 {
                Orden::Siguiente
            } else {
                Orden::Anterior
            });
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let playlist = self.hay_playlist();
        let mut m = vec![entrada(&linea(self.estado.as_ref()), "", false, None)];
        if !self.error.is_empty() {
            m.push(entrada(&format!("⚠ {}", self.error), "", false, None));
        }
        m.extend([
            MenuItem::Separator,
            entrada("Abrir Wallux", "wallux", true, Some(Orden::Abrir)),
            entrada(
                "Selector de fondos",
                "preferences-desktop-wallpaper",
                true,
                Some(Orden::Selector),
            ),
            entrada("Pantallas", "video-display", true, Some(Orden::Pantallas)),
            MenuItem::Separator,
            entrada(
                "Siguiente fondo",
                "media-skip-forward",
                playlist,
                Some(Orden::Siguiente),
            ),
            entrada(
                "Fondo anterior",
                "media-skip-backward",
                playlist,
                Some(Orden::Anterior),
            ),
            entrada(
                "Pausar o reanudar el fondo",
                "media-playback-pause",
                true,
                Some(Orden::Pausa),
            ),
            MenuItem::Separator,
        ]);
        let arranque = self.arranque;
        m.push(
            CheckmarkItem {
                label: "Arrancar con la sesión".into(),
                checked: arranque,
                activate: Box::new(move |b: &mut Bandeja| b.mandar(Orden::Arranque(!arranque))),
                ..Default::default()
            }
            .into(),
        );
        m.push(entrada(
            "Quitar de la bandeja",
            "window-close",
            true,
            Some(Orden::Salir),
        ));
        m
    }
}

pub fn ruta_arranque(config_usuario: &Path) -> PathBuf {
    config_usuario.join("autostart").join(ARRANQUE)
}

/// Comillas de la especificación de Desktop Entry para `Exec`.
fn entre_comillas(exe: &Path) -> String {
    let s = exe.to_string_lossy();
    if !s
        .chars()
        .any(|c| c.is_whitespace() || "\"'\\$`".contains(c))
    {
        return s.into_owned();
    }
    let mut escapado = String::from('"');
    for c in s.chars() {
        if "\"\\$`".contains(c) {
            escapado.push('\\');
        }
        escapado.push(c);
    }
    escapado.push('"');
    escapado
}

pub fn texto_arranque(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Wallux (bandeja)\n\
         Comment=Icono de Wallux en la bandeja del sistema\n\
         Exec={}\n\
         Icon=wallux\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n",
        entre_comillas(exe)
    )
}

/// Pone o quita el arranque con la sesión. Solo toca [`ARRANQUE`].
pub fn arranque(config_usuario: &Path, exe: &Path, si: bool) -> Resultado<()> {
    let ruta = ruta_arranque(config_usuario);
    if si {
        return nucleo::escribir_atomico(&ruta, texto_arranque(exe).as_bytes());
    }
    match std::fs::remove_file(&ruta) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(Error::io(&ruta, &e)),
        _ => Ok(()),
    }
}

/// Lo que dice un comando de la CLI al fallar, sin el «wallux: » del principio.
pub fn mensaje_de_error(stderr: &str) -> String {
    let linea = stderr
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("");
    let linea = linea.strip_prefix("wallux: ").unwrap_or(linea);
    linea
        .strip_prefix("error: ")
        .unwrap_or(linea)
        .trim()
        .to_owned()
}

struct Bucle {
    rutas: Rutas,
    /// Este binario, para el arranque con la sesión.
    exe: PathBuf,
    /// `wallux`, que cumple siguiente, anterior y pausa.
    cli: PathBuf,
    /// Ventanas abiertas desde la bandeja: se recogen al cerrarse para que no queden zombis.
    hijos: Vec<Child>,
    error: String,
}

impl Bucle {
    fn estado(&self) -> Option<EstadoRotador> {
        cliente::pedir(&self.rutas.socket(), Peticion::Estado)
            .ok()
            .flatten()
    }

    fn atender(&mut self, orden: Orden) {
        self.error.clear();
        if let Err(e) = self.cumplir(orden) {
            let texto = e.to_string();
            eprintln!("wallux-bandeja: {texto}");
            self.error = texto;
        }
    }

    fn cumplir(&mut self, orden: Orden) -> Resultado<()> {
        if let Orden::Arranque(si) = orden {
            return arranque(&self.rutas.config_usuario, &self.exe, si);
        }
        let Some((programa, args)) = orden.comando() else {
            return Ok(());
        };
        match programa {
            Programa::Ventana => {
                let ventana = crate::ruta_de("wallux-ventana");
                let hijo = Command::new(&ventana)
                    .args(args)
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                    .map_err(|e| {
                        Error::sistema(format!("no se pudo abrir {}: {e}", ventana.display()))
                    })?;
                self.hijos.push(hijo);
                Ok(())
            }
            Programa::Wallux => {
                let salida = Command::new(&self.cli)
                    .args(args)
                    .stdin(Stdio::null())
                    .output()
                    .map_err(|e| Error::sistema(format!("no se pudo ejecutar wallux: {e}")))?;
                if salida.status.success() {
                    Ok(())
                } else {
                    Err(Error::sistema(mensaje_de_error(&String::from_utf8_lossy(
                        &salida.stderr,
                    ))))
                }
            }
        }
    }

    fn recoger(&mut self) {
        self.hijos.retain_mut(|h| matches!(h.try_wait(), Ok(None)));
    }
}

/// Bucle de la bandeja; vuelve al elegir «Quitar de la bandeja».
pub fn ejecutar(rutas: Rutas) -> Resultado<()> {
    let candado = rutas.runtime.join("wallux-bandeja.sock");
    if std::os::unix::net::UnixStream::connect(&candado).is_ok() {
        println!("La bandeja de Wallux ya está en marcha.");
        return Ok(());
    }
    // El socket solo sirve de candado: mientras viva, otra `wallux bandeja` sale sin hacer nada.
    let _candado = crate::rotador::abrir_socket(&candado)?;
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("wallux-bandeja"));
    let mut bucle = Bucle {
        rutas,
        exe,
        cli: crate::ruta_de("wallux"),
        hijos: vec![],
        error: String::new(),
    };
    let (envio, recibo) = mpsc::channel();
    let mut bandeja = Bandeja::new(envio);
    bandeja.estado = bucle.estado();
    bandeja.arranque = ruta_arranque(&bucle.rutas.config_usuario).exists();
    // Al arrancar con la sesión, la bandeja de Plasma puede no estar lista todavía.
    let mango = bandeja
        .assume_sni_available(true)
        .spawn()
        .map_err(|e| Error::sistema(format!("no se pudo poner el icono en la bandeja: {e}")))?;
    loop {
        match recibo.recv_timeout(REFRESCO) {
            Ok(Orden::Salir) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(orden) => bucle.atender(orden),
            Err(RecvTimeoutError::Timeout) => {}
        }
        bucle.recoger();
        let estado = bucle.estado();
        let arranque = ruta_arranque(&bucle.rutas.config_usuario).exists();
        let error = bucle.error.clone();
        // ksni compara con lo anterior y solo emite por D-Bus lo que cambió.
        mango.update(|b| (b.estado, b.arranque, b.error) = (estado, arranque, error));
    }
    mango.shutdown().wait();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nucleo::protocolo::{FondoActual, InfoReproduccion};

    fn reproduccion(nombre: &str) -> InfoReproduccion {
        InfoReproduccion {
            nombre: nombre.into(),
            origen: nucleo::propias::Origen::Propia,
            pantalla: None,
            lugar: 3,
            total: 20,
            faltan: 0,
            intervalo_min: 10,
            orden: nucleo::we::Orden::Aleatorio,
            segundos_restantes: 60,
        }
    }

    fn con_playlist() -> EstadoRotador {
        EstadoRotador {
            fondo: Some(FondoActual {
                id: "123".into(),
                titulo: "Atardecer".into(),
            }),
            reproduccion: Some(reproduccion("Favoritos")),
            ..Default::default()
        }
    }

    fn etiquetas(b: &Bandeja) -> Vec<(String, bool)> {
        ksni::Tray::menu(b)
            .into_iter()
            .filter_map(|m| match m {
                MenuItem::Standard(s) => Some((s.label, s.enabled)),
                MenuItem::Checkmark(c) => Some((
                    format!("[{}] {}", if c.checked { "x" } else { " " }, c.label),
                    c.enabled,
                )),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn linea_de_estado() {
        assert_eq!(linea(None), "El rotador no está en marcha");
        assert_eq!(linea(Some(&con_playlist())), "Atardecer · Favoritos 3/20");
        let mut e = con_playlist();
        e.reproduccion = None;
        assert_eq!(linea(Some(&e)), "Atardecer · sin playlist");
        e.reproduccion = Some(reproduccion("A"));
        e.otras = vec![reproduccion("B")];
        assert_eq!(linea(Some(&e)), "Atardecer · 2 playlists");
    }

    #[test]
    fn menu_sin_y_con_playlist() {
        let (envio, recibo) = mpsc::channel();
        let mut b = Bandeja::new(envio);
        let l = etiquetas(&b);
        assert_eq!(l[0], ("El rotador no está en marcha".into(), false));
        assert!(l.contains(&("Abrir Wallux".into(), true)));
        assert!(l.contains(&("Siguiente fondo".into(), false)));
        assert!(l.contains(&("Pausar o reanudar el fondo".into(), true)));
        assert!(l.contains(&("[ ] Arrancar con la sesión".into(), true)));

        b.estado = Some(con_playlist());
        b.arranque = true;
        b.error = "el rotador no respondió".into();
        let l = etiquetas(&b);
        assert!(l.contains(&("⚠ el rotador no respondió".into(), false)));
        assert!(l.contains(&("Siguiente fondo".into(), true)));
        assert!(l.contains(&("Fondo anterior".into(), true)));
        assert!(l.contains(&("[x] Arrancar con la sesión".into(), true)));

        ksni::Tray::scroll(&mut b, -1, ksni::Orientation::Vertical);
        ksni::Tray::scroll(&mut b, 1, ksni::Orientation::Vertical);
        ksni::Tray::scroll(&mut b, 1, ksni::Orientation::Horizontal);
        ksni::Tray::activate(&mut b, 0, 0);
        let recibido: Vec<_> = recibo.try_iter().collect();
        assert_eq!(recibido, [Orden::Siguiente, Orden::Anterior, Orden::Abrir]);
    }

    #[test]
    fn la_rueda_no_hace_nada_sin_playlist() {
        let (envio, recibo) = mpsc::channel();
        let mut b = Bandeja::new(envio);
        ksni::Tray::scroll(&mut b, -1, ksni::Orientation::Vertical);
        assert!(recibo.try_recv().is_err());
    }

    #[test]
    fn cada_orden_lanza_su_comando() {
        assert_eq!(Orden::Abrir.comando(), Some((Programa::Ventana, &[][..])));
        assert_eq!(
            Orden::Selector.comando(),
            Some((Programa::Ventana, &["--selector"][..]))
        );
        assert_eq!(
            Orden::Pantallas.comando(),
            Some((Programa::Ventana, &["--pantallas"][..]))
        );
        assert_eq!(
            Orden::Siguiente.comando(),
            Some((Programa::Wallux, &["siguiente"][..]))
        );
        assert_eq!(
            Orden::Anterior.comando(),
            Some((Programa::Wallux, &["anterior"][..]))
        );
        assert_eq!(
            Orden::Pausa.comando(),
            Some((Programa::Wallux, &["pausa"][..]))
        );
        assert_eq!(Orden::Arranque(true).comando(), None);
        assert_eq!(Orden::Salir.comando(), None);
    }

    #[test]
    fn errores_de_la_cli_sin_prefijo() {
        assert_eq!(
            mensaje_de_error("wallux: el rotador no está en marcha: systemctl\n"),
            "el rotador no está en marcha: systemctl"
        );
        assert_eq!(
            mensaje_de_error("wallux: error: sin D-Bus\n\n"),
            "sin D-Bus"
        );
        assert_eq!(mensaje_de_error(""), "");
    }

    #[test]
    fn exec_con_y_sin_espacios() {
        assert!(
            texto_arranque(Path::new("/home/a/.local/bin/wallux-bandeja"))
                .contains("Exec=/home/a/.local/bin/wallux-bandeja\n")
        );
        assert!(
            texto_arranque(Path::new("/home/a b/wal\"lux-bandeja"))
                .contains("Exec=\"/home/a b/wal\\\"lux-bandeja\"\n")
        );
    }

    #[test]
    fn arranque_se_pone_y_se_quita() {
        let dir = tempfile::tempdir().unwrap();
        let exe = Path::new("/usr/bin/wallux-bandeja");
        let ruta = ruta_arranque(dir.path());
        assert!(!ruta.exists());
        arranque(dir.path(), exe, true).unwrap();
        assert!(
            std::fs::read_to_string(&ruta)
                .unwrap()
                .starts_with("[Desktop Entry]\n")
        );
        arranque(dir.path(), exe, false).unwrap();
        arranque(dir.path(), exe, false).unwrap();
        assert!(!ruta.exists());
    }
}
