//! `wallux reglas …`: ver, crear y quitar reglas de automatización (`nucleo::reglas`).

use kde::Shell as _;
use lexopt::prelude::*;
use nucleo::protocolo::Peticion;
use nucleo::reglas::{self, Dia, Regla, Reglas, hora_texto};
use nucleo::rutas::Rutas;
use nucleo::{Error, Resultado};

use crate::cliente;

fn comprobar_pantalla(pantalla: i32, conocidas: Option<Vec<i32>>) -> Resultado<()> {
    match conocidas {
        _ if pantalla < 0 => Err(Error::usuario("--pantalla espera un número (0, 1…)")),
        Some(lista) if !lista.contains(&pantalla) => Err(Error::usuario(format!(
            "no hay pantalla {pantalla}; las de Plasma son: {}",
            lista
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ))),
        // Sin Plasma a la vista se acepta: la regla espera a que exista.
        _ => Ok(()),
    }
}

fn error_args(e: &lexopt::Error) -> Error {
    Error::usuario(format!("{e} (mira: wallux --ayuda)"))
}

fn texto(args: &mut lexopt::Parser) -> Resultado<String> {
    args.value()
        .map_err(|e| error_args(&e))?
        .string()
        .map_err(|e| error_args(&e))
}

/// `pantallas` da los números de pantalla que tiene Plasma (`None` si no se pudo preguntar), para
/// no aceptar reglas para una pantalla que no existe.
pub fn ejecutar(
    rutas: &Rutas,
    args: &mut lexopt::Parser,
    pantallas: impl Fn() -> Option<Vec<i32>>,
) -> Resultado<()> {
    let mut valores: Vec<String> = Vec::new();
    let mut cuando = Vec::new();
    let mut hacer = None;
    let mut pantalla = None;
    let mut quitar = false;
    while let Some(arg) = args.next().map_err(|e| error_args(&e))? {
        match arg {
            Long("cuando") => cuando.push(texto(args)?),
            Long("hacer") => hacer = Some(texto(args)?),
            Long("pantalla") => {
                pantalla = Some(
                    texto(args)?
                        .parse()
                        .map_err(|_| Error::usuario("--pantalla espera un número (0, 1…)"))?,
                );
            }
            Long("quitar") => quitar = true,
            // Números negativos (longitud oeste) no son opciones.
            Short(c) if c.is_ascii_digit() => {
                let resto = args
                    .optional_value()
                    .map(|v| v.to_string_lossy().into_owned())
                    .unwrap_or_default();
                valores.push(format!("-{c}{resto}"));
            }
            Value(v) => valores.push(v.string().map_err(|e| error_args(&e))?),
            otro => return Err(error_args(&otro.unexpected())),
        }
    }
    let ruta = rutas.reglas();
    let mut archivo = Reglas::leer(&ruta)?;
    let nombre = || {
        valores
            .get(1)
            .cloned()
            .ok_or_else(|| Error::usuario("falta el nombre de la regla"))
    };
    let hecho = match valores.first().map(String::as_str) {
        None => {
            listar(&archivo);
            return Ok(());
        }
        Some("crear") => {
            let nombre = nombre()?;
            let hacer = hacer.ok_or_else(|| Error::usuario("falta --hacer"))?;
            if cuando.is_empty() {
                return Err(Error::usuario("falta --cuando"));
            }
            if let Some(p) = pantalla {
                comprobar_pantalla(p, pantallas())?;
            }
            archivo.poner(Regla {
                nombre: nombre.clone(),
                activa: true,
                cuando,
                hacer,
                pantalla,
            })?;
            format!("Regla «{nombre}» guardada.")
        }
        Some("borrar") => {
            let nombre = nombre()?;
            archivo.borrar(&nombre)?;
            format!("Regla «{nombre}» borrada.")
        }
        Some(a @ ("activar" | "desactivar")) => {
            let nombre = nombre()?;
            archivo.buscar_mut(&nombre)?.activa = a == "activar";
            format!(
                "Regla «{nombre}» {}.",
                if a == "activar" {
                    "activada"
                } else {
                    "desactivada"
                }
            )
        }
        Some("lugar") => lugar(&mut archivo, &valores[1..], quitar)?,
        Some(_) => {
            return Err(Error::usuario(
                "uso: wallux reglas [crear|borrar|activar|desactivar|lugar] … (mira: wallux --ayuda)",
            ));
        }
    };
    archivo.guardar(&ruta)?;
    let _ = cliente::pedir(&rutas.socket(), Peticion::Recargar);
    println!("{hecho}");
    Ok(())
}

