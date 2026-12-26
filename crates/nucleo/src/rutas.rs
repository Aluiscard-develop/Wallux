use std::path::{Path, PathBuf};

/// Dónde está cada cosa. Se construye una vez desde el entorno; las pruebas la construyen a mano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rutas {
    pub steam: PathBuf,
    pub config: PathBuf,
    pub estado: PathBuf,
    pub cache: PathBuf,
    /// `~/.local/share/wallux`: los fondos que agregas (ver `agregar`).
    pub datos: PathBuf,
    pub runtime: PathBuf,
    /// `~/.config`, donde viven los archivos de Plasma y del plugin.
    pub config_usuario: PathBuf,
}

fn var(nombre: &str) -> Option<PathBuf> {
    std::env::var_os(nombre)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Expande `~/` al principio de una ruta.
pub fn expandir(ruta: &str, home: &Path) -> PathBuf {
    match ruta.strip_prefix("~/") {
        Some(resto) => home.join(resto),
        None if ruta == "~" => home.to_path_buf(),
        None => PathBuf::from(ruta),
    }
}

impl Rutas {
    pub fn desde_entorno() -> Self {
        let home = var("HOME").unwrap_or_else(|| PathBuf::from("/"));
        let config_usuario = var("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
        let estado = var("XDG_STATE_HOME").unwrap_or_else(|| home.join(".local/state"));
        let cache = var("XDG_CACHE_HOME").unwrap_or_else(|| home.join(".cache"));
        let datos = var("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share"));
        let runtime = var("XDG_RUNTIME_DIR").unwrap_or_else(std::env::temp_dir);
        for base in [&config_usuario, &estado, &cache] {
            migrar_nombre_antiguo(base);
        }
        let config = config_usuario.join("wallux");
        let steam = var("WALLUX_STEAM")
            .or_else(|| steam_de_config(&config.join("config.toml"), &home))
            .or_else(|| crate::steam::buscar_biblioteca(&home))
            .unwrap_or_else(|| home.join(".local/share/Steam"));
        Self {
            steam,
            config,
            estado: estado.join("wallux"),
            cache: cache.join("wallux"),
            datos: datos.join("wallux"),
            runtime,
            config_usuario,
        }
    }

    pub fn wallpaper_engine(&self) -> PathBuf {
        self.steam.join("steamapps/common/wallpaper_engine")
    }

    pub fn config_we(&self) -> PathBuf {
        self.wallpaper_engine().join("config.json")
    }

    /// Carpetas donde hay fondos: Workshop, proyectos propios, los de serie y los agregados con
    /// Wallux.
    pub fn carpetas_de_fondos(&self) -> Vec<PathBuf> {
        let we = self.wallpaper_engine();
        vec![
            self.steam.join("steamapps/workshop/content/431960"),
            we.join("projects/myprojects"),
            we.join("projects/defaultprojects"),
            self.fondos_agregados(),
        ]
    }

    /// Donde `wallux agregar` copia los fondos (nunca dentro de Wallpaper Engine).
    pub fn fondos_agregados(&self) -> PathBuf {
        crate::agregar::carpeta(&self.datos)
    }

    /// Lo que se baja de un enlace para usarlo en las propiedades de un fondo.
    pub fn enlaces(&self) -> PathBuf {
        self.datos.join("enlaces")
    }

    pub fn ocultos(&self) -> PathBuf {
        self.config.join("ocultos.toml")
    }

    /// Etiquetas que pone el usuario (`nucleo::etiquetas`).
    pub fn etiquetas(&self) -> PathBuf {
        self.config.join("etiquetas.toml")
    }

    /// Efectos y colores del «Estudio» por fondo (`nucleo::estudio`).
    pub fn estudio(&self) -> PathBuf {
        self.config.join("estudio.toml")
    }

    /// Comandos que se lanzan al poner un fondo (`nucleo::comandos`).
    /// Cómo se optimizan las imágenes al agregarlas.
    pub fn agregar(&self) -> PathBuf {
        self.config.join("agregar.toml")
    }

    /// Salvapantallas (`nucleo::salvapantallas`).
    pub fn salvapantallas(&self) -> PathBuf {
        self.config.join("salvapantallas.toml")
    }

    pub fn comandos(&self) -> PathBuf {
        self.config.join("comandos.toml")
    }

    /// Reglas de automatización (`nucleo::reglas`).
    pub fn reglas(&self) -> PathBuf {
        self.config.join("reglas.toml")
    }

    pub fn playlists_propias(&self) -> PathBuf {
        self.config.join("playlists.toml")
    }

    /// Favoritos, recientes, modo y orden del selector a pantalla completa.
    pub fn selector(&self) -> PathBuf {
        self.config.join("selector.toml")
    }

    /// Esquema de color que había antes del primer tema de Wallux.
    pub fn respaldo_tema(&self) -> PathBuf {
        self.estado.join("tema.toml")
    }

    /// Lo que había en la pantalla de bloqueo antes de que Wallux pusiera un fondo.
    pub fn respaldo_bloqueo(&self) -> PathBuf {
        self.estado.join("bloqueo.toml")
    }

    /// `kdeglobals`, donde Plasma anota el esquema de color en uso.
    pub fn kdeglobals(&self) -> PathBuf {
        self.config_usuario.join("kdeglobals")
    }

    pub fn archivo_estado(&self) -> PathBuf {
        self.estado.join("estado.json")
    }

    /// Colores del último tema para otros programas (`colors.sh`, `colors.json`…, como pywal).
    pub fn colores_externos(&self) -> PathBuf {
        self.cache.join("colores")
    }

    pub fn miniaturas(&self) -> PathBuf {
        self.cache.join("miniaturas")
    }

    /// Medidas de cada fondo (`nucleo::metadatos::Cache`).
    pub fn cache_metadatos(&self) -> PathBuf {
        self.miniaturas().join("metadatos.tsv")
    }

    pub fn socket(&self) -> PathBuf {
        self.runtime.join("wallux.sock")
    }

    pub fn global_del_plugin(&self) -> PathBuf {
        self.config_usuario.join("wekde/global.json")
    }

    pub fn appletsrc(&self) -> PathBuf {
        self.config_usuario
            .join("plasma-org.kde.plasma.desktop-appletsrc")
    }
}

#[derive(serde::Deserialize)]
struct ConfigSteam {
    steam: Option<String>,
}

/// Escribe `steam = "<carpeta>"` en `config.toml`: cambia la línea que ya hubiera o la pone antes
/// de la primera tabla (`[…]`), para que siga siendo una clave de arriba. El resto del archivo,
/// comentarios incluidos, queda igual.
pub fn guardar_steam(archivo: &Path, carpeta: &Path) -> crate::Resultado<()> {
    let texto = match std::fs::read_to_string(archivo) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(crate::Error::io(archivo, &e)),
    };
    let linea = format!(
        "steam = {}",
        toml::Value::String(carpeta.to_string_lossy().into_owned())
    );
    let es_steam = |l: &str| {
        l.trim_start()
            .strip_prefix("steam")
            .is_some_and(|resto| resto.trim_start().starts_with('='))
    };
    let mut lineas: Vec<String> = texto.lines().map(str::to_owned).collect();
    let primera_tabla = lineas.iter().position(|l| l.trim_start().starts_with('['));
    let arriba = primera_tabla.unwrap_or(lineas.len());
    match lineas[..arriba].iter().position(|l| es_steam(l)) {
        Some(i) => lineas[i] = linea,
        None => lineas.insert(arriba, linea),
    }
    let mut nuevo = lineas.join("\n");
    nuevo.push('\n');
    crate::escribir_atomico(archivo, nuevo.as_bytes())
}

