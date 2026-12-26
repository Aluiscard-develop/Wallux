//! Idioma de la ventana y del selector. Los textos se escriben en español; si el sistema no está
//! en español se muestran en inglés. Los de `ui/*.slint` los traduce Slint con `lang/en`; los que
//! pone Rust pasan por [`tr`] y [`trf`] con la tabla de abajo.

use std::fmt::{Display, Write as _};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Idioma {
    Espanol,
    Ingles,
}

/// Español mientras nadie diga otra cosa: así las pruebas no dependen del idioma de la máquina.
static INGLES: AtomicBool = AtomicBool::new(false);

pub fn fijar(idioma: Idioma) {
    INGLES.store(idioma == Idioma::Ingles, Ordering::Relaxed);
}

#[must_use]
pub fn actual() -> Idioma {
    if INGLES.load(Ordering::Relaxed) {
        Idioma::Ingles
    } else {
        Idioma::Espanol
    }
}

/// El idioma del sistema, mirando `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` y `LANG` como gettext.
#[must_use]
pub fn del_sistema() -> Idioma {
    del_entorno(|v| std::env::var(v).ok())
}

fn del_entorno(leer: impl Fn(&str) -> Option<String>) -> Idioma {
    let Some(valor) = ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(leer)
        .find(|v| !v.is_empty())
    else {
        return Idioma::Espanol;
    };
    // «es_CR.UTF-8», «es:en» o «es@euro»: cuenta la lengua del primero.
    let primero = valor.split(':').next().unwrap_or_default();
    let lengua = primero
        .split(['_', '.', '@', '-'])
        .next()
        .unwrap_or_default();
    if lengua == "es" {
        Idioma::Espanol
    } else {
        Idioma::Ingles
    }
}

/// Pasa el idioma a los textos de Slint. Va justo después de crear cada ventana.
pub(crate) fn aplicar_a_slint() {
    let codigo = match actual() {
        Idioma::Espanol => "",
        Idioma::Ingles => "en",
    };
    // Solo falla si la interfaz se compiló sin traducciones: entonces se queda en español.
    let _ = slint::select_bundled_translation(codigo);
}

