//! `wallux`: CLI y rotador.

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use kde::{Plasma, PlasmaDbus};
use lexopt::prelude::*;
use nucleo::filtro::Filtro;
use nucleo::propias::{Origen, Propias};
use nucleo::protocolo::{EstadoRotador, Peticion};
use nucleo::reproductor::Xorshift;
use nucleo::rutas::Rutas;
use nucleo::we::{Ajustes, Orden, Tipo};
use nucleo::{Error, Resultado};
use wallux::{Servicio, cliente, enlace, rotador, segundos_monotonos, semilla};

const AYUDA: &str = "\
wallux — gestor ligero de Wallpaper Engine para KDE Plasma 6

Biblioteca:
  wallux fondos [--buscar TEXTO] [--tipo scene|video|web] [--etiqueta E]... [--json]
  wallux playlists [-d] [--json]
  wallux poner <id> [--pantalla N]        pone un fondo (todas las pantallas por defecto)
  wallux ascii <enlace|archivo> [--pantalla N]
                                           convierte en ASCII una imagen, un GIF o un vídeo tuyo o
                                             de un enlace (YouTube y otros, con yt-dlp) y lo pone
  wallux restaurar                         vuelve al fondo, ajustes y colores de antes de wallux
  wallux deshacer [--pantalla N]           vuelve a poner el fondo de antes del último cambio
                                             (de esa pantalla, o el último de todos)
  wallux historial [--json]                los últimos cambios de fondo, el más reciente primero
  wallux pantallas [--json]                resolución, fondo y ajustes de cada pantalla
  wallux captura [--pantalla N] [archivo.png]
                                           guarda como imagen el fondo de esa pantalla (por
                                             defecto la primera, en tu carpeta de imágenes)
  wallux ajustar [--pantalla N] [--encaje auto|ajustar|recortar|estirar] [--fps 5-60]
                 [--silencio si|no] [--volumen 0-100] [--extender si|no] [--pausa si|no]
                 [--giro 0|90|180|270] [--voltear no|h|v|hv]
  wallux opciones [--pantalla N] [--json]  reproducción, calidad y avanzado, como los ajustes
                                             de Wallpaper Engine (qué hacer con otra app a
                                             pantalla completa, con la pantalla apagada…)
  wallux opciones <clave> <valor> [--pantalla N]
                                           cambia una (p. ej. completa liberar, foco pausar,
                                             texturas mitad, devtools si)
  wallux opciones --de-fabrica             todas como venían
  wallux calidad baja|media|alta|ultra     FPS, resplandor, texturas y suavizado de una vez
  wallux pausar | reanudar [--pantalla N]  para el fondo (ni se anima ni suena) o lo sigue
  wallux pausa [--pantalla N]              alterna entre las dos (para un atajo de teclado)
  wallux propiedades <id>                  los ajustes del fondo (colores, deslizadores…)
  wallux propiedades <id> <clave> <valor>  cambia uno (color: #rrggbb; interruptor: si|no;
                                             archivo: una ruta o un enlace)
  wallux propiedades <id> --original [clave]
  wallux propiedades <id> --guardar|--usar|--borrar-preajuste <nombre>
                                           preajustes: los ajustes de ahora, con nombre
                                           vuelve a lo que trae el fondo (todo o esa clave)
  wallux motor [plugin|wallux] [--pantalla N]
                                           quién pinta: Wallux (por defecto) o el plugin de
                                             Wallpaper Engine para KDE, si lo tienes
  wallux desinstalar <id> [--si]           Workshop: lo oculta y abre Steam para desuscribirte;
                                             proyecto propio: a la papelera (pide --si)
  wallux mostrar <id>                      vuelve a mostrar un fondo oculto
  wallux agregar <ruta> [--titulo T] [--etiqueta E]... [--sin-optimizar]
                                           copia a Wallux una imagen, un vídeo, un shader GLSL
                                             (.glsl/.frag, estilo Shadertoy), un modelo 3D
                                             (.glb/.gltf), una carpeta web (con index.html) o
                                             un proyecto (con project.json)
  wallux optimizar [si|no] [--lado N] [--calidad N]
                                           cómo se reducen las imágenes al agregarlas
                                             (por defecto: sí, 3840 px, calidad 90)
  wallux workshop                          abre el Workshop de Wallpaper Engine en Steam

Playlists (necesitan el rotador en marcha):
  wallux reproducir <playlist> [--we|--propia] [--pantalla N]
  wallux siguiente | anterior | detener | estado [--json]
  wallux ir <id>                           salta a un fondo de la playlist en curso
  wallux intervalo <playlist> [MIN] [--orden aleatorio|secuencial] [--al-terminar si|no]
                   [--we|--propia]       --al-terminar: un vídeo dura hasta que termina
                                           cuánto dura cada fondo (1–1440 min); en las de
                                             Wallpaper Engine se guarda en Wallux, no en WE
  wallux intervalo <playlist> --original   la de Wallpaper Engine vuelve a su intervalo

Playlists propias:
  wallux propia crear <nombre>
  wallux propia borrar <nombre>
  wallux propia renombrar <nombre> <nuevo>
  wallux propia anadir <nombre> <id>...
  wallux propia quitar <nombre> <id>
  wallux propia filtrar <nombre> «filtro»  se llena sola con los fondos que pasan el filtro
                 (lo mismo que la búsqueda del selector: «color:azul forma:ancha -anime»);
                 --quitar la vuelve manual
  wallux propia ajustar <nombre> [--intervalo MIN] [--orden aleatorio|secuencial]
                   [--al-terminar si|no]
                 [--pantalla N|todas|extendida]  dónde sale si no se dice otra cosa

Comandos al poner un fondo (por ejemplo, sacar sus colores):
  wallux comandos                          los que hay, numerados
  wallux comandos anadir «comando»         marcadores: %ruta% %imagen% %carpeta% %id%
                                           %nombre% %tipo% %pantalla% %color% (ya van entre
                                           comillas)
  wallux comandos quitar <n>
  wallux rgb [si|no]                       luces RGB (OpenRGB) con el color de cada fondo

Lienzo (un fondo repartido entre las pantallas que elijas):
  wallux lienzo <pantalla> <pantalla>…     las demás quedan con su fondo
  wallux lienzo --quitar

Estado:
  wallux salud [--json] [--sin-red]        servicios, memoria, ritmo de cuadros, registros y
                                             si hay versión nueva
  wallux salud --reiniciar-render          vuelve a arrancar el renderizador

Workshop de Steam (sin cuenta; suscribirse lo hace Steam):
  wallux workshop buscar [TEXTO] [--tipo escena|video|web]
         [--orden tendencia|recientes|valorados|suscritos] [--pagina N] [--todo-publico] [--json]
  wallux workshop ver <id>… [--json]       título, tipo, tamaño, suscripciones, si ya lo tienes
  wallux workshop suscribir <id>           abre su página en Steam para suscribirte
  wallux workshop faltan [playlist]        los fondos de las playlists que no tienes instalados,
                                             con su nombre (y los que ya no están en Steam)

Salvapantallas (lo lleva el rotador):
  wallux salvapantallas [MIN|no]           tras MIN minutos sin tocar nada esconde las ventanas
                                             y deja ver el fondo animado; al volver, regresan

Pantallas fijadas:
  wallux fijar <pantalla>                  lo que va a todas las pantallas no la cambia
  wallux soltar <pantalla>                 la vuelve a incluir

Reglas (el rotador las mira cada minuto y actúa al empezar a cumplirse una):
  wallux reglas                            las reglas, cuál manda ahora y el sol de hoy
  wallux reglas crear <nombre> --cuando «condición» --hacer «acción» [--pantalla N]
                 condición: hora:20-6  dia:lun-vie  fecha:12-01..12-31  sol:noche
                            bateria:<20  enchufado:no  pantallas:>=2  programa:krita
                            escritorio:2  tema:oscuro  (espacio = y, a|b = o, -x = no;
                            repetir --cuando = cualquiera de ellas)
                 acción: playlist:<nombre>  fondo:<id>  azar  detener  pausar  reanudar
                 (ahorro con batería: --cuando enchufado:no --hacer pausar, y otra
                  --cuando enchufado:si --hacer reanudar; fondo por escritorio virtual:
                  una regla --cuando escritorio:N --hacer fondo:<id> por escritorio)
  wallux reglas borrar|activar|desactivar <nombre>
  wallux reglas lugar <latitud> <longitud> para sol:… (--quitar lo borra)

Selector:
  wallux atajo                             muestra el atajo que abre el selector
  wallux atajo <teclas>                    lo cambia, p. ej. «Meta+F9» o «Ctrl+Alt+Mayús+W»
  wallux atajo --quitar | --original       sin atajo | vuelve a Ctrl+Alt+Mayús+W

Bandeja del sistema:
  wallux bandeja                           icono junto al reloj: abrir Wallux, el selector o
                                             Pantallas, siguiente/anterior (también con la
                                             rueda), pausar y arrancar con la sesión

Pantalla de bloqueo (vídeo tal cual; escenas y web, con su vista previa):
  wallux bloqueo                           qué fondo tiene
  wallux bloqueo <id>                      le pone ese fondo
  wallux bloqueo --igual                   el de la pantalla principal, y cambia con él
  wallux bloqueo --por-pantalla            cada pantalla con el último fondo que tuvo
  wallux bloqueo <id> --pantalla N         ese fondo solo en la pantalla N (las demás, el suyo)
  wallux bloqueo --soltar N                la pantalla N vuelve a llevar el de su escritorio
  wallux bloqueo --quitar                  vuelve a la de antes (también con restaurar)

Inicio de sesión (SDDM; cada pantalla con su último fondo: vídeo, GIF o imagen):
  wallux inicio                            cómo está y lo pone al día
  wallux inicio --instalar                 instala el tema «wallux» de SDDM (pide contraseña)
  wallux inicio --quitar                   vuelve al tema de antes (pide contraseña)

Temas de color (esquema de KDE sacado del fondo):
  wallux tema <id> [--claro]               pone los colores de ese fondo (oscuro por defecto)
  wallux tema --quitar                     vuelve al esquema de color de antes

  wallux rotador                           proceso residente (lo arranca systemd)

  --json en fondos, playlists, pantallas y estado: la misma información en JSON, para scripts.
  wallux --version
";

