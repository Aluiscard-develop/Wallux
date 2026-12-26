//! Desinstalar un fondo: los del Workshop se ocultan y se abre su página de Steam para
//! desuscribirse (Steam borra los archivos); los proyectos propios van a la papelera; los que trae
//! Wallpaper Engine solo se ocultan (sus archivos son de la instalación de Wallpaper Engine).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use nucleo::desinstalar::{Ocultos, Procedencia, biblioteca_visible, procedencia};
use nucleo::rutas::Rutas;
use nucleo::{Error, Resultado};

/// Lo que se hace fuera del programa, separado para poder probarlo.
pub trait Sistema {
    fn abrir(&self, url: &str) -> Resultado<()>;
    fn a_la_papelera(&self, ruta: &Path) -> Resultado<()>;
    /// Diálogo para elegir un fondo que agregar; `None` si se cancela.
    fn elegir_fondo(&self) -> Resultado<Option<PathBuf>> {
        Ok(None)
    }
    /// Diálogo para elegir un archivo de esos tipos (`*.png *.mp4`); `None` si se cancela.
    fn elegir_archivo(&self, _filtro: &str) -> Resultado<Option<PathBuf>> {
        Ok(None)
    }
    /// Quien baja los enlaces: una función suelta, porque se llama desde otro hilo.
    fn bajador(&self) -> crate::enlace::Bajador {
        crate::enlace::bajar
    }
    /// Diálogo para elegir una carpeta; `None` si se cancela.
    fn elegir_carpeta(&self, _titulo: &str) -> Resultado<Option<PathBuf>> {
        Ok(None)
    }
    /// ¿Arranca el rotador con la sesión? `None` si no se sabe (sin systemd de usuario).
    fn rotador_con_sesion(&self) -> Option<bool> {
        None
    }
    /// Que arranque (y arrancarlo ya) o que deje de arrancar con la sesión (sin pararlo).
    fn poner_rotador_con_sesion(&self, _si: bool) -> Resultado<()> {
        Ok(())
    }
    /// Si el rotador está en marcha, que vuelva a arrancar (p. ej. con otra carpeta de Steam).
    fn reiniciar_rotador(&self) -> Resultado<()> {
        Ok(())
    }
}

/// Página del Workshop de Wallpaper Engine en el cliente de Steam: al suscribirte, Steam descarga
/// el fondo a la carpeta del Workshop y Wallux lo ve al recargar.
pub const WORKSHOP: &str = "steam://url/SteamWorkshopPage/431960";

const FILTRO: &str = "*.png *.jpg *.jpeg *.webp *.gif *.bmp *.mp4 *.webm *.mkv *.mov *.avi *.m4v \
                      *.glsl *.frag *.fs *.shader *.glb *.gltf \
                      project.json index.html";

/// Lanza un diálogo y devuelve lo que escribió en la salida; `None` si no existe el programa o
/// se canceló.
fn dialogo(programa: &str, args: &[&str]) -> Resultado<Option<PathBuf>> {
    let salida = match Command::new(programa)
        .args(args)
        .stderr(Stdio::null())
        .output()
    {
        Ok(salida) => salida,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(Error::sistema(format!(
                "no se pudo ejecutar {programa}: {e}"
            )));
        }
    };
    let texto = String::from_utf8_lossy(&salida.stdout);
    let ruta = texto.trim_end_matches(['\n', '\r']);
    Ok((salida.status.success() && !ruta.is_empty()).then(|| PathBuf::from(ruta)))
}

fn hay(programa: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|rutas| {
        std::env::split_paths(&rutas).any(|carpeta| carpeta.join(programa).is_file())
    })
}

/// `xdg-open` para abrir Steam y `gio trash` (o `kioclient`) para la papelera.
pub struct SistemaReal;

fn lanzar(programa: &str, args: &[&str]) -> Resultado<bool> {
    match Command::new(programa)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(estado) => Ok(estado.success()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::sistema(format!(
            "no se pudo ejecutar {programa}: {e}"
        ))),
    }
}

impl Sistema for SistemaReal {
    fn abrir(&self, url: &str) -> Resultado<()> {
        // Se lanza sin esperar: si Steam no está abierto, xdg-open tarda lo que tarde en arrancar.
        Command::new("xdg-open")
            .arg(url)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(drop)
            .map_err(|e| Error::sistema(format!("no se pudo abrir Steam: {e}")))
    }

    fn a_la_papelera(&self, ruta: &Path) -> Resultado<()> {
        let texto = ruta.to_string_lossy();
        if lanzar("gio", &["trash", &texto])? || lanzar("kioclient", &["move", &texto, "trash:/"])?
        {
            return Ok(());
        }
        Err(Error::sistema(format!(
            "no se pudo mandar a la papelera {texto}"
        )))
    }

    fn elegir_fondo(&self) -> Resultado<Option<PathBuf>> {
        let orden = "wallux agregar <ruta>";
        elegir("Agregar fondo a Wallux", "Fondos", FILTRO, orden)
    }

    fn elegir_archivo(&self, filtro: &str) -> Resultado<Option<PathBuf>> {
        let orden = "wallux propiedades <id> <clave> <ruta>";
        elegir("Elegir archivo", "Archivos", filtro, orden)
    }

    fn elegir_carpeta(&self, titulo: &str) -> Resultado<Option<PathBuf>> {
        if hay("kdialog") {
            let inicio = std::env::var("HOME").unwrap_or_else(|_| "/".into());
            return dialogo(
                "kdialog",
                &["--title", titulo, "--getexistingdirectory", &inicio],
            );
        }
        if hay("zenity") {
            let titulo = format!("--title={titulo}");
            return dialogo("zenity", &["--file-selection", "--directory", &titulo]);
        }
        Err(Error::usuario(
            "no encuentro kdialog ni zenity para elegir la carpeta; escribe la ruta en \
             ~/.config/wallux/config.toml (steam = \"…\")",
        ))
    }

