//! Reglas de automatización (`nucleo::reglas`, `reglas.toml`) y comandos al poner un fondo
//! (`nucleo::comandos`) en «Ajustes» de la ventana. El rotador los relee al recibir «recargar».

use nucleo::Resultado;
use nucleo::comandos::Comandos;
use nucleo::protocolo::Peticion;
use nucleo::reglas::{self, Dia, Regla, Reglas, hora_texto};
use nucleo::rutas::Rutas;
use slint::{ModelRc, VecModel};

use crate::idioma::{tr, trf};
use crate::interfaz::{ItemRegla, Ventana};

pub(crate) fn pintar_comandos(ui: &Ventana, rutas: &Rutas) {
    let lista = Comandos::leer(&rutas.comandos()).unwrap_or_default();
    let filas: Vec<slint::SharedString> = lista.al_poner.iter().map(Into::into).collect();
    ui.set_comandos(ModelRc::new(VecModel::from(filas)));
}

fn editar_comandos(
    rutas: &Rutas,
    cambio: impl FnOnce(&mut Comandos) -> Resultado<String>,
) -> Resultado<String> {
    let ruta = rutas.comandos();
    let mut lista = Comandos::leer(&ruta)?;
    let hecho = cambio(&mut lista)?;
    lista.guardar(&ruta)?;
    let _ = wallux::cliente::pedir(&rutas.socket(), Peticion::Recargar);
    Ok(hecho)
}

pub(crate) fn anadir_comando(rutas: &Rutas, comando: &str) -> Resultado<String> {
    editar_comandos(rutas, |l| {
        l.anadir(comando)?;
        Ok(tr("Comando añadido: se lanzará con el próximo fondo.").to_owned())
    })
}

pub(crate) fn quitar_comando(rutas: &Rutas, n: usize) -> Resultado<String> {
    editar_comandos(rutas, |l| {
        l.quitar(n)?;
        Ok(tr("Comando quitado.").to_owned())
    })
}

pub(crate) fn pintar(ui: &Ventana, rutas: &Rutas) {
    pintar_comandos(ui, rutas);
    let (archivo, aviso) = match Reglas::leer(&rutas.reglas()) {
        Ok(r) => (r, String::new()),
        Err(e) => (Reglas::default(), e.to_string()),
    };
    // El escritorio virtual no se pregunta aquí (otra llamada a KWin al pintar).
    let contexto = wallux::sensores::contexto(reglas::Necesita {
        bateria: true,
        programas: true,
        tema: true,
        ..Default::default()
    });
    let sol = archivo.sol(&contexto);
    let leidas = archivo.leidas().unwrap_or_default();
    let mandan: Vec<String> = reglas::elegir(&leidas, &contexto, sol)
        .iter()
        .map(|r| r.nombre.clone())
        .collect();
    let filas: Vec<ItemRegla> = archivo
        .reglas
        .iter()
        .map(|r| {
            let donde = r
                .pantalla
                .map(|p| trf(" (pantalla {})", &[&p]))
                .unwrap_or_default();
            ItemRegla {
                nombre: r.nombre.as_str().into(),
                resumen: format!(
                    "{} → {}{donde}",
                    r.cuando.join(&format!(" {} ", tr("o"))),
                    r.hacer
                )
                .into(),
                activa: r.activa,
                ahora: r.activa && mandan.contains(&r.nombre),
            }
        })
        .collect();
    ui.set_reglas(ModelRc::new(VecModel::from(filas)));
    let lugar = match (archivo.latitud, archivo.longitud) {
        (Some(lat), Some(lon)) => format!("{lat}, {lon}"),
        _ => String::new(),
    };
    ui.set_reglas_lugar(lugar.into());
    let sol = match sol {
        Some(Dia::Normal { salida, puesta }) => trf(
            "Hoy el sol sale a las {} y se pone a las {}.",
            &[&hora_texto(salida), &hora_texto(puesta)],
        ),
        Some(Dia::SiempreDia) => tr("Hoy el sol no se pone.").to_owned(),
        Some(Dia::SiempreNoche) => tr("Hoy el sol no sale.").to_owned(),
        None => tr("Sin lugar, las condiciones «sol:» no se cumplen.").to_owned(),
    };
    ui.set_reglas_estado(if aviso.is_empty() { sol } else { aviso }.into());
}

fn editar(rutas: &Rutas, cambio: impl FnOnce(&mut Reglas) -> Resultado<()>) -> Resultado<()> {
    let ruta = rutas.reglas();
    let mut archivo = Reglas::leer(&ruta)?;
    cambio(&mut archivo)?;
    archivo.guardar(&ruta)?;
    let _ = wallux::cliente::pedir(&rutas.socket(), Peticion::Recargar);
    Ok(())
}

pub(crate) fn crear(rutas: &Rutas, nombre: &str, cuando: &str, hacer: &str) -> Resultado<String> {
    let nombre = nombre.trim().to_owned();
    // Varias condiciones separadas por « ; »: basta con una.
    let cuando: Vec<String> = cuando
        .split(';')
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(str::to_owned)
        .collect();
    editar(rutas, |r| {
        r.poner(Regla {
            nombre: nombre.clone(),
            activa: true,
            cuando,
            hacer: hacer.trim().to_owned(),
            pantalla: None,
        })
    })?;
    Ok(trf("Regla «{}» guardada.", &[&nombre]))
}

pub(crate) fn activar(rutas: &Rutas, nombre: &str, si: bool) -> Resultado<String> {
    editar(rutas, |r| {
        r.buscar_mut(nombre)?.activa = si;
        Ok(())
    })?;
    Ok(String::new())
}

pub(crate) fn borrar(rutas: &Rutas, nombre: &str) -> Resultado<String> {
    editar(rutas, |r| r.borrar(nombre))?;
    Ok(trf("Regla «{}» borrada.", &[&nombre]))
}

/// «9.93, -84.08» (vacío: quitar).
pub(crate) fn lugar(rutas: &Rutas, texto: &str) -> Resultado<String> {
    let texto = texto.trim();
    let coordenadas = if texto.is_empty() {
        None
    } else {
        let numeros: Vec<f64> = texto
            .split([',', ' ', ';'])
            .filter(|t| !t.is_empty())
            .filter_map(|t| t.parse().ok())
            .collect();
        match numeros[..] {
            [lat, lon] if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) => {
                Some((lat, lon))
            }
            _ => {
                return Err(nucleo::Error::usuario(tr(
                    "escribe latitud y longitud, por ejemplo «9.93, -84.08»",
                )));
            }
        }
    };
    editar(rutas, |r| {
        r.latitud = coordenadas.map(|c| c.0);
        r.longitud = coordenadas.map(|c| c.1);
        Ok(())
    })?;
    Ok(if coordenadas.is_some() {
        tr("Lugar guardado.").to_owned()
    } else {
        tr("Lugar quitado.").to_owned()
    })
}