fn steam_de_config(archivo: &Path, home: &Path) -> Option<PathBuf> {
    let texto = std::fs::read_to_string(archivo).ok()?;
    let config: ConfigSteam = toml::from_str(&texto).ok()?;
    config.steam.map(|s| expandir(&s, home))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guardar_steam_respeta_el_resto_del_archivo() {
        let dir = std::env::temp_dir().join(format!("wallux-guardar-steam-{}", std::process::id()));
        let archivo = dir.join("config.toml");
        let home = Path::new("/h");
        guardar_steam(&archivo, Path::new("/juegos/Steam")).unwrap();
        assert_eq!(
            steam_de_config(&archivo, home),
            Some(PathBuf::from("/juegos/Steam"))
        );
        std::fs::write(
            &archivo,
            "# mío\nsteam = \"~/Viejo\"\notra = 1\n[tabla]\nsteam = \"no es esta\"\n",
        )
        .unwrap();
        guardar_steam(&archivo, Path::new("/otra \"rara\"/Steam")).unwrap();
        let texto = std::fs::read_to_string(&archivo).unwrap();
        assert!(texto.starts_with("# mío\nsteam = "), "{texto}");
        assert!(
            texto.contains("otra = 1\n[tabla]\nsteam = \"no es esta\"\n"),
            "{texto}"
        );
        assert_eq!(
            steam_de_config(&archivo, home),
            Some(PathBuf::from("/otra \"rara\"/Steam"))
        );
        // Sin clave arriba: va antes de la primera tabla.
        std::fs::write(&archivo, "[tabla]\nx = 1\n").unwrap();
        guardar_steam(&archivo, Path::new("/s")).unwrap();
        assert_eq!(
            std::fs::read_to_string(&archivo).unwrap(),
            "steam = \"/s\"\n[tabla]\nx = 1\n"
        );
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn expande_la_carpeta_personal() {
        let home = Path::new("/home/u");
        assert_eq!(expandir("~/Steam", home), PathBuf::from("/home/u/Steam"));
        assert_eq!(expandir("~", home), PathBuf::from("/home/u"));
        assert_eq!(expandir("/opt/x", home), PathBuf::from("/opt/x"));
    }

    #[test]
    fn steam_desde_config_toml() {
        let dir = std::env::temp_dir().join(format!("wallux-rutas-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let archivo = dir.join("config.toml");
        std::fs::write(&archivo, "steam = \"~/OtroSteam\"\n").unwrap();
        assert_eq!(
            steam_de_config(&archivo, Path::new("/h")),
            Some(PathBuf::from("/h/OtroSteam"))
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

/// La app se llamaba `wegestor`: si su carpeta existe y la de `wallux` no, se renombra (playlists
/// propias, ocultos, respaldo del escritorio y miniaturas siguen igual).
fn migrar_nombre_antiguo(base: &Path) {
    let (antigua, nueva) = (base.join("wegestor"), base.join("wallux"));
    if antigua.is_dir() && !nueva.exists() {
        let _ = std::fs::rename(antigua, nueva);
    }
}

#[cfg(test)]
mod pruebas_migracion {
    use super::*;

    #[test]
    fn la_carpeta_antigua_pasa_a_wallux_sin_pisar_la_nueva() {
        let base = std::env::temp_dir().join(format!("wallux-migra-{}", std::process::id()));
        std::fs::create_dir_all(base.join("wegestor")).unwrap();
        std::fs::write(base.join("wegestor/playlists.toml"), "x").unwrap();
        migrar_nombre_antiguo(&base);
        assert!(base.join("wallux/playlists.toml").exists());
        assert!(!base.join("wegestor").exists());

        std::fs::create_dir_all(base.join("wegestor")).unwrap();
        migrar_nombre_antiguo(&base);
        assert!(
            base.join("wegestor").exists(),
            "si ya hay carpeta nueva no se toca nada"
        );
        std::fs::remove_dir_all(base).unwrap();
    }
}
