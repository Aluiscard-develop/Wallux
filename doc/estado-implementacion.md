# Estado de implementación

## Gestor en Rust (actual)

| Hito | Estado | Verificado con |
|---|---|---|
| R0 — Cimientos | hecho | Workspace, CI y hooks de Cargo; pruebas de concepto abajo |
| R1 — Leer la biblioteca | hecho | `wallux fondos`: 105 fondos (Workshop + proyectos); `playlists`: «Fondoslinux», 55 instalados y 12 que faltan |
| R2 — Poner un fondo | hecho | `wallux poner` en el escritorio real: 0,02 s, 4,3 MB de pico; respaldo en `estado.json` |
| R3 — Rotador | hecho | Escritorio real: reproducir en la pantalla 1, siguiente/anterior, cambio a mano detectado, retoma tras reiniciar |
| R4 — Ventana: biblioteca | hecho | Capturas; miniaturas en caché |
| R5 — Buscar y filtrar | hecho | Prueba de interfaz (texto, tipo, etiqueta) |
| R6 — Ventana: reproducir | hecho | Prueba de interfaz (aviso sin rotador) + rotador real por CLI |
| R7 — Playlists propias | hecho | Prueba de interfaz: crear, añadir, ajustar, renombrar, quitar, borrar |
| R8 — Empaquetado y medida | hecho | `empaquetado/instalar.sh` en la PC; medidas abajo |
| W1 — Pausa automática | hecho, sin probar en el fondo de Plasma | Configuración del fondo «Wallux» → «Pausa automática»: parar con pantalla completa (por defecto), maximizada o cualquier ventana de esa pantalla; ventanas que no cuentan (app o título, con `*`); pausar con la pantalla bloqueada (por defecto); con batería o GameMode, pausar o solo silenciar; espera al seguir (1 s por defecto). Regla pura en `ui/pausa.js` con 13 pruebas (`qmltestrunner -platform offscreen -input empaquetado/plasma/prueba/tst_pausa.qml`). `Tapado.qml` da las ventanas (probado fuera de Plasma en la PC: lee app, título y maximizada de las ventanas reales); `Sistema.qml` pregunta cada 3 s por D-Bus (`org.kde.plasma.workspace.dbus`, no escucha señales) solo lo que se usa (probado: bloqueo y batería leen `false`; sin GameMode cuenta como no). Si el fondo se ve, la pausa deja foto como `wallux pausar`; si no, se para sin foto. Silenciar una escena: `Silencio(nodo, si)` en el D-Bus de `wallux-render` (prueba de `Silencios`; la llamada llega al servicio, falta reiniciarlo con el binario nuevo). Falta: verlo en Plasma real (caché QML). El rotador no cambia |
| R22 — Selector como skwd-wall: biblioteca y modos | hecho, sin probar en la PC | Ideas de skwd-wall (MIT) en Rust. Núcleo: `metadatos` (resolución de escenas por `scene.json` suelto o dentro de `scene.pkg` leyendo solo la tabla; de MP4 por `tkhd`/`mvhd`; contraste, colorido y detalle de la vista previa a 48×48), `etiquetas` (propias, en `etiquetas.toml`), condiciones de búsqueda (`filtro::Condicion`), órdenes y filtros nuevos, perfiles, curva y `agrupar` (Colección); 6 pruebas nuevas. Ventana: caché `metadatos.tsv` (sustituye a `colores.tsv`), panel de etiquetas, acciones del reverso (`wl-copy`/`xclip`, `xdg-open`), insignias, perfiles en Ajustes, `vigilar` (fecha de las carpetas en el temporizador que ya había: sin hilos ni inotify; el rotador no cambia) y modos Muro, Colección, Arena (granos en Slint solo mientras cae, ~1 s) y Diamantes. Prueba de interfaz con teclas S/C/O/E/P/K, panel y reverso; capturas con Xvfb |
| R23 — Playlists filtradas (bloque B de skwd-wall) | hecho, sin probar en la PC | `PlaylistPropia.filtro` en `playlists.toml`; `propias::resolver_filtros` llena `ids` con los fondos de la biblioteca que pasan el filtro, al recargar (rotador, ventana y selector). Las condiciones de medidas (color, forma, resolución…) leen `metadatos.tsv` (`metadatos::Cache`, la que llena la ventana) y, si falta un fondo, su archivo; solo si alguna playlist es filtrada y su filtro las usa, así que el rotador no cambia de memoria sin playlists filtradas. CLI `wallux propia filtrar`; ventana «Llenar sola con». 1 prueba nueva |
| R24 — Reglas de automatización (bloque B de skwd-wall) | hecho, sin probar en la PC | `nucleo::reglas` (puro): `reglas.toml` con condiciones en texto (misma forma que la búsqueda: espacio = y, `a\|b` = o, `-` = no; lista en `cuando` = cualquiera), sol por la fórmula de la NOAA, y `elegir` (la primera que se cumple manda en su pantalla). `wallux::sensores`: hora local con `chrono` (zona de `/etc/localtime`, sin `unsafe`) y batería de `/sys/class/power_supply` solo si alguna regla la usa; las pantallas se cuentan por D-Bus solo si alguna regla las usa. El rotador las mira al cambiar el minuto y tras «recargar»; la acción se hace al entrar la regla y no se repite (una playlist que ya suena no se reinicia). RSS del rotador medido en release: 4,4 MB con y sin reglas (sin cambio). CLI `wallux reglas`; ventana: grupo «Reglas» en Ajustes. 5 pruebas nuevas |
| R25 — Fijar pantalla, comandos al poner y ahorro con batería (bloque B de skwd-wall) | hecho, sin probar en la PC | `Estado.fijadas` + `Peticion::Fijar`: `aplicar` sin pantalla se salta las fijadas (y la de bloqueo solo sigue a la 0 si no está fijada). `nucleo::comandos` (`comandos.toml`, marcadores ya citados para `sh -c`); el servicio los lanza sin esperar (tope 16 a la vez) y el rotador los recoge en cada vuelta (`try_wait`, sin hilos). Acciones de regla `pausar`/`reanudar` (`CambioPantalla.pausa`). Falta de skwd-wall: fondo por escritorio virtual de KWin (necesita un script de KWin que avise; queda para después). 3 pruebas nuevas |
| R26 — Vídeo del selector por la gráfica | hecho, sin probar en la PC | `vivo.rs`: el códec sale de `stsd` (`metadatos::codec_mp4`, sin procesos); con NVIDIA, `*_cuvid` con `-crop` a 16:9 y `-resize 640x360` en la gráfica; con `/dev/dri/renderD128`, `scale_vaapi` + `hwdownload` y recorte del cuadro ya pequeño; si una vía no da el primer cuadro se prueba la siguiente y al final el procesador. Antes (medido en su PC): Wallux 25–40 % + ffmpeg 24–63 % de CPU decodificando en el procesador; falta medir en su RTX 2060 Super. 2 pruebas nuevas |
| R27 — 44 transiciones (bloque C de skwd-wall; 36 desde R52) | hecho, sin probar en Plasma | 16 efectos nuevos en `transicion.frag` (28–43: familias arena, dibujo y estudio, más espiral, gota, burbujas, rasgado y telón), escritos desde cero; `.qsb` recompilado con `pyside6-qsb` (PySide6-Essentials en un venv; necesita libegl1). Revisados cuadro a cuadro con `cuadros-fijos.py` en Xvfb + llvmpipe. Siguen sin coste en reposo |
| R28 — Estudio de efectos y colores (bloque C de skwd-wall) | hecho, sin probar en la PC | `nucleo::efectos` (puro, sin dependencias nuevas): 13 efectos sobre RGBA en orden (desenfoque de caja en 3 pasadas, giro de tono de Rodrigues, grano xorshift). `tema::AjustesColor` + `paleta_con` (tono, saturación, contraste, calidez, claro). `nucleo::estudio` guarda recetas y colores por fondo en `estudio.toml`. Ventana: vista «Estudio» (−6): trabaja sobre una muestra de ≤960 px y guarda a ≤3840 px como fondo nuevo con `agregar` (etiqueta «Estudio»); vídeos usan un cuadro sacado con ffmpeg. Colores a Plasma por `kde::colores`. El rotador no cambia. 3 pruebas nuevas + recorrido en la prueba de interfaz |
| R29 — Vista previa al pasar el ratón (bloque D de skwd-wall) | hecho, sin probar en la PC | `pasar.rs` en la ventana: `changed has-hover` de cada tarjeta avisa; tras 450 ms arranca `vivo` (el mismo de R26, NVDEC/VA-API) solo para esa tarjeta, una a la vez, y la miniatura sigue hasta el primer cuadro. Al salir, cambiar de sección o apagarlo se suelta el `Vivo` (termina el hilo y ffmpeg). Preferencia `sin_previa_al_pasar` en `selector.toml`. El rotador no cambia |
| R30 — Optimizar imágenes al agregarlas (bloque D de skwd-wall) | hecho, sin probar en la PC | `nucleo::agregar::Optimizar` (`agregar.toml`: activo, lado_maximo 3840, calidad 90) y `agregar_con` con un ajuste que pone quien llama (el núcleo no decodifica). `wallux::optimizar` (crate `image` con bmp/jpeg/png/webp): reduce con CatmullRom y guarda JPEG, o PNG si hay transparencia; solo si se redujo u ocupa menos; los GIF no se tocan. Una PNG de 7680×4320 tarda 1,2 s en release. Lo usan `wallux agregar`, «Agregar fondo…» y el Estudio. RSS del rotador medido en release tras enlazar `image`: sin cambio (no lo carga). 4 pruebas nuevas |
| R31 — Organizar el selector en pantalla (bloque D de skwd-wall) | hecho, sin probar en la PC | `selector::Disposicion` en `selector.toml` (tamaño 60–140 %, altura del centro 25–65 %, barra abajo, sin ayuda). El selector escala `ancho-grande` y `celda`, mueve `centro-y`, la barra y el arranque de las cuadrículas; tecla L entra en «organizar» (las teclas mueven y Enter/Esc guardan). En la ventana, grupo «Selector en pantalla» en Ajustes. Con teclado en vez de arrastrar: el selector se maneja con teclado. 1 prueba nueva + recorridos en la de interfaz |
| R32 — Teclas configurables y buscador de ajustes (bloque D de skwd-wall) | hecho, sin probar en la PC | `nucleo::teclas`: 13 acciones con tecla de un carácter (Mayús = variante), sin repetir ni pisar las reservadas; solo las cambiadas van a `selector.toml` (`[teclas]`). El selector compara con `teclas`/`teclas-mayus` en vez de letras fijas y Rust rehace la ayuda si hay cambios. Ajustes: grupo «Teclas del selector» y buscador arriba (cada grupo con sus palabras en español e inglés, sin tildes). 2 pruebas nuevas + interfaz |
| R33 — Mezclador de audio (bloque D de skwd-wall) | hecho, sin probar en la PC | Grupo «Mezclador» arriba en Pantallas: por pantalla, silencio y volumen (al soltar) con `Peticion::Ajustar` que solo lleva `silencio`/`volumen`, así encaje y FPS no se tocan; «Silenciar todas» / «Sonido en todas» van sin pantalla. Sin cambios en el rotador. Prueba en la de interfaz |
| R34 — Arreglos tras probar en la PC (skwd-wall) | hecho, sin probar en la PC | Probado en Hellsing (develop cc4852a): 234 pruebas, CLI, reglas, optimizar (8K→3840 en 1,2 s), NVDEC (`h264_cuvid`) y Ajustes/Pantallas bien. Arreglado: (1) en Rebanadas no se anima el fondo (el abanico lo tapa y el renderizador por software repintaba la pantalla entera a 24 cuadros/s: 30–93 % de CPU) y si la biblioteca cambia con la misma elegida no se relanza ffmpeg; (2) un PNG plano reducido se prueba también en PNG; (3) `wallux reglas crear --pantalla N` rechaza pantallas que Plasma no tiene. **RSS del rotador**: medido aislado en release, 4,25 → 4,67 MB al enlazar `image` (R30, binario 2,6 → 3,4 MB); el aumento es casi todo `Private_Clean` (páginas del binario, recuperables), memoria anónima +24 kB. En su PC, 5,4 MB con D-Bus. Si molesta, se puede sacar `optimizar` a `wallux-ventana` |
| R35 — Clics y música en las escenas (de WE, Lively y Plash) | hecho, sin probar en la PC | Los fondos web ya tenían ratón y MPRIS; faltaba en SceneScript. `wallux-render` publica `Clic(tipo, "x y")` y `Medio(tipo, json)` en su D-Bus (`raton.rs`: lista numerada de avisos, 64 guardados; la escena nueva recibe la música de ahora y no los clics viejos). `Avisos.qml` (cargado por `Escena.qml`) cuenta el botón izquierdo donde no hay icono ni widget (`capa.js`, compartido con `Web.qml`) y la música de `Musica.qml`. El preludio llama `cursorDown/Up/Click/Enter/Leave/Move` en la capa de más arriba bajo el cursor (rectángulo sin el giro; solo capas con guion que escuche al ratón) y `mediaStatus/Properties/Playback/Timeline/ThumbnailChanged` en todos; colores de la carátula con la paleta de `nucleo::tema` si la carátula es `file://`. 4 pruebas nuevas |
| R36 — Reglas por programa, escritorio virtual y tema (de Lively y Smart Video Wallpaper; B15 de skwd-wall) | hecho, sin probar en la PC | Condiciones `programa:krita` (`/proc/*/comm` y el nombre del primer argumento, normalizados; `comm` corta a 15 letras y se aceptan los dos), `escritorio:2` (`org.kde.KWin.VirtualDesktopManager`: `current` y `desktops`, posición desde 1) y `tema:oscuro\|claro` (luz de `[Colors:Window] BackgroundNormal` en `kdeglobals`). Solo si alguna regla las usa, el rotador mira cada 2 s en vez de cada minuto; sin ellas no cambia nada. Fondo por escritorio virtual = una regla `escritorio:N → fondo:<id>` por escritorio. 3 pruebas nuevas |
| R37 — Fondos de shader (de Lively) | hecho, probado en Chromium | `wallux agregar x.frag` (o `.glsl`, `.fs`, `.shader`) crea una página WebGL (`nucleo/src/plantillas/shader.html`): estilo Shadertoy (`mainImage`, WebGL2, `iTime`, `iResolution`, `iMouse`, `iFrame`, `iDate`) o GLSL Sandbox (`main`, `time`, `resolution`, `mouse`); propiedades «Tamaño de la imagen» (25–100 %) y «Velocidad»; FPS del fondo. Sin `iChannel`. Probado con los dos estilos en Chromium (SwiftShader). 1 prueba nueva |
| R38 — Cámara lenta en vez de pausa y velocidad (de Smart Video Wallpaper) | hecho, sin probar en Plasma | Claves `Velocidad` (10–400 %), `EnVezDePausa` (`pausar`/`lento`) y `VelocidadLenta` (5–90 %) en la configuración del fondo «Wallux». `pausa.js` devuelve `lento` en vez de una pausa con foto (ventana, batería, GameMode); pantalla completa y bloqueo paran igual. Vídeo: `playbackRate`; escena: D-Bus `Velocidad(nodo, v)` → `Orden::Velocidad`, reloj de la escena con base y velocidad (a 1 sigue con `inicio`, así casan los trozos de un extendido). `tst_pausa.qml` con una prueba más (pasada con un arnés de Node; aquí no hay qmltestrunner) |
| R39 — Datos del sistema para fondos web (de Lively) | hecho, sin probar en la PC | `/sistema` en el servidor de `oyentes.rs`: una vez por segundo y solo con alguien escuchando, CPU (`/proc/stat`), memoria, red, gráfica (`gpu_busy_percent`; con NVIDIA, `nvidia-smi` cada 2 s), temperatura (`k10temp`/`coretemp`/`zenpower` o zona 0) y batería. Nombres de Lively (`livelySystemInformation(texto)`) más `Temperatura` y `Bateria`; también `wallpaperRegisterSystemListener(f)`. 2 pruebas nuevas |
| R40 — `wallux captura` (de linux-wallpaperengine) | hecho, sin probar en la PC | Escena: `wallux-render captura` a la resolución de la pantalla; vídeo: un cuadro de `ffmpeg` recortado; web: Chromium `--headless --screenshot`; si falta el programa, la vista previa. 2 pruebas nuevas |
| R41 — Colores para otras apps y luces RGB (de pywal y WE) | hecho, sin probar en la PC | Al poner un tema (`kde::colores::poner`): `colors.json`, `colors.sh`, `colors.css`, `colors-kitty.conf` en `~/.cache/wallux/colores` y `Wallux.colorscheme` de Konsole (`nucleo::tema::terminal`: 16 colores, tonos de siempre un 15 % hacia el acento). `%color%` en `comandos.toml` (clave de color de `metadatos.tsv`, leída solo si algún comando la usa) y `wallux rgb si\|no` con `openrgb --mode static --color %color%`. 2 pruebas nuevas |
| R42 — Salvapantallas (de Lively y WE) | hecho, sin probar en la PC | `wallux salvapantallas MIN\|no` (`salvapantallas.toml`). El rotador lanza aparte `wallux salvapantallas vigilar MIN` (y lo relanza si cae, como mucho una vez por minuto): en Wayland, `ext-idle-notify-v1` (crates `wayland-client`/`wayland-protocols`, ya en el árbol por Slint); en X11, `GetSessionIdleTime` cada 2 s (en Wayland KDE siempre da 0, bug 449488). Al pasar el tiempo, `showDesktop(true)` de KWin; al volver, `false`. **RSS del rotador** (R35–R42 juntos, aislado en release, mismo contenedor): 4,79 → 5,12 MB; casi todo páginas del binario (3,4 → 3,7 MB), memoria anónima +8 kB. El vigilante es otro proceso y solo existe si el salvapantallas está activo. 2 pruebas nuevas |
| R43 — Encaje automático | hecho, probado con PySide6 en Xvfb (imagen y vídeo), sin probar en Plasma | `Encaje::Auto` (`DisplayMode` 3, nuevo por defecto en `main.xml` y en `AjustesPantalla`). Regla en `nucleo::estado::elegir_encaje` y en `contents/ui/encaje.js`: si al recortar se pierde ≤ 40 % (`PERDIDA_MAXIMA`), recorta; si no, ajusta y `Difuso.qml` pone detrás una copia (`ShaderEffectSource` a ¼, `MultiEffect` desenfoque 64, brillo −0,25) agrandada hasta cubrir. Vídeo usa `sourceRect`/`contentRect` del `VideoOutput`; imagen, `sourceSize`/`paintedWidth`. Escenas: recorta (`geometria.rs`). Extendido: recorta. Al plugin de Wallpaper Engine se le escribe 1 (recortar) en `script_escribir`. Rotador sin cambios. 2 pruebas nuevas |
| R44 — Cambiar al terminar el vídeo (de waywallen) | hecho, sin probar en la PC | `al_terminar` en `ajustes` de cada playlist (de Wallpaper Engine en `[[we]]` de `playlists.toml`, y propias). `servicio::espera_de`: con un vídeo, lo que dura (`metadatos::leer_archivo`, cabecera MP4) + 1 s, mínimo 10 s; si no se sabe, el intervalo. CLI `--al-terminar si\|no` en `intervalo` y `propia ajustar`; ventana: casilla «Vídeos: hasta que terminen». 1 prueba nueva |
| R45 — Pausa por ventana con foco y al sonar otra app (de waywallen) | hecho, regla probada con `tst_pausa.qml` (16 pruebas), sin probar en Plasma | `pausa.js`: nivel «foco» (la ventana activa de esa pantalla) y `porSonido` (pausar o silenciar). `Tapado.qml` da `IsActive`; `Sonido.qml` (MPRIS, `Mpris2Model`) solo se carga si «Al sonar otra app» ≠ nada; excepciones por `desktopEntry` o nombre. Claves `AlSonar`, `SonidoExcluido` |
| R46 — Preajustes de propiedades (de waywallen) | hecho, sin probar en la PC | `nucleo::ajustes_fondo`: `config/preajustes/<id>.json` con nombre → propiedades. `wallux propiedades <id> --guardar-preajuste\|--usar-preajuste\|--borrar-preajuste N`; fila de preajustes en Propiedades de la ventana. 2 pruebas nuevas |
| R47 — Estado (de waywallen) | hecho, sin probar en la PC | `wallux salud [--json] [--sin-red] [--reiniciar-render]`: servicios (`systemctl --user show`), RSS de `/proc`, ritmo de cuadros p50/p95/p99 de `wallux-render` (D-Bus `Ritmo()`, `ritmo.rs`, huecos > 2 s no cuentan), últimos registros de journald y versión nueva en GitHub (curl, 4 s). Ventana: grupo «Estado» en Ajustes, mira en otro hilo. 3 pruebas nuevas |
| R48 — Lienzos, girar y voltear (de waywallen) | hecho, giro probado con PySide6 en Xvfb, sin probar en Plasma | `AjustesPantalla.giro` (0/90/180/270) y `voltear` (no/h/v/hv), claves `Giro`/`Voltear`. `wallux lienzo N N…` junta pantallas en un fondo extendido (`SpanScreens` + `Lienzo` «x,y,w,h;…»), `--quitar` lo deshace. `main.qml` gira con un `Item` que envuelve el `Loader`; el renderizador cambia ancho y alto a 90/270. Ventana: combos en Pantallas. 1 prueba nueva |
| R49 — Explorar el Workshop (de waywallen) | hecho, probado con un `curl` falso (el proxy de la sesión no deja llegar a Steam), sin probar en la PC | `wallux::workshop`: la búsqueda lee la página pública del Workshop (los enlaces `filedetails/?id=`; también `sharedfile_<id>` de la página antigua) y los datos salen de `ISteamRemoteStorage/GetPublishedFileDetails` (POST, sin clave); solo fondos (escena, vídeo, web) y «Everyone» por defecto; marca lo que ya está descargado. Suscribirse abre `steam://url/CommunityFilePage/<id>`: Wallux no guarda sesión ni contraseña de Steam. Vistas previas en `~/.cache/wallux/miniaturas/workshop/` (extensión por sus primeros bytes). CLI `wallux workshop buscar\|ver\|suscribir` (sin nada, abre el Workshop en Steam como antes); ventana: vista «Workshop» (−7, `wallux-ventana --workshop`), que no toca la red hasta pulsar «Buscar». 6 pruebas nuevas |
| R50 — Fondos de modelos 3D glTF (de waywallen) | hecho, probado en Chromium sin pantalla (SwiftShader) con Fox, DamagedHelmet y Duck de Khronos, sin probar en la PC | `wallux agregar x.glb\|x.gltf`: fondo web con `plantillas/modelo.html` (visor WebGL2 propio, sin bibliotecas: PBR metal/rugosidad, emisión, alfa MASK/BLEND, doble cara, jerarquía, animaciones TRS con LINEAR/STEP, pieles con las matrices en una textura RGBA32F) y `modelo.js` con el modelo en base64; un `.gltf` mete dentro sus búferes e imágenes (solo de su carpeta). Cámara que encuadra la caja del modelo (se aleja en pantallas verticales), giro, altura, distancia, luz, animación, colores de fondo y sombra en el suelo como propiedades; sigue un poco al ratón; no pinta si nada se mueve. Sin vista previa todavía. 1 prueba nueva. **RSS del rotador** (R44–R50, release, mismo contenedor, dos medidas): 5,13–5,16 → 5,18–5,33 MB; memoria anónima igual (240 kB), el resto son páginas del binario. En Hellsing, recién arrancado: 6,9 MB (antes 5,9 MB en fe712e0, medida no comparable: otra hora y otro estado de la caché de páginas) |
| R51 — Selector simplificado | hecho, sin probar en la PC | Teclas del selector: solo flechas, Enter, Esc, `/`, Tab, Ctrl+↑↓, F, R, M y Espacio (`nucleo::teclas::Accion` pasa de 13 a 4; las teclas guardadas de acciones que ya no existen se ignoran). Orden, curva, animación al abrir/al poner, perfil y modos que recorre M (`Preferencias::modos`, vacío = todos). Quedan 5 modos (Carrusel, Rejilla, Abanico, Rebanadas, Muro): se quitan Profundidad, Rueda, Panal, Pila, Triángulos, Colección, Arena y Diamantes, con sus formas de miniatura y los estantes; un nombre viejo en `selector.toml` se lee como carrusel. Orden, curva, animaciones y perfil en Ajustes → Selector en pantalla. Etiquetas y colores del fondo, en el reverso. Ayuda en una línea; la pastilla de filtros solo con filtros. Animaciones: entrada 1,1 s → 0,45 s, mover 240 → 180 ms, foco 320 → 220 ms, al poner 650 → 400 ms; sin animación al poner, la ventana se esconde antes de pedir el fondo. El rotador no cambia |
| R52 — 36 transiciones, más cortas | hecho, sin probar en Plasma | Se quitan 9 de `transicion.frag` (estrellas, cuadros, caleidoscopio, arcoíris, cartas, lamas, corazón, burbujas, telón), se añade `circulo`, `deslizar` sin rebote y `zoom` con dos lecturas por píxel (antes 24). `.qsb` 122 → 98 KB. Duración por defecto 1100 → 550 ms (×1,4 los de varias fases), curva `OutCubic`, foto a los 32 ms, espera máxima del fondo nuevo 4 → 2 s. Los 36 revisados con `cuadros-fijos.py` (Xvfb + llvmpipe) |
| R53 — Fuga de memoria del renderizador | hecho, sin medir en la PC | En la PC de Luis `wallux-render` subía de 417 a 761 MB en una hora. Causa probable: con el anillo dmabuf lleno (Plasma no devuelve imágenes: fondo tapado, pantalla apagada) cada cuadro se pintaba y se enviaba a la cola sin llamar nunca a `poll`, así que wgpu no soltaba nada. Ahora `hilo::pintar` no pinta si no hay imagen libre (y recoge lo terminado con `PollType::Poll`), y `entregar` también recoge si se queda sin imagen. Falta medir una hora en su PC |
| R54 — `forma:` con medidas reales | hecho | `metadatos::matroska`: ancho, alto y duración de WebM/MKV leyendo solo la cabecera EBML (hasta 4 MiB, antes del primer `Cluster`); probado con archivos de ffmpeg. Los vídeos guardados sin medidas en `metadatos.tsv` se vuelven a medir. Un fondo web vale para cualquier `forma:` (se adapta a la pantalla). 1 prueba nueva |
| R55 — Teclado y clic derecho en fondos web | hecho, probado en Chromium sin pantalla, sin probar en Plasma | Tras un clic en el fondo (no en un icono) las teclas van a la página hasta Esc (`Web.qml` → `__walluxTecla` en `raton.js`: `keydown`/`keyup` al elemento con foco y, en campos de texto, escribe con `execCommand`). Opción «Teclado para la página» (`TecladoWeb`). El clic derecho llega como `pointerdown`/`mouseup`/`contextmenu` con `button: 2`; el menú de Plasma sale igual |
| R56 — Partículas: bandada y control de movimiento | hecho | Operadores `boids` (separación, alineación y cohesión con 64 vecinas de muestra como mucho), `capvelocity`, `reducemovementnearcontrolpoint` y `maintaindistancetocontrolpoint`. Nombres de parámetros como los de Wallpaper Engine conocidos; sin un fondo real que los use, sin comparar. Fluidos: no hechos (necesitan saber qué efecto de Wallpaper Engine es y un fondo de ejemplo). 1 prueba nueva |
| R57 — Fondos que faltan de una playlist | hecho, probado con un `curl` falso | En una playlist con fondos no instalados, botón «Faltan N…»: abre la vista Workshop con sus datos de Steam (`workshop::detalles`) y nombra los que Steam ya no da (borrados o privados). CLI `wallux workshop faltan [playlist] [--json]` |
| R59 — Fondo «Wallux Letras» y fondos de serie instalados | hecho, probado en Chromium sin pantalla, sin probar en Wallpaper Engine ni en Plasma | `fondos/wallux-letras`: letras como código (modo IDE o terminal; JavaScript, Python, Rust, Go o uno al azar), canciones originales y la del usuario (`letra`, versos con `/`), paletas y colores propios (`type: color`, solo con paleta «propia»), brillo con el audio de Wallpaper Engine. `instalar.sh` copia `fondos/*` a `~/.local/share/wallux/fondos/wallux-<carpeta>` (mismo id que `wallux agregar`), los pone al día y no recrea los desinstalados (`.incluidos`); el PKGBUILD los deja en `/usr/share/wallux/fondos` |
| R58 — Encaje automático en el inicio de sesión | hecho, probado con PySide6 en Xvfb, sin probar en SDDM | `WalluxAnimado.qml`/`WalluxVideo.qml` usan `encaje.js` y `Difuso.qml` del fondo de Plasma (los copia `instalar.sh` y el PKGBUILD); la imagen quieta de Wallux también va con encaje automático. La pantalla de bloqueo ya usaba el fondo «Wallux» con `DisplayMode` 3 |
| W4 — Desenfoque en pausa | hecho, sin probar en Plasma | «Desenfocar en pausa» (0–100, apagado por defecto): `MultiEffect` sobre la foto de la pausa, entra en 400 ms y se aclara al seguir. Sin coste si está apagado o el fondo no está en pausa |
| W2 — Fondo en la pantalla de bloqueo | hecho, sin verlo en el greeter | ADR 0005. `wallux bloqueo [<id>|--igual|--quitar]`: vídeo con el fondo «Wallux» (callado, sin pausa automática); escena y web con `org.kde.image` y su vista previa. `--igual` la cambia con la pantalla 0 (también desde el rotador; si falla, solo avisa). Respaldo en `bloqueo.toml`; `restaurar` también la devuelve. Pruebas: núcleo (5), `kde` con doble (2) y servicio (sigue solo a la pantalla 0, aviso sin vista previa). En la PC: puso un vídeo, `--igual` y `--quitar` dejan `kscreenlockerrc` igual byte a byte. Ventana: menú de la tarjeta «Poner en la pantalla de bloqueo» y, en «Pantallas», «Igual que la pantalla principal» y «Volver a la de antes» (prueba de interfaz con doble; captura revisada). Falta verlo con `kscreenlocker_greet --testing`. El rotador solo lanza `kwriteconfig6` si se pidió `--igual` |
| W5 — Fondo de cada pantalla al bloquear y al iniciar sesión | hecho, sin probar en la PC | ADR 0007. `wallux bloqueo --por-pantalla`: el greeter usa el fondo «Wallux» con la lista de pantallas en `PorPantalla` y cada ventana elige la suya (`ui/pantalla.js`: nombre, posición y tamaño, tamaño, posición; si no, la primera). Escena y web con su vista previa (`Imagen.qml`). `wallux inicio --instalar|--quitar`: tema «wallux» de SDDM (Breeze con dos líneas cambiadas) con `pkexec`; luego Wallux copia la vista previa de cada pantalla a `/var/lib/wallux/inicio` sin root; encima va el vídeo (fondos de vídeo, enlace duro si se puede) o el GIF de la vista previa (`WalluxAnimado.qml`, `WalluxVideo.qml`; probados con PySide6 6.x en Xvfb con GL: vídeo en bucle, GIF animado, pantalla sin entrada → la primera). Los dos se ponen al día al poner un fondo o al notar un cambio a mano. Pruebas: núcleo (5), `kde` (2), servicio (1), `pantalla.js` con node y `tst_pantalla.qml`; `inicio.sh` instalado y quitado en una raíz de prueba sobre el `Main.qml` de Breeze de `plasma-desktop` master, y `wallux.js` cargado con Qt 6 a través del enlace. Falta: `kscreenlocker_greet --testing` y cerrar sesión en la PC. El rotador solo hace algo si se pidió |
| W3 — `--json` en la CLI | hecho | `fondos`, `playlists`, `pantallas` y `estado` aceptan `--json` (claves en español, fijas; `crates/wallux/src/json.rs`, 4 pruebas). En la PC: 98 fondos, las dos pantallas y el estado del rotador salen en JSON válido; `\| head` ya no da pánico. Idea de waywallen (`09-ideas-de-waywallen.md`). El rotador no cambia |
| R21 — Orden de la ventana (revisión de UI/UX) | hecho, sin probar en la PC | Revisión con el agente `wallux-revisor-ui` (`.claude/agents/`, plantilla de Normas): barra lateral Biblioteca/Pantallas/Ajustes, «+» para nueva playlist y estado del rotador abajo; sección nueva «Ajustes» (`--ajustes`) con atajo, transparencia y pantalla de bloqueo, y «Pantallas» solo con lo de cada monitor (y estado vacío con «Reintentar»); «Agregar fondo…»/«Workshop» en la cabecera de la Biblioteca; barra de acciones con «Poner» el último y su pantalla al lado, «Más ▾» (bloqueo, quitar, desinstalar) y confirmación de desinstalar que aparta «Poner»; teclado: Tab llega a la barra lateral y a la rejilla (un solo punto de Tab; flechas, Inicio/Fin, Intro pone); estados vacíos con «Quitar filtros»; filtros que no se pierden al cambiar de sección; contraste del rojo de error y del detalle activo ≥ 4,5:1; tamaño mínimo 980×560 para que nada se corte. Capturas con Xvfb antes/después. El rotador no cambia |
| R20 — Transparencia de la ventana y el selector | hecho, sin probar en la PC | Pantallas → «Transparencia» (0–80 %, en `selector.toml`, compartida). Con transparencia la ventana arranca con femtovg (OpenGL): el de software pinta sin alfa en Wayland. Medido en Xvfb con llvmpipe: ~210 MB con transparencia frente a ~50 MB sin ella; solo se paga si la pides. El rotador no cambia. Probado con el backend de pruebas (guarda, tope, aviso de volver a abrir) y una captura RGBA sobre un fondo; falta verla en Plasma real |
| R19 — Selector: más modos, animaciones y vista previa en vivo | hecho, sin probar en la PC | Ideas de skwd-wall (MIT) rehechas en Slint: modos profundidad, abanico, rueda, panal (miniaturas en hexágono) y pila además de carrusel y rejilla; 6 entradas de tarjetas (subir, cascada, barajar, espiral, repartir, acercar) y 5 animaciones al poner (expandir, destello, cortina, círculo, persiana), fijas o al azar, en `selector.toml`. Vista previa animada de la elegida tras 350 ms: vídeo con `ffmpeg` (640×360, 24 fps, en bucle) o la vista previa si es GIF animado; un hilo que se para al cambiar de tarjeta. El renderizador por software de Slint no gira ni escala (`transform-rotation`/`transform-scale` no hacen nada), así que no hay giros y la escala cambia el tamaño. Capturas de los 7 modos, de una entrada en espiral y del vídeo en vivo con Xvfb y un Steam falso; prueba de interfaz recorre los modos y las animaciones. Sin medir la RAM del selector con un vídeo en marcha. El rotador no cambia |
| R18 — Agregar fondos | hecho, sin probar en la PC | `wallux agregar <ruta>` y botón «Agregar fondo…» (kdialog/zenity): imagen, vídeo, carpeta web o proyecto con `project.json` se copian a `~/.local/share/wallux/fondos/wallux-<nombre>/` con un `project.json` de Wallux; nunca se escribe en Wallpaper Engine. La imagen va incrustada (`data:`) en una página web, así no depende del parche de `file://`. «Workshop» / `wallux workshop` abre `steam://url/SteamWorkshopPage/431960` para suscribirse. Se desinstalan como los propios (papelera). Pruebas: núcleo (5) e interfaz; página de imagen comprobada en Chromium. Falta ver en la PC que el plugin dibuja fondos fuera de la carpeta de Steam |
| R17 — Temas de color y animaciones del selector | hecho (falta probar en la PC) | Núcleo: paleta y esquema `.colors` (pruebas de tono, luz y secciones); kde: respaldo una vez, alternar WalluxA/B y quitar con doble; ventana: paleta de una imagen real y tecla T en el recorrido. `plasma-apply-colorscheme` real sin probar. El rotador no cambia: `colores` solo se usa desde la CLI y la ventana |
| R16 — Selector: buscar, filtrar, favoritos y rejilla | hecho (falta probar en la PC) | Núcleo: vista (filtro, orden, favoritos, recientes, azar distinto del actual) y `selector.toml` con pruebas; interfaz: recorrido con teclado de favoritos, solo favoritos, Tab, búsqueda con `/` y Esc, orden, reverso, azar y rejilla. No se ha visto en pantalla: el aspecto de la rejilla está sin revisar |
| R15 — Intervalo y atajo a elegir | hecho (falta probar en la PC) | `wallux intervalo <playlist> [MIN] [--orden …] [--original]` y los controles de tiempo en la vista de cualquier playlist; en las de WE va a `[[we]]` de `playlists.toml` y `config.json` queda intacto (prueba de interfaz). Con el rotador en marcha, `Recargar` recalcula el próximo cambio desde el último (prueba de servicio). Atajo: `wallux atajo [teclas|--quitar|--original]` y campo en «Pantallas»; si KDE lo rechaza por estar ocupado se vuelve al anterior; el instalador usa `wallux atajo --instalar` (solo pone Ctrl+Alt+Mayús+W si no hay ninguno). Pruebas con doble de kglobalaccel; la llamada real por D-Bus no se ha probado en la PC |
| Pulido — Steam, errores e instalador | hecho (falta probar en la PC) | Steam se busca solo en `~/.local/share/Steam`, `~/.steam`, Flatpak y Snap, y en las bibliotecas de otro disco de `libraryfolders.vdf` (pruebas del núcleo). CLI: errores de opciones en español, `wallux ayuda`/`version`, `propia …` confirma lo que hizo, `fondos` avisa si no encuentra la biblioteca. Fallos de D-Bus explicados (sin sesión, servicio caído). `wallux-ventana`: rechaza opciones desconocidas, `--version`, y sin sesión gráfica lo dice en vez del error de winit. Instalador: comprueba cargo y el plugin, reinicia el rotador si estaba activo y avisa si `~/.local/bin` no está en el PATH. Nuevo `empaquetado/desinstalar.sh [--todo]`: restaura el escritorio y quita todo (probado en un HOME de prueba; si no puede restaurar, conserva el respaldo). README con desinstalar y problemas frecuentes. Sin cambios en el rotador |
| Versión 0.3.0 — Release y AUR | preparada, sin publicar | `CHANGELOG.md` (español e inglés). `publicar.yml`: con una etiqueta `vX.Y.Z` compila los tres programas, arma `wallux-X.Y.Z-x86_64-linux.tar.gz`, prueba `instalar.sh` sin Rust en un HOME vacío y deja la Release en **borrador**. `instalar.sh` usa los binarios del archivo si vienen en `bin/`. Lanzadores en inglés con traducción al español. `empaquetado/aur/`: `PKGBUILD`, `wallux.install`, `.SRCINFO` y `LEEME.md`; `paquete-arch.yml` lo compila en un Arch limpio, pasa `namcap` y lo instala. Falta: la etiqueta, la suma del archivo en el `PKGBUILD` y ver si el nombre `wallux` está libre en AUR |
| Inglés — ventana, selector y README | hecho (falta verlo en la PC) | La ventana y el selector salen en inglés si `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` o `LANG` no son español. Los textos de `ui/*.slint` van con `@tr` y `lang/en/LC_MESSAGES/wallux-ventana.po` (Slint los mete en el binario, sin gettext); los que pone Rust pasan por `idioma::tr`/`trf`. Prueba de interfaz en inglés y comprobación de la tabla. `README.en.md`. Quedan en español la CLI y los errores que vienen de `nucleo` y `kde`. |
| Seguridad — fondos dañados y permisos | hecho (falta probar en la PC los servicios) | Los fondos del Workshop no son de fiar: el lector de `.tex` ya no reserva lo que diga el archivo (número de imágenes, tamaño LZ4 acotado a 1 GiB y a ~255× lo comprimido), un vídeo muy estrecho no da textura vacía, el texto se acota a 8192 px, los modelos no desbordan al multiplicar y SceneScript tiene pila de 256 KiB (prueba de recursión sin fin). Pruebas con archivos estropeados (proptest, 512 casos por lector) en `crates/escena/tests/archivos_rotos.rs`. ffmpeg solo abre archivos locales y mpv va sin yt-dlp. Servicios con `NoNewPrivileges`, `RestrictNamespaces`, `MemoryMax` (rotador 256 MB, renderizador 3 GB) y otros cierres. CI: `cargo-deny` (avisos de RustSec y orígenes) en `dependencias.yml`, también los lunes. RSS del rotador sin cambios (no se tocó su código) |
| R14 — Ajustes por pantalla | hecho | Sección «Pantallas» (ventana, `--pantallas`) y `wallux pantallas` / `wallux ajustar`: resolución y orientación de cada monitor, encaje (ajustar/rellenar/estirar con vista previa), FPS 5–60, sonido y volumen, extender por todas. Entra en el respaldo y «restaurar» lo devuelve (también con respaldos antiguos). Pruebas: núcleo, kde, servicio e interfaz; en la PC: `wallux pantallas` lee 1920×1080 y 1080×1920 y la sección se ve (captura) |
| R13 — Nombre Wallux e icono | hecho | Crates, binarios, rutas, servicio, lanzadores y atajo renombrados; migración de `~/.config|.local/state|.cache/wegestor` (prueba + en la PC: ocultos, respaldo y miniaturas pasaron a `wallux`); instalador quita lo de `wegestor`; atajo invocado por D-Bus abre el selector. Icono original (pantalla con atardecer + «L» de luz), revisado a 256 y 48 px |
| R12 — Fondos sin `type` | hecho | Se deduce por la extensión del archivo (prueba); en la PC aparecen Audiophile y Techno (112 fondos). Que el plugin los dibuje no está comprobado: Audiophile es un visualizador y sin audio sale casi negro |
| R11 — Ocultar los incluidos | hecho | Prueba de integración; en la PC: `desinstalar arsenal` lo oculta (111 → 110 fondos, archivos intactos) y `mostrar arsenal` lo devuelve |
| R10 — Desinstalar fondos | hecho | Pruebas (Workshop oculto + Steam, propio a la papelera con confirmación, incluido solo oculto (R11), puesto rechazado, poda); botón de la ventana con doble clic. En la PC: ocultar y mostrar un incluido, `mostrar`, y un Workshop real (ver nota) |
| V1 — Renderizador: leer y pintar escenas estáticas | hecho, sin probar en la PC | Crate `escena` (pkg, tex, scene.json) y `wallux-render captura`; prueba de pintado en lavapipe (mezcla por alfa) |
| V2 — Motor Wallux en Plasma | hecho, sin probar en la PC | Fondo «Wallux» (escena por PipeWire, vídeo, web), `wallux motor`, `wallux-render servir`; PipeWire probado con GStreamer como consumidor; cambio de motor y restaurar con pruebas del servicio. Plan en `07-renderizador.md` |
| V3 — Escenas animadas en tiempo real | hecho, sin probar en la PC | Bucle por pantalla a sus FPS, solo pinta si hay animación y alguien mira; sprites `TEXS` |
| V4 — Efectos de WE (en parte) | hecho; capturas de todas las escenas instaladas revisadas en la PC | Shaders de WE traducidos a GLSL 450 (validado con naga), pases, intermedias y copias; falta `_rt_FullFrameBuffer` de la escena entera |
| V6 — Partículas (en parte) | hecho; capturas de todas las escenas instaladas revisadas en la PC | Emisores, inicializadores y operadores comunes en CPU, dibujo por instancias |
| V8 — Texto, resplandor y audio (en parte) | hecho; capturas de todas las escenas instaladas revisadas en la PC | Capas de texto con `ab_glyph`; `bloom` en 4 pases a media resolución; espectro del audio del equipo (FFT propia) para efectos y guiones |
| V9 — SceneScript (en parte) | hecho; capturas de todas las escenas instaladas revisadas en la PC | QuickJS (`rquickjs`) solo en `wallux-render`; relojes y propiedades animadas por guion; límite de tiempo y memoria |
| V7 — Parallax y ratón (en parte) | hecho; capturas de todas las escenas instaladas revisadas en la PC | Script de KWin manda el cursor por D-Bus; parallax de cámara, `g_PointerPosition` y `input` de SceneScript. Marionetas con huesos y animaciones (sintéticas; falta una real). Temblor de cámara; modelos 3D con cámara en perspectiva, luces y reflejos |
| V5 — Rendimiento | hecho, sin probar en la PC | Mipmaps, no repinta si nada cambia, pausa a pantalla completa, texturas BC comprimidas, cuadros por dmabuf con vuelta a memoria compartida (protocolo probado con `pipewiresrc`; la exportación no, lavapipe no exporta). Falta medir contra skwd-wall |
| V10 — Transiciones entre fondos | hecho, sin probar en la PC | Fondo «Wallux»: 28 efectos propios (los 9 primeros, y desde la 0.3.1 persianas, panal, píxeles, remolino, cubo, página, tinta, fuego, glitch, diafragma, lluvia, cuadros, caleidoscopio, zoom, deslizar, cartas y tres que siguen la imagen: luz, neón y arcoíris) y «al azar», elegibles con duración en la configuración del fondo; esperan a que el fondo nuevo pinte. wallux-render pone `NodeId` a 0 al quitar una escena (arregla la escena nueva conectada a un nodo reusado). Probado fuera de Plasma con PySide6 + llvmpipe (cuadros de cada efecto, flujo vídeo→vídeo y escena→escena con dobles). Sin coste en reposo; el rotador no cambia. Detalle en `08-transiciones.md` |
| R21 — Wallhaven en la ventana | retirado | Se hizo (crate `wallhaven`, sección de la ventana) y Luis lo probó en su PC el 2026-12-13: da imágenes quietas, no fondos animados, así que se quitó. Ver ADR 0006 |
| R9 — Selector con atajo | hecho | Ctrl+Alt+Mayús+W registrado en kglobalaccel e invocado por D-Bus: abre en la pantalla activa; prueba con eventos de teclado |

