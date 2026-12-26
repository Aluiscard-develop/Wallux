//! El `.po` de inglés no repite textos. Sin contexto por componente (`build.rs`), un mismo texto
//! en español tiene una sola traducción: si se repite, `msgfmt` lo rechaza y Slint usa una de las
//! dos (pasó con «Bajar»: descargar un enlace y mover un efecto abajo salían igual).

use std::collections::BTreeMap;

const PO: &str = include_str!("../lang/en/LC_MESSAGES/wallux-ventana.po");

/// Cada `msgid`, juntando las líneas `"…"` que lo continúan.
fn textos(po: &str) -> Vec<String> {
    let mut salida = Vec::new();
    let mut actual: Option<String> = None;
    for linea in po.lines().map(str::trim) {
        if let Some(resto) = linea.strip_prefix("msgid ") {
            if let Some(t) = actual.take() {
                salida.push(t);
            }
            actual = Some(resto.trim_matches('"').to_owned());
        } else if linea.starts_with('"') {
            if let Some(t) = actual.as_mut() {
                t.push_str(linea.trim_matches('"'));
            }
        } else if let Some(t) = actual.take() {
            salida.push(t);
        }
    }
    salida.extend(actual);
    salida
}

#[test]
fn ningun_texto_repetido() {
    let mut veces: BTreeMap<String, usize> = BTreeMap::new();
    for t in textos(PO).into_iter().filter(|t| !t.is_empty()) {
        *veces.entry(t).or_default() += 1;
    }
    let repetidos: Vec<_> = veces.into_iter().filter(|(_, n)| *n > 1).collect();
    assert!(
        repetidos.is_empty(),
        "textos repetidos en el .po: {repetidos:?}"
    );
}

#[test]
fn junta_los_textos_de_varias_lineas() {
    let po = "msgid \"\"\n\"Hola \"\n\"mundo\"\nmsgstr \"x\"\n\nmsgid \"Uno\"\nmsgstr \"y\"\n";
    assert_eq!(textos(po), ["Hola mundo", "Uno"]);
}
