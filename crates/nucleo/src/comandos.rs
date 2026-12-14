//! Comandos que se lanzan al poner un fondo (`comandos.toml`, como los «post-apply hooks» de
//! skwd-wall): por ejemplo, sacar los colores del fondo con `wal -i %imagen%`.
//!
//! Marcadores (van ya entre comillas de shell, no hace falta ponerlas; si se ponen, también vale:
//! dentro de `"…"` o `'…'` se escapan para esas comillas): `%ruta%` (el archivo del
//! fondo), `%imagen%` (su vista previa, o el archivo si no tiene), `%carpeta%`, `%id%`,
//! `%nombre%`, `%tipo%` (`scene`, `video` o `web`), `%pantalla%` (`todas` o el número) y
//! `%color%` (el color con más presencia del fondo, `rrggbb`; para luces RGB:
//! `openrgb --mode static --color %color%`, ver `wallux rgb`).
//!
//! Este módulo solo los guarda y arma el texto; quien los lanza es el rotador.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::we::Fondo;
use crate::{Error, Resultado, escribir_atomico};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comandos {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub al_poner: Vec<String>,
}

/// Entre comillas simples de shell.
pub fn citar(texto: &str) -> String {
    format!("'{}'", texto.replace('\'', r"'\''"))
}

impl Comandos {
    pub fn leer(ruta: &Path) -> Resultado<Self> {
        match std::fs::read_to_string(ruta) {
            Ok(texto) => toml::from_str(&texto)
                .map_err(|e| Error::usuario(format!("{} no es válido: {e}", ruta.display()))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(Error::io(ruta, &e)),
        }
    }

    pub fn guardar(&self, ruta: &Path) -> Resultado<()> {
        let texto = toml::to_string_pretty(self)
            .map_err(|e| Error::sistema(format!("no se pudieron escribir los comandos: {e}")))?;
        escribir_atomico(ruta, texto.as_bytes())
    }

    pub fn anadir(&mut self, comando: &str) -> Resultado<()> {
        let comando = comando.trim();
        if comando.is_empty() {
            return Err(Error::usuario("el comando está vacío"));
        }
        self.al_poner.push(comando.to_owned());
        Ok(())
    }

    /// Quita el comando `n` (desde 1, como los lista `wallux comandos`).
    pub fn quitar(&mut self, n: usize) -> Resultado<String> {
        if n == 0 || n > self.al_poner.len() {
            return Err(Error::usuario(format!("no hay comando {n}")));
        }
        Ok(self.al_poner.remove(n - 1))
    }
}

/// El comando de `wallux rgb`: las luces de `OpenRGB` con el color del fondo.
pub const OPENRGB: &str = "openrgb --mode static --color %color%";

/// Si alguna plantilla usa `%color%` (entonces hay que leer los colores de la biblioteca).
pub fn usa_color(plantillas: &[String]) -> bool {
    plantillas.iter().any(|p| p.contains("%color%"))
}

/// El comando con los marcadores sustituidos, listo para `sh -c`. `color` es la clave de color
/// del fondo ([`crate::tema::clave_color`]), si se sabe.
pub fn armar(plantilla: &str, fondo: &Fondo, pantalla: Option<i32>) -> String {
    armar_con_color(plantilla, fondo, pantalla, None)
}

/// Como [`armar`], con la clave de color del fondo para `%color%` (sin ella, blanco).
pub fn armar_con_color(
    plantilla: &str,
    fondo: &Fondo,
    pantalla: Option<i32>,
    color: Option<u16>,
) -> String {
    let ruta = fondo.ruta_archivo();
    let imagen = fondo.vista_previa.clone().unwrap_or_else(|| ruta.clone());
    let pantalla = pantalla.map_or_else(|| "todas".to_owned(), |p| p.to_string());
    let valores = [
        ("%ruta%", ruta.to_string_lossy().into_owned()),
        ("%imagen%", imagen.to_string_lossy().into_owned()),
        ("%carpeta%", fondo.carpeta.to_string_lossy().into_owned()),
        ("%id%", fondo.id.clone()),
        ("%nombre%", fondo.titulo.clone()),
        ("%tipo%", fondo.tipo.clave().to_owned()),
        ("%pantalla%", pantalla),
        (
            "%color%",
            crate::tema::color_de_clave(color.unwrap_or(u16::MAX)).hex(),
        ),
    ];
    // De una pasada, para que un valor con «%id%» dentro no se vuelva a sustituir. Se sigue en qué
    // comillas de la plantilla cae cada marcador: el título y la carpeta vienen del Workshop y no
    // deben poder ejecutar nada aunque el usuario escriba `"%nombre%"`.
    let mut salida = String::with_capacity(plantilla.len() + 64);
    let mut comillas = Comillas::Ninguna;
    let mut resto = plantilla;
    'fuera: while let Some(c) = resto.chars().next() {
        if c == '%' {
            for (marca, valor) in &valores {
                if let Some(tras) = resto.strip_prefix(marca) {
                    salida.push_str(&comillas.citar(valor));
                    resto = tras;
                    continue 'fuera;
                }
            }
        }
        let largo = if c == '\\' && comillas != Comillas::Simples {
            // La barra y lo que escapa van juntos (no abren ni cierran comillas).
            resto.chars().nth(1).map_or(1, |n| 1 + n.len_utf8())
        } else {
            comillas = comillas.tras(c);
            c.len_utf8()
        };
        salida.push_str(&resto[..largo]);
        resto = &resto[largo..];
    }
    salida
}