Gate: `cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test
--workspace` → 123 pruebas en verde tras mezclar R15–R18, el pulido y el renderizador hasta V9 (núcleo 46,
kde 15, servicio y socket 10, ventana 3, interfaz 1 y las de `escena` y `wallux-render`).

### Medidas (2026-12-08, release, RTX 2060 Super, Wayland)

| Proceso | RSS | CPU en reposo | Notas |
|---|---|---|---|
| `wallux rotador` | 4,3 MB | 0 ticks en 30 s | 2 hilos; mira `appletsrc` con un `stat` cada 5 s |
| `wallux poner` | 4,3 MB de pico | — | 0,02 s |
| `wallux-ventana` (software) | 50 MB | 0 ticks en 10 s | 105 fondos con miniatura |
| `wallux-ventana` (femtovg) | 256 MB + 29 MiB de VRAM | — | por eso se usa el renderizador por software |
| `wallux-ventana --selector` | 66 MB | — | tarjetas inclinadas solo de las ~19 cercanas; vista grande del centro |

### Medidas del renderizador (2026-12-09, release, RTX 2060 Super, Wayland)

Una escena en la pantalla vertical (1080×1920, 15 FPS). Soltar los píxeles que ya están en la GPU
baja la memoria a menos de la mitad:

| Fondo | RSS antes | RSS ahora | Memoria de vídeo |
|---|---|---|---|
| JOJO (3558294482), efectos y partículas | 416 MB | 174 MB | 715 MiB |
| Abyss Gaming (3675966045), 19 capas con guiones | 417 MB | 193 MB | 660 MiB |
| Chill Mario (1934547783), GIF largo | 741 MB | 191 MB | 786 MiB |

