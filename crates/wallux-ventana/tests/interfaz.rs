//! Recorre la ventana con el backend de pruebas de Slint: sin pantalla, sin D-Bus y sin rotador.

use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use i_slint_backend_testing::ElementHandle;
use kde::{PLUGIN, Shell};
use nucleo::Resultado;
use nucleo::rutas::Rutas;
use serde_json::{Value, json};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, Model};
use wallux_ventana::{Opciones, OpcionesSelector, Ventana, montar, montar_selector};

#[derive(Clone)]
struct PlasmaFalso(Arc<Mutex<Vec<Value>>>);

impl Shell for PlasmaFalso {
    fn evaluar(&self, script: &str) -> Resultado<String> {
        let mut escritorios = self.0.lock().unwrap();
        let Some(inicio) = script.find("var C=") else {
            return Ok(Value::Array(escritorios.clone()).to_string());
        };
        let fin = script.find(";var n=0").unwrap();
        let cambios: Value = serde_json::from_str(&script[inicio + 6..fin]).unwrap();
        for (id, v) in cambios.as_object().unwrap() {
            if let Some(e) = escritorios
                .iter_mut()
                .find(|e| e["id"].as_i64() == id.parse().ok())
            {
                if let Some(w) = v.get("WallpaperWorkShopId") {
                    e["workshop"] = w.clone();
                }
                for (clave, campo) in [
                    ("Fps", "fps"),
                    ("DisplayMode", "modo"),
                    ("Volume", "volumen"),
                ] {
                    if let Some(x) = v.get(clave) {
                        e[campo] = x.clone();
                    }
                }
                for (clave, campo) in [("MuteAudio", "silencio"), ("SpanScreens", "extender")] {
                    if let Some(x) = v.get(clave) {
                        e[campo] = json!(x.to_string());
                    }
                }
            }
        }
        Ok("1".into())
    }
}

/// `kscreenlockerrc` en memoria: «grupos/clave» → valor.
#[derive(Default)]
struct BloqueoFalso(std::sync::Mutex<std::collections::BTreeMap<String, String>>);

impl BloqueoFalso {
    fn valor(&self, ruta: &str) -> Option<String> {
        self.0.lock().unwrap().get(ruta).cloned()
    }
}

impl kde::bloqueo::Bloqueo for BloqueoFalso {
    fn leer(&self, c: &nucleo::bloqueo::Clave) -> Resultado<Option<String>> {
        Ok(self.valor(&format!("{}/{}", c.grupos.join("/"), c.clave)))
    }
    fn escribir(&self, c: &nucleo::bloqueo::Clave) -> Resultado<()> {
        let ruta = format!("{}/{}", c.grupos.join("/"), c.clave);
        let mut m = self.0.lock().unwrap();
        match &c.valor {
            Some(v) => m.insert(ruta, v.clone()),
            None => m.remove(&ruta),
        };
        Ok(())
    }
}

fn proyecto(carpeta: &Path, titulo: &str, tipo: &str, etiquetas: &[&str]) {
    std::fs::create_dir_all(carpeta).unwrap();
    let datos = json!({"title": titulo, "type": tipo, "file": "f", "tags": etiquetas});
    std::fs::write(carpeta.join("project.json"), datos.to_string()).unwrap();
}

fn titulos(ui: &Ventana) -> Vec<String> {
    ui.get_tarjetas()
        .iter()
        .map(|t| t.titulo.to_string())
        .collect()
}

fn playlists(ui: &Ventana) -> Vec<String> {
    ui.get_playlists()
        .iter()
        .map(|p| p.nombre.to_string())
        .collect()
}

struct Entorno {
    _dir: tempfile::TempDir,
    rutas: Rutas,
    escritorios: Arc<Mutex<Vec<Value>>>,
}

impl Entorno {
    fn nuevo() -> Self {
        let dir = tempfile::TempDir::new().unwrap();
        let steam = dir.path().join("steam");
        let workshop = steam.join("steamapps/workshop/content/431960");
        proyecto(
            &workshop.join("111"),
            "Ciudad de noche",
            "scene",
            &["Anime", "Cyberpunk"],
        );
        proyecto(&workshop.join("222"), "Bosque", "video", &["Anime"]);
        proyecto(&workshop.join("333"), "Reloj web", "web", &[]);
        // Una vista previa de verdad, para el Estudio.
        image::RgbImage::from_fn(64, 36, |x, _| {
            image::Rgb([u8::try_from(x * 3).unwrap(), 90, 160])
        })
        .save(workshop.join("111/preview.png"))
        .unwrap();
        let datos = json!({"title": "Ciudad de noche", "type": "scene", "file": "f",
                           "preview": "preview.png", "tags": ["Anime", "Cyberpunk"]});
        std::fs::write(workshop.join("111/project.json"), datos.to_string()).unwrap();
        let we = steam.join("steamapps/common/wallpaper_engine");
        std::fs::create_dir_all(&we).unwrap();
        let item = |id: &str| format!("Z:{}/{id}/f", workshop.display());
        let config = json!({"u": {"general": {"playlists": [
            {"name": "Fondoslinux", "items": [item("111"), item("999")], "settings": {"delay": 60, "order": "random"}}
        ]}}});
        std::fs::write(we.join("config.json"), config.to_string()).unwrap();
        let rutas = Rutas {
            steam,
            config: dir.path().join("config/wallux"),
            estado: dir.path().join("estado"),
            cache: dir.path().join("cache"),
            datos: dir.path().join("datos"),
            runtime: dir.path().join("run"),
            config_usuario: dir.path().join("config"),
        };
        let escritorios = Arc::new(Mutex::new(vec![
            json!({"id": 500, "pantalla": 0, "plugin": PLUGIN, "fuente": "file:/x/1/f+scene", "workshop": "1", "aleatorio": "true"}),
            json!({"id": 501, "pantalla": 1, "plugin": PLUGIN, "fuente": "", "workshop": "", "aleatorio": "false",
                   "modo": 1, "fps": 15, "silencio": "true", "volumen": 100, "extender": "false", "tam": [1080, 1920]}),
        ]));
        Self {
            _dir: dir,
            rutas,
            escritorios,
        }
    }

    fn shell(&self) -> wallux_ventana::Fabrica {
        let compartido = self.escritorios.clone();
        Rc::new(move || Box::new(PlasmaFalso(compartido.clone())))
    }
}

/// Apunta lo que se pediría a Steam o a la papelera.
/// El segundo campo es lo que «elegiría» el diálogo de agregar fondo.
#[derive(Default)]
struct SistemaFalso(
    std::cell::RefCell<Vec<String>>,
    std::cell::RefCell<Option<std::path::PathBuf>>,
);

impl wallux::desinstalar::Sistema for SistemaFalso {
    fn abrir(&self, url: &str) -> nucleo::Resultado<()> {
        self.0.borrow_mut().push(url.to_owned());
        Ok(())
    }

    fn a_la_papelera(&self, ruta: &std::path::Path) -> nucleo::Resultado<()> {
        self.0.borrow_mut().push(ruta.display().to_string());
        Ok(())
    }

    fn elegir_fondo(&self) -> nucleo::Resultado<Option<std::path::PathBuf>> {
        Ok(self.1.borrow_mut().take())
    }

