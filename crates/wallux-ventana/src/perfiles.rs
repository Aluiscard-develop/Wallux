//! Perfiles de biblioteca e insignias en «Ajustes» de la ventana. Se guardan en `selector.toml`
//! (`nucleo::selector::Preferencias`) y los usa el selector (tecla P).

use std::path::PathBuf;

use nucleo::Resultado;
use nucleo::agregar::{LADOS, Optimizar};
use nucleo::rutas::Rutas;
use nucleo::selector::{Disposicion, Perfil, Preferencias};
use nucleo::teclas::{self, Accion};
use slint::{ModelRc, VecModel};

use crate::idioma::{tr, trf};
use crate::interfaz::{ItemPerfil, ItemTecla, Ventana};

const NOMBRES_CARPETAS: [&str; 4] = [
    "Steam Workshop",
    "Mis proyectos",
    "Incluidos",
    "Agregados con Wallux",
];

fn resumen(rutas: &Rutas, perfil: &Perfil) -> String {
    let carpetas: Vec<&str> = NOMBRES_CARPETAS
        .into_iter()
        .zip(rutas.carpetas_de_fondos())
        .filter(|(_, c)| perfil.ocultar_carpetas.contains(c))
        .map(|(n, _)| tr(n))
        .collect();
    let mut partes = Vec::new();
    if !carpetas.is_empty() {
        partes.push(trf("esconde {}", &[&carpetas.join(", ")]));
    }
    if !perfil.ocultar_etiquetas.is_empty() {
        let etiquetas: Vec<&str> = perfil
            .ocultar_etiquetas
            .iter()
            .map(String::as_str)
            .collect();
        partes.push(trf("sin las etiquetas {}", &[&etiquetas.join(", ")]));
    }
    if partes.is_empty() {
        tr("muestra todo").to_owned()
    } else {
        partes.join(" · ")
    }
}

pub(crate) fn pintar(ui: &Ventana, rutas: &Rutas) {
    let p = Preferencias::leer(&rutas.selector()).unwrap_or_default();
    let activo = p.perfil().map(|a| a.nombre.clone());
    let filas: Vec<ItemPerfil> = p
        .perfiles
        .iter()
        .map(|perfil| ItemPerfil {
            nombre: perfil.nombre.as_str().into(),
            resumen: resumen(rutas, perfil).into(),
            activo: activo.as_deref() == Some(perfil.nombre.as_str()),
        })
        .collect();
    ui.set_perfiles(ModelRc::new(VecModel::from(filas)));
    ui.set_insignias(!p.sin_insignias);
    ui.set_previa_al_pasar(!p.sin_previa_al_pasar);
    pintar_teclas(ui, &p);
    let d = p.disposicion.acotada();
    ui.set_sel_tamano(i32::from(d.tamano));
    ui.set_sel_altura(i32::from(d.altura));
    ui.set_sel_barra_abajo(d.barra_abajo);
    ui.set_sel_ayuda(!d.sin_ayuda);
    let o = Optimizar::leer(&rutas.agregar()).unwrap_or_default();
    ui.set_optimizar_activo(o.activo);
    let lado = LADOS
        .iter()
        .position(|&l| l >= o.lado_maximo)
        .unwrap_or(LADOS.len() - 1);
    ui.set_optimizar_lado(i32::try_from(lado).unwrap_or(2));
}

fn pintar_teclas(ui: &Ventana, p: &Preferencias) {
    let en_uso = teclas::en_uso(&p.teclas);
    let filas: Vec<ItemTecla> = Accion::TODAS
        .iter()
        .zip(en_uso)
        .map(|(a, t)| {
            let (sola, con_mayus) = a.descripcion();
            let descripcion = match con_mayus {
                Some(otra) => trf("{} (con Mayús: {})", &[&tr(sola), &tr(otra)]),
                None => tr(sola).to_owned(),
            };
            ItemTecla {
                descripcion: descripcion.into(),
                tecla: t.to_string().into(),
            }
        })
        .collect();
    ui.set_teclas_selector(ModelRc::new(VecModel::from(filas)));
}

/// Cambia la tecla de la acción `i` (o todas a las de fábrica con `None`).
pub(crate) fn cambiar_tecla(rutas: &Rutas, cambio: Option<(i32, &str)>) -> Resultado<String> {
    let ruta = rutas.selector();
    let mut p = Preferencias::leer(&ruta)?;
    let mensaje = match cambio {
        None => {
            p.teclas.clear();
            tr("Teclas de fábrica puestas.").to_owned()
        }
        Some((i, texto)) => {
            let accion = usize::try_from(i)
                .ok()
                .and_then(|i| Accion::TODAS.get(i).copied())
                .ok_or_else(|| nucleo::Error::usuario("esa acción no existe"))?;
            let tecla = teclas::cambiar(&mut p.teclas, accion, texto)?;
            trf(
                "Tecla de «{}»: {}",
                &[&tr(accion.descripcion().0), &teclas::mayuscula(tecla)],
            )
        }
    };
    p.guardar(&ruta)?;
    Ok(mensaje)
}