/// `wallux estado | head`: cuando quien lee se va, `println!` entra en pánico (con `panic =
/// "abort"`, además, aborta). Se sale en silencio con el código de SIGPIPE, como cualquier
/// programa de terminal; los demás pánicos siguen como siempre.
fn salir_en_silencio_si_se_rompe_la_tuberia() {
    let anterior = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let p = info.payload();
        let texto = (p.downcast_ref::<String>().map(String::as_str))
            .or_else(|| p.downcast_ref::<&str>().copied())
            .unwrap_or_default();
        if es_tuberia_rota(texto) {
            std::process::exit(141);
        }
        anterior(info);
    }));
}

/// El mensaje de `println!` al fallar con EPIPE (el número no depende del idioma).
fn es_tuberia_rota(mensaje: &str) -> bool {
    mensaje.starts_with("failed printing to stdout") && mensaje.contains("(os error 32)")
}

fn main() -> ExitCode {
    salir_en_silencio_si_se_rompe_la_tuberia();
    match ejecutar() {
        Ok(()) => ExitCode::SUCCESS,
        Err(Error::Usuario(texto)) => {
            eprintln!("wallux: {texto}");
            ExitCode::from(2)
        }
        Err(Error::Sistema(texto)) => {
            eprintln!("wallux: error: {texto}");
            ExitCode::from(3)
        }
    }
}

#[allow(clippy::needless_pass_by_value)] // map_err entrega el error por valor
fn error_args(e: lexopt::Error) -> Error {
    use lexopt::Error as E;
    let texto = match &e {
        E::MissingValue { option: Some(o) } => format!("a {o} le falta su valor"),
        E::MissingValue { option: None } => "falta un argumento".to_owned(),
        E::UnexpectedOption(o) => format!("opción desconocida {o}"),
        E::UnexpectedArgument(a) => format!("sobra «{}»", a.to_string_lossy()),
        E::UnexpectedValue { option, .. } => format!("{option} no lleva valor"),
        E::NonUnicodeValue(v) => format!("«{}» no es texto válido", v.to_string_lossy()),
        otro => otro.to_string(),
    };
    Error::usuario(format!("{texto} (mira: wallux --ayuda)"))
}

fn plasma_en(rutas: &Rutas) -> Plasma<PlasmaDbus> {
    let home = std::env::var_os("HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    Plasma::nuevo(PlasmaDbus, rutas.global_del_plugin(), home)
}

fn servicio(rutas: &Rutas) -> Servicio<PlasmaDbus> {
    Servicio::nuevo(
        rutas.clone(),
        plasma_en(rutas),
        Box::new(Xorshift::nuevo(semilla())),
    )
}

/// Por el rotador si está en marcha; si no, directamente (solo para órdenes que no lo necesitan).
fn pedir_o_local(rutas: &Rutas, peticion: Peticion) -> Resultado<EstadoRotador> {
    if let Some(estado) = cliente::pedir(&rutas.socket(), peticion.clone())? {
        return Ok(estado);
    }
    let mut s = servicio(rutas);
    s.atender(peticion, segundos_monotonos())
}

fn pedir_rotador(rutas: &Rutas, peticion: Peticion) -> Resultado<EstadoRotador> {
    cliente::pedir(&rutas.socket(), peticion)?.ok_or_else(|| {
        Error::usuario(
            "el rotador no está en marcha: systemctl --user start wallux (o: wallux rotador)",
        )
    })
}

fn describir(estado: &EstadoRotador) {
    match &estado.fondo {
        Some(f) => println!("Fondo: {}  [{}]", f.titulo, f.id),
        None => println!("Fondo: (desconocido)"),
    }
    for r in estado.reproducciones() {
        let pantalla = r
            .pantalla
            .map_or_else(|| "todas".to_owned(), |p| p.to_string());
        println!(
            "Playlist: {} ({}) · {}/{} · cada {} min, {} · pantallas: {pantalla}",
            r.nombre,
            r.origen.nombre(),
            r.lugar,
            r.total,
            r.intervalo_min,
            r.orden.nombre()
        );
        println!(
            "Siguiente en {} min {} s",
            r.segundos_restantes / 60,
            r.segundos_restantes % 60
        );
        if r.faltan > 0 {
            println!("⚠ {} fondos de la playlist no están instalados", r.faltan);
        }
    }
    if estado.reproduccion.is_none() {
        println!("Playlist: ninguna");
    }
}

fn texto(args: &mut lexopt::Parser) -> Resultado<String> {
    args.value()
        .map_err(error_args)?
        .string()
        .map_err(error_args)
}

fn pantalla(valor: std::ffi::OsString) -> Resultado<i32> {
    valor
        .string()
        .map_err(error_args)?
        .parse()
        .map_err(|_| Error::usuario("--pantalla espera un número (0, 1…)"))
}

/// `wallux restaurar`: colores, bloqueo y fondo como estaban antes de Wallux.
fn restaurar(rutas: &Rutas) -> Resultado<()> {
    // Los colores van aparte del fondo: se devuelven aunque no haya respaldo del fondo.
    if let Some(esquema) = quitar_tema(rutas)? {
        println!("Esquema de color restaurado: {esquema}.");
    }
    if kde::bloqueo::quitar(&kde::bloqueo::BloqueoKde, &rutas.respaldo_bloqueo())? {
        println!("Pantalla de bloqueo restaurada.");
    }
    pedir_o_local(rutas, Peticion::Restaurar)?;
    println!("Fondo y ajustes de antes restaurados.");
    if nucleo::inicio::activo(Path::new(nucleo::inicio::CARPETA)) {
        println!(
            "El inicio de sesión sigue con el tema de Wallux; «wallux inicio --quitar» \
             lo devuelve (pide contraseña)."
        );
    }
    Ok(())
}

fn ejecutar() -> Resultado<()> {
    let rutas = Rutas::desde_entorno();
    let mut args = lexopt::Parser::from_env();
    let Some(primero) = args.next().map_err(error_args)? else {
        print!("{AYUDA}");
        return Ok(());
    };
    let orden = match primero {
        _ if es_version(&primero) => {
            println!("wallux {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ if es_ayuda(&primero) => {
            print!("{AYUDA}");
            return Ok(());
        }
        Value(v) => v.string().map_err(error_args)?,
        otro => return Err(error_args(otro.unexpected())),
    };
    match orden.as_str() {
        "fondos" => fondos(&rutas, &mut args),
        "playlists" => playlists(&rutas, &mut args),
        "poner" => poner(&rutas, &mut args),
        "ascii" => ascii(&rutas, &mut args),
        "restaurar" => sin_argumentos(&mut args, || restaurar(&rutas)),
        "deshacer" => deshacer(&rutas, &mut args),
        "historial" => historial(&rutas, solo_json(&mut args)?),
        "tema" => tema(&rutas, &mut args),
        "bloqueo" => bloqueo(&rutas, &mut args),
        "inicio" => inicio(&rutas, &mut args),
        "pantallas" => pantallas(&rutas, solo_json(&mut args)?),
        "captura" => captura(&rutas, &mut args),
        "ajustar" => ajustar(&rutas, &mut args),
        "opciones" => opciones(&rutas, &mut args),
        "calidad" => {
            let nivel = texto(&mut args)?;
            sin_argumentos(&mut args, || {
                if nucleo::opciones::preset(&nivel).is_none() {
                    return Err(Error::usuario("la calidad es baja, media, alta o ultra"));
                }
                println!(
                    "{}",
                    wallux::opciones::cambiar(&rutas, &plasma_en(&rutas), None, "calidad", &nivel)?
                );
                Ok(())
            })
        }
        "pausar" => pausar(&rutas, &mut args, Some(true)),
        "reanudar" => pausar(&rutas, &mut args, Some(false)),
        "pausa" => pausar(&rutas, &mut args, None),
        "motor" => motor(&rutas, &mut args),
        "propiedades" => propiedades(&rutas, &mut args),
        "desinstalar" => desinstalar(&rutas, &mut args),
        "mostrar" => mostrar(&rutas, &mut args),
        "agregar" => agregar(&rutas, &mut args),
        "optimizar" => optimizar(&rutas, &mut args),
        "reproducir" => reproducir(&rutas, &mut args),
        "siguiente" => sin_argumentos(&mut args, || {
            describir(&pedir_rotador(&rutas, Peticion::Siguiente)?);
            Ok(())
        }),
        "anterior" => sin_argumentos(&mut args, || {
            describir(&pedir_rotador(&rutas, Peticion::Anterior)?);
            Ok(())
        }),
        "detener" => sin_argumentos(&mut args, || {
            pedir_rotador(&rutas, Peticion::Detener)?;
            println!("Playlist detenida; el fondo actual se queda.");
            Ok(())
        }),
        "ir" => {
            let fondo = texto(&mut args)?;
            describir(&pedir_rotador(&rutas, Peticion::IrA { fondo })?);
            Ok(())
        }
        "estado" => estado(&rutas, &mut args),
        "intervalo" => intervalo(&rutas, &mut args),
        "atajo" => atajo(&mut args),
        "propia" => propia(&rutas, &mut args),
        accion @ ("fijar" | "soltar") => fijar(&rutas, &mut args, accion == "fijar"),
        "reglas" => wallux::reglas_cli::ejecutar(&rutas, &mut args, || pantallas_de(&rutas)),
        "comandos" => comandos(&rutas, &mut args),
        "rgb" => rgb(&rutas, &mut args),
        "salvapantallas" => salvapantallas(&rutas, &mut args),
        "salud" => salud(&mut args),
        "workshop" => workshop(&rutas, &mut args),
        "lienzo" => lienzo(&rutas, &mut args),
        "bandeja" => bandeja(&mut args),
        "rotador" => sin_argumentos(&mut args, || {
            let escucha = rotador::abrir_socket(&rutas.socket())?;
            eprintln!("wallux rotador escuchando en {}", rutas.socket().display());
            rotador::ejecutar(servicio(&rutas), escucha)
        }),
        otra => Err(Error::usuario(format!(
            "orden desconocida «{otra}» (mira: wallux --ayuda)"
        ))),
    }
}

fn es_ayuda(arg: &lexopt::Arg) -> bool {
    match arg {
        Long("ayuda" | "help") | Short('h') => true,
        Value(v) => v == "ayuda" || v == "help",
        _ => false,
    }
}

fn es_version(arg: &lexopt::Arg) -> bool {
    match arg {
        Long("version") | Short('V') => true,
        Value(v) => v == "version",
        _ => false,
    }
}

fn estado(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let json = solo_json(args)?;
    let (estado, rotador) = if let Some(estado) = cliente::pedir(&rutas.socket(), Peticion::Estado)?
    {
        (estado, true)
    } else {
        let mut s = servicio(rutas);
        s.leer_fondo_puesto()?;
        (s.estado_actual(0), false)
    };
    if json {
        imprimir_json(&wallux::json::estado(&estado, rotador));
    } else {
        describir(&estado);
        if !rotador {
            println!("(rotador parado)");
        }
    }
    Ok(())
}

/// Para las órdenes que solo aceptan `--json`.
fn solo_json(args: &mut lexopt::Parser) -> Resultado<bool> {
    let mut json = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("json") => json = true,
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    Ok(json)
}

/// Sin pánico si quien lee se va antes (`| head`, `| jq -e …`).
fn imprimir_json(v: &serde_json::Value) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout().lock(), "{v:#}");
}