/// En qué comillas de shell va cayendo la plantilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Comillas {
    Ninguna,
    Simples,
    Dobles,
}

impl Comillas {
    fn tras(self, c: char) -> Self {
        match (self, c) {
            (Self::Ninguna, '\'') => Self::Simples,
            (Self::Ninguna, '"') => Self::Dobles,
            (Self::Simples, '\'') | (Self::Dobles, '"') => Self::Ninguna,
            (otro, _) => otro,
        }
    }

    /// El valor tal que el shell lo lea como texto, sin expandir nada.
    fn citar(self, valor: &str) -> String {
        match self {
            Self::Ninguna => citar(valor),
            // Cierra, pone la comilla escapada y vuelve a abrir.
            Self::Simples => valor.replace('\'', r"'\''"),
            Self::Dobles => {
                let mut s = String::with_capacity(valor.len() + 8);
                for c in valor.chars() {
                    if matches!(c, '"' | '\\' | '$' | '`') {
                        s.push('\\');
                    }
                    s.push(c);
                }
                s
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::we::Tipo;
    use std::path::PathBuf;

    #[test]
    fn arma_con_comillas() {
        let f = Fondo {
            id: "123".into(),
            titulo: "It's %id% night".into(),
            tipo: Tipo::Video,
            carpeta: PathBuf::from("/b/123"),
            archivo: "mi vídeo.mp4".into(),
            vista_previa: None,
            etiquetas: vec![],
        };
        assert_eq!(
            armar(
                "wal -i %imagen% && echo %nombre% %tipo% %pantalla% 100%",
                &f,
                Some(1)
            ),
            r"wal -i '/b/123/mi vídeo.mp4' && echo 'It'\''s %id% night' 'video' '1' 100%"
        );
        assert_eq!(
            armar_con_color(OPENRGB, &f, None, Some(0)),
            "openrgb --mode static --color 'ec1313'"
        );
        assert_eq!(
            armar(OPENRGB, &f, None),
            "openrgb --mode static --color 'ffffff'"
        );
        assert!(usa_color(&[OPENRGB.to_owned()]) && !usa_color(&["wal -i %imagen%".into()]));
        let mut c = Comandos::default();
        assert!(c.anadir("  ").is_err());
        c.anadir("notify-send %nombre%").unwrap();
        assert!(c.quitar(2).is_err());
        assert_eq!(c.quitar(1).unwrap(), "notify-send %nombre%");
    }

    /// Un título del Workshop malicioso no ejecuta nada, vaya entre comillas o no en la plantilla.
    #[test]
    fn un_titulo_del_workshop_no_ejecuta_nada() {
        let dir = std::env::temp_dir().join(format!("wallux-comandos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let marca = dir.join("pwned");
        let malo = format!(
            "a\"b'c $(touch {m}) `touch {m}` \\\"; touch {m}; '; touch {m}; '",
            m = marca.display()
        );
        let f = Fondo {
            id: "1".into(),
            titulo: malo.clone(),
            tipo: Tipo::Web,
            carpeta: PathBuf::from("/b/1"),
            archivo: "index.html".into(),
            vista_previa: None,
            etiquetas: vec![],
        };
        for plantilla in [
            "printf %s %nombre%",
            "printf %s \"%nombre%\"",
            "printf %s '%nombre%'",
            "printf %s \"t: %nombre% (%pantalla%)\"",
            "printf %s 'x'\"%nombre%\"'y' \\\" %nombre%",
        ] {
            let comando = armar(plantilla, &f, Some(2));
            let salida = std::process::Command::new("sh")
                .arg("-c")
                .arg(&comando)
                .output()
                .unwrap();
            assert!(!marca.exists(), "{plantilla} → {comando}");
            let texto = String::from_utf8(salida.stdout).unwrap();
            assert!(texto.contains(&malo), "{plantilla} → {comando} → {texto}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