Con vídeo o web `wallux-render` queda en 9 MB si no pintó antes ninguna escena (no abre la GPU).
**Falta**: comparar con skwd-wall (no está instalado en la PC) y medir CPU y GPU en vivo: con un
juego a pantalla completa en la otra pantalla el fondo se paraba en las dos, y el arreglo
(`Tapado.qml`) no entra hasta reiniciar plasmashell.

### Comparación con skwd-wall y el plugin de KDE (2026-12-10)

En la PC (RTX 2060 Super, NVIDIA, Wayland), pantalla de 1080×1920 a 30 FPS, la otra con color liso.
skwd-wall 1.0.0-beta.29. CPU en % de un núcleo; GPU y vatios, de toda la tarjeta (sin fondo: 1,8 %
y 37 W). Wallux = kwin + plasmashell + wallux-render + ffmpeg.

| Fondo | Wallux CPU / GPU / W | skwd-wall | Plugin de KDE |
|---|---|---|---|
| 3684018768 | 4,9 / 4,6 % / 37,1 | 3,0 / 4,7 % / 37,3 | 3,9 / 5,2 % / 36,9 |
| 3787341007 (Lain) | 5,8 / 5,4 % / 38,0 | 5,8 / 7,0 % / 38,4 | sin medir |
| 2967942442 | 5,1 / 4,7 % / sin medir | 4,9 / 5,3 % / sin medir | sin medir |
| 2990901174 | 11,5 / 7,7 % / 38,0 | 3,8 / 5,6 % / 37,8 | sin medir |
| 3784370784 (Miyabi) | 23,2 / 27,2 % / 47,6 | 9,7 / 33,6 % / 61,7 | no la muestra (199 % de CPU) |
| 3675966045 (Abyss) | 8,8 / 24,6 % / 42,3 | 8,8 / 35,2 % / 46,6 | no la muestra (199 % de CPU) |
| vídeo 886053580 | 10,1 / 10,3 % | 7,9 / 11,2 % | 10,4 / 10,5 % |