/// `wallux bandeja`: pasa a ser `wallux-bandeja`, que va aparte para que el rotador (este mismo
/// binario) no cargue `ksni` ni su D-Bus.
fn bandeja(args: &mut lexopt::Parser) -> Resultado<()> {
    use std::os::unix::process::CommandExt;
    sin_argumentos(args, || {
        let programa = wallux::ruta_de("wallux-bandeja");
        let e = std::process::Command::new(&programa).exec();
        Err(Error::sistema(format!(
            "no se pudo ejecutar {}: {e}",
            programa.display()
        )))
    })
}

fn sin_argumentos(
    args: &mut lexopt::Parser,
    hacer: impl FnOnce() -> Resultado<()>,
) -> Resultado<()> {
    if let Some(arg) = args.next().map_err(error_args)? {
        return Err(error_args(arg.unexpected()));
    }
    hacer()
}

fn fondos(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut filtro = Filtro::default();
    let mut json = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("json") => json = true,
            Long("buscar") => filtro.texto = texto(args)?,
            Long("tipo") => {
                let texto = texto(args)?;
                let tipo = Tipo::desde_clave(&texto)
                    .ok_or_else(|| Error::usuario("--tipo espera scene, video o web"))?;
                filtro.tipos.push(tipo);
            }
            Long("etiqueta") => {
                filtro.etiquetas.push(texto(args)?);
            }
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let mut s = servicio(rutas);
    for aviso in s.tomar_avisos() {
        eprintln!("aviso: {aviso}");
    }
    if s.biblioteca().is_empty() {
        eprintln!(
            "No encuentro fondos en {}. Si Steam está en otro sitio, indícalo con WALLUX_STEAM \
             o «steam = \"~/ruta\"» en ~/.config/wallux/config.toml.",
            rutas.steam.display()
        );
    }
    let biblioteca = s.biblioteca();
    let elegidos = filtro.aplicar(biblioteca.fondos());
    if json {
        imprimir_json(&wallux::json::fondos(&elegidos, biblioteca.len()));
        return Ok(());
    }
    for f in &elegidos {
        let etiquetas = if f.etiquetas.is_empty() {
            String::new()
        } else {
            format!("  [{}]", f.etiquetas.join(", "))
        };
        println!(
            "{:<12} {:<6} {}{etiquetas}",
            f.id,
            f.tipo.nombre(),
            f.titulo
        );
    }
    println!("{} de {} fondos", elegidos.len(), biblioteca.len());
    Ok(())
}

fn playlists(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut detalle = false;
    let mut json = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Short('d') | Long("detalle") => detalle = true,
            Long("json") => json = true,
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let mut s = servicio(rutas);
    for aviso in s.tomar_avisos() {
        eprintln!("aviso: {aviso}");
    }
    if json {
        let lista = s.playlists().iter().map(|p| {
            let (hay, faltan) = s.biblioteca().resolver(&p.ids);
            (p, hay, faltan)
        });
        imprimir_json(&wallux::json::playlists(lista));
        return Ok(());
    }
    if s.playlists().is_empty() {
        println!(
            "No hay playlists. Créalas en Wallpaper Engine o con: wallux propia crear <nombre>"
        );
    }
    for p in s.playlists() {
        let (hay, faltan) = s.biblioteca().resolver(&p.ids);
        let aviso = if faltan.is_empty() {
            String::new()
        } else {
            format!("  ⚠ {} no instalados", faltan.len())
        };
        println!(
            "{}  ({}; {} fondos, cada {} min, {}{}){aviso}",
            p.nombre,
            p.origen.nombre(),
            hay.len(),
            p.ajustes.intervalo_min,
            p.ajustes.orden.nombre(),
            if p.ajustada {
                ", ajustada en Wallux"
            } else {
                ""
            }
        );
        if let Some(filtro) = &p.filtro {
            println!("    filtro: {filtro}");
        }
        if detalle {
            for f in hay {
                println!("    {:<12} {:<6} {}", f.id, f.tipo.nombre(), f.titulo);
            }
            for id in faltan {
                println!("    {id:<12} (falta)");
            }
        }
    }
    Ok(())
}