    fn elegir_archivo(&self, _filtro: &str) -> nucleo::Resultado<Option<std::path::PathBuf>> {
        Ok(self.1.borrow_mut().take())
    }

    fn elegir_carpeta(&self, _titulo: &str) -> nucleo::Resultado<Option<std::path::PathBuf>> {
        Ok(self.1.borrow_mut().take())
    }

    /// Lo último que se pidió con `poner_rotador_con_sesion` (al principio, no).
    fn rotador_con_sesion(&self) -> Option<bool> {
        let ultimo = self
            .0
            .borrow()
            .iter()
            .rev()
            .find_map(|s| s.strip_prefix("rotador-con-sesion:").map(|v| v == "true"));
        Some(ultimo.unwrap_or(false))
    }

    fn poner_rotador_con_sesion(&self, si: bool) -> nucleo::Resultado<()> {
        self.0.borrow_mut().push(format!("rotador-con-sesion:{si}"));
        Ok(())
    }

    fn reiniciar_rotador(&self) -> nucleo::Resultado<()> {
        self.0.borrow_mut().push("reiniciar-rotador".to_owned());
        Ok(())
    }

    fn bajador(&self) -> wallux::enlace::Bajador {
        |rutas, enlace| {
            if enlace.contains("roto") {
                return Err(nucleo::Error::usuario("Video unavailable"));
            }
            let ruta = rutas.enlaces().join("clip.webm");
            std::fs::create_dir_all(rutas.enlaces()).unwrap();
            std::fs::write(&ruta, b"x").unwrap();
            Ok(ruta)
        }
    }
}

/// kglobalaccel de mentira: rechaza Meta+L como si ya lo usara otra acción.
#[derive(Default)]
struct AtajosFalsos(std::cell::RefCell<Vec<i32>>);

impl kde::atajo::GlobalAccel for AtajosFalsos {
    fn registrar(&self) -> nucleo::Resultado<()> {
        Ok(())
    }
    fn leer(&self) -> nucleo::Resultado<Vec<i32>> {
        Ok(self.0.borrow().clone())
    }
    fn poner(&self, teclas: &[i32]) -> nucleo::Resultado<Vec<i32>> {
        let ocupada = kde::atajo::interpretar("Meta+L").unwrap();
        let libres: Vec<i32> = teclas.iter().copied().filter(|&t| t != ocupada).collect();
        self.0.replace(libres.clone());
        Ok(libres)
    }
}

/// Esquema de color de Plasma de mentira: recuerda el último aplicado.
#[derive(Default)]
struct ColoresFalsos(std::cell::RefCell<Option<String>>);

impl kde::colores::Colores for ColoresFalsos {
    fn actual(&self) -> nucleo::Resultado<Option<String>> {
        Ok(self.0.borrow().clone())
    }
    fn instalar(&self, _nombre: &str, _contenido: &str) -> nucleo::Resultado<()> {
        Ok(())
    }
    fn aplicar(&self, nombre: &str) -> nucleo::Resultado<()> {
        self.0.replace(Some(nombre.to_owned()));
        Ok(())
    }
}

/// Slint solo admite iniciar la plataforma una vez por proceso: un único test recorre todo.
#[test]
fn interfaz() {
    i_slint_backend_testing::init_integration_test_with_mock_time();
    recorrido_por_la_ventana();
    ajustes_de_un_fondo();
    selector_con_teclado();
    selector_filtros_etiquetas_y_reverso();
    en_ingles();
}

/// Con el sistema en inglés, la ventana sale en inglés: lo de Slint y lo que pone Rust.
fn en_ingles() {
    use wallux_ventana::idioma::{self, Idioma};
    idioma::fijar(Idioma::Ingles);
    let e = Entorno::nuevo();
    let bloqueo = std::sync::Arc::new(BloqueoFalso::default());
    let (ui, _temporizador) = montar(Opciones {
        rutas: e.rutas.clone(),
        shell: e.shell(),
        miniaturas: false,
        sistema: Rc::new(SistemaFalso::default()),
        atajos: Rc::new(AtajosFalsos::default()),
        bloqueo: bloqueo.clone(),
        colores: Rc::new(ColoresFalsos::default()),
    })
    .unwrap();
    ui.window().set_size(slint::LogicalSize::new(1180.0, 760.0));
    ui.show().unwrap();
    assert_eq!(ui.get_vista_titulo(), "Library");
    assert_eq!(ui.get_pantallas().row_data(0).unwrap(), "All screens");
    assert!(
        ElementHandle::find_by_accessible_label(&ui, "New playlist")
            .next()
            .is_some(),
        "el botón «Nueva playlist» no sale traducido"
    );
    assert!(
        ElementHandle::find_by_accessible_label(&ui, "Nueva playlist")
            .next()
            .is_none()
    );
    ui.hide().unwrap();
    idioma::fijar(Idioma::Espanol);
}

/// Un enlace se baja en otro hilo y queda puesto; si falla, se dice y no cambia nada.
fn enlaces_de_una_propiedad(ui: &Ventana) {
    let foto = || {
        ui.get_lista_propiedades()
            .iter()
            .find(|p| p.clave == "foto")
            .unwrap()
            .valor
    };
    let bajar = |enlace: &str| {
        ui.invoke_cambiar_propiedad("foto".into(), enlace.into());
        assert!(ui.get_bajando());
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(10));
            slint::invoke_from_event_loop(|| slint::quit_event_loop().unwrap()).unwrap();
            slint::run_event_loop_until_quit().unwrap();
            if !ui.get_bajando() {
                return;
            }
        }
        panic!("el enlace no terminó de bajar");
    };
    bajar("https://a.b/roto");
    assert!(ui.get_mensaje_error());
    assert_eq!(foto(), "");
    bajar("https://youtu.be/x");
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(foto(), "clip.webm");
    ui.invoke_propiedad_original("foto".into());
}