En gráfica Wallux gasta menos o lo mismo en 6 de 7; en CPU skwd-wall suele gastar algo menos. Abyss
está medido el mismo día tras dos arreglos (antes: 39 % y 89 W; el CPU es kwin + el motor): los
efectos con máscara solo pintan su trozo (`trozos.rs`; el personaje, de 4608×3200, repintaba 14
enteros) y los uniformes en lista, como el espectro de audio, ya no se copian en cada píxel
(`shader::sin_copias`; las barras de música pasaban de 6 ms por cuadro). Memoria de `wallux-render`: unos 236 MB, frente a 120–149 MB de skwd-wall.

Cómo se ven: con las 51 escenas instaladas, contra la vista previa del autor. De ahí salieron los
arreglos de los valores de `project.json`, el color de las partículas, los textos partidos o
alineados a un lado y los fotogramas girados.

### Pruebas de concepto de R0

- **zbus 6** ya no tiene API bloqueante: se usa `zbus::block_on` con una conexión por llamada. Sin
  runtime residente; el rotador se queda en 2 hilos.
- **Slint**: `ListView` solo crea las filas visibles (la rejilla son filas de N tarjetas). El
  renderizador por software gasta 5 veces menos memoria que femtovg con el driver de NVIDIA.
- El backend de pruebas de Slint necesita `with_debug_info(true)` (solo en debug) para encontrar
  elementos por etiqueta accesible, y solo se puede iniciar una vez por proceso.