    fn rotador_con_sesion(&self) -> Option<bool> {
        let salida = Command::new("systemctl")
            .args(["--user", "is-enabled", "wallux.service"])
            .stderr(Stdio::null())
            .output()
            .ok()?;
        match String::from_utf8_lossy(&salida.stdout).trim() {
            "enabled" => Some(true),
            "disabled" => Some(false),
            _ => None,
        }
    }

    fn poner_rotador_con_sesion(&self, si: bool) -> Resultado<()> {
        let args: &[&str] = if si {
            &["--user", "enable", "--now", "wallux.service"]
        } else {
            &["--user", "disable", "wallux.service"]
        };
        if lanzar("systemctl", args)? {
            return Ok(());
        }
        Err(Error::sistema(format!(
            "systemctl {} no funcionó (¿está instalado wallux.service?)",
            args.join(" ")
        )))
    }

    fn reiniciar_rotador(&self) -> Resultado<()> {
        lanzar("systemctl", &["--user", "try-restart", "wallux.service"]).map(drop)
    }
}

/// `kdialog` (viene con Plasma) o, si no está, `zenity`; `None` si se cancela. `orden` es lo que se
/// puede escribir en la terminal si no hay ninguno de los dos.
fn elegir(titulo: &str, nombre: &str, filtro: &str, orden: &str) -> Resultado<Option<PathBuf>> {
    if hay("kdialog") {
        let inicio = std::env::var("HOME").unwrap_or_else(|_| "/".into());
        let filtro = format!("{nombre} ({filtro})");
        let args = ["--title", titulo, "--getopenfilename", &inicio, &filtro];
        return dialogo("kdialog", &args);
    }
    if hay("zenity") {
        let titulo = format!("--title={titulo}");
        let filtro = format!("--file-filter={nombre} | {filtro}");
        return dialogo("zenity", &["--file-selection", &titulo, &filtro]);
    }
    Err(Error::usuario(format!(
        "no encuentro kdialog ni zenity para elegir el archivo; usa «{orden}»"
    )))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Desinstalado {
    /// Oculto aquí; falta desuscribirse en la página de Steam que se abrió.
    EnSteam {
        titulo: String,
    },
    Papelera {
        titulo: String,
    },
    /// Viene con Wallpaper Engine: solo se oculta en wallux.
    Oculto {
        id: String,
        titulo: String,
    },
}

impl Desinstalado {
    pub fn mensaje(&self) -> String {
        match self {
            Self::EnSteam { titulo } => format!(
                "«{titulo}» oculto. Pulsa «Desuscribirse» en la página de Steam que se abrió y Steam \
                 borrará sus archivos."
            ),
            Self::Papelera { titulo } => format!("«{titulo}» enviado a la papelera."),
            Self::Oculto { id, titulo } => format!(
                "«{titulo}» viene con Wallpaper Engine: queda oculto (wallux mostrar {id} lo devuelve)."
            ),
        }
    }
}

/// Desinstala el fondo `id`. `en_pantalla` son los fondos puestos ahora: esos no se quitan, porque
/// el escritorio se quedaría sin fondo. Un proyecto propio solo va a la papelera si `confirmado`.
pub fn desinstalar(
    rutas: &Rutas,
    id: &str,
    en_pantalla: &[String],
    confirmado: bool,
    sistema: &dyn Sistema,
) -> Resultado<Desinstalado> {
    let biblioteca = biblioteca_visible(rutas);
    let fondo = biblioteca
        .por_id(id)
        .ok_or_else(|| Error::usuario(format!("no hay ningún fondo instalado con id {id}")))?;
    let titulo = fondo.titulo.clone();
    if en_pantalla.iter().any(|p| p == id) {
        return Err(Error::usuario(format!(
            "«{titulo}» está puesto en el escritorio: pon otro fondo antes de desinstalarlo"
        )));
    }
    match procedencia(rutas, fondo) {
        Procedencia::Workshop => {
            ocultar(rutas, id)?;
            sistema.abrir(&format!("steam://url/CommunityFilePage/{id}"))?;
            Ok(Desinstalado::EnSteam { titulo })
        }
        Procedencia::Propio if !confirmado => Err(Error::usuario(format!(
            "«{titulo}» es un proyecto tuyo: su carpeta irá a la papelera; confírmalo para seguir"
        ))),
        Procedencia::Propio => {
            sistema.a_la_papelera(&fondo.carpeta)?;
            Ok(Desinstalado::Papelera { titulo })
        }
        Procedencia::Incluido => {
            ocultar(rutas, id)?;
            Ok(Desinstalado::Oculto {
                id: id.to_owned(),
                titulo,
            })
        }
    }
}

fn ocultar(rutas: &Rutas, id: &str) -> Resultado<()> {
    let ruta = rutas.ocultos();
    let mut ocultos = Ocultos::leer(&ruta)?;
    ocultos.ocultos.insert(id.to_owned());
    ocultos.guardar(&ruta)
}

/// Vuelve a mostrar un fondo oculto (por ejemplo, si al final no te desuscribiste).
pub fn mostrar(rutas: &Rutas, id: &str) -> Resultado<()> {
    let ruta = rutas.ocultos();
    let mut ocultos = Ocultos::leer(&ruta)?;
    if !ocultos.ocultos.remove(id) {
        return Err(Error::usuario(format!("el fondo {id} no estaba oculto")));
    }
    ocultos.guardar(&ruta)
}
