//! Salida `--json` de la CLI: lo mismo que el texto, para scripts y widgets. Las claves no cambian
//! con el idioma; si se añade una, se añade al final y no se quita ninguna.

use nucleo::estado::Escritorio;
use nucleo::propias::Playlist;
use nucleo::protocolo::EstadoRotador;
use nucleo::we::Fondo;
use serde_json::{Value, json};

fn fondo(f: &Fondo) -> Value {
    json!({
        "id": f.id,
        "titulo": f.titulo,
        "tipo": f.tipo,
        "archivo": f.ruta_archivo(),
        "vista_previa": f.vista_previa,
        "etiquetas": f.etiquetas,
    })
}

/// `wallux fondos --json`: los que pasan el filtro y cuántos hay en total.
pub fn fondos(elegidos: &[&Fondo], total: usize) -> Value {
    json!({
        "total": total,
        "fondos": elegidos.iter().map(|f| fondo(f)).collect::<Vec<_>>(),
    })
}

/// `wallux playlists --json`: cada una con los fondos que hay y los ids que faltan.
pub fn playlists<'a>(
    lista: impl IntoIterator<Item = (&'a Playlist, Vec<&'a Fondo>, Vec<&'a str>)>,
) -> Value {
    Value::Array(
        lista
            .into_iter()
            .map(|(p, hay, faltan)| {
                json!({
                    "nombre": p.nombre,
                    "origen": p.origen,
                    "intervalo_min": p.ajustes.intervalo_min,
                    "orden": p.ajustes.orden,
                    "ajustada": p.ajustada,
                    "pantalla": p.pantalla,
                    "extender": p.extender,
                    "fondos": hay.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(),
                    "faltan": faltan,
                })
            })
            .collect(),
    )
}

/// `wallux pantallas --json`. `fondo` es el id puesto (si es de Wallux) y su título, si se conoce.
pub fn pantallas<'a>(
    lista: impl IntoIterator<Item = (&'a Escritorio, Option<String>, Option<String>)>,
) -> Value {
    Value::Array(
        lista
            .into_iter()
            .map(|(e, id, titulo)| {
                json!({
                    "pantalla": e.pantalla,
                    "tamano": e.tamano.map(|(an, al)| [an, al]),
                    "posicion": e.posicion.map(|(x, y)| [x, y]),
                    "nuestro": kde::es_nuestro(&e.plugin),
                    "plugin": e.plugin,
                    "fondo": id,
                    "titulo": titulo,
                    "ajustes": e.ajustes,
                })
            })
            .collect(),
    )
}

/// `wallux estado --json`: lo que cuenta el rotador, y si está en marcha.
pub fn estado(estado: &EstadoRotador, rotador: bool) -> Value {
    let mut v = serde_json::to_value(estado).unwrap_or_else(|_| json!({}));
    if let Value::Object(m) = &mut v {
        m.insert("rotador".into(), Value::Bool(rotador));
        m.entry("otras").or_insert_with(|| json!([]));
        m.entry("fijadas").or_insert_with(|| json!([]));
    }
    v
}

#[cfg(test)]
mod pruebas {
    use std::path::PathBuf;

    use nucleo::estado::AjustesPantalla;
    use nucleo::propias::Origen;
    use nucleo::protocolo::{FondoActual, InfoReproduccion};
    use nucleo::we::{Ajustes, Orden, Tipo};

    use super::*;

    fn un_fondo(id: &str) -> Fondo {
        Fondo {
            id: id.into(),
            titulo: format!("Fondo {id}"),
            tipo: Tipo::Video,
            carpeta: PathBuf::from("/b").join(id),
            archivo: "v.mp4".into(),
            vista_previa: None,
            etiquetas: vec!["Anime".into()],
        }
    }

    #[test]
    fn fondos_lleva_ruta_tipo_y_total() {
        let a = un_fondo("1");
        let v = fondos(&[&a], 7);
        assert_eq!(v["total"], 7);
        assert_eq!(v["fondos"][0]["id"], "1");
        assert_eq!(v["fondos"][0]["tipo"], "video");
        assert_eq!(v["fondos"][0]["archivo"], "/b/1/v.mp4");
        assert_eq!(v["fondos"][0]["vista_previa"], Value::Null);
        assert_eq!(v["fondos"][0]["etiquetas"][0], "Anime");
    }

    #[test]
    fn playlists_separa_los_que_faltan() {
        let a = un_fondo("1");
        let p = Playlist {
            nombre: "Noche".into(),
            origen: Origen::Propia,
            ajustes: Ajustes {
                intervalo_min: 15,
                orden: Orden::Secuencial,
                al_terminar: false,
            },
            ajustada: false,
            pantalla: Some(1),
            extender: false,
            ids: vec!["1".into(), "2".into()],
            filtro: None,
        };
        let v = playlists([(&p, vec![&a], vec!["2"])]);
        assert_eq!(v[0]["nombre"], "Noche");
        assert_eq!(v[0]["origen"], "propia");
        assert_eq!(v[0]["orden"], "secuencial");
        assert_eq!(v[0]["intervalo_min"], 15);
        assert_eq!(v[0]["fondos"], json!(["1"]));
        assert_eq!(v[0]["faltan"], json!(["2"]));
    }

    #[test]
    fn pantallas_marca_las_de_otro_fondo() {
        let e = Escritorio {
            id: 3,
            pantalla: 0,
            plugin: "org.kde.image".into(),
            fuente: String::new(),
            workshop_id: String::new(),
            aleatorio: false,
            ajustes: None,
            tamano: Some((1920, 1080)),
            posicion: Some((0, 0)),
        };
        let mut nuestra = e.clone();
        nuestra.plugin = "com.github.aluiscard.wallux".into();
        nuestra.ajustes = Some(AjustesPantalla::default());
        let v = pantallas([
            (&e, None, None),
            (&nuestra, Some("9".into()), Some("Nueve".into())),
        ]);
        assert_eq!(v[0]["nuestro"], false);
        assert_eq!(v[0]["tamano"], json!([1920, 1080]));
        assert_eq!(v[0]["ajustes"], Value::Null);
        assert_eq!(v[1]["nuestro"], true);
        assert_eq!(v[1]["fondo"], "9");
        assert_eq!(v[1]["ajustes"]["fps"], 15);
    }

    #[test]
    fn estado_dice_si_el_rotador_esta_en_marcha() {
        let e = EstadoRotador {
            fondo: Some(FondoActual {
                id: "5".into(),
                titulo: "Cinco".into(),
            }),
            reproduccion: Some(InfoReproduccion {
                nombre: "Noche".into(),
                origen: Origen::We,
                pantalla: None,
                lugar: 1,
                total: 3,
                faltan: 0,
                intervalo_min: 10,
                orden: Orden::Aleatorio,
                segundos_restantes: 42,
            }),
            otras: Vec::new(),
            hay_respaldo: true,
            fijadas: Vec::new(),
            puede_deshacer: true,
        };
        let v = estado(&e, false);
        assert_eq!(v["puede_deshacer"], true);
        assert_eq!(v["rotador"], false);
        assert_eq!(v["fondo"]["id"], "5");
        assert_eq!(v["reproduccion"]["segundos_restantes"], 42);
        // Siempre está, aunque no haya otras: así quien lo lea no tiene que comprobarlo.
        assert_eq!(v["otras"], json!([]));
    }
}