### Nota de la prueba de R10 en la PC (2026-12-08)

Al probar «no se desinstala lo que está puesto» se usó un id que ya no estaba en pantalla (la
rotación al azar del plugin lo había cambiado), así que `desinstalar` ocultó «Doom Marine» y abrió
su página de Steam. Se deshizo con `wallux mostrar 2799397646`; los archivos no se tocaron. Ese
caso queda cubierto por la prueba automática, no en vivo.

### Fondos web en blanco (2026-12-08): resuelto con el parche

Con el plugin `0.8.0.r760` y `qt6-webengine 6.14` un fondo web (Bocchi Terminal) se queda en
blanco sin errores en el diario. Probado fuera de Plasma con un `WebEngineView` mínimo: la página
carga, pero **todas** sus subcargas `file://` (scripts y estilos) fallan, incluso en una página
de dos archivos; con `settings.localContentCanAccessFileUrls: true` cargan y Bocchi se ve. El
plugin solo activa `localContentCanAccessRemoteUrls`. No es del fondo ni de la lectura de
`qwebchannel.js` (comprobado: `FileHelper.readFile` devuelve el script entero).

Aplicado en la PC el 2026-12-08 y verificado: tras `plasmashell --replace`, Bocchi Terminal se ve
en la pantalla 1 (captura). Arreglo: `parches/plugin-web.sh` añade esa línea a `backend/QtWebView.qml` (necesita sudo; guarda
`.orig`; `deshacer` lo revierte; probado sobre una copia). Reporte para el plugin: pendiente de
abrirlo en RainyPixel/wallpaper-engine-kde-plugin (pedir OK, es público).