/// Cómo se organiza el selector en pantalla.
pub(crate) fn disposicion(
    rutas: &Rutas,
    tamano: i32,
    altura: i32,
    barra_abajo: bool,
    ayuda: bool,
) -> Resultado<String> {
    let ruta = rutas.selector();
    let mut p = Preferencias::leer(&ruta)?;
    p.disposicion = Disposicion {
        tamano: u8::try_from(tamano.clamp(0, 255)).unwrap_or(100),
        altura: u8::try_from(altura.clamp(0, 255)).unwrap_or(45),
        barra_abajo,
        sin_ayuda: !ayuda,
    }
    .acotada();
    p.guardar(&ruta)?;
    Ok(String::new())
}

/// Optimizar imágenes al agregarlas (`agregar.toml`).
pub(crate) fn optimizar(rutas: &Rutas, activo: bool, lado: i32) -> Resultado<String> {
    let ruta = rutas.agregar();
    let mut o = Optimizar::leer(&ruta)?;
    o.activo = activo;
    if let Some(&l) = usize::try_from(lado).ok().and_then(|i| LADOS.get(i)) {
        o.lado_maximo = l;
    }
    o.guardar(&ruta)?;
    Ok(String::new())
}

pub(crate) fn crear(
    rutas: &Rutas,
    nombre: &str,
    carpetas: [bool; 4],
    etiquetas: &str,
) -> Resultado<String> {
    let ruta = rutas.selector();
    let mut p = Preferencias::leer(&ruta)?;
    let ocultar_carpetas = carpetas
        .into_iter()
        .zip(rutas.carpetas_de_fondos())
        .filter(|(si, _)| *si)
        .map(|(_, c)| c)
        .collect::<std::collections::BTreeSet<PathBuf>>();
    let ocultar_etiquetas = etiquetas
        .split(',')
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(str::to_owned)
        .collect();
    p.guardar_perfil(Perfil {
        nombre: nombre.to_owned(),
        ocultar_carpetas,
        ocultar_etiquetas,
    })?;
    p.guardar(&ruta)?;
    Ok(trf(
        "Perfil «{}» guardado. En el selector, P cambia de perfil.",
        &[&nombre.trim()],
    ))
}

pub(crate) fn borrar(rutas: &Rutas, nombre: &str) -> Resultado<String> {
    let ruta = rutas.selector();
    let mut p = Preferencias::leer(&ruta)?;
    p.borrar_perfil(nombre);
    p.guardar(&ruta)?;
    Ok(trf("Perfil «{}» borrado.", &[&nombre]))
}

pub(crate) fn previa_al_pasar(rutas: &Rutas, animar: bool) -> Resultado<String> {
    let ruta = rutas.selector();
    let mut p = Preferencias::leer(&ruta)?;
    p.sin_previa_al_pasar = !animar;
    p.guardar(&ruta)?;
    Ok(String::new())
}

pub(crate) fn insignias(rutas: &Rutas, mostrar: bool) -> Resultado<String> {
    let ruta = rutas.selector();
    let mut p = Preferencias::leer(&ruta)?;
    p.sin_insignias = !mostrar;
    p.guardar(&ruta)?;
    Ok(String::new())
}

/// Palabras de cada grupo de «Ajustes», en español e inglés, para el buscador. Mismo orden que en
/// `app.slint`.
const GRUPOS: [&str; 9] = [
    "selector atajo teclado insignias tipo raton pasar vista previa video gif imagenes nuevas \
     reducir comprimir optimizar shortcut badges hover preview images compress",
    "selector en pantalla tamano altura barra lista filtros abajo arriba ayuda organizar \
     size height bar bottom help arrange layout",
    "teclas del selector tecla atajos fabrica keys shortcuts bindings default",
    "perfiles de biblioteca perfil carpetas etiquetas ocultar profiles folders tags hide",
    "reglas automatizacion hora dias sol amanecer bateria enchufado lugar latitud longitud \
     rules automation time sun battery location",
    "comandos al poner un fondo comando wal hooks commands",
    "apariencia transparencia opacidad appearance transparency",
    "pantalla de bloqueo bloqueo sddm lock screen",
    "estado salud servicios memoria registros cuadros ritmo renderizador version nueva \
     status health services memory logs frames renderer version update",
];

/// Qué grupos de «Ajustes» se ven con `texto` (todas sus palabras tienen que aparecer).
pub(crate) fn buscar(ui: &Ventana, texto: &str) {
    let palabras: Vec<String> = nucleo::filtro::normalizar(texto)
        .split_whitespace()
        .map(str::to_owned)
        .collect();
    let visibles: Vec<bool> = GRUPOS
        .iter()
        .map(|g| {
            let g = nucleo::filtro::normalizar(g);
            palabras.iter().all(|p| g.contains(p.as_str()))
        })
        .collect();
    ui.set_sin_ajustes(!visibles.contains(&true));
    ui.set_grupos_ajustes(ModelRc::new(VecModel::from(visibles)));
}
