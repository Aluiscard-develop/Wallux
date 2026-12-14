//! Comandos que se lanzan al poner un fondo (`comandos.toml`, como los «post-apply hooks» de
//! skwd-wall): por ejemplo, sacar los colores del fondo con `wal -i %imagen%`.
//!
//! Marcadores (van ya entre comillas de shell, no hace falta ponerlas): `%ruta%` (el archivo del
//! fondo), `%imagen%` (su vista previa, o el archivo si no tiene), `%carpeta%`, `%id%`,
//! `%nombre%`, `%tipo%` (`scene`, `video` o `web`) y `%pantalla%` (`todas` o el número).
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

/// El comando con los marcadores sustituidos, listo para `sh -c`.
pub fn armar(plantilla: &str, fondo: &Fondo, pantalla: Option<i32>) -> String {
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
    ];
    // De una pasada, para que un valor con «%id%» dentro no se vuelva a sustituir.
    let mut salida = String::with_capacity(plantilla.len() + 64);
    let mut resto = plantilla;
    'fuera: while let Some(i) = resto.find('%') {
        salida.push_str(&resto[..i]);
        resto = &resto[i..];
        for (marca, valor) in &valores {
            if let Some(tras) = resto.strip_prefix(marca) {
                salida.push_str(&citar(valor));
                resto = tras;
                continue 'fuera;
            }
        }
        salida.push('%');
        resto = &resto[1..];
    }
    salida.push_str(resto);
    salida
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
        let mut c = Comandos::default();
        assert!(c.anadir("  ").is_err());
        c.anadir("notify-send %nombre%").unwrap();
        assert!(c.quitar(2).is_err());
        assert_eq!(c.quitar(1).unwrap(), "notify-send %nombre%");
    }
}