/// Los ajustes de un fondo: se ven según su tipo, se guardan aparte y se devuelven a lo original.
fn ajustes_de_un_fondo() {
    let e = Entorno::nuevo();
    let sistema = Rc::new(SistemaFalso::default());
    let carpeta = e.rutas.steam.join("steamapps/workshop/content/431960/333");
    let datos = json!({"title": "Reloj web", "type": "web", "file": "f", "general": {"properties": {
        "titulo": {"type": "text", "text": "<b>Reloj</b>", "order": 0},
        "color": {"type": "color", "text": "Color", "value": "1 0 0", "order": 1},
        "vel": {"type": "slider", "text": "Velocidad", "value": 1, "min": 0, "max": 2, "order": 2},
        "segundos": {"type": "bool", "text": "Segundos", "value": false, "order": 3},
        "estilo": {"type": "combo", "text": "Estilo", "value": "a", "order": 4,
                   "options": [{"label": "Analógico", "value": "a"}, {"label": "Digital", "value": "d"}]},
        "aguja": {"type": "color", "text": "Aguja", "value": "0 0 0", "order": 5, "condition": "estilo.value == 'a'"},
        "foto": {"type": "file", "text": "Foto", "value": "", "order": 6}
    }}});
    std::fs::write(carpeta.join("project.json"), datos.to_string()).unwrap();
    let bloqueo = std::sync::Arc::new(BloqueoFalso::default());
    let (ui, _temporizador) = montar(Opciones {
        rutas: e.rutas.clone(),
        shell: e.shell(),
        miniaturas: false,
        sistema: sistema.clone(),
        atajos: Rc::new(AtajosFalsos::default()),
        bloqueo: bloqueo.clone(),
        colores: Rc::new(ColoresFalsos::default()),
    })
    .unwrap();
    ui.window().set_size(slint::LogicalSize::new(1180.0, 760.0));
    ui.show().unwrap();
    ui.set_seleccion("333".into());
    ElementHandle::find_by_accessible_label(&ui, "Propiedades del fondo")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert_eq!(ui.get_vista(), -3);
    let filas = |ui: &Ventana| -> Vec<(String, i32, String)> {
        ui.get_lista_propiedades()
            .iter()
            .map(|p| (p.clave.to_string(), p.tipo, p.valor.to_string()))
            .collect()
    };
    let claves = |ui: &Ventana| filas(ui).into_iter().map(|f| f.0).collect::<Vec<_>>();
    assert_eq!(
        claves(&ui),
        [
            "titulo", "color", "vel", "segundos", "estilo", "aguja", "foto"
        ]
    );
    assert_eq!(filas(&ui)[1], ("color".into(), 3, "#ff0000".into()));

    ui.invoke_cambiar_propiedad("estilo".into(), "1".into());
    ui.invoke_cambiar_propiedad("vel".into(), "1.5".into());
    ui.invoke_cambiar_propiedad("color".into(), "rgb 0 0 255".into());
    ui.invoke_cambiar_propiedad("segundos".into(), "si".into());
    assert_eq!(
        claves(&ui),
        ["titulo", "color", "vel", "segundos", "estilo", "foto"],
        "la aguja solo en analógico"
    );
    let guardado = nucleo::ajustes_fondo::cargar(&nucleo::ajustes_fondo::ruta(&e.rutas, "333"));
    assert_eq!(
        Value::Object(guardado),
        json!({"estilo": "d", "vel": 1.5, "color": "0.0000 0.0000 1.0000", "segundos": true})
    );
    assert!(ui.get_lista_propiedades().row_data(2).unwrap().cambiada);
    // Preajustes: se guardan los de ahora, se vuelve a lo de fábrica y se recuperan.
    ui.invoke_guardar_preajuste("Azul".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(ui.get_lista_preajustes().row_count(), 1);
    ui.invoke_propiedad_original("".into());
    ui.invoke_usar_preajuste("Azul".into());
    assert!(ui.get_lista_propiedades().row_data(2).unwrap().cambiada);
    ui.invoke_borrar_preajuste("Azul".into());
    assert_eq!(ui.get_lista_preajustes().row_count(), 0);
    ui.invoke_cambiar_propiedad("vel".into(), "9".into());
    assert!(ui.get_mensaje_error(), "fuera de rango");
    ui.invoke_propiedad_original("vel".into());
    assert!(!ui.get_lista_propiedades().row_data(2).unwrap().cambiada);
    ui.invoke_propiedad_original("".into());
    assert!(!nucleo::ajustes_fondo::ruta(&e.rutas, "333").exists());
    // Un archivo: cancelar no cambia nada; elegirlo guarda la ruta y enseña el nombre.
    let foto = |ui: &Ventana| filas(ui).into_iter().find(|f| f.0 == "foto").unwrap();
    ui.invoke_elegir_propiedad("foto".into());
    assert_eq!(foto(&ui), ("foto".into(), 6, String::new()));
    let imagen = e.rutas.config.join("mi foto.gif");
    std::fs::create_dir_all(&e.rutas.config).unwrap();
    std::fs::write(&imagen, b"GIF89a").unwrap();
    *sistema.1.borrow_mut() = Some(imagen.clone());
    ElementHandle::find_by_accessible_label(&ui, "Elegir archivo: Foto")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(foto(&ui).2, "mi foto.gif");
    let guardado = nucleo::ajustes_fondo::cargar(&nucleo::ajustes_fondo::ruta(&e.rutas, "333"));
    assert_eq!(guardado["foto"], json!(imagen.to_str().unwrap()));
    ui.invoke_propiedad_original("foto".into());
    enlaces_de_una_propiedad(&ui);
    ui.invoke_cerrar_ajustes();
    assert_eq!(ui.get_vista(), -1);
    let datos_fondo = std::fs::read_to_string(carpeta.join("project.json")).unwrap();
    assert_eq!(datos_fondo, datos.to_string(), "el project.json no se toca");
    ui.hide().unwrap();
}

#[allow(clippy::too_many_lines)] // un recorrido de punta a punta se lee mejor de corrido
fn recorrido_por_la_ventana() {
    let e = Entorno::nuevo();
    let (rutas, escritorios) = (e.rutas.clone(), e.escritorios.clone());
    let sistema = Rc::new(SistemaFalso::default());
    let bloqueo = std::sync::Arc::new(BloqueoFalso::default());
    let (ui, _temporizador) = montar(Opciones {
        rutas: rutas.clone(),
        shell: e.shell(),
        miniaturas: false,
        sistema: sistema.clone(),
        atajos: Rc::new(AtajosFalsos(std::cell::RefCell::new(vec![234_881_111]))),
        bloqueo: bloqueo.clone(),
        colores: Rc::new(ColoresFalsos::default()),
    })
    .unwrap();
    ui.window().set_size(slint::LogicalSize::new(1180.0, 760.0));
    ui.show().unwrap();

    // Bienvenida de la primera vez: encuentra la biblioteca de prueba y su atajo.
    assert!(ui.get_bienvenida());
    assert!(ui.get_bienvenida_steam_ok());
    assert_eq!(ui.get_bienvenida_fondos(), 3);
    assert_ne!(
        ui.get_atajo(),
        "",
        "la bienvenida enseña el atajo sin abrir «Ajustes»"
    );
    assert!(ui.get_bienvenida_rotador_sabido() && !ui.get_bienvenida_rotador());
    ui.invoke_bienvenida_rotador_con_sesion(true);
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert!(
        sistema
            .0
            .borrow()
            .contains(&"rotador-con-sesion:true".to_owned())
    );
    assert!(ui.get_bienvenida_rotador());
    // Una carpeta sin Wallpaper Engine se rechaza; una de dentro de la biblioteca vale.
    *sistema.1.borrow_mut() = Some(rutas.steam.parent().unwrap().to_path_buf());
    ui.invoke_bienvenida_elegir_steam();
    assert!(ui.get_mensaje_error());
    assert!(
        ui.get_mensaje()
            .contains("steamapps/common/wallpaper_engine")
    );
    assert!(!rutas.config.join("config.toml").exists());
    *sistema.1.borrow_mut() = Some(rutas.steam.join("steamapps/common/wallpaper_engine"));
    ui.invoke_bienvenida_elegir_steam();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    let config = std::fs::read_to_string(rutas.config.join("config.toml")).unwrap();
    assert!(config.contains(&*rutas.steam.to_string_lossy()), "{config}");
    assert!(sistema.0.borrow().contains(&"reiniciar-rotador".to_owned()));
    assert!(ui.get_bienvenida_steam_ok());
    ui.invoke_bienvenida_terminar();
    assert!(!ui.get_bienvenida());
    assert!(rutas.config.join("bienvenida").exists());
    ui.invoke_ver_bienvenida();
    assert!(ui.get_bienvenida());
    ui.invoke_bienvenida_terminar();
    // Lo que viene después cuenta solo sus propias llamadas al sistema.
    sistema.0.borrow_mut().clear();

    // Biblioteca, ordenada por título; selector de pantallas con las dos que usan el plugin.
    assert_eq!(titulos(&ui), ["Bosque", "Ciudad de noche", "Reloj web"]);
    assert_eq!(ui.get_total(), 3);
    let pantallas: Vec<String> = ui.get_pantallas().iter().map(|p| p.to_string()).collect();
    assert_eq!(
        pantallas,
        ["Todas las pantallas", "Pantalla 0", "Pantalla 1"]
    );
    assert_eq!(ui.get_etiquetas().row_data(1).unwrap(), "Anime (2)");
    assert!(!ui.get_rotador_activo());

    // Filtros: texto sin tildes, tipo y etiqueta.
    ui.invoke_buscar("CIUDAD".into());
    assert_eq!(titulos(&ui), ["Ciudad de noche"]);
    ui.invoke_buscar("".into());
    ui.invoke_filtrar_tipo(2);
    assert_eq!(titulos(&ui), ["Bosque"]);
    ui.invoke_filtrar_tipo(0);
    ui.invoke_filtrar_etiqueta(2);
    assert_eq!(titulos(&ui), ["Ciudad de noche"]);
    ui.invoke_filtrar_etiqueta(0);

    // Seleccionar una tarjeta con la acción accesible y ponerla en la pantalla 1.
    let tarjeta = ElementHandle::find_by_accessible_label(&ui, "Bosque")
        .next()
        .unwrap();
    tarjeta.invoke_accessible_default_action();
    assert_eq!(ui.get_seleccion(), "222");
    ui.invoke_elegir_pantalla(2);
    ui.invoke_poner("222".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    let puesto: Vec<String> = escritorios
        .lock()
        .unwrap()
        .iter()
        .map(|e| e["workshop"].to_string())
        .collect();
    assert_eq!(puesto, ["\"1\"", "\"222\""]);
    assert!(ui.get_hay_respaldo());
    assert!(ui.get_tarjetas().iter().any(|t| t.id == "222" && t.actual));

    // Deshacer: «Reloj web» encima de «Bosque» en la pantalla 1, y el botón lo devuelve.
    assert!(
        !ui.get_puede_deshacer(),
        "la pantalla 1 no tenía un fondo que volver a poner"
    );
    ui.invoke_poner("333".into());
    assert!(ui.get_puede_deshacer());
    ui.invoke_deshacer();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(ui.get_mensaje(), "Vuelto al fondo de antes.");
    assert_eq!(escritorios.lock().unwrap()[1]["workshop"], "222");
    assert!(!ui.get_puede_deshacer());

    // Sin rotador, reproducir avisa en vez de fallar en silencio.
    ui.invoke_abrir_vista(0);
    assert_eq!(ui.get_vista_titulo(), "Fondoslinux");
    assert_eq!(titulos(&ui), ["Ciudad de noche"]);
    ui.invoke_reproducir();
    assert!(ui.get_mensaje_error());
    assert!(ui.get_mensaje().contains("Iniciar rotador"));

    // Playlist propia: crear, añadir, ajustar, renombrar, quitar y borrar.
    ui.invoke_crear_playlist("  Mía ".into());
    assert_eq!(playlists(&ui), ["Fondoslinux", "Mía"]);
    assert!(ui.get_vista_propia());
    ui.invoke_crear_playlist("Mía".into());
    assert!(ui.get_mensaje().contains("ya existe"));
    ui.invoke_anadir_a(0, "333".into());
    ui.invoke_anadir_a(0, "111".into());
    ui.invoke_anadir_a(0, "111".into());
    assert!(ui.get_mensaje().contains("Ya estaba"));
    assert_eq!(titulos(&ui), ["Reloj web", "Ciudad de noche"]);
    ui.invoke_ajustar_playlist(5, 1, true);
    assert_eq!((ui.get_vista_intervalo(), ui.get_vista_orden()), (5, 1));
    assert!(ui.get_vista_al_terminar());
    ui.invoke_renombrar_playlist("Noches".into());
    assert_eq!(ui.get_vista_titulo(), "Noches");
    ui.invoke_quitar("333".into());
    assert_eq!(titulos(&ui), ["Ciudad de noche"]);
    let guardado = std::fs::read_to_string(rutas.playlists_propias()).unwrap();
    assert!(guardado.contains("nombre = \"Noches\"") && guardado.contains("intervalo_min = 5"));
    // Filtrada: se llena sola con lo que pasa el filtro y vuelve a manual con el campo vacío.
    ui.invoke_filtrar_playlist("tipo:web".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(titulos(&ui), ["Reloj web"]);
    assert_eq!(ui.get_vista_filtro(), "tipo:web");
    ui.invoke_filtrar_playlist(" ".into());
    assert_eq!(titulos(&ui), ["Ciudad de noche"]);
    assert_eq!(ui.get_vista_filtro(), "");
    ui.invoke_borrar_playlist();
    assert_eq!(playlists(&ui), ["Fondoslinux"]);
    assert_eq!(ui.get_vista(), -1);

    // Reglas en Ajustes: crear (con dos opciones), apagar, lugar y borrar.
    ui.invoke_crear_regla(
        "Noche".into(),
        "hora:20-6; sol:noche".into(),
        "playlist:Fondoslinux".into(),
    );
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    let regla = ui.get_reglas().row_data(0).unwrap();
    assert!(
        regla.activa && regla.resumen.contains("hora:20-6 o sol:noche"),
        "{}",
        regla.resumen
    );
    ui.invoke_crear_regla("Mal".into(), "luna:llena".into(), "azar".into());
    assert!(ui.get_mensaje_error() && ui.get_mensaje().contains("luna:llena"));
    ui.invoke_activar_regla("Noche".into(), false);
    assert!(!ui.get_reglas().row_data(0).unwrap().activa);
    ui.invoke_guardar_lugar("9.93, -84.08".into());
    assert_eq!(ui.get_reglas_lugar(), "9.93, -84.08");
    assert!(
        ui.get_reglas_estado().contains("sol sale"),
        "{}",
        ui.get_reglas_estado()
    );
    ui.invoke_guardar_lugar("norte".into());
    assert!(ui.get_mensaje_error());
    let guardado = std::fs::read_to_string(rutas.reglas()).unwrap();
    assert!(guardado.contains("activa = false") && guardado.contains("latitud = 9.93"));
    ui.invoke_borrar_regla("Noche".into());
    assert_eq!(ui.get_reglas().row_count(), 0);
    // Comandos al poner un fondo.
    ui.invoke_anadir_comando("notify-send %nombre%".into());
    assert_eq!(ui.get_comandos().row_count(), 1);
    ui.invoke_anadir_comando("  ".into());
    assert!(ui.get_mensaje_error());
    ui.invoke_quitar_comando(1);
    assert_eq!(ui.get_comandos().row_count(), 0);

    // Playlist de Wallpaper Engine: su tiempo se cambia en Wallux sin tocar config.json.
    let config_we = rutas.config_we();
    let config_antes = std::fs::read(&config_we).unwrap();
    ui.invoke_abrir_vista(0);
    assert!(!ui.get_vista_propia() && !ui.get_vista_ajustada());
    ui.invoke_ajustar_playlist(3, 1, false);
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert!(ui.get_vista_ajustada());
    assert_eq!((ui.get_vista_intervalo(), ui.get_vista_orden()), (3, 1));
    assert!(ui.get_vista_detalle().contains("cada 3 min"));
    assert_eq!(std::fs::read(&config_we).unwrap(), config_antes);
    ui.invoke_intervalo_original();
    assert!(!ui.get_vista_ajustada());
    assert_ne!(ui.get_vista_intervalo(), 3);

    // Pantallas: se ven con su forma y sus ajustes; cambiar uno lo aplica solo en esa pantalla.
    ui.invoke_abrir_pantallas();
    assert_eq!(ui.get_vista(), -2);
    // Fijar una pantalla (sin rotador, se guarda igual) y soltarla.
    ui.invoke_fijar_pantalla(0, true);
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert!(ui.get_lista_pantallas().row_data(0).unwrap().fijada);
    ui.invoke_fijar_pantalla(0, false);
    assert!(!ui.get_lista_pantallas().row_data(0).unwrap().fijada);

    // Ajustes de Wallux (atajo, transparencia, bloqueo): sección propia, aparte de Pantallas.
    ui.invoke_abrir_preferencias();
    assert_eq!(ui.get_vista(), -4);

    // Atajo del selector: se lee de KDE, se cambia y, si otra acción lo usa, se queda el de antes.
    assert_eq!(ui.get_atajo(), "Ctrl+Alt+Mayús+W");
    ui.invoke_cambiar_atajo("meta+f9".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(ui.get_atajo(), "Meta+F9");
    ui.invoke_cambiar_atajo("Meta+L".into());
    assert!(ui.get_mensaje().contains("otra acción"));
    assert_eq!(ui.get_atajo(), "Meta+F9");
    ui.invoke_cambiar_atajo("W".into());
    assert!(ui.get_mensaje_error());
    ui.invoke_quitar_atajo();
    assert_eq!(ui.get_atajo(), "");

    // Transparencia: se guarda con tope para la ventana y el selector. Con el renderizador de
    // pruebas (sin alfa) no se pinta hasta volver a abrir, y lo dice.
    assert_eq!(ui.get_transparencia(), 0);
    ui.invoke_cambiar_transparencia(95);
    assert_eq!(ui.get_transparencia(), 80);
    assert!(
        ui.get_mensaje().contains("Vuelve a abrir"),
        "{}",
        ui.get_mensaje()
    );
    assert!((ui.get_opacidad() - 1.0).abs() < f32::EPSILON);
    let guardadas = nucleo::selector::Preferencias::leer(&e.rutas.selector()).unwrap();
    assert_eq!(guardadas.transparencia, 80);
    wallux_ventana::transparencia_viva(true);
    ui.invoke_cambiar_transparencia(30);
    assert!((ui.get_opacidad() - 0.7).abs() < 1e-6);
    assert_eq!(ui.get_mensaje(), "");
    ui.invoke_cambiar_transparencia(0);
    wallux_ventana::transparencia_viva(false);
    let lista: Vec<_> = ui.get_lista_pantallas().iter().collect();
    assert_eq!(lista.len(), 2);
    assert_eq!(lista[1].detalle, "1080 × 1920 · vertical");
    assert!(lista[1].proporcion > 1.0);
    assert_eq!((lista[1].encaje, lista[1].fps), (1, 15));
    ui.invoke_ajustar_pantalla(1, 2, 30, false, 40);
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    {
        let e = escritorios.lock().unwrap();
        assert_eq!(
            (e[1]["fps"].clone(), e[1]["modo"].clone()),
            (json!(30), json!(2))
        );
        assert_eq!(e[1]["silencio"], "false");
    }
    assert_eq!(ui.get_lista_pantallas().row_data(1).unwrap().fps, 30);
    ui.invoke_ajustar_pantalla(1, 2, 3, false, 40);
    assert!(ui.get_mensaje_error(), "FPS fuera de rango");
    // Mezclador: silencio y volumen sin tocar encaje ni FPS; -1 = todas.
    ui.invoke_mezclar(1, false, 70);
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    let p1 = ui.get_lista_pantallas().row_data(1).unwrap();
    assert_eq!((p1.volumen, p1.fps, p1.encaje), (70, 30, 2));
    ui.invoke_mezclar(-1, true, -1);
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    let todas: Vec<bool> = ui
        .get_lista_pantallas()
        .iter()
        .map(|p| p.silencio)
        .collect();
    assert!(todas.iter().all(|s| *s), "{todas:?}");
    assert_eq!(ui.get_lista_pantallas().row_data(1).unwrap().volumen, 70);
    ui.invoke_mezclar(-1, false, -1);
    ui.invoke_extender(true);
    assert!(ui.get_extendido());

    // Pantalla de bloqueo: de KDE hasta que Wallux pone algo (menú de la tarjeta); «igual que la
    // principal» pone la de la pantalla 0, y restaurar la deja como estaba.
    assert!(!ui.get_bloqueo_nuestra());
    ui.invoke_poner_en_bloqueo("222".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(
        bloqueo.valor("Greeter/WallpaperPlugin").as_deref(),
        Some(nucleo::bloqueo::PLUGIN_WALLUX)
    );
    assert!(ui.get_bloqueo_nuestra() && !ui.get_bloqueo_igual());
    // La pantalla 0 tiene un fondo que no está en la biblioteca: no hay qué poner.
    ui.invoke_bloqueo_seguir(true);
    assert!(
        ui.get_mensaje().contains("pantalla principal"),
        "{}",
        ui.get_mensaje()
    );
    assert!(!ui.get_bloqueo_igual());
    escritorios.lock().unwrap()[0]["workshop"] = json!("222");
    ui.invoke_bloqueo_seguir(true);
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert!(ui.get_mensaje().contains("Bosque"), "{}", ui.get_mensaje());
    assert!(ui.get_bloqueo_igual());
    ui.invoke_bloqueo_seguir(false);
    assert!(ui.get_bloqueo_nuestra() && !ui.get_bloqueo_igual());
    ui.invoke_abrir_vista(-1);
    assert_eq!(ui.get_vista(), -1);

    // Restaurar devuelve el fondo original y los ajustes de pantalla.
    ui.invoke_restaurar();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert!(!ui.get_hay_respaldo());
    assert_eq!(escritorios.lock().unwrap()[1]["workshop"], "");
    assert_eq!(escritorios.lock().unwrap()[1]["fps"], 15);
    assert_eq!(escritorios.lock().unwrap()[1]["extender"], "false");
    assert_eq!(bloqueo.valor("Greeter/WallpaperPlugin"), None);

    // Desinstalar: el menú («Desinstalar…») pide confirmar en la barra, apartado de «Poner»;
    // elegir otro fondo lo anula. El del Workshop se oculta y se abre su página de Steam.
    ElementHandle::find_by_accessible_label(&ui, "Reloj web")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    let boton = |texto: &str| ElementHandle::find_by_accessible_label(&ui, texto).next();
    assert!(boton("Desinstalar").is_none(), "sin confirmar no hay botón");
    ui.set_confirmar_desinstalar(true);
    assert!(boton("Poner").is_none(), "al confirmar, «Poner» se aparta");
    boton("Cancelar")
        .unwrap()
        .invoke_accessible_default_action();
    assert!(!ui.get_confirmar_desinstalar());
    assert_eq!(titulos(&ui).len(), 3);
    ui.set_confirmar_desinstalar(true);
    boton("Desinstalar")
        .unwrap()
        .invoke_accessible_default_action();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert!(ui.get_mensaje().contains("Desuscribirse"));
    assert_eq!(titulos(&ui), ["Bosque", "Ciudad de noche"]);
    assert_eq!(*sistema.0.borrow(), ["steam://url/CommunityFilePage/333"]);
    assert_eq!(ui.get_seleccion(), "");

    // Agregar un vídeo propio: se copia a la carpeta de Wallux y queda elegido. Cancelar el
    // diálogo no hace nada.
    let agregar = || {
        ElementHandle::find_by_accessible_label(&ui, "Agregar fondo")
            .next()
            .unwrap()
            .invoke_accessible_default_action();
    };
    agregar();
    assert_eq!(titulos(&ui).len(), 2);
    assert!(!rutas.fondos_agregados().exists());
    let video = rutas.datos.with_file_name("Mar en calma.mp4");
    std::fs::create_dir_all(video.parent().unwrap()).unwrap();
    std::fs::write(&video, b"mp4").unwrap();
    *sistema.1.borrow_mut() = Some(video);
    agregar();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(titulos(&ui), ["Bosque", "Ciudad de noche", "Mar en calma"]);
    assert_eq!(ui.get_seleccion(), "wallux-mar-en-calma");
    assert!(
        rutas
            .fondos_agregados()
            .join("wallux-mar-en-calma/video.mp4")
            .is_file()
    );
    // Un fondo agregado se desinstala como un proyecto propio: con confirmación, a la papelera.
    ui.set_confirmar_desinstalar(true);
    boton("Desinstalar")
        .unwrap()
        .invoke_accessible_default_action();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(
        sistema.0.borrow().last().unwrap(),
        &rutas
            .fondos_agregados()
            .join("wallux-mar-en-calma")
            .display()
            .to_string()
    );
    ElementHandle::find_by_accessible_label(&ui, "Abrir el Workshop")
        .next()
        .unwrap()
        .invoke_accessible_default_action();
    // «Workshop» abre el buscador (sin tocar la red hasta pulsar «Buscar»)…
    assert_eq!(ui.get_vista(), -7);
    assert!(!ui.get_ws_buscando());
    assert!(ui.get_ws_aviso().contains("Buscar"));
    // …y desde allí, «Abrir en Steam» abre el Workshop en el cliente.
    ui.invoke_abrir_workshop_steam();
    assert_eq!(
        sistema.0.borrow().last().unwrap(),
        "steam://url/SteamWorkshopPage/431960"
    );
    ui.invoke_abrir_vista(-1);
    assert_eq!(ui.get_vista(), -1);
    ui.hide().unwrap();

    // Estudio: efectos apilados, guardar como fondo nuevo y colores del tema.
    ui.invoke_abrir_estudio("111".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    assert_eq!(ui.get_vista(), -6);
    assert_eq!(ui.get_estudio_paleta().row_count(), 6);
    ui.invoke_estudio_guardar("".into());
    assert!(ui.get_mensaje_error(), "sin efectos no se guarda");
    ui.invoke_estudio_anadir(6); // Viñeta
    ui.invoke_estudio_anadir(11); // Blanco y negro
    ui.invoke_estudio_editar(1, 100, -1, false);
    let pila: Vec<String> = ui
        .get_estudio_pila()
        .iter()
        .map(|e| e.nombre.to_string())
        .collect();
    assert_eq!(pila, ["Blanco y negro", "Viñeta"]);
    ui.set_estudio_tono(120);
    ui.invoke_estudio_color();
    ui.invoke_estudio_aplicar_colores();
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    ui.invoke_estudio_guardar("Ciudad gris".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    let receta = std::fs::read_to_string(rutas.estudio()).unwrap();
    assert!(
        receta.contains("grises") && receta.contains("tono = 120"),
        "{receta}"
    );
    ui.invoke_cerrar_estudio();
    assert!(
        titulos(&ui).contains(&"Ciudad gris".to_owned()),
        "{:?}",
        titulos(&ui)
    );
    ui.invoke_abrir_estudio("111".into());
    assert_eq!(
        ui.get_estudio_pila().row_count(),
        2,
        "la receta se recuerda"
    );
    ui.invoke_cerrar_estudio();

    // Vista previa al pasar el ratón: sin miniaturas no arranca ffmpeg, y se puede apagar.
    assert!(ui.get_previa_al_pasar());
    ui.invoke_pasar_por("111".into(), true);
    ui.invoke_pasar_por("111".into(), false);
    assert_eq!(ui.get_vivo_id(), "");
    ui.invoke_cambiar_previa_al_pasar(false);
    assert!(!ui.get_previa_al_pasar());
    let preferencias = std::fs::read_to_string(rutas.selector()).unwrap();
    assert!(
        preferencias.contains("sin_previa_al_pasar = true"),
        "{preferencias}"
    );

    // Teclas configurables y buscador de Ajustes.
    assert_eq!(ui.get_teclas_selector().row_count(), 4);
    ui.invoke_cambiar_tecla(0, "z".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    ui.invoke_cambiar_tecla(3, "z".into());
    assert!(ui.get_mensaje_error(), "z ya es de azar");
    assert_eq!(ui.get_teclas_selector().row_data(0).unwrap().tecla, "z");
    ui.invoke_buscar_ajuste("batería".into());
    let visibles: Vec<bool> = ui.get_grupos_ajustes().iter().collect();
    assert_eq!(visibles.iter().filter(|v| **v).count(), 2);
    assert!(visibles[4] && visibles[9], "Reglas y Reproducción");
    ui.invoke_buscar_ajuste("lock".into());
    assert!(ui.get_grupos_ajustes().row_data(7).unwrap());
    ui.invoke_buscar_ajuste("xyz".into());
    assert!(ui.get_sin_ajustes());
    ui.invoke_buscar_ajuste("".into());
    assert!(!ui.get_sin_ajustes());

    // Opciones al estilo de Wallpaper Engine: calidad y avanzado van a opciones.toml.
    ui.invoke_cambiar_opcion("texturas".into(), "1".into());
    assert!(!ui.get_mensaje_error(), "{}", ui.get_mensaje());
    let opciones = std::fs::read_to_string(rutas.config.join("opciones.toml")).unwrap();
    assert!(
        opciones.contains("texturas = \"mitad\"") && opciones.contains("calidad = \"propia\""),
        "{opciones}"
    );
    let texturas = ui
        .get_opciones_calidad()
        .iter()
        .find(|p| p.clave == "texturas")
        .unwrap();
    assert!(texturas.cambiada && texturas.indice == 1);
    assert!(ui.get_opciones_reproduccion().row_count() > 5);
    ui.invoke_opcion_original("texturas".into());
    assert!(
        std::fs::read_to_string(rutas.config.join("opciones.toml"))
            .unwrap()
            .contains("texturas = \"completa\"")
    );
    ui.invoke_opciones_de_fabrica();
    assert!(!rutas.config.join("opciones.toml").exists());

    // Organizar el selector desde Ajustes.
    assert_eq!(ui.get_sel_tamano(), 100);
    ui.invoke_cambiar_disposicion(80, 50, true, false);
    let d = nucleo::selector::Preferencias::leer(&rutas.selector())
        .unwrap()
        .disposicion;
    assert_eq!(
        (d.tamano, d.altura, d.barra_abajo, d.sin_ayuda),
        (80, 50, true, true)
    );
    assert!(ui.get_sel_barra_abajo() && !ui.get_sel_ayuda());

    // Lo que salió de las teclas del selector: modos de M, orden, curva, animaciones y perfil.
    assert_eq!(ui.get_modos().row_count(), 5);
    assert!(
        ui.get_modos().row_data(0).unwrap().activo,
        "Carrusel, de fábrica"
    );
    ui.invoke_alternar_modo(2, false);
    ui.invoke_cambiar_opcion_selector(0, 1);
    ui.invoke_cambiar_opcion_selector(1, 2);
    ui.invoke_cambiar_opcion_selector(2, 1);
    ui.invoke_cambiar_opcion_selector(3, 2);
    let p = nucleo::selector::Preferencias::leer(&rutas.selector()).unwrap();
    assert!(!p.modos_en_uso().contains(&nucleo::selector::Modo::Abanico));
    assert_eq!(p.orden, nucleo::selector::Orden::Nombre);
    assert_eq!(p.curva, nucleo::selector::Curva::Cinta);
    assert_eq!(p.entrada, nucleo::selector::Entrada::Subir);
    assert_eq!(p.al_poner, nucleo::selector::AlPoner::Expandir);
    assert_eq!(ui.get_sel_opciones().row_data(1), Some(2));
    ui.invoke_cambiar_opcion_selector(4, 7);
    assert!(ui.get_mensaje_error(), "ese perfil no existe");
    ui.invoke_cambiar_opcion_selector(3, 0);

    // Optimizar imágenes al agregarlas.
    assert!(ui.get_optimizar_activo());
    assert_eq!(ui.get_optimizar_lado(), 2, "3840 px por defecto");
    ui.invoke_cambiar_optimizar(true, 1);
    assert_eq!(ui.get_optimizar_lado(), 1);
    let agregar = std::fs::read_to_string(rutas.agregar()).unwrap();
    assert!(agregar.contains("lado_maximo = 2560"), "{agregar}");
}

fn tecla(ui: &wallux_ventana::Selector, tecla: Key) {
    let texto: slint::SharedString = tecla.into();
    ui.window().dispatch_event(WindowEvent::KeyPressed {
        text: texto.clone(),
    });
    ui.window()
        .dispatch_event(WindowEvent::KeyReleased { text: texto });
}

fn teclear(ui: &wallux_ventana::Selector, texto: &str) {
    for c in texto.chars() {
        let texto: slint::SharedString = c.to_string().into();
        ui.window().dispatch_event(WindowEvent::KeyPressed {
            text: texto.clone(),
        });
        ui.window()
            .dispatch_event(WindowEvent::KeyReleased { text: texto });
    }
}

fn favoritos(ui: &wallux_ventana::Selector) -> Vec<bool> {
    ui.get_cartas().iter().map(|c| c.favorito).collect()
}

/// Favoritos, tipo, búsqueda, orden, detalles, azar y rejilla. Empieza y acaba en «Ciudad de
/// noche» (posición 1 de la biblioteca).
fn vista_del_selector(ui: &wallux_ventana::Selector, rutas: &Rutas) {
    teclear(ui, "f");
    assert_eq!(favoritos(ui), [false, true, false]);
    let guardadas = nucleo::selector::Preferencias::leer(&rutas.selector()).unwrap();
    assert!(guardadas.es_favorito("111"));
    teclear(ui, "F");
    assert_eq!(ui.get_cartas().row_count(), 1, "solo favoritos");
    assert!(ui.get_filtros().contains("solo favoritos"));
    teclear(ui, "F");
    assert_eq!(ui.get_cartas().row_count(), 3);
    assert_eq!(ui.get_actual(), 1, "se queda en el elegido");

    tecla(ui, Key::Tab);
    assert!(ui.get_filtros().contains("Tipo: Escena"));
    assert_eq!(ui.get_cartas().row_count(), 1);
    for _ in 0..3 {
        tecla(ui, Key::Tab);
    }
    assert!(
        !ui.get_filtros().contains("Tipo"),
        "sin filtro, sin pastilla"
    );
    assert_eq!(ui.get_cartas().row_count(), 3);

    teclear(ui, "/");
    assert!(ui.get_buscando());
    teclear(ui, "reloj");
    assert_eq!(ui.get_cartas().row_count(), 1);
    assert_eq!(ui.get_cartas().row_data(0).unwrap().titulo, "Reloj web");
    tecla(ui, Key::Return);
    assert!(!ui.get_buscando());
    assert_eq!(ui.get_busqueda(), "reloj");
    teclear(ui, "/");
    tecla(ui, Key::Escape);
    assert!(!ui.get_buscando());
    assert_eq!(ui.get_busqueda(), "");
    assert_eq!(ui.get_cartas().row_count(), 3);
    assert_eq!(ui.get_actual(), 2, "sigue en Reloj web");
    tecla(ui, Key::LeftArrow);

    teclear(ui, " ");
    assert!(ui.get_volteada());
    assert!(ui.get_detalles().contains("Cyberpunk"));
    tecla(ui, Key::Escape);
    assert!(
        !ui.get_volteada(),
        "Esc da la vuelta a la tarjeta sin cerrar"
    );

    // Sus colores, desde el reverso (segunda acción).
    teclear(ui, " ");
    tecla(ui, Key::DownArrow);
    tecla(ui, Key::Return);
    assert!(
        ui.get_mensaje()
            .contains("Colores de «Ciudad de noche» puestos"),
        "{}",
        ui.get_mensaje()
    );
    ui.set_mensaje("".into());
    tecla(ui, Key::Escape);

    teclear(ui, "r");
    assert_ne!(ui.get_actual(), 1, "al azar, otro distinto");
    tecla(ui, Key::Home);

    teclear(ui, "m");
    assert!(ui.get_rejilla());
    assert!(ui.get_columnas() > 2);
    tecla(ui, Key::DownArrow);
    assert_eq!(ui.get_actual(), 2, "una fila abajo, sin pasar del último");
    tecla(ui, Key::UpArrow);
    assert_eq!(ui.get_actual(), 0);
    assert_eq!(
        ui.get_lista(),
        "Biblioteca",
        "en la rejilla ↑ ↓ no cambian de lista"
    );
    // M recorre solo los modos elegidos en Ajustes (de fábrica: carrusel, rejilla, abanico,
    // rebanadas y muro, con filas); de vuelta al carrusel.
    for (modo, filas) in [(3, false), (8, false), (9, true)] {
        teclear(ui, "m");
        assert_eq!(ui.get_modo(), modo);
        assert_eq!(ui.get_cuadricula(), filas, "modo {modo}");
        assert!(
            ui.get_mensaje().starts_with("Modo: "),
            "{}",
            ui.get_mensaje()
        );
        tecla(ui, Key::RightArrow);
        tecla(ui, Key::LeftArrow);
        assert_eq!(ui.get_actual(), 0);
    }
    teclear(ui, "m");
    assert!(!ui.get_rejilla());
    assert_eq!(ui.get_modo(), 0);
    teclear(ui, "M");
    assert_eq!(ui.get_modo(), 9, "Mayús+M, el anterior");
    teclear(ui, "m");
    let guardadas = nucleo::selector::Preferencias::leer(&rutas.selector()).unwrap();
    assert_eq!(guardadas.modo, nucleo::selector::Modo::Carrusel);
    // Las teclas que se fueron a Ajustes ya no hacen nada.
    for t in ["a", "A", "k", "s", "c", "o", "p", "l", "t"] {
        teclear(ui, t);
    }
    assert_eq!(ui.get_modo(), 0);
    assert!(!ui.get_buscando() && !ui.get_etiquetando());
    ui.set_mensaje("".into());
    tecla(ui, Key::RightArrow);
}

fn selector_con_teclado() {
    let e = Entorno::nuevo();
    let ui = montar_selector(OpcionesSelector {
        rutas: e.rutas.clone(),
        shell: e.shell(),
        pantalla: Some(1),
        miniaturas: false,
        colores: Rc::new(ColoresFalsos::default()),
    })
    .unwrap();
    ui.window()
        .set_size(slint::LogicalSize::new(1920.0, 1080.0));
    ui.show().unwrap();
    assert_eq!(ui.get_pantalla(), "Pantalla 1");
    assert_eq!(ui.get_lista(), "Biblioteca");
    assert_eq!(ui.get_actual(), 0);
    assert_eq!(ui.get_cartas().row_count(), 3);

    tecla(&ui, Key::RightArrow);
    tecla(&ui, Key::RightArrow);
    tecla(&ui, Key::RightArrow);
    assert_eq!(ui.get_actual(), 2, "no pasa del último");
    tecla(&ui, Key::LeftArrow);
    assert_eq!(
        ui.get_cartas().row_data(1).unwrap().titulo,
        "Ciudad de noche"
    );

    tecla(&ui, Key::DownArrow);
    assert_eq!(ui.get_lista(), "Fondoslinux (Wallpaper Engine)");
    assert_eq!(ui.get_cartas().row_count(), 1);
    tecla(&ui, Key::UpArrow);
    assert_eq!(ui.get_lista(), "Biblioteca");
    assert_eq!(ui.get_actual(), 0);

    tecla(&ui, Key::RightArrow);
    assert_eq!(ui.get_actual(), 1, "tras volver a la biblioteca");
    vista_del_selector(&ui, &e.rutas);
    tecla(&ui, Key::Return);
    let puestos: Vec<Value> = e
        .escritorios
        .lock()
        .unwrap()
        .iter()
        .map(|d| d["workshop"].clone())
        .collect();
    assert_eq!(
        puestos,
        [json!("1"), json!("111")],
        "solo cambia la pantalla 1"
    );
    let guardadas = nucleo::selector::Preferencias::leer(&e.rutas.selector()).unwrap();
    assert_eq!(guardadas.recientes, ["111"]);
}

/// Filtros de forma, color y carpeta, panel de etiquetas, acciones del reverso y perfiles.
fn selector_filtros_etiquetas_y_reverso() {
    let e = Entorno::nuevo();
    let mut propias = nucleo::propias::Propias::default();
    propias.crear("Mía").unwrap();
    propias.guardar(&e.rutas.playlists_propias()).unwrap();
    let ui = montar_selector(OpcionesSelector {
        rutas: e.rutas.clone(),
        shell: e.shell(),
        pantalla: Some(1),
        miniaturas: false,
        colores: Rc::new(ColoresFalsos::default()),
    })
    .unwrap();
    ui.window()
        .set_size(slint::LogicalSize::new(1920.0, 1080.0));
    ui.show().unwrap();
    assert_eq!(ui.get_cartas().row_count(), 3);
    assert!(ui.get_cartas().iter().any(|c| c.insignia == "WE"));

    // Etiquetas (primera acción del reverso): la escrita se añade al elegido y se puede filtrar
    // por ella.
    let elegido = ui.get_cartas().row_data(0).unwrap().id.to_string();
    abrir_etiquetas(&ui);
    assert!(ui.get_etiquetas().iter().any(|t| t.nombre == "Anime"));
    teclear(&ui, "Paisaje");
    tecla(&ui, Key::Return);
    let guardadas = nucleo::etiquetas::Etiquetas::leer(&e.rutas.etiquetas()).unwrap();
    assert_eq!(
        guardadas.de(&elegido).collect::<Vec<_>>(),
        ["Paisaje"],
        "{}",
        ui.get_mensaje()
    );
    let fila = ui
        .get_etiquetas()
        .iter()
        .position(|t| t.nombre == "Paisaje")
        .unwrap();
    assert!(ui.get_etiquetas().row_data(fila).unwrap().propia);
    ui.set_etiqueta_actual(i32::try_from(fila).unwrap());
    tecla(&ui, Key::Return);
    assert!(ui.get_filtros().contains("Etiquetas: Paisaje"));
    assert_eq!(ui.get_cartas().row_count(), 1);
    tecla(&ui, Key::Escape);
    assert!(!ui.get_etiquetando());

    // Reverso: la última acción añade el elegido a la playlist propia.
    teclear(&ui, " ");
    assert!(ui.get_volteada());
    let acciones: Vec<String> = ui.get_acciones().iter().map(|a| a.to_string()).collect();
    assert_eq!(acciones.last().unwrap(), "Añadir a «Mía»");
    for _ in 1..acciones.len() {
        tecla(&ui, Key::DownArrow);
    }
    tecla(&ui, Key::Return);
    assert!(ui.get_mensaje().contains("Añadido"), "{}", ui.get_mensaje());
    let mias = nucleo::propias::Propias::leer(&e.rutas.playlists_propias()).unwrap();
    assert_eq!(
        mias.buscar("Mía").unwrap().fondos,
        std::slice::from_ref(&elegido)
    );
    assert!(ui.get_detalles().contains("Puesto desde Wallux: 0 veces"));
    tecla(&ui, Key::Escape);

    quitar_filtro_de_etiqueta(&ui);
    ui.hide().unwrap();
}

/// Espacio y la primera acción del reverso: el panel de etiquetas.
fn abrir_etiquetas(ui: &wallux_ventana::Selector) {
    teclear(ui, " ");
    assert!(ui.get_volteada());
    assert_eq!(ui.get_acciones().row_data(0).unwrap(), "Etiquetas…");
    tecla(ui, Key::Return);
    assert!(ui.get_etiquetando());
    assert!(!ui.get_volteada());
}

/// Quita el filtro de etiqueta.
fn quitar_filtro_de_etiqueta(ui: &wallux_ventana::Selector) {
    // Se quita el filtro de etiqueta.
    abrir_etiquetas(ui);
    let fila = ui
        .get_etiquetas()
        .iter()
        .position(|t| t.nombre == "Paisaje")
        .unwrap();
    ui.set_etiqueta_actual(i32::try_from(fila).unwrap());
    tecla(ui, Key::Return);
    tecla(ui, Key::Escape);
    assert_eq!(ui.get_cartas().row_count(), 3);
}