fn lugar(archivo: &mut Reglas, valores: &[String], quitar: bool) -> Resultado<String> {
    if quitar {
        archivo.latitud = None;
        archivo.longitud = None;
        return Ok("Lugar quitado: las condiciones «sol:» ya no se cumplen.".to_owned());
    }
    let numero = |i: usize| -> Resultado<f64> {
        valores
            .get(i)
            .and_then(|v| v.replace(',', ".").parse().ok())
            .ok_or_else(|| Error::usuario("uso: wallux reglas lugar <latitud> <longitud>"))
    };
    let (lat, lon) = (numero(0)?, numero(1)?);
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return Err(Error::usuario(
            "latitud entre -90 y 90, longitud entre -180 y 180",
        ));
    }
    archivo.latitud = Some(lat);
    archivo.longitud = Some(lon);
    Ok(format!("Lugar guardado ({lat}, {lon})."))
}

fn listar(archivo: &Reglas) {
    if archivo.reglas.is_empty() {
        println!(
            "No hay reglas. Crea una con: wallux reglas crear Noche --cuando \"hora:20-6\" \
             --hacer \"playlist:Noche\""
        );
        return;
    }
    let mut contexto = crate::sensores::contexto(nucleo::reglas::Necesita {
        bateria: true,
        programas: true,
        tema: true,
        ..Default::default()
    });
    contexto.escritorio = kde::PlasmaDbus.escritorio_virtual().unwrap_or(0);
    let sol = archivo.sol(&contexto);
    match sol {
        Some(Dia::Normal { salida, puesta }) => println!(
            "Hoy el sol sale a las {} y se pone a las {}.",
            hora_texto(salida),
            hora_texto(puesta)
        ),
        Some(Dia::SiempreDia) => println!("Hoy el sol no se pone."),
        Some(Dia::SiempreNoche) => println!("Hoy el sol no sale."),
        None => {}
    }
    let leidas = archivo.leidas().unwrap_or_default();
    // Las pantallas no se preguntan aquí (cuestan una llamada a Plasma): sin ellas, una regla
    // que dependa de cuántas hay sale como que no se cumple.
    let mandan: Vec<&str> = reglas::elegir(&leidas, &contexto, sol)
        .iter()
        .map(|r| r.nombre.as_str())
        .collect();
    for r in &archivo.reglas {
        let marca = if !r.activa {
            "  (apagada)"
        } else if mandan.contains(&r.nombre.as_str()) {
            "  ← ahora"
        } else {
            ""
        };
        let donde = r
            .pantalla
            .map(|p| format!(" en la pantalla {p}"))
            .unwrap_or_default();
        println!("{}{marca}", r.nombre);
        println!("    cuando {}", r.cuando.join("  o  "));
        println!("    hacer {}{donde}", r.hacer);
    }
}

#[cfg(test)]
mod pruebas {
    use super::comprobar_pantalla;

    #[test]
    fn pantalla_que_no_existe() {
        assert!(comprobar_pantalla(1, Some(vec![0, 1])).is_ok());
        let e = comprobar_pantalla(9, Some(vec![0, 1])).unwrap_err();
        assert!(e.to_string().contains("0, 1"), "{e}");
        assert!(comprobar_pantalla(9, None).is_ok());
        assert!(comprobar_pantalla(-1, None).is_err());
    }
}