### Pendiente de probar a mano

No hay forma de simular ratón ni teclado reales en la sesión: los clics en la ventana y las teclas
del selector están probados con el backend de pruebas de Slint (mismo código .slint), y el atajo se
invocó por D-Bus en KWin, no pulsándolo.

## Versión Python «temas» (sustituida)

Hitos 0–7 hechos y probados; código en el historial hasta `9275200`. El 2026-12-07 se desinstaló de
la PC de Fernando y su escritorio volvió al estado original (fondos 2799397646 y 1616446193,
rotación al azar, BreezeDark, acento `61,212,37`). Lo que sigue se conserva por lo aprendido.

## Resultados de las pruebas de concepto (Hito 0, 2026-12-07)

1. **Cambiar el fondo con el scripting de Plasma: funciona.** `evaluateScript` con
   `currentConfigGroup = ["Wallpaper", "com.github.catsout.wallpaperEngineKde", "General"]` y
   `writeConfig("WallpaperSource", …)` hace que el plugin cargue el fondo nuevo al momento (el
   registro muestra `load backend: backend/QtMultimedia.qml` justo después). `desktops()` da un
   escritorio por pantalla con `screen` y `readConfig`.
2. **Ruta D-Bus del modo global: no hace falta.** Con la vía 1 funcionando se descarta escribir
   `global.json` (ADR 0001).