fn bloqueo(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let (mut id, mut igual, mut quitar, mut cada) = (None, false, false, false);
    let (mut en_pantalla, mut soltar) = (None, None);
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("igual") => igual = true,
            Long("por-pantalla") => cada = true,
            Long("quitar") => quitar = true,
            Long("pantalla") => en_pantalla = Some(pantalla(args.value().map_err(error_args)?)?),
            Long("soltar") => soltar = Some(pantalla(args.value().map_err(error_args)?)?),
            Value(v) if id.is_none() => id = Some(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let b = kde::bloqueo::BloqueoKde;
    let respaldo = rutas.respaldo_bloqueo();
    if en_pantalla.is_some() || soltar.is_some() {
        let (numero, fondo) = match (en_pantalla, soltar, &id) {
            (Some(n), None, Some(id)) if !igual && !cada && !quitar => (n, Some(id.as_str())),
            (None, Some(n), None) if !igual && !cada && !quitar => (n, None),
            _ => {
                return Err(Error::usuario(
                    "usa «wallux bloqueo <id> --pantalla N» o «wallux bloqueo --soltar N»",
                ));
            }
        };
        return bloqueo_en_pantalla(rutas, numero, fondo);
    }
    if quitar {
        if id.is_some() || igual || cada {
            return Err(Error::usuario("--quitar va solo"));
        }
        if kde::bloqueo::quitar(&b, &respaldo)? {
            println!("Pantalla de bloqueo como estaba antes de Wallux.");
        } else {
            println!("Wallux no había tocado la pantalla de bloqueo.");
        }
        return Ok(());
    }
    if cada {
        if id.is_some() || igual {
            return Err(Error::usuario("--por-pantalla va solo"));
        }
        let s = servicio(rutas);
        let pantallas = s.pantallas_para_bloqueo()?;
        for aviso in kde::bloqueo::poner_por_pantalla(&b, &respaldo, &pantallas)? {
            eprintln!("wallux: aviso: {aviso}");
        }
        for (p, f) in &pantallas {
            let nombre = p.nombre.as_deref().unwrap_or("sin nombre");
            println!("  pantalla {} ({nombre}): «{}»", p.numero, f.titulo);
        }
        println!(
            "Pantalla de bloqueo: cada pantalla con su fondo; cambiará con ellas. Se verá la \
             próxima vez que bloquees."
        );
        return Ok(());
    }
    if id.is_none() && !igual {
        let (plugin, sigue) = kde::bloqueo::describir(&b, &respaldo)?;
        let plugin = plugin.unwrap_or_else(|| nucleo::bloqueo::PLUGIN_IMAGEN.to_owned());
        let de_quien = match sigue {
            None => " (no es de Wallux)",
            Some(_) if kde::bloqueo::por_pantalla(&respaldo) => ", cada pantalla con su fondo",
            Some(true) => ", igual que la pantalla principal",
            Some(false) => ", puesta con Wallux",
        };
        println!("Pantalla de bloqueo: {plugin}{de_quien}");
        return Ok(());
    }
    let mut s = servicio(rutas);
    let id = if let Some(id) = id {
        id
    } else {
        s.leer_fondo_puesto()?;
        s.estado_actual(0)
            .fondo
            .map(|f| f.id)
            .ok_or_else(|| Error::usuario("la pantalla principal no tiene un fondo de Wallux"))?
    };
    let fondo = s
        .biblioteca()
        .por_id(&id)
        .ok_or_else(|| Error::usuario(format!("no hay ningún fondo con id «{id}»")))?;
    kde::bloqueo::poner(&b, &respaldo, fondo, Some(igual))?;
    let como = if fondo.tipo == nucleo::we::Tipo::Video {
        "en vídeo"
    } else {
        "con su vista previa"
    };
    let sigue = if igual {
        "; cambiará con la pantalla principal"
    } else {
        ""
    };
    println!(
        "Pantalla de bloqueo: «{}» {como}{sigue}. Se verá la próxima vez que bloquees.",
        fondo.titulo
    );
    Ok(())
}

/// `wallux bloqueo <id> --pantalla N` y `wallux bloqueo --soltar N`.
fn bloqueo_en_pantalla(rutas: &Rutas, numero: i32, fondo: Option<&str>) -> Resultado<()> {
    let mut s = servicio(rutas);
    let pantallas = s.bloqueo_en_pantalla(numero, fondo)?;
    for aviso in s.tomar_avisos() {
        eprintln!("wallux: aviso: {aviso}");
    }
    let fijos = kde::bloqueo::fijos(&rutas.respaldo_bloqueo());
    for (p, f) in &pantallas {
        let nombre = p.nombre.as_deref().unwrap_or("sin nombre");
        let como = if fijos.iter().any(|x| x.pantalla == p.numero) {
            "fijo"
        } else {
            "el de su escritorio"
        };
        println!(
            "  pantalla {} ({nombre}): «{}» ({como})",
            p.numero, f.titulo
        );
    }
    println!("Pantalla de bloqueo puesta al día. Se verá la próxima vez que bloquees.");
    Ok(())
}

/// El tema de SDDM se instala y se quita con permisos de administrador (`pkexec`); el script va con
/// Wallux en `~/.local/share/wallux/sddm/` (lo copia `instalar.sh`).
fn inicio(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut accion = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("instalar") if accion.is_none() => accion = Some("instalar"),
            Long("quitar") if accion.is_none() => accion = Some("quitar"),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let carpeta = Path::new(nucleo::inicio::CARPETA);
    if let Some(accion) = accion {
        // Con instalar.sh va en ~/.local/share/wallux; con el paquete de AUR, en /usr/share.
        let script = [
            rutas.datos.join("sddm/inicio.sh"),
            "/usr/share/wallux/sddm/inicio.sh".into(),
        ]
        .into_iter()
        .find(|s| s.is_file())
        .ok_or_else(|| {
            Error::usuario(
                "no encuentro el script del tema de SDDM: vuelve a ejecutar empaquetado/instalar.sh",
            )
        })?;
        let usuario = std::env::var("USER")
            .map_err(|_| Error::sistema("no sé qué usuario eres (falta $USER)"))?;
        println!("Hace falta la contraseña de administrador para tocar SDDM.");
        let hecho = std::process::Command::new("pkexec")
            .arg("/bin/bash")
            .arg(&script)
            .args([accion, &usuario])
            .status()
            .map_err(|e| {
                Error::sistema(format!(
                    "no se pudo ejecutar pkexec ({e}); hazlo a mano: sudo bash {} {accion} {usuario}",
                    script.display()
                ))
            })?;
        if !hecho.success() {
            return Err(Error::sistema("no se cambió el inicio de sesión"));
        }
        if accion == "quitar" {
            println!("Inicio de sesión como estaba antes de Wallux.");
            return Ok(());
        }
    }
    if !nucleo::inicio::activo(carpeta) {
        println!(
            "El inicio de sesión no es de Wallux. «wallux inicio --instalar» pone en cada pantalla \
             su último fondo (el vídeo, la vista previa animada o la imagen)."
        );
        return Ok(());
    }
    if !nucleo::inicio::tema_al_dia(Path::new(nucleo::inicio::TEMA)) {
        eprintln!(
            "wallux: aviso: el tema de SDDM es de una versión anterior y solo muestra imágenes \
             quietas; «wallux inicio --instalar» lo pone al día (vídeo y GIF)."
        );
    }
    let mut s = servicio(rutas);
    let pantallas = s.pantallas_con_fondo()?;
    s.actualizar_inicio(&pantallas)?;
    for aviso in s.tomar_avisos() {
        eprintln!("wallux: aviso: {aviso}");
    }
    for (p, f) in &pantallas {
        let nombre = p.nombre.as_deref().unwrap_or("sin nombre");
        println!("  pantalla {} ({nombre}): «{}»", p.numero, f.titulo);
    }
    println!(
        "Inicio de sesión: cada pantalla con su fondo; cambiará con ellas. Se verá al cerrar sesión."
    );
    Ok(())
}

fn quitar_tema(rutas: &Rutas) -> Resultado<Option<String>> {
    let colores = kde::colores::ColoresKde::desde_rutas(rutas);
    kde::colores::quitar(&colores, &rutas.respaldo_tema())
}

/// `wallux tema`: quitar se hace aquí; poner necesita leer la imagen del fondo, así que lo hace
/// `wallux-ventana --tema` (este binario es también el rotador y no carga decodificadores).
fn tema(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut id = None;
    let mut quitar = false;
    let mut claro = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("quitar") => quitar = true,
            Long("claro") => claro = true,
            Value(v) if id.is_none() => id = Some(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    match (id, quitar) {
        (None, true) => {
            match quitar_tema(rutas)? {
                Some(esquema) => println!("Esquema de color restaurado: {esquema}."),
                None => println!("No hay ningún tema de Wallux puesto."),
            }
            Ok(())
        }
        (Some(id), false) => {
            let ventana = wallux::ruta_de("wallux-ventana");
            let mut orden = std::process::Command::new(&ventana);
            orden.args(["--tema", &id]);
            if claro {
                orden.arg("--claro");
            }
            let estado = orden.status().map_err(|e| {
                Error::sistema(format!("no se pudo ejecutar {}: {e}", ventana.display()))
            })?;
            if estado.success() {
                Ok(())
            } else {
                Err(Error::sistema("no se pudo poner el tema"))
            }
        }
        _ => Err(Error::usuario(
            "usa: wallux tema <id> [--claro] | wallux tema --quitar",
        )),
    }
}

fn atajo(args: &mut lexopt::Parser) -> Resultado<()> {
    use kde::atajo::{self, KGlobalAccelDbus};
    let mut teclas = None;
    let mut quitar = false;
    let mut original = false;
    let mut instalar = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("quitar") => quitar = true,
            Long("original") => original = true,
            // Lo usa empaquetado/instalar.sh: pone el de por defecto solo si no hay ninguno.
            Long("instalar") => instalar = true,
            Value(v) if teclas.is_none() => teclas = Some(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let kde = KGlobalAccelDbus;
    let opciones = usize::from(quitar) + usize::from(original) + usize::from(instalar);
    if opciones + usize::from(teclas.is_some()) > 1 {
        return Err(Error::usuario(
            "usa solo una: <teclas>, --quitar, --original o --instalar",
        ));
    }
    let nuevo = if instalar {
        match atajo::instalar(&kde)? {
            Some(t) => println!("Atajo del selector: {}", atajo::describir(t)),
            None => println!(
                "{} ya lo usa otra acción: elige otro con «wallux atajo <teclas>»",
                atajo::POR_DEFECTO
            ),
        }
        return Ok(());
    } else if quitar {
        None
    } else if original {
        Some(atajo::interpretar(atajo::POR_DEFECTO)?)
    } else if let Some(t) = teclas {
        Some(atajo::interpretar(&t)?)
    } else {
        match atajo::actual(&kde)? {
            Some(t) => println!("Atajo del selector: {}", atajo::describir(t)),
            None => println!("El selector no tiene atajo (ponlo con: wallux atajo <teclas>)"),
        }
        return Ok(());
    };
    atajo::cambiar(&kde, nuevo)?;
    match nuevo {
        Some(t) => println!("Atajo del selector: {}", atajo::describir(t)),
        None => println!("El selector ya no tiene atajo."),
    }
    Ok(())
}

fn orden_de(texto: &str) -> Resultado<Orden> {
    match texto {
        "aleatorio" => Ok(Orden::Aleatorio),
        "secuencial" => Ok(Orden::Secuencial),
        _ => Err(Error::usuario("--orden espera aleatorio o secuencial")),
    }
}

fn minutos(texto: &str) -> Resultado<u32> {
    texto
        .parse()
        .map_err(|_| Error::usuario(format!("«{texto}» no son minutos")))
}

fn intervalo(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut nombre = None;
    let mut min = None;
    let mut orden = None;
    let mut origen = None;
    let mut original = false;
    let mut al_terminar = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("al-terminar") => al_terminar = Some(si_no(&texto(args)?)?),
            Long("we") => origen = Some(Origen::We),
            Long("propia") => origen = Some(Origen::Propia),
            Long("orden") => orden = Some(orden_de(&texto(args)?)?),
            Long("original") => original = true,
            Value(v) if nombre.is_none() => nombre = Some(v.string().map_err(error_args)?),
            Value(v) if min.is_none() => min = Some(minutos(&v.string().map_err(error_args)?)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let nombre = nombre.ok_or_else(|| Error::usuario("falta el nombre de la playlist"))?;
    let s = servicio(rutas);
    let playlist = nucleo::propias::buscar(s.playlists(), &nombre, origen)?.clone();
    let ruta = rutas.playlists_propias();
    let mut propias = Propias::leer(&ruta)?;
    if original {
        if playlist.origen != Origen::We
            || min.is_some()
            || orden.is_some()
            || al_terminar.is_some()
        {
            return Err(Error::usuario(
                "--original va solo, y únicamente con playlists de Wallpaper Engine",
            ));
        }
        if !propias.olvidar_we(&playlist.nombre) {
            println!("«{}» ya usa lo que dice Wallpaper Engine.", playlist.nombre);
            return Ok(());
        }
    } else if min.is_none() && orden.is_none() && al_terminar.is_none() {
        let de_donde = if playlist.ajustada {
            " (ajustado en Wallux)"
        } else {
            ""
        };
        let videos = if playlist.ajustes.al_terminar {
            "; los vídeos, hasta que terminan"
        } else {
            ""
        };
        println!(
            "«{}»: cada {} min, {}{videos}{de_donde}",
            playlist.nombre,
            playlist.ajustes.intervalo_min,
            playlist.ajustes.orden.nombre()
        );
        return Ok(());
    } else {
        let ajustes = Ajustes {
            intervalo_min: min.unwrap_or(playlist.ajustes.intervalo_min),
            orden: orden.unwrap_or(playlist.ajustes.orden),
            al_terminar: al_terminar.unwrap_or(playlist.ajustes.al_terminar),
        };
        match playlist.origen {
            Origen::We => propias.ajustar_we(&playlist.nombre, ajustes)?,
            Origen::Propia => propias.ajustar(&playlist.nombre, ajustes)?,
        }
    }
    propias.guardar(&ruta)?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    let s = servicio(rutas);
    let p = nucleo::propias::buscar(s.playlists(), &playlist.nombre, Some(playlist.origen))?;
    println!(
        "«{}»: cada {} min, {}.",
        p.nombre,
        p.ajustes.intervalo_min,
        p.ajustes.orden.nombre()
    );
    Ok(())
}

/// Vuelve a mostrar un fondo escondido con «desinstalar --ocultar».
fn mostrar(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let id = texto(args)?;
    wallux::desinstalar::mostrar(rutas, &id)?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    println!("El fondo {id} vuelve a verse.");
    Ok(())
}

fn fijar(rutas: &Rutas, args: &mut lexopt::Parser, fijar: bool) -> Resultado<()> {
    let pantalla = pantalla(args.value().map_err(error_args)?)?;
    sin_argumentos(args, || {
        pedir_o_local(rutas, Peticion::Fijar { pantalla, fijar })?;
        if fijar {
            println!(
                "Pantalla {pantalla} fijada: lo que va a todas las pantallas (playlists, reglas, \
                 «poner» sin --pantalla) ya no la cambia."
            );
        } else {
            println!("Pantalla {pantalla} suelta.");
        }
        Ok(())
    })
}

fn comandos(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use nucleo::comandos::Comandos;
    let mut valores: Vec<String> = Vec::new();
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Value(v) => valores.push(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let ruta = rutas.comandos();
    let mut lista = Comandos::leer(&ruta)?;
    let hecho = match valores.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {
            if lista.al_poner.is_empty() {
                println!(
                    "No hay comandos. Añade uno con: wallux comandos anadir \"wal -i %imagen%\""
                );
            }
            for (i, c) in lista.al_poner.iter().enumerate() {
                println!("{}  {c}", i + 1);
            }
            return Ok(());
        }
        ["anadir" | "añadir", comando] => {
            lista.anadir(comando)?;
            format!("Comando {} añadido.", lista.al_poner.len())
        }
        ["quitar", n] => {
            let n = n
                .parse()
                .map_err(|_| Error::usuario("quitar espera el número del comando"))?;
            format!("Quitado: {}", lista.quitar(n)?)
        }
        _ => {
            return Err(Error::usuario(
                "uso: wallux comandos [anadir «comando» | quitar <n>] (mira: wallux --ayuda)",
            ));
        }
    };
    lista.guardar(&ruta)?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    println!("{hecho}");
    Ok(())
}

/// `wallux captura [--pantalla N] [archivo.png]`.
fn captura(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut pantalla = None;
    let mut salida = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("pantalla") => pantalla = Some(i32::try_from(numero(&texto(args)?)?).unwrap_or(0)),
            Value(v) if salida.is_none() => {
                salida = Some(std::path::PathBuf::from(v));
            }
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let lista = servicio(rutas).pantallas_con_fondo()?;
    let (p, fondo) = match pantalla {
        Some(n) => lista
            .into_iter()
            .find(|(p, _)| p.numero == n)
            .ok_or_else(|| {
                Error::usuario(format!(
                    "la pantalla {n} no tiene un fondo de Wallux (mira «wallux pantallas»)"
                ))
            })?,
        None => lista
            .into_iter()
            .min_by_key(|(p, _)| p.numero)
            .ok_or_else(|| Error::usuario("ninguna pantalla tiene un fondo de Wallux"))?,
    };
    let tam = match (p.ancho, p.alto) {
        (Some(a), Some(h)) if a > 0 && h > 0 => [a.unsigned_abs(), h.unsigned_abs()],
        _ => [1920, 1080],
    };
    let salida = salida.unwrap_or_else(|| {
        wallux::captura::carpeta_imagenes().join(wallux::captura::nombre_por_defecto(&fondo))
    });
    let hecha = wallux::captura::capturar(&fondo, tam, &salida)?;
    println!(
        "«{}» (pantalla {}, {}×{}) guardado en {}",
        fondo.titulo,
        p.numero,
        tam[0],
        tam[1],
        hecha.display()
    );
    Ok(())
}

/// `wallux lienzo <pantalla> <pantalla>… | --quitar`.
fn lienzo(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut elegidas = Vec::new();
    let mut quitar = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("quitar") => quitar = true,
            Value(v) => elegidas.push(pantalla(v)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    if quitar != elegidas.is_empty() {
        return Err(Error::usuario(
            "usa: wallux lienzo <pantalla> <pantalla>… o wallux lienzo --quitar",
        ));
    }
    let n = plasma_en(rutas).lienzo(&elegidas)?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    if n == 0 {
        println!("Ninguna pantalla comparte el fondo.");
    } else {
        println!("Lienzo de {n} pantallas: el fondo se reparte entre ellas.");
    }
    Ok(())
}

/// `wallux salud [--json] [--sin-red] [--reiniciar-render]`.
fn salud(args: &mut lexopt::Parser) -> Resultado<()> {
    let (mut json, mut red, mut reiniciar) = (false, true, false);
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("json") => json = true,
            Long("sin-red") => red = false,
            Long("reiniciar-render") => reiniciar = true,
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    if reiniciar {
        wallux::salud::reiniciar_render()?;
        println!("wallux-render reiniciado.");
        return Ok(());
    }
    let s = wallux::salud::revisar(red);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&s).map_err(|e| Error::sistema(e.to_string()))?
        );
    } else {
        print!("{}", wallux::salud::en_texto(&s));
    }
    Ok(())
}

/// `wallux workshop buscar|ver|suscribir`: explorar el Workshop sin salir de Wallux.
fn workshop(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use wallux::workshop::{self, Busqueda, Orden};
    let Ok(accion) = texto(args) else {
        use wallux::desinstalar::Sistema;
        wallux::desinstalar::SistemaReal.abrir(wallux::desinstalar::WORKSHOP)?;
        println!(
            "Abriendo el Workshop en Steam. Lo que suscribas se descarga solo y sale en \
             «wallux fondos»."
        );
        return Ok(());
    };
    let mut b = Busqueda {
        pagina: 1,
        ..Busqueda::default()
    };
    let (mut json, mut libres) = (false, Vec::<String>::new());
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("json") => json = true,
            Long("todo-publico") => b.todo_publico = true,
            Long("tipo") => {
                let t = args
                    .value()
                    .map_err(error_args)?
                    .string()
                    .map_err(error_args)?;
                if workshop::etiqueta_de_tipo(&t).is_none() {
                    return Err(Error::usuario(format!(
                        "tipo «{t}» desconocido (escena, video o web)"
                    )));
                }
                b.tipo = Some(t);
            }
            Long("orden") => {
                let o = args
                    .value()
                    .map_err(error_args)?
                    .string()
                    .map_err(error_args)?;
                b.orden = Orden::desde_texto(&o).ok_or_else(|| {
                    Error::usuario(format!(
                        "orden «{o}» desconocido ({})",
                        Orden::NOMBRES.join(", ")
                    ))
                })?;
            }
            Long("pagina") => {
                let n = args
                    .value()
                    .map_err(error_args)?
                    .string()
                    .map_err(error_args)?;
                b.pagina = n
                    .parse()
                    .map_err(|_| Error::usuario(format!("página «{n}» no es un número")))?;
            }
            Value(v) => libres.push(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let articulos = match accion.as_str() {
        "buscar" => {
            b.texto = libres.join(" ");
            workshop::buscar(rutas, &b)?
        }
        "ver" if !libres.is_empty() => workshop::detalles(rutas, &libres)?,
        "faltan" => return workshop_faltan(rutas, libres.first().map(String::as_str), json),
        "suscribir" if libres.len() == 1 => {
            workshop::abrir_en_steam(&libres[0])?;
            println!(
                "Página abierta en Steam: pulsa «Suscribirse» y Steam lo descarga; Wallux lo \
                 muestra solo al terminar."
            );
            return Ok(());
        }
        _ => {
            return Err(Error::usuario(
                "uso: wallux workshop buscar [TEXTO] | ver <id>… | suscribir <id> | faltan [playlist]",
            ));
        }
    };
    imprimir_articulos(&articulos, json)
}

/// La lista de `wallux workshop buscar|ver`.
fn imprimir_articulos(articulos: &[wallux::workshop::Articulo], json: bool) -> Resultado<()> {
    use wallux::workshop;
    if json {
        imprimir_json(&serde_json::to_value(articulos).map_err(|e| Error::sistema(e.to_string()))?);
        return Ok(());
    }
    if articulos.is_empty() {
        println!("No se encontró nada.");
    }
    for a in articulos {
        let marca = if a.instalado { " · ya lo tienes" } else { "" };
        println!(
            "{}  {} ({}, {}, {} suscripciones){marca}",
            a.id,
            a.titulo,
            if a.tipo.is_empty() { "?" } else { &a.tipo },
            workshop::tamano(a.bytes),
            workshop::miles(a.suscripciones)
        );
    }
    Ok(())
}

/// `wallux workshop faltan [playlist]`: lo que falta de cada playlist, con su nombre del Workshop.
fn workshop_faltan(rutas: &Rutas, nombre: Option<&str>, json: bool) -> Resultado<()> {
    let s = servicio(rutas);
    let mut salida = Vec::new();
    for p in s.playlists() {
        if nombre.is_some_and(|n| n != p.nombre) {
            continue;
        }
        let faltan: Vec<String> = s
            .biblioteca()
            .resolver(&p.ids)
            .1
            .into_iter()
            .map(str::to_owned)
            .collect();
        if faltan.is_empty() {
            continue;
        }
        let numeros: Vec<String> = faltan
            .iter()
            .filter(|i| wallux::workshop::es_id(i))
            .cloned()
            .collect();
        let articulos = wallux::workshop::detalles(rutas, &numeros)?;
        let perdidos: Vec<String> = faltan
            .into_iter()
            .filter(|i| !articulos.iter().any(|a| a.id == *i))
            .collect();
        salida.push((p.nombre.clone(), articulos, perdidos));
    }
    if json {
        let v: Vec<serde_json::Value> = salida
            .iter()
            .map(|(n, a, p)| serde_json::json!({"playlist": n, "en_steam": a, "perdidos": p}))
            .collect();
        imprimir_json(&serde_json::Value::Array(v));
        return Ok(());
    }
    if salida.is_empty() {
        println!("No falta ningún fondo de tus playlists.");
    }
    for (n, articulos, perdidos) in &salida {
        println!("{n}:");
        for a in articulos {
            println!(
                "  {}  {} ({}, {})  → wallux workshop suscribir {}",
                a.id,
                a.titulo,
                if a.tipo.is_empty() { "?" } else { &a.tipo },
                wallux::workshop::tamano(a.bytes),
                a.id
            );
        }
        for id in perdidos {
            println!("  {id}  ya no está en el Workshop (borrado o privado)");
        }
    }
    Ok(())
}

/// `wallux salvapantallas [MIN|no]` (y `vigilar MIN`, el proceso que lanza el rotador).
fn salvapantallas(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use nucleo::salvapantallas::Salvapantallas;
    let mut valores: Vec<String> = Vec::new();
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Value(v) => valores.push(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let ruta = rutas.salvapantallas();
    let mut ajustes = Salvapantallas::leer(&ruta)?;
    match valores.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => {
            if ajustes.activo() {
                println!(
                    "Salvapantallas: a los {} min sin tocar nada.",
                    ajustes.minutos
                );
            } else {
                println!("Salvapantallas: apagado (enciéndelo con «wallux salvapantallas 5»).");
            }
            return Ok(());
        }
        ["vigilar", minutos] => {
            return wallux::inactividad::vigilar(&PlasmaDbus, numero(minutos)?);
        }
        ["no" | "off" | "0"] => ajustes.minutos = 0,
        [minutos] => {
            let m = numero(minutos)?;
            if !(1..=240).contains(&m) {
                return Err(Error::usuario("los minutos van de 1 a 240"));
            }
            ajustes.minutos = m;
        }
        _ => return Err(Error::usuario("uso: wallux salvapantallas [MIN|no]")),
    }
    ajustes.guardar(&ruta)?;
    let rotador = cliente::pedir(&rutas.socket(), Peticion::Recargar)
        .ok()
        .flatten()
        .is_some();
    if ajustes.activo() {
        println!(
            "Listo: a los {} min sin tocar nada se verá el fondo.{}",
            ajustes.minutos,
            if rotador {
                ""
            } else {
                "\nOjo: el rotador no está en marcha (systemctl --user enable --now wallux)."
            }
        );
    } else {
        println!("Salvapantallas apagado.");
    }
    Ok(())
}

/// `wallux rgb [si|no]`: las luces de `OpenRGB` con el color de cada fondo que se pone (un
/// comando más de `comandos.toml`).
fn rgb(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use nucleo::comandos::{Comandos, OPENRGB};
    let valor = match args.next().map_err(error_args)? {
        None => None,
        Some(Value(v)) => Some(v.string().map_err(error_args)?),
        Some(otro) => return Err(error_args(otro.unexpected())),
    };
    let ruta = rutas.comandos();
    let mut lista = Comandos::leer(&ruta)?;
    let activo = lista.al_poner.iter().any(|c| c == OPENRGB);
    let quiere = match valor.as_deref().map(nucleo::filtro::normalizar).as_deref() {
        None => {
            println!(
                "Luces RGB con el color del fondo: {}",
                if activo { "sí" } else { "no" }
            );
            return Ok(());
        }
        Some("si" | "yes" | "on") => true,
        Some("no" | "off") => false,
        Some(_) => return Err(Error::usuario("uso: wallux rgb [si|no]")),
    };
    if quiere == activo {
        println!("Ya estaba así.");
        return Ok(());
    }
    if quiere {
        lista.anadir(OPENRGB)?;
    } else {
        lista.al_poner.retain(|c| c != OPENRGB);
    }
    lista.guardar(&ruta)?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    if quiere {
        let hay = std::env::var_os("PATH")
            .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("openrgb").is_file()));
        println!(
            "Listo: al poner un fondo, las luces toman su color ({OPENRGB}).{}",
            if hay {
                ""
            } else {
                "\nOjo: no encuentro «openrgb»; instálalo (y deja su servidor en marcha si lo usas)."
            }
        );
        println!("El color sale de la ventana de Wallux: ábrela una vez para que lo calcule.");
    } else {
        println!("Listo: las luces ya no cambian con el fondo.");
    }
    Ok(())
}

fn propia(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let accion = texto(args)?;
    let mut valores: Vec<String> = Vec::new();
    let mut intervalo = None;
    let mut orden = None;
    let mut donde = None;
    let mut quitar_filtro = false;
    let mut al_terminar = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("al-terminar") => al_terminar = Some(si_no(&texto(args)?)?),
            Long("pantalla") => donde = Some(texto(args)?),
            Long("quitar") => quitar_filtro = true,
            Long("intervalo") => intervalo = Some(minutos(&texto(args)?)?),
            Long("orden") => orden = Some(orden_de(&texto(args)?)?),
            Value(v) => valores.push(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let ruta = rutas.playlists_propias();
    let mut propias = Propias::leer(&ruta)?;
    let falta = || Error::usuario("falta el nombre de la playlist");
    let nombre = valores.first().cloned().ok_or_else(falta)?;
    let hecho = match (accion.as_str(), &valores[1..]) {
        ("crear", []) => {
            propias.crear(&nombre)?;
            format!(
                "Playlist «{nombre}» creada. Añade fondos con: wallux propia anadir {nombre} <id>…"
            )
        }
        ("borrar", []) => {
            propias.borrar(&nombre)?;
            format!("Playlist «{nombre}» borrada.")
        }
        ("renombrar", [nuevo]) => {
            propias.renombrar(&nombre, nuevo)?;
            format!("«{nombre}» ahora se llama «{nuevo}».")
        }
        ("anadir" | "añadir", ids) if !ids.is_empty() => {
            let s = servicio(rutas);
            if let Some(id) = ids.iter().find(|id| s.biblioteca().por_id(id).is_none()) {
                return Err(Error::usuario(format!("no encuentro el fondo {id}")));
            }
            let n = propias.anadir(&nombre, ids)?;
            format!("{n} fondos añadidos a «{nombre}».")
        }
        ("filtrar", []) if quitar_filtro => {
            propias.filtrar(&nombre, None)?;
            format!("«{nombre}» vuelve a ser manual (con los fondos que tenía guardados).")
        }
        ("filtrar", [filtro]) => {
            propias.filtrar(&nombre, Some(filtro))?;
            // Se cuenta con la playlist ya filtrada (aún no está guardada).
            let mut lista = nucleo::propias::todas(&[], &propias);
            let biblioteca = nucleo::desinstalar::biblioteca_visible(rutas);
            wallux::servicio::resolver_filtros(&mut lista, &biblioteca, rutas);
            let n = lista
                .iter()
                .find(|p| p.nombre == nombre)
                .map_or(0, |p| p.ids.len());
            format!("«{nombre}» ahora es filtrada: «{filtro}» ({n} fondos hoy).")
        }
        ("quitar", [id]) => {
            propias.quitar(&nombre, id)?;
            format!("Fondo {id} quitado de «{nombre}».")
        }
        ("ajustar", []) => {
            let actual = propias.buscar(&nombre).ok_or_else(|| {
                Error::usuario(format!("no existe la playlist propia «{nombre}»"))
            })?;
            let ajustes = Ajustes {
                intervalo_min: intervalo.unwrap_or(actual.intervalo_min),
                orden: orden.unwrap_or(actual.orden),
                al_terminar: al_terminar.unwrap_or(actual.al_terminar),
            };
            propias.ajustar(&nombre, ajustes)?;
            match donde.as_deref() {
                None => {}
                Some("todas") => propias.situar(&nombre, None, false)?,
                Some("extendida") => propias.situar(&nombre, None, true)?,
                Some(n) => propias.situar(&nombre, Some(pantalla(n.into())?), false)?,
            }
            format!(
                "«{nombre}»: cada {} min, {}.",
                ajustes.intervalo_min,
                ajustes.orden.nombre()
            )
        }
        _ => {
            return Err(Error::usuario(
                "uso: wallux propia crear|borrar|renombrar|anadir|quitar|filtrar|ajustar … (mira: wallux --ayuda)",
            ));
        }
    };
    propias.guardar(&ruta)?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    println!("{hecho}");
    Ok(())
}

fn poner(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut id = None;
    let mut en = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("pantalla") => en = Some(pantalla(args.value().map_err(error_args)?)?),
            Value(v) if id.is_none() => id = Some(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let fondo = id.ok_or_else(|| Error::usuario("falta el id del fondo"))?;
    describir(&pedir_o_local(
        rutas,
        Peticion::Poner {
            fondo,
            pantalla: en,
        },
    )?);
    Ok(())
}

fn deshacer(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut en = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("pantalla") => en = Some(pantalla(args.value().map_err(error_args)?)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    describir(&pedir_o_local(rutas, Peticion::Deshacer { pantalla: en })?);
    Ok(())
}

/// Lee `estado.json` (el rotador lo guarda tras cada cambio), sin pedir nada al rotador.
fn historial(rutas: &Rutas, json: bool) -> Resultado<()> {
    let (estado, aviso) = nucleo::estado::Estado::cargar(&rutas.archivo_estado());
    if let Some(e) = aviso {
        return Err(e);
    }
    let biblioteca = nucleo::desinstalar::biblioteca_visible(rutas);
    let titulo = |id: &str| {
        biblioteca
            .por_id(id)
            .map_or_else(|| id.to_owned(), |f| f.titulo.clone())
    };
    if json {
        let pasos: Vec<serde_json::Value> = (estado.historial.pasos())
            .map(|p| {
                serde_json::json!({
                    "cuando": p.cuando,
                    "fondo": p.fondo,
                    "titulo": titulo(&p.fondo),
                    "antes": p.antes.iter().map(|(n, id)| serde_json::json!({
                        "pantalla": n, "fondo": id, "titulo": titulo(id)
                    })).collect::<Vec<_>>(),
                })
            })
            .collect();
        imprimir_json(&serde_json::Value::Array(pasos));
        return Ok(());
    }
    if estado.historial.es_vacio() {
        println!("Aún no hay cambios de fondo que deshacer.");
        return Ok(());
    }
    for (i, p) in estado.historial.pasos().enumerate() {
        let antes: Vec<String> = (p.antes.iter())
            .map(|(n, id)| format!("pantalla {n}: {}", titulo(id)))
            .collect();
        println!(
            "{:>2}. {}  (antes: {})",
            i + 1,
            titulo(&p.fondo),
            antes.join(" · ")
        );
    }
    println!("«wallux deshacer» vuelve al de antes del 1.");
    Ok(())
}

/// Como `ajustes_fondo::interpretar`, pero una propiedad de archivo también acepta un enlace.
fn interpretar_o_bajar(
    rutas: &Rutas,
    p: &nucleo::ajustes_fondo::Propiedad,
    valor: &str,
) -> Resultado<serde_json::Value> {
    use nucleo::ajustes_fondo::{Tipo, interpretar};
    if matches!(p.tipo, Tipo::Archivo(_)) && enlace::es_enlace(valor) {
        println!(
            "Bajando {}… (un vídeo largo puede tardar unos minutos)",
            valor.trim()
        );
        let ruta = enlace::bajar_con(rutas, valor, &mut avance_en_terminal())?;
        if std::io::stderr().is_terminal() {
            eprint!("\r\x1b[K");
        }
        println!("Guardado en {}", ruta.display());
        return interpretar(p, &ruta.to_string_lossy());
    }
    interpretar(p, valor)
}

/// Cuánto lleva la bajada, en la misma línea; nada si la salida no es una terminal.
fn avance_en_terminal() -> impl FnMut(&str) {
    let terminal = std::io::stderr().is_terminal();
    move |cuanto| {
        if terminal {
            eprint!("\r\x1b[K  {cuanto}");
        }
    }
}

/// `wallux ascii <enlace|archivo>`: se lo da a «Wallux ASCII» y pone ese fondo.
fn ascii(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use nucleo::ajustes_fondo as af;
    let mut origen = None;
    let mut en = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("pantalla") => en = Some(pantalla(args.value().map_err(error_args)?)?),
            Value(v) if origen.is_none() => origen = Some(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let origen = origen
        .filter(|o| !o.trim().is_empty())
        .ok_or_else(|| Error::usuario("usa: wallux ascii <enlace o archivo> [--pantalla N]"))?;
    let biblioteca = nucleo::desinstalar::biblioteca_visible(rutas);
    let (fondo, p) = enlace::fondo_ascii(&biblioteca).ok_or_else(|| {
        Error::usuario(
            "falta el fondo «Wallux ASCII» (o el tuyo es antiguo y no acepta archivos): agrégalo \
             con «wallux agregar <repositorio>/fondos/wallux-imagen-ascii» (o \
             /usr/share/wallux/fondos/…)",
        )
    })?;
    let valor = interpretar_o_bajar(rutas, &p, &origen)?;
    let ruta = af::ruta(rutas, &fondo.id);
    let mut cambios = af::cargar(&ruta);
    af::anotar(&mut cambios, &p, valor);
    af::guardar(&ruta, &cambios)?;
    describir(&pedir_o_local(
        rutas,
        Peticion::Poner {
            fondo: fondo.id.clone(),
            pantalla: en,
        },
    )?);
    Ok(())
}

/// Los números de pantalla que tiene Plasma (`None` si no responde).
fn pantallas_de(rutas: &Rutas) -> Option<Vec<i32>> {
    let lista = plasma_en(rutas).escritorios().ok()?;
    Some(
        lista
            .iter()
            .map(|e| e.pantalla)
            .filter(|p| *p >= 0)
            .collect(),
    )
}

fn pantallas(rutas: &Rutas, json: bool) -> Resultado<()> {
    let biblioteca = nucleo::desinstalar::biblioteca_visible(rutas);
    let escritorios = plasma_en(rutas).escritorios()?;
    if json {
        let lista = escritorios.iter().map(|e| {
            let id = kde::es_nuestro(&e.plugin).then(|| kde::id_de(e)).flatten();
            let titulo = id
                .as_deref()
                .and_then(|id| biblioteca.por_id(id))
                .map(|f| f.titulo.clone());
            (e, id, titulo)
        });
        imprimir_json(&wallux::json::pantallas(lista));
        return Ok(());
    }
    let fijadas = nucleo::estado::Estado::cargar(&rutas.archivo_estado())
        .0
        .fijadas;
    for e in escritorios {
        let tamano = e.tamano.map_or_else(String::new, |(an, al)| {
            let forma = if al > an { "vertical" } else { "horizontal" };
            format!("{an}×{al} {forma}")
        });
        if !kde::es_nuestro(&e.plugin) {
            println!("Pantalla {}  {tamano}  (otro fondo de KDE)", e.pantalla);
            continue;
        }
        let fondo = kde::id_de(&e)
            .map(|id| {
                biblioteca
                    .por_id(&id)
                    .map_or(id.clone(), |f| f.titulo.clone())
            })
            .unwrap_or_default();
        let a = e.ajustes.unwrap_or_default();
        let audio = if a.silencio {
            "sin sonido".to_owned()
        } else {
            format!("volumen {}", a.volumen)
        };
        let extender = if a.extender { " · extendido" } else { "" };
        let pausa = if a.pausa { " · en pausa" } else { "" };
        let giro = match (a.giro, a.voltear.clave()) {
            (0, "") => String::new(),
            (g, "") => format!(" · girada {g}°"),
            (0, v) => format!(" · volteada {v}"),
            (g, v) => format!(" · girada {g}° y volteada {v}"),
        };
        let fijada = if fijadas.contains(&e.pantalla) {
            " · fijada"
        } else {
            ""
        };
        println!(
            "Pantalla {}  {tamano}  {} · {} FPS · {audio}{extender}{pausa}{giro}{fijada}\n  {fondo}",
            e.pantalla,
            a.encaje.nombre(),
            a.fps
        );
    }
    Ok(())
}

fn si_no(texto: &str) -> Resultado<bool> {
    match texto.to_lowercase().as_str() {
        "si" | "sí" | "s" | "true" => Ok(true),
        "no" | "n" | "false" => Ok(false),
        otro => Err(Error::usuario(format!("se esperaba si o no, no «{otro}»"))),
    }
}

fn ajustar(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use nucleo::estado::{CambioPantalla, Encaje};
    let mut cambio = CambioPantalla::default();
    let mut en = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        let clave = match arg {
            Long(nombre) => nombre.to_owned(),
            otro => return Err(error_args(otro.unexpected())),
        };
        let v = args
            .value()
            .map_err(error_args)?
            .string()
            .map_err(error_args)?;
        match clave.as_str() {
            "pantalla" => en = Some(pantalla(v.into())?),
            "encaje" => {
                cambio.encaje = Some(Encaje::desde_clave(&v).ok_or_else(|| {
                    Error::usuario(format!(
                        "encaje «{v}»: usa auto, ajustar, recortar o estirar"
                    ))
                })?);
            }
            "fps" => cambio.fps = Some(numero(&v)?),
            "volumen" => cambio.volumen = Some(numero(&v)?),
            "silencio" => cambio.silencio = Some(si_no(&v)?),
            "extender" => cambio.extender = Some(si_no(&v)?),
            "pausa" => cambio.pausa = Some(si_no(&v)?),
            "giro" => {
                cambio.giro = Some(
                    u16::try_from(numero(&v)?)
                        .map_err(|_| Error::usuario("el giro es 0, 90, 180 o 270"))?,
                );
            }
            "voltear" => {
                cambio.voltear =
                    Some(nucleo::estado::Volteo::desde_clave(&v).ok_or_else(|| {
                        Error::usuario(format!("voltear «{v}»: usa no, h, v o hv"))
                    })?);
            }
            otra => {
                return Err(Error::usuario(format!(
                    "opción --{otra} desconocida (mira: wallux --ayuda)"
                )));
            }
        }
    }
    pedir_o_local(
        rutas,
        Peticion::Ajustar {
            pantalla: en,
            cambio,
        },
    )?;
    pantallas(rutas, false)
}

/// `wallux opciones`: lista, cambia una o las deja de fábrica.
fn opciones(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use nucleo::ajustes_fondo as af;
    let (mut en, mut json, mut fabrica, mut sueltos) = (None, false, false, Vec::new());
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("pantalla") => en = Some(pantalla(args.value().map_err(error_args)?)?),
            Long("json") => json = true,
            Long("de-fabrica") => fabrica = true,
            Value(v) => sueltos.push(v.string().map_err(error_args)?),
            // Tras la clave, el valor va tal cual aunque empiece por «--» (opciones de Chromium).
            Long(nombre) if sueltos.len() == 1 => {
                let mut valor = format!("--{nombre}");
                if let Some(resto) = args.optional_value() {
                    valor.push('=');
                    valor.push_str(&resto.string().map_err(error_args)?);
                }
                sueltos.push(valor);
            }
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let plasma = plasma_en(rutas);
    if fabrica {
        println!("{}", wallux::opciones::de_fabrica(rutas, &plasma)?);
        return Ok(());
    }
    match sueltos.as_slice() {
        [] => {}
        [clave, valor] => {
            println!(
                "{}",
                wallux::opciones::cambiar(rutas, &plasma, en, clave, valor)?
            );
            return Ok(());
        }
        _ => {
            return Err(Error::usuario(
                "usa: wallux opciones [<clave> <valor>] [--pantalla N]",
            ));
        }
    }
    let (filas, en_plasma) = wallux::opciones::leer(rutas, &plasma, en)?;
    if json {
        let lista: Vec<serde_json::Value> = filas
            .iter()
            .map(|f| {
                serde_json::json!({
                    "clave": f.opcion.propiedad.clave,
                    "grupo": f.opcion.grupo.nombre(),
                    "texto": f.opcion.propiedad.texto,
                    "valor": f.valor,
                    "de_fabrica": f.opcion.propiedad.original,
                })
            })
            .collect();
        println!("{}", serde_json::Value::Array(lista));
        return Ok(());
    }
    let valores = wallux::opciones::valores(&filas);
    let mut grupo = None;
    for f in &filas {
        let p = &f.opcion.propiedad;
        if grupo != Some(f.opcion.grupo) {
            grupo = Some(f.opcion.grupo);
            println!("{}", f.opcion.grupo.nombre());
        }
        if !af::visible(p.condicion.as_deref(), &valores) {
            continue;
        }
        let que = match &p.tipo {
            af::Tipo::Interruptor => if f.valor.as_bool() == Some(true) {
                "sí"
            } else {
                "no"
            }
            .to_owned(),
            af::Tipo::Deslizador { min, max, .. } => {
                format!("{}  ({min} a {max})", af::en_texto(&f.valor))
            }
            af::Tipo::Desplegable(ops) => {
                let v = af::en_texto(&f.valor);
                let claves: Vec<&str> = ops.iter().map(|(v, _)| v.as_str()).collect();
                format!("{v}  ({})", claves.join(", "))
            }
            _ => format!("«{}»", af::en_texto(&f.valor)),
        };
        println!("  {:<17} {}: {que}", p.clave, p.texto);
    }
    if !en_plasma {
        println!(
            "\nNinguna pantalla usa el fondo «Wallux»: la reproducción y los FPS salen de fábrica \
             y se aplican cuando lo pongas."
        );
    }
    Ok(())
}

/// `si`: `Some(true)` pausa, `Some(false)` sigue, `None` alterna (si alguna se mueve, pausa todas).
fn pausar(rutas: &Rutas, args: &mut lexopt::Parser, si: Option<bool>) -> Resultado<()> {
    use nucleo::estado::CambioPantalla;
    let mut en = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("pantalla") => en = Some(pantalla(args.value().map_err(error_args)?)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let pausa = match si {
        Some(si) => si,
        None => plasma_en(rutas)
            .escritorios()?
            .iter()
            .filter(|e| kde::es_nuestro(&e.plugin) && en.is_none_or(|p| p == e.pantalla))
            .any(|e| !e.ajustes.unwrap_or_default().pausa),
    };
    let cambio = CambioPantalla {
        pausa: Some(pausa),
        ..CambioPantalla::default()
    };
    pedir_o_local(
        rutas,
        Peticion::Ajustar {
            pantalla: en,
            cambio,
        },
    )?;
    println!(
        "{}",
        if pausa {
            "Fondo en pausa."
        } else {
            "Fondo en marcha."
        }
    );
    Ok(())
}

/// `--guardar`, `--usar` o `--borrar-preajuste` de `wallux propiedades`.
fn usar_preajuste(
    rutas: &Rutas,
    fondo: &nucleo::we::Fondo,
    que: &str,
    nombre: &str,
) -> Resultado<String> {
    use nucleo::ajustes_fondo as af;
    let id = &fondo.id;
    Ok(match que {
        "guardar" => format!(
            "Preajuste «{}» guardado.",
            af::guardar_preajuste(rutas, id, nombre)?
        ),
        "usar" => {
            af::usar_preajuste(rutas, id, nombre)?;
            format!("«{}» usa el preajuste «{}».", fondo.titulo, nombre.trim())
        }
        _ => {
            af::borrar_preajuste(rutas, id, nombre)?;
            format!("Preajuste «{}» borrado.", nombre.trim())
        }
    })
}

fn propiedades(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    use nucleo::ajustes_fondo as af;
    let mut sueltos = Vec::new();
    let mut original = false;
    let mut preajuste: Option<(&str, String)> = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("original") => original = true,
            Long("guardar") => preajuste = Some(("guardar", texto(args)?)),
            Long("usar") => preajuste = Some(("usar", texto(args)?)),
            Long("borrar-preajuste") => preajuste = Some(("borrar", texto(args)?)),
            Value(v) => sueltos.push(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let Some(id) = sueltos.first() else {
        return Err(Error::usuario(
            "usa: wallux propiedades <id> [<clave> <valor>]",
        ));
    };
    let biblioteca = nucleo::desinstalar::biblioteca_visible(rutas);
    let fondo = biblioteca
        .por_id(id)
        .ok_or_else(|| Error::usuario(format!("no hay ningún fondo {id}")))?;
    if let Some((que, nombre)) = preajuste {
        println!("{}", usar_preajuste(rutas, fondo, que, &nombre)?);
        return Ok(());
    }
    let lista = af::leer_proyecto(&fondo.carpeta)?;
    let ruta = af::ruta(rutas, id);
    let mut cambios = af::cargar(&ruta);
    match (&sueltos[1..], original) {
        ([], false) => {}
        ([clave, valor], false) => {
            let p = lista.iter().find(|p| &p.clave == clave).ok_or_else(|| {
                Error::usuario(format!("«{}» no tiene la propiedad {clave}", fondo.titulo))
            })?;
            let valor = interpretar_o_bajar(rutas, p, valor)?;
            af::anotar(&mut cambios, p, valor);
            af::guardar(&ruta, &cambios)?;
        }
        ([], true) => {
            cambios.clear();
            af::guardar(&ruta, &cambios)?;
        }
        ([clave], true) => {
            cambios.remove(clave);
            af::guardar(&ruta, &cambios)?;
        }
        _ => {
            return Err(Error::usuario(
                "usa: wallux propiedades <id> [<clave> <valor>]",
            ));
        }
    }
    if lista.is_empty() {
        println!("«{}» no tiene ajustes.", fondo.titulo);
    }
    println!("{}", fondo.titulo);
    for p in &lista {
        let actual = cambios.get(&p.clave).unwrap_or(&p.original);
        let que = match &p.tipo {
            af::Tipo::Rotulo => {
                println!("  — {}", p.texto);
                continue;
            }
            af::Tipo::Interruptor => if actual.as_bool() == Some(true) {
                "sí"
            } else {
                "no"
            }
            .to_owned(),
            af::Tipo::Deslizador { min, max, .. } => {
                format!("{}  ({min} a {max})", af::en_texto(actual))
            }
            af::Tipo::Desplegable(ops) => {
                let v = af::en_texto(actual);
                let nombres: Vec<&str> = ops.iter().map(|(v, _)| v.as_str()).collect();
                let etiqueta = ops
                    .iter()
                    .find(|(o, _)| *o == v)
                    .map_or(v.as_str(), |(_, e)| e);
                format!("{etiqueta}  ({})", nombres.join(" | "))
            }
            af::Tipo::Archivo(_) if af::en_texto(actual).is_empty() => "(ninguno)".into(),
            _ => af::en_texto(actual),
        };
        let marca = if cambios.contains_key(&p.clave) {
            "  *cambiado"
        } else {
            ""
        };
        println!("  {:<22} {}: {que}{marca}", p.clave, p.texto);
    }
    imprimir_preajustes(rutas, id);
    Ok(())
}

fn imprimir_preajustes(rutas: &Rutas, id: &str) {
    use nucleo::ajustes_fondo as af;
    let preajustes = af::leer_preajustes(&af::ruta_preajustes(rutas, id));
    if !preajustes.is_empty() {
        let nombres: Vec<&str> = preajustes.keys().map(String::as_str).collect();
        println!("Preajustes: {}", nombres.join(", "));
    }
}

fn motor(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut motor = None;
    let mut en = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("pantalla") => {
                en = Some(pantalla(args.value().map_err(error_args)?)?);
            }
            Value(v) if motor.is_none() => {
                let v = v.string().map_err(error_args)?;
                motor =
                    Some(kde::Motor::desde_clave(&v).ok_or_else(|| {
                        Error::usuario(format!("motor «{v}»: usa plugin o wallux"))
                    })?);
            }
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    if let Some(motor) = motor {
        pedir_o_local(
            rutas,
            Peticion::Motor {
                pantalla: en,
                motor,
            },
        )?;
    }
    for e in plasma_en(rutas).escritorios()? {
        let quien = kde::motor_de(&e.plugin).map_or("otro fondo de KDE", kde::Motor::nombre);
        println!("Pantalla {}: {quien}", e.pantalla);
    }
    Ok(())
}

fn numero(texto: &str) -> Resultado<u32> {
    texto
        .parse()
        .map_err(|_| Error::usuario(format!("«{texto}» no es un número")))
}

fn desinstalar(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut id = None;
    let mut si = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("si") => si = true,
            Value(v) if id.is_none() => id = Some(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let id = id.ok_or_else(|| Error::usuario("falta el id del fondo"))?;
    let puestos = plasma_en(rutas).fondos_puestos()?;
    let hecho = wallux::desinstalar::desinstalar(
        rutas,
        &id,
        &puestos,
        si,
        &wallux::desinstalar::SistemaReal,
    )
    .map_err(|e| match e {
        Error::Usuario(t) if t.contains("papelera") => {
            Error::usuario(format!("{t} (repite con --si)"))
        }
        otro => otro,
    })?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    println!("{}", hecho.mensaje());
    Ok(())
}

fn optimizar(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let ruta = rutas.agregar();
    let mut ajustes = nucleo::agregar::Optimizar::leer(&ruta)?;
    let mut cambio = false;
    while let Some(arg) = args.next().map_err(error_args)? {
        cambio = true;
        match arg {
            Value(v) if v == "si" || v == "sí" => ajustes.activo = true,
            Value(v) if v == "no" => ajustes.activo = false,
            Long("lado") => ajustes.lado_maximo = numero(&texto(args)?)?.max(320),
            Long("calidad") => {
                ajustes.calidad = u8::try_from(numero(&texto(args)?)?.clamp(1, 100)).unwrap_or(90);
            }
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    if cambio {
        ajustes.guardar(&ruta)?;
    }
    if ajustes.activo {
        println!(
            "Las imágenes nuevas se reducen a {} px de lado y se guardan en JPEG con calidad {} \
             (PNG si tienen transparencia).",
            ajustes.lado_maximo, ajustes.calidad
        );
    } else {
        println!("Las imágenes nuevas se copian tal cual.");
    }
    Ok(())
}

fn agregar(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut ruta = None;
    let mut titulo = None;
    let mut etiquetas = Vec::new();
    let mut optimizar = true;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("titulo" | "título") => titulo = Some(texto(args)?),
            Long("sin-optimizar") => optimizar = false,
            Long("etiqueta") => etiquetas.push(texto(args)?),
            Value(v) if ruta.is_none() => ruta = Some(std::path::PathBuf::from(v)),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let ruta = ruta.ok_or_else(|| Error::usuario("falta la ruta del fondo que quieres agregar"))?;
    let fondo = if optimizar {
        wallux::optimizar::agregar(rutas, &ruta, titulo.as_deref(), &etiquetas)?
    } else {
        nucleo::agregar::agregar(
            &ruta,
            &rutas.fondos_agregados(),
            titulo.as_deref(),
            &etiquetas,
        )?
    };
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    println!(
        "Agregado «{}» ({}) con id {}. Ponlo con: wallux poner {}",
        fondo.titulo,
        fondo.tipo.nombre(),
        fondo.id,
        fondo.id
    );
    Ok(())
}

fn reproducir(rutas: &Rutas, args: &mut lexopt::Parser) -> Resultado<()> {
    let mut nombre = None;
    let mut origen = None;
    let mut en = None;
    while let Some(arg) = args.next().map_err(error_args)? {
        match arg {
            Long("we") => origen = Some(Origen::We),
            Long("propia") => origen = Some(Origen::Propia),
            Long("pantalla") => en = Some(pantalla(args.value().map_err(error_args)?)?),
            Value(v) if nombre.is_none() => nombre = Some(v.string().map_err(error_args)?),
            otro => return Err(error_args(otro.unexpected())),
        }
    }
    let playlist = nombre.ok_or_else(|| Error::usuario("falta el nombre de la playlist"))?;
    let peticion = Peticion::Reproducir {
        playlist,
        origen,
        pantalla: en,
    };
    describir(&pedir_rotador(rutas, peticion)?);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn reconoce_la_tuberia_rota() {
        assert!(super::es_tuberia_rota(
            "failed printing to stdout: Broken pipe (os error 32)"
        ));
        assert!(super::es_tuberia_rota(
            "failed printing to stdout: Tubería rota (os error 32)"
        ));
        assert!(!super::es_tuberia_rota(
            "failed printing to stdout: No space (os error 28)"
        ));
        assert!(!super::es_tuberia_rota("index out of bounds"));
    }
}