/// El texto en el idioma actual. Si falta en la tabla, sale en español.
#[must_use]
pub fn tr(es: &'static str) -> &'static str {
    if actual() == Idioma::Espanol {
        return es;
    }
    INGLES_DE
        .iter()
        .find(|(original, _)| *original == es)
        .map_or(es, |(_, en)| en)
}

/// Como [`tr`], rellenando cada `{}` con el siguiente argumento, en orden.
#[must_use]
pub fn trf(es: &'static str, argumentos: &[&dyn Display]) -> String {
    let plantilla = tr(es);
    let mut salida = String::with_capacity(plantilla.len() + 16);
    let mut argumentos = argumentos.iter();
    let mut resto = plantilla;
    while let Some(i) = resto.find("{}") {
        salida.push_str(&resto[..i]);
        if let Some(a) = argumentos.next() {
            let _ = write!(salida, "{a}");
        }
        resto = &resto[i + 2..];
    }
    salida.push_str(resto);
    salida
}

/// Los textos que pone Rust, en español y en inglés. Los `{}` van en el mismo orden.
const INGLES_DE: &[(&str, &str)] = &[
    ("Renderizador reiniciado.", "Renderer restarted."),
    // Enlaces en las propiedades de un fondo.
    (
        "Bajando el enlace… puede tardar un poco.",
        "Downloading the link… it may take a while.",
    ),
    ("Enlace bajado y guardado.", "Link downloaded and saved."),
    // Preajustes de un fondo.
    ("Preajuste «{}» guardado.", "Preset «{}» saved."),
    ("Preajuste «{}» puesto.", "Preset «{}» applied."),
    ("Preajuste «{}» borrado.", "Preset «{}» deleted."),
    // Teclas configurables del selector.
    ("azar", "random"),
    ("favorito", "favorite"),
    ("solo favoritos", "favorites only"),
    ("colores", "colors"),
    ("colores claros", "light colors"),
    ("modo", "mode"),
    ("modo anterior", "previous mode"),
    ("animación al abrir", "opening animation"),
    ("animación al poner", "apply animation"),
    ("curva", "curve"),
    ("curva anterior", "previous curve"),
    ("forma", "shape"),
    ("forma anterior", "previous shape"),
    ("color", "color"),
    ("color anterior", "previous color"),
    ("carpeta", "folder"),
    ("carpeta anterior", "previous folder"),
    ("perfil", "profile"),
    ("perfil anterior", "previous profile"),
    ("etiquetas", "tags"),
    ("buscar", "search"),
    ("organizar", "arrange"),
    ("Tab tipo", "Tab type"),
    ("Espacio detalles", "Space details"),
    ("Mayús+{} {}", "Shift+{} {}"),
    ("{} (con Mayús: {})", "{} (with Shift: {})"),
    ("Teclas de fábrica puestas.", "Default keys restored."),
    ("Tecla de «{}»: {}", "Key for “{}”: {}"),
    (
        "← → elegir   ·   Enter poner (Mayús: todas)   ·   {} buscar   ·   Tab tipo   ·   Ctrl+↑ ↓ lista   ·   {} favorito   ·   {} azar   ·   {} modo   ·   Espacio detalles   ·   Esc cerrar",
        "← → choose   ·   Enter apply (Shift: all)   ·   {} search   ·   Tab type   ·   Ctrl+↑ ↓ list   ·   {} favorite   ·   {} random   ·   {} mode   ·   Space details   ·   Esc close",
    ),
    ("Modo: {}", "Mode: {}"),
    ("Tipo: {}", "Type: {}"),
    ("Orden: {}", "Sort: {}"),
    ("★ solo favoritos", "★ favorites only"),
    ("Perfil: {}", "Profile: {}"),
    ("Etiquetas: {}", "Tags: {}"),
    ("Etiquetas…", "Tags…"),
    ("Usar sus colores (oscuro)", "Use its colors (dark)"),
    ("Usar sus colores (claro)", "Use its colors (light)"),
    ("todo (sin perfil)", "everything (no profile)"),
    (
        "Tiene que quedar al menos un modo.",
        "At least one mode has to stay.",
    ),
    // Estudio: efectos de imagen y colores del tema.
    ("Brillo", "Brightness"),
    ("Contraste", "Contrast"),
    ("Saturación", "Saturation"),
    ("Tono", "Hue"),
    ("Calidez", "Warmth"),
    ("Desenfoque", "Blur"),
    ("Viñeta", "Vignette"),
    ("Grano", "Grain"),
    ("Pixelado", "Pixelate"),
    ("Nitidez", "Sharpen"),
    ("Sepia", "Sepia"),
    ("Blanco y negro", "Black and white"),
    ("Invertir", "Invert"),
    ("elige antes un fondo", "pick a wallpaper first"),
    (
        "«{}» no tiene imagen con la que trabajar",
        "“{}” has no image to work with",
    ),
    ("añade antes algún efecto", "add an effect first"),
    ("{} (estudio)", "{} (studio)"),
    (
        "Guardado como fondo nuevo: «{}».",
        "Saved as a new wallpaper: “{}”.",
    ),
    (
        "Colores puestos en Plasma (esquema {}). «Restaurar escritorio» los devuelve.",
        "Colors applied to Plasma (scheme {}). “Restore desktop” brings them back.",
    ),
    // Filtros, etiquetas, reverso y perfiles (ideas de skwd-wall).
    ("Sin etiqueta", "Untagged"),
    ("Curva de la cuadrícula: {}", "Grid curve: {}"),
    ("plana", "flat"),
    ("arco", "arc"),
    ("cinta", "ribbon"),
    ("curva S", "S curve"),
    ("cilindro", "cylinder"),
    ("Muro", "Wall"),
    ("Colección", "Collection"),
    ("Arena", "Sand"),
    ("Diamantes", "Diamonds"),
    ("ancha", "wide"),
    ("alta", "tall"),
    ("cuadrada", "square"),
    ("rojo", "red"),
    ("naranja", "orange"),
    ("amarillo", "yellow"),
    ("verde", "green"),
    ("cian", "cyan"),
    ("azul", "blue"),
    ("morado", "purple"),
    ("rosa", "pink"),
    ("gris", "gray"),
    ("mayor resolución", "highest resolution"),
    ("contraste", "contrast"),
    ("colorido", "colorful"),
    ("minimalista", "minimalist"),
    ("más usados", "most used"),
    ("Steam Workshop", "Steam Workshop"),
    ("Mis proyectos", "My projects"),
    (
        "Incluidos con Wallpaper Engine",
        "Bundled with Wallpaper Engine",
    ),
    ("Agregados con Wallux", "Added with Wallux"),
    ("\nResolución: {}×{}", "\nResolution: {}×{}"),
    ("\nTamaño: {}", "\nSize: {}"),
    ("\nDuración: {}", "\nDuration: {}"),
    ("\nModificado: {}", "\nModified: {}"),
    (
        "\nPuesto desde Wallux: {} veces",
        "\nSet from Wallux: {} times",
    ),
    ("Copiar imagen", "Copy image"),
    ("Copiar ruta", "Copy path"),
    ("Abrir la carpeta", "Open folder"),
    ("Regenerar miniatura", "Regenerate thumbnail"),
    ("Añadir a «{}»", "Add to “{}”"),
    ("Imagen copiada", "Image copied"),
    ("Ruta copiada", "Path copied"),
    ("Miniatura regenerada", "Thumbnail regenerated"),
    (
        "este fondo no tiene vista previa",
        "this wallpaper has no preview",
    ),
    ("Ya estaba en «{}»", "Already in “{}”"),
    ("Añadido a «{}»", "Added to “{}”"),
    (
        "Etiqueta «{}» añadida a {} fondo(s)",
        "Tag “{}” added to {} wallpaper(s)",
    ),
    ("Etiqueta «{}» quitada", "Tag “{}” removed"),
    (
        "Solo se pueden quitar las etiquetas propias (✎) del fondo elegido",
        "Only your own tags (✎) on the chosen wallpaper can be removed",
    ),
    (
        "no se pudo copiar: instala wl-clipboard (wl-copy) o xclip",
        "could not copy: install wl-clipboard (wl-copy) or xclip",
    ),
    (
        "no se pudo abrir la carpeta: {}",
        "could not open the folder: {}",
    ),
    ("Incluidos", "Bundled"),
    ("esconde {}", "hides {}"),
    ("sin las etiquetas {}", "without tags {}"),
    ("muestra todo", "shows everything"),
    (
        "Perfil «{}» guardado. En el selector, P cambia de perfil.",
        "Profile “{}” saved. In the picker, P switches profile.",
    ),
    ("Perfil «{}» borrado.", "Profile “{}” deleted."),
    (
        "Vuelve a abrir Wallux para ver la transparencia.",
        "Reopen Wallux to see the transparency.",
    ),
    // Nombres que vienen de `nucleo`.
    ("Escena", "Scene"),
    ("Vídeo", "Video"),
    ("aleatorio", "random"),
    ("secuencial", "in order"),
    ("propia", "own"),
    ("todos", "all"),
    ("Carrusel", "Carousel"),
    ("Rejilla", "Grid"),
    ("Profundidad", "Depth"),
    ("Abanico", "Fan"),
    ("Rueda", "Wheel"),
    ("Panal", "Honeycomb"),
    ("Pila", "Stack"),
    ("Triángulos", "Triangles"),
    ("Rebanadas", "Slices"),
    ("al azar", "random"),
    ("subir", "rise"),
    ("cascada", "cascade"),
    ("barajar", "shuffle"),
    ("espiral", "spiral"),
    ("repartir", "deal"),
    ("acercar", "zoom in"),
    (
        "ninguna (solo la del escritorio)",
        "none (only the desktop one)",
    ),
    ("expandir", "expand"),
    ("destello", "flash"),
    ("cortina", "curtain"),
    ("círculo", "circle"),
    ("persiana", "blinds"),
    ("Animación al abrir: {}", "Opening animation: {}"),
    ("Animación al poner: {}", "Apply animation: {}"),
    ("el de la lista", "playlist order"),
    ("nombre", "name"),
    ("recién instalados", "recently installed"),
    ("usados hace poco", "recently used"),
    // Ventana.
    ("{} · {} fondos · {} min", "{} · {} wallpapers · {} min"),
    ("{} · {} fondo · {} min", "{} · {} wallpaper · {} min"),
    (" · {} faltan", " · {} missing"),
    (" · {} falta", " · {} missing"),
    (
        "Reproduciendo «{}» en la pantalla {}.",
        "Playing “{}” on screen {}.",
    ),
    (
        "Bloqueo de la pantalla {}: «{}»; las demás llevan el fondo de su escritorio.",
        "Lock screen of screen {}: “{}”; the others show their desktop wallpaper.",
    ),
    ("Playlist de Wallpaper Engine", "Wallpaper Engine playlist"),
    (
        "Playlist de Wallpaper Engine (tiempo ajustado en Wallux)",
        "Wallpaper Engine playlist (timing changed in Wallux)",
    ),
    ("Playlist propia", "Your own playlist"),
    ("{} · cada {} min · {}", "{} · every {} min · {}"),
    ("Biblioteca", "Library"),
    (
        "Todos los fondos instalados de Wallpaper Engine",
        "All installed Wallpaper Engine wallpapers",
    ),
    ("Sin fondo conocido", "No known wallpaper"),
    (
        "{} · {}/{} · siguiente en {} min {} s",
        "{} · {}/{} · next in {} min {} s",
    ),
    (
        "Rotador en marcha, sin playlist",
        "Rotator running, no playlist",
    ),
    (
        "Rotador parado: las playlists no avanzan",
        "Rotator stopped: playlists don't advance",
    ),
    (
        "el rotador no está en marcha: pulsa «Iniciar rotador»",
        "the rotator isn't running: press “Start rotator”",
    ),
    ("elige antes una playlist", "choose a playlist first"),
    (
        "elige antes una playlist propia",
        "choose one of your own playlists first",
    ),
    (
        "Rotador iniciado con systemd.",
        "Rotator started with systemd.",
    ),
    (
        "no se pudo lanzar el rotador: {}",
        "couldn't start the rotator: {}",
    ),
    (
        "Rotador iniciado (sin systemd: se parará al cerrar la sesión).",
        "Rotator started (without systemd: it stops when you log out).",
    ),
    ("vertical", "portrait"),
    ("horizontal", "landscape"),
    ("Pantalla {}", "Screen {}"),
    ("El selector se abre con {}.", "The picker opens with {}."),
    (
        "El selector ya no tiene atajo.",
        "The picker no longer has a shortcut.",
    ),
    ("Pantalla {} ajustada.", "Screen {} updated."),
    (
        "Extendido: pon un fondo en «Todas las pantallas» para que cruce los monitores.",
        "Spanned: set a wallpaper on “All screens” so it crosses the monitors.",
    ),
    ("Un fondo puesto con Wallux", "A wallpaper put by Wallux"),
    (
        "La de KDE (Wallux no la ha tocado)",
        "KDE's own (Wallux hasn't touched it)",
    ),
    ("No se pudo leer", "Couldn't read it"),
    (
        "Pantalla de bloqueo: «{}». Se verá la próxima vez que bloquees.",
        "Lock screen: «{}». You'll see it next time you lock.",
    ),
    (
        "la pantalla principal no tiene un fondo de Wallux",
        "the main screen doesn't have a Wallux wallpaper",
    ),
    (
        "La pantalla de bloqueo se queda con el fondo que tiene.",
        "The lock screen keeps the wallpaper it has.",
    ),
    (
        "Pantalla de bloqueo como estaba antes de Wallux.",
        "Lock screen back to how it was before Wallux.",
    ),
    (
        "Cada pantalla vuelve a dibujar su fondo entero.",
        "Each screen draws its whole wallpaper again.",
    ),
    (
        "«{}» agregado a la biblioteca. Pulsa «Poner» para usarlo.",
        "“{}” added to the library. Press “Set” to use it.",
    ),
    ("Fondo puesto.", "Wallpaper set."),
    ("Reproduciendo «{}».", "Playing “{}”."),
    (
        "Playlist detenida; el fondo se queda.",
        "Playlist stopped; the wallpaper stays.",
    ),
    (
        "Escritorio restaurado como estaba.",
        "Desktop restored as it was.",
    ),
    (
        "Vuelto al fondo de antes.",
        "Back to the previous wallpaper.",
    ),
    (
        "En {} no está Wallpaper Engine (falta steamapps/common/wallpaper_engine).",
        "Wallpaper Engine isn't in {} (steamapps/common/wallpaper_engine is missing).",
    ),
    (
        "Biblioteca de Steam guardada: {}.",
        "Steam library saved: {}.",
    ),
    (
        "Carpeta de tu biblioteca de Steam",
        "Your Steam library folder",
    ),
    (
        "El rotador arranca con la sesión.",
        "The rotator starts with the session.",
    ),
    (
        "El rotador ya no arranca con la sesión.",
        "The rotator no longer starts with the session.",
    ),
    (
        "Playlist «{}» creada: añade fondos desde la biblioteca.",
        "Playlist “{}” created: add wallpapers from the library.",
    ),
    ("Playlist renombrada.", "Playlist renamed."),
    (
        "La playlist vuelve a ser manual.",
        "The playlist is manual again.",
    ),
    (
        "Playlist filtrada: {} fondos.",
        "Filtered playlist: {} wallpapers.",
    ),
    (
        "Playlist filtrada: {} fondo.",
        "Filtered playlist: {} wallpaper.",
    ),
    ("Playlist «{}» borrada.", "Playlist “{}” deleted."),
    ("Ajustes guardados.", "Settings saved."),
    (
        "Vuelve a usar el tiempo de Wallpaper Engine.",
        "Back to Wallpaper Engine's timing.",
    ),
    ("elige la playlist de destino", "choose the target playlist"),
    ("Ya estaba en «{}».", "Already in “{}”."),
    ("Añadido a «{}».", "Added to “{}”."),
    ("Quitado de la playlist.", "Removed from the playlist."),
    ("Todas las pantallas", "All screens"),
    ("Todas las etiquetas", "All tags"),
    (
        "No encuentro fondos de Wallpaper Engine en {}. Indica tu carpeta de Steam en ~/.config/wallux/config.toml (steam = \"…\").",
        "I can't find Wallpaper Engine wallpapers in {}. Set your Steam folder in ~/.config/wallux/config.toml (steam = \"…\").",
    ),
    // Selector.
    ("Proyecto propio", "Your own project"),
    (
        "Incluido con Wallpaper Engine",
        "Included with Wallpaper Engine",
    ),
    ("sin etiquetas", "no tags"),
    ("\n★ Favorito", "\n★ Favorite"),
    (
        "Tipo: {}\nEtiquetas: {}\nOrigen: {}\nId: {}\nCarpeta: {}{}",
        "Type: {}\nTags: {}\nSource: {}\nId: {}\nFolder: {}{}",
    ),
    (
        "Colores de «{}» puestos ({}). «wallux tema --quitar» devuelve los de antes.",
        "Colors from “{}” applied ({}). “wallux tema --quitar” brings back the old ones.",
    ),
    ("oscuro", "dark"),
    ("claro", "light"),
    ("no hay ningún fondo elegido", "no wallpaper is selected"),
    ("Web", "Web"),
    ("{} · {} · {} suscripciones", "{} · {} · {} subscriptions"),
    ("Buscando en el Workshop…", "Searching the Workshop…"),
    ("No se encontró nada.", "Nothing found."),
    (
        "Escribe qué buscas, o pulsa «Buscar» con la caja vacía para ver lo más popular. No hace falta cuenta de Steam.",
        "Type what you are looking for, or press “Search” with an empty box to see the most popular. No Steam account needed.",
    ),
    (
        "{} fondos. «Suscribirse» abre su página en Steam; al descargarse sale solo en la Biblioteca.",
        "{} wallpapers. “Subscribe” opens its page in Steam; once downloaded it shows up in the Library.",
    ),
    (
        "Página abierta en Steam: pulsa «Suscribirse» allí. Al descargarse sale sola en la Biblioteca.",
        "Page opened in Steam: press “Subscribe” there. Once downloaded it shows up in the Library.",
    ),
    (
        "{} fondos de la playlist no están instalados. «Suscribirse» los descarga con Steam.",
        "{} wallpapers of the playlist are not installed. “Subscribe” downloads them with Steam.",
    ),
    (
        "Ya no están en el Workshop (borrados o privados): {}.",
        "No longer in the Workshop (deleted or private): {}.",
    ),
];

#[cfg(test)]
mod pruebas {
    use super::*;

    fn entorno<'a>(pares: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |clave| {
            pares
                .iter()
                .find(|(k, _)| *k == clave)
                .map(|(_, v)| (*v).to_owned())
        }
    }

    #[test]
    fn lee_el_idioma_como_gettext() {
        assert_eq!(
            del_entorno(entorno(&[("LANG", "es_CR.UTF-8")])),
            Idioma::Espanol
        );
        assert_eq!(
            del_entorno(entorno(&[("LANG", "en_US.UTF-8")])),
            Idioma::Ingles
        );
        assert_eq!(
            del_entorno(entorno(&[("LANG", "de_DE.UTF-8")])),
            Idioma::Ingles
        );
        // LANGUAGE manda sobre LANG, y de su lista cuenta el primero.
        assert_eq!(
            del_entorno(entorno(&[("LANGUAGE", "es:en"), ("LANG", "en_US.UTF-8")])),
            Idioma::Espanol
        );
        assert_eq!(
            del_entorno(entorno(&[
                ("LANGUAGE", ""),
                ("LC_ALL", "en_GB.UTF-8"),
                ("LANG", "es_ES")
            ])),
            Idioma::Ingles
        );
        assert_eq!(del_entorno(entorno(&[("LANG", "C")])), Idioma::Ingles);
        assert_eq!(del_entorno(entorno(&[])), Idioma::Espanol);
        // «et» (estonio) no es español aunque empiece parecido.
        assert_eq!(del_entorno(entorno(&[("LANG", "et_EE")])), Idioma::Ingles);
    }

    #[test]
    fn la_tabla_conserva_los_huecos() {
        let mut vistos = std::collections::HashSet::new();
        for (es, en) in INGLES_DE {
            assert!(vistos.insert(es), "repetido: {es}");
            assert_eq!(es.matches("{}").count(), en.matches("{}").count(), "{es}");
        }
    }

    #[test]
    fn rellena_los_huecos_en_orden() {
        // Sin fijar idioma: español.
        assert_eq!(trf("Pantalla {} ajustada.", &[&2]), "Pantalla 2 ajustada.");
        assert_eq!(tr("texto que no está"), "texto que no está");
    }
}