3. **Colores: funciona con un matiz.**
   - `plasma-apply-colorscheme <nombre>` aplica un `.colors` propio de `~/.local/share/color-schemes/`.
   - `--accent-color` cambia los colores al momento pero **no** guarda `AccentColor` en
     `kdeglobals`, y el siguiente esquema lo pisa. Lo correcto: `kwriteconfig6 --file kdeglobals
     --group General --key AccentColor r,g,b` y después aplicar el esquema.

## Hallazgos durante la implementación

- Playlists por pantalla y fondos extendidos (2026-12-11): cada pantalla puede llevar su playlist y
  un fondo puede abarcar todas (escenas repartidas en `wallux-render`, vídeo y web en el QML). Las
  escenas en perspectiva (con cámara 3D) no se reparten: cada pantalla ve la suya entera. RSS del
  rotador con dos playlists en marcha: 4,7 MB.
- Ratón tras las ventanas en fondos web (2026-12-11): con ventanas delante, Plasma no da el ratón
  al fondo. `wallux-render` reparte la posición global del script de KWin en `/raton` (mismo
  servidor local y clave que el audio) y `wallpaper.js` la pasa a la página con la esquina que le da
  `Web.qml` (`__walluxOrigen`). Sobre el escritorio manda `Web.qml` (con clics); `__walluxCapa`
  evita duplicados. Las escenas ya seguían el ratón por el mismo script; los clics en escenas
  (`cursorClick` de SceneScript) aún no llegan.
- Restaurar sin el plugin de Wallpaper Engine: si ya no está instalado, `restaurar` pone el mismo
  fondo con el plugin de Wallux y `wallux motor plugin` avisa en vez de romper el escritorio.
- Playlists en marcha (2026-12-11): al recargar (`Peticion::Recargar`, que mandan `propia anadir`,
  `quitar`, etc.) una playlist que suena toma su lista nueva sin cambiar el fondo ni la hora del
  próximo (`Servicio::actualizar_fondos`). Antes seguía con la lista de cuando empezó.
- Ajustes de cada fondo (2026-12-11): las propiedades de usuario de `project.json` (color,
  deslizador, interruptor, desplegable, texto) se ven y se cambian en la ventana (botón «Ajustes»,
  vista -3, `ajustes.rs`) o con `wallux propiedades`. Lo cambiado va a
  `~/.config/wallux/propiedades/<id>.json` (`nucleo::ajustes_fondo`); el `project.json` no se toca.
  Las condiciones de visibilidad (`a.value && b.value == 1`) se evalúan en `ajustes_fondo::visible`.
  Web: `wallpaper.js` mezcla el archivo con lo de fábrica al cargar y lo mira cada 2 s para mandar
  solo lo que cambia. Escenas: `wallux-render` mira la carpeta cada segundo, el texto del archivo va
  en el `Pedido` y un cambio recarga la escena (`Fuente::con_propiedades`).
  `cargo test -p wallux-ventana --test captura -- --ignored` con `WALLUX_CAPTURA` y `WALLUX_FONDO`
  saca una imagen de la sección sin abrir ventanas.
- Pausa (2026-12-11): `wallux pausar | reanudar | pausa [--pantalla N]` escriben `Pausado` en el
  plugin. `main.qml` deja una foto encima (`ShaderEffectSource`) y para el fondo: escena sin nodo
  (wallux-render no pinta), vídeo en pausa, web congelada (`lifecycleState` Frozen, oculta antes
  porque Chromium no congela una vista visible) y `setPaused` a la página. En pausa no se cambia de
  fondo; al seguir, se aplica el pendiente. La pausa con ventana a pantalla completa (`Tapado.qml`)
  pasó a `main.qml` y ahora vale también para vídeo y web. Probado en el PC: web y escena quietas.
- Fondos web: al cargar reciben `applyUserProperties` con los valores por defecto de su
  `project.json` y `applyGeneralProperties` con los FPS. Aún no se pueden cambiar esos valores.
- wallux-render y PipeWire (2026-12-11): si PipeWire se reinicia, la conexión queda muerta (escenas
  quietas, sin audio) y no se rehace. Ahora sale con error al perderla y la unidad lleva
  `PartOf=pipewire.service`. Probado reiniciando PipeWire: vuelve solo, con escenas y audio.
- Falta frente a Wallpaper Engine: pausar con otra app en primer plano (sin maximizar) y silenciar
  cuando otra app suena. Pausar con ventana maximizada o con cualquiera, reglas por aplicación,
  bloqueo, batería y GameMode: W1.
- Audio en los fondos web (2026-12-11): el navegador de Plasma no ve los monitores de `PipeWire`,
  así que `wallux-render` reparte su espectro (64 bandas por canal) por un servidor local en
  `127.0.0.1` con clave (`$XDG_RUNTIME_DIR/wallux-audio.json`, 0600) y `wallpaper.js` lo entrega a
  `wallpaperRegisterAudioListener`. La captura solo corre mientras una escena o una página escucha.
  La música que suena (título, carátula, estado, tiempo) sale de MPRIS (`Musica.qml`). El rotador
  no cambia; `wallux-render` suma un hilo que espera conexiones y uno por página que escucha.
- Ratón en los fondos web (2026-12-11): el escritorio se queda con el ratón, así que `Web.qml` lo mira
  desde encima sin quitárselo y `raton.js` lo repite dentro de la página (mover, clic izquierdo,
  rueda). No pasa el teclado ni el clic derecho. El `HoverHandler` va en la raíz de la ventana: en un
  elemento hermano por encima, los iconos dejan de notar el ratón.
- Plasma ofrece sus formatos de PipeWire en un orden que cambia en cada arranque: con RGBx entre los
  de memoria a veces ganaba a dmabuf (plasmashell al 13 % de CPU en vez de 2,5 %). Solo se ofrece RGBA.
- El plugin **sí lee las playlists de Wallpaper Engine** (`WallpaperListModel.qml`, `loadPlaylists`),
  pero solo como filtro de su rotación aleatoria.
- `readConfig("WallpaperSource")` devuelve `file:$HOME/…` sin expandir; al restaurar hay que expandir
  `$HOME`, porque `writeConfig` no conserva la marca `[$e]`.
- YAML lee los ids del Workshop sin comillas como enteros: se normalizan a texto.
- plasmashell guarda en caché el QML de un plasmoid: tras `kpackagetool6 -u` hay que reiniciar
  plasmashell (o probar con `plasmawindowed`, que es un proceso nuevo).
- En QML, `conexion: conexion` dentro de un componente con una propiedad del mismo nombre se refiere a
  sí misma: el id del objeto de conexión se llama `servicio`.
