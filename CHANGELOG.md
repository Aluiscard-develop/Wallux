# Cambios / Changelog

Formato de [Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/); versiones con
[SemVer](https://semver.org/lang/es/). Cada versión va en español y en inglés.

## Sin publicar / Unreleased

### Español

- **Icono en la bandeja del sistema**: `wallux bandeja` (o «Icono en la bandeja» en el menú de
  Wallux) pone el icono de Wallux junto al reloj. Clic: abre Wallux; rueda: fondo siguiente o
  anterior; menú: selector, Pantallas, siguiente/anterior, pausar o reanudar, arrancar con la
  sesión y quitar de la bandeja. Es un proceso aparte: el rotador no cambia.

### English

- **System tray icon**: `wallux bandeja` (or "Tray icon" in Wallux's menu entry) puts the Wallux
  icon next to the clock. Click: opens Wallux; wheel: next or previous wallpaper; menu: picker,
  Screens, next/previous, pause or resume, start with the session and remove from the tray. It is
  a separate process: the rotator doesn't change.

## [0.4.0] — 2026-12-26

Primera versión publicada de Wallux en Rust; trae también todo lo de 0.3.0, que no se llegó a
publicar. / First published release of Wallux in Rust; it also includes everything in 0.3.0,
which was never published.

### Español

- **Bienvenida**: la primera vez, la ventana enseña cuántos fondos encontró y dónde (o deja
  elegir la carpeta de Steam), el atajo del selector y una casilla para arrancar el rotador con
  la sesión. Se vuelve a ver en Ajustes → Estado.
- **«Resolución de las texturas» ahorra memoria de vídeo de verdad**: en «mitad» y «cuarto» los
  efectos de las escenas también se calculan a esa resolución (antes seguían a tamaño completo).
  En dos escenas reales: de 1164 a 644 MiB en «mitad» y de 1100 a 380 MiB en «cuarto»; «completa»
  se ve igual que antes.
- **Deshacer el último fondo**: `wallux deshacer [--pantalla N]` o «↶ Deshacer fondo» en la
  ventana devuelven cada pantalla al fondo que tenía antes del último cambio (puesto a mano, por
  una playlist o por una regla). `wallux historial` enseña los últimos 50 cambios; se recuerdan
  aunque se reinicie el rotador.
- **Opciones como las de Wallpaper Engine** (Ajustes → Reproducción, Calidad y Avanzado;
  `wallux opciones`, `wallux calidad`):
  - **Reproducción**: una acción para cada caso (otra app a pantalla completa, maximizada, con el
    foco, cualquier ventana, otra app con sonido, pantalla apagada o bloqueada, batería, GameMode):
    seguir, silenciar, cámara lenta, pausar (también por una ventana de otra pantalla) o parar y
    liberar la memoria.
  - **Reglas por aplicación**, y el fondo se pausa al apagarse la pantalla (lo avisa
    `wallux-render`).
  - **Calidad** baja, media, alta y ultra: FPS, resplandor, resolución de las texturas y suavizado
    de bordes por supermuestreo.
  - **Avanzado**: pausar si se acaba la memoria de la gráfica, prioridad del renderizador, registro
    con detalle, inspector (DevTools) y opciones de Chromium para los fondos web.
  - «Todo como venía» lo devuelve todo a lo de fábrica.
  - Lo que ya tenías configurado en la pausa automática se respeta.
- **Guiones de escena**: `getParent()` y `getChildren()` dan la capa padre y las hijas (antes,
  nada). Los docks de iconos, como el de «Aesthetic Media Visualizer», ya no fallan en cada cuadro.
- **«Wallux ASCII» acepta enlaces**: `wallux ascii <enlace>` (o pegarlo en las propiedades del
  fondo) baja la imagen o el vídeo, lo convierte a ASCII y lo pone. Directos con `curl`; YouTube y
  otros sitios, con `yt-dlp` si lo tienes, en 480p y enseñando cuánto lleva. Vale en cualquier
  propiedad de tipo archivo. `wallux ascii` encuentra el fondo aunque lo hayas agregado con su
  nombre de antes.
- **«Wallux ASCII» sin pétalos de serie**: se encienden con «Pétalos que caen» en las propiedades,
  y ahí mismo se elige cuántos y su color (aparte del color que se conserva).
- **«Wallux ASCII» aclara solo los archivos oscuros** (se puede apagar) y ya no deja asomar la escena
  mientras se abre tu archivo.
- **Fondo «Wallux Letras»** (`fondos/wallux-letras`): letras de canciones que se escriben como
  código, **sincronizadas con la canción que suena** (letras de LRCLIB), en un editor (con
  JavaScript de mentira alrededor de cada verso) o en una terminal, con **tema oscuro o claro**, varios cursores,
  dispersión y brillo con la música; sin música, **hora y fecha en ASCII**; japonés, coreano, árabe y otras escrituras se ven bien; tu letra y tus
  colores (o los de la carátula) en las propiedades. Listo para subir al Workshop de Wallpaper Engine.
- **«Wallux ASCII» e «Imagen ASCII» son ahora un solo fondo**, que acepta imagen, GIF y vídeo, con
  aspecto nuevo: plata con un solo color vivo, pétalos que caen, luz desde arriba y zoom lento. Sin
  archivo pinta una escena (noche, humo, planeta, lluvia u ondas). Reacciona al ratón y a la música y
  dibuja con la gráfica (WebGL2).
- **Quitados los fondos Grieta, Máquina y Ojo ASCII**: de serie quedan Wallux Letras y Wallux ASCII.
- **Elegir archivos en las propiedades de un fondo**: botón «Elegir…» en la ventana y ruta en
  `wallux propiedades`. Vale también para los fondos web de Wallpaper Engine que piden una imagen o
  un vídeo tuyos.
- **Los fondos de serie ya vienen puestos**: `instalar.sh` copia los de `fondos/` a la biblioteca
  (uno que desinstales no vuelve). El paquete de AUR los deja en `/usr/share/wallux/fondos`.
- **Selector más simple**: dentro quedan solo las teclas principales (flechas, Enter, Esc,
  `/` buscar, Tab tipo, Ctrl+↑↓ lista, F favorito, R azar, M modo y Espacio detalles) con la
  ayuda en una línea. Orden, curva, animaciones, perfil y qué modos recorre M se eligen en
  Ajustes → Selector en pantalla; etiquetas y «usar sus colores», en el reverso de la tarjeta.
  Quedan 5 modos (Carrusel, Rejilla, Abanico, Rebanadas y Muro): se quitaron Profundidad, Rueda,
  Panal, Pila, Triángulos, Colección, Arena y Diamantes.
- **Animaciones más cortas y fluidas**: transiciones de 550 ms (antes 1100) con curva que arranca
  rápido; abrir el selector 0,45 s (antes 1,1 s). El cambio de fondo empieza antes.
- **36 transiciones** (antes 44): fuera estrellas, cuadros, caleidoscopio, arcoíris, cartas,
  lamas, corazón, burbujas y telón; nueva «círculo»; «deslizar» sin rebote y «zoom» más ligero.

- **Arreglos y lo que faltaba**: el renderizador ya no crece en memoria con el fondo tapado;
  `forma:` mide también WebM y MKV (y los fondos web valen para cualquier forma); los fondos web
  reciben el **teclado** tras un clic y el **clic derecho**; partículas con **bandadas** (boids),
  tope de velocidad, frenar y mantener distancia; botón **«Faltan N…»** en las playlists (y
  `wallux workshop faltan`) para bajar del Workshop lo que no tienes; y **encaje automático en el
  inicio de sesión**.
- **Ideas de waywallen** (segunda tanda, `doc/09-ideas-de-waywallen.md`):
  - **Cambiar al terminar el vídeo**: casilla «Vídeos: hasta que terminen» en cada playlist o
    `--al-terminar si`.
  - **Pausa con la ventana activa** y **pausar o silenciar cuando otra app suena** (con
    excepciones), en «Pausa automática» del fondo.
  - **Preajustes** de las propiedades de cada fondo (`wallux propiedades <id> --guardar-preajuste`).
  - **Estado**: `wallux salud` y grupo «Estado» en Ajustes (servicios, memoria, ritmo de cuadros,
    registros, versión nueva, reiniciar el renderizador).
  - **Lienzos** (`wallux lienzo 0 1`), **girar** y **voltear** el fondo de cada pantalla.
  - **Workshop desde Wallux**: buscar sin cuenta (`wallux workshop buscar`, vista «Workshop») y
    suscribirse en Steam con un clic.
  - **Fondos de modelos 3D**: `wallux agregar modelo.glb` (o `.gltf`), con animaciones, giro y luz.
- **Encaje automático** (nuevo por defecto): cada fondo cubre la pantalla y se ve bien. Si al
  recortarlo se pierde poco, se recorta; si no (un vídeo ancho en la pantalla vertical), va entero
  sobre una copia suya agrandada y desenfocada. Las escenas se recortan, como en Wallpaper Engine.
  `wallux ajustar --encaje auto` o «Automático» en Pantallas.
- **Ideas de otros 10 proyectos** (Wallpaper Engine, Lively, linux-wallpaperengine, Hidamari,
  Komorebi, Plash, swww, mpvpaper, Smart Video Wallpaper y el plugin de KDE; ver
  `doc/10-ideas-de-otros-proyectos.md`):
  - Las **escenas responden al clic** y **saben qué música suena** (SceneScript: `cursorClick`,
    `mediaPropertiesChanged`…), como ya hacían los fondos web.
  - **Reglas nuevas**: `programa:krita` (un programa abierto), `escritorio:2` (fondo por
    escritorio virtual) y `tema:oscuro|claro`; se miran cada 2 s.
  - **Fondos de shader**: `wallux agregar ondas.frag` (estilo Shadertoy o GLSL Sandbox).
  - **Cámara lenta en vez de pausa** y **velocidad** de vídeos y escenas (configuración del fondo).
  - **Datos del sistema** para fondos web (CPU, RAM, red, gráfica, temperatura), compatibles con
    los fondos de Lively.
  - **`wallux captura`** guarda el fondo de una pantalla como imagen.
  - **Colores en otras apps**: el tema deja `colors.sh`, `colors.json`, CSS, kitty y un esquema de
    Konsole en `~/.cache/wallux/colores`.
  - **Luces RGB**: `wallux rgb si` pone OpenRGB del color de cada fondo (`%color%` en comandos).
  - **Salvapantallas**: `wallux salvapantallas 5` esconde las ventanas tras 5 min sin tocar nada.

- **El inicio de sesión se mueve**: el tema «wallux» de SDDM pone en cada pantalla el vídeo de su
  fondo de vídeo, o la vista previa animada (GIF) de una escena o web, encima de la imagen quieta.
  Sin QtMultimedia, o si el vídeo falla, queda la imagen. Los vídeos se enlazan en vez de copiarse
  cuando se puede. `wallux inicio` avisa si el tema instalado es el de antes (solo imágenes):
  hay que volver a ejecutar `wallux inicio --instalar`.
- Seguridad: en `comandos.toml`, los marcadores (`%nombre%`, `%carpeta%`…) ya no pueden ejecutar
  nada aunque la plantilla los ponga entre comillas (`"%nombre%"`): el título de un fondo del
  Workshop con `$(…)` se quedaba como orden.
- **Playlist en una pantalla**: junto a «Reproducir» se elige si suena en todas las pantallas o
  en una; cada pantalla puede llevar su playlist.
- **Bloqueo de una sola pantalla**: `wallux bloqueo <id> --pantalla N` (o, en la ventana, «Poner
  en» una pantalla y «Más ▾ → Poner en el bloqueo de esa pantalla») fija ese fondo en el bloqueo
  de esa pantalla; las demás siguen con el de su escritorio. `wallux bloqueo --soltar N` la
  devuelve; `wallux bloqueo <id>` sin pantalla los quita todos.
- Ventana más clara: «Restaurar escritorio» también devuelve los colores de Plasma que pusieron el
  Estudio o la tecla T (antes solo se podían quitar con `wallux tema --quitar`); al elegir otro
  fondo se borra el aviso viejo y el rojo de un error ya no se queda pegado al nombre; al abrir
  una playlist se suelta el fondo elegido si no está en ella; «Reproducir» se apaga con la
  playlist vacía; «1 fondo», «1 falta» en singular; la Biblioteca sigue marcada en Propiedades y
  Estudio.
- El selector gasta mucha menos CPU en Rebanadas (ya no anima el fondo que tapa el abanico) y no
  relanza la vista previa si el fondo elegido no cambió. `wallux reglas crear --pantalla N` avisa
  si esa pantalla no existe.
- **Mezclador de audio**: arriba en Pantallas, el volumen y el silencio de cada pantalla en una sola
  vista, con «Silenciar todas» y «Sonido en todas».
- **Teclas configurables del selector** (azar, favorito, modo, curva, filtros, etiquetas, buscar,
  organizar…; con Mayús, la variante) en Ajustes → «Teclas del selector»; la ayuda se rehace con
  las teclas nuevas. **Buscador de ajustes** arriba en Ajustes (en español o inglés).
- **Organizar el selector en pantalla**: con la tecla L dentro del selector (↑ ↓ altura, ← → tamaño,
  B barra arriba o abajo, H ayuda, 0 como venía) o en Ajustes → «Selector en pantalla». Se guarda.
- **Optimizar imágenes al agregarlas**: las imágenes nuevas (también las del Estudio) se
  reducen a 3840 px de lado y se guardan en JPEG (PNG si tienen transparencia) cuando así ocupan
  menos. Se ajusta en Ajustes o con `wallux optimizar [si|no] [--lado N] [--calidad N]`;
  `wallux agregar --sin-optimizar` las copia tal cual.
- **Vista previa al pasar el ratón**: en la biblioteca, dejar el ratón medio segundo sobre un vídeo
  o un GIF lo reproduce en su tarjeta (por la gráfica si se puede); al salir se para. Se apaga en
  Ajustes.
- **Estudio de efectos y colores** (como el de skwd-wall): en «Más ▾ → Estudio» se apilan efectos
  sobre la imagen de un fondo (brillo, contraste, saturación, tono, calidez, desenfoque, viñeta,
  grano, pixelado, nitidez, sepia, blanco y negro, invertir), se reordenan y se guarda el resultado
  como un fondo nuevo (el original no se toca). Debajo, la paleta de Plasma sacada de ese fondo con
  tono, saturación, contraste, calidez y claro/oscuro ajustables; se guarda por fondo y se aplica a
  Plasma con un botón.
- **44 transiciones** (antes 28), como las familias de skwd-wall pero propias: arena que cae, duna,
  reloj de arena, acuarela, carboncillo, pincel de tinta, recortes de fotos, lamas que giran,
  corazón de papel, arcade (televisor de tubo), polaroid, espiral, gota de agua, burbujas, papel
  rasgado y telón.
- **Vista previa de vídeo por la gráfica**: el selector decodifica y reduce el vídeo con NVDEC
  (NVIDIA) o VA-API (Intel, AMD) y solo cae al procesador si la gráfica no puede.
  `WALLUX_VIDEO=cpu` obliga a usar el procesador.
- **Pantallas fijadas**: una pantalla fijada no cambia con lo que va «a todas» (playlists, reglas,
  poner sin elegir pantalla); pedirla por su número sí la cambia. En Pantallas o con
  `wallux fijar N` / `wallux soltar N`.
- **Comandos al poner un fondo** (como los de skwd-wall): por ejemplo `wal -i %imagen%` para sacar
  sus colores. Marcadores `%ruta%`, `%imagen%`, `%carpeta%`, `%id%`, `%nombre%`, `%tipo%` y
  `%pantalla%`, ya entre comillas. En Ajustes o con `wallux comandos`.
- **Ahorro con batería**: las reglas pueden `pausar` y `reanudar` el fondo animado (por ejemplo
  `enchufado:no` → pausar).
- **Reglas** (como las de skwd-wall): «cuando pase esto, haz aquello». Condiciones de hora, días,
  fechas, sol (amanecer, día, atardecer, noche; con tu latitud y longitud), batería, enchufado y
  número de pantallas, combinables con y / o / no; acciones: poner una playlist, un fondo, uno al
  azar o detener, en todas las pantallas o en una. El rotador las mira cada minuto y actúa solo al
  empezar a cumplirse, así que lo que cambies a mano se respeta. En Ajustes («Reglas») o con
  `wallux reglas`.
- **Playlists filtradas**: una playlist propia puede llenarse sola con los fondos que pasan un
  filtro (el mismo texto que la búsqueda del selector, p. ej. `color:azul forma:ancha -anime`) y
  se actualiza al instalar o borrar fondos. En la ventana («Llenar sola con») o con
  `wallux propia filtrar <nombre> «filtro»` (`--quitar` la vuelve manual).
- **Selector como skwd-wall (bloque A)**: órdenes por mayor resolución, contraste, colorido,
  minimalista y más usados; filtros de forma (S), color (C), carpeta (O) y perfil (P); la búsqueda
  entiende `ancho:1920..3840`, `duracion:<30s`, `tamano:>=10MiB`, `color:azul|rojo`,
  `forma:alto` y `a|b`. Etiquetas propias con un panel (E): filtrar con todas o cualquiera, añadir
  al elegido o a todos los de la vista. El reverso (Espacio) muestra resolución, tamaño, duración y
  veces puesto, y tiene acciones: copiar imagen o ruta, abrir la carpeta, regenerar la miniatura y
  añadir a una playlist propia. Insignias de tipo en las tarjetas, perfiles de biblioteca en
  Ajustes y la biblioteca se actualiza sola al instalar o borrar fondos. La resolución se lee del
  `scene.json` (también dentro de `scene.pkg`) y de las cajas del MP4, sin abrir procesos.
- **Modos nuevos**: Muro (pared sin huecos), Colección (un estante por etiqueta, ↑ ↓ cambian de
  estante), Arena (la elegida se arma con granos que caen) y Diamantes; las cuadrículas pueden ir
  planas, en arco, en cinta, en S o en cilindro (K).
- **Ventana reordenada**: la barra lateral queda en Biblioteca, Pantallas y Ajustes (nueva: atajo,
  transparencia y pantalla de bloqueo); Pantallas solo tiene lo de cada monitor. «Poner» va siempre
  el último con su pantalla al lado, y lo que se usa menos (desinstalar, quitar, bloqueo) está en
  «Más ▾». Se puede usar entera con el teclado (Tab y flechas en la rejilla, Intro pone el fondo) y
  los estados vacíos dicen qué hacer.
- **28 transiciones** en el plugin de Plasma (antes 9): persianas, panal, píxeles, remolino, cubo,
  página que se dobla, tinta, fuego, glitch, diafragma, lluvia, caleidoscopio, cartas y más. Tres
  siguen la imagen nueva: entra primero por sus zonas claras, por sus bordes o por su tono.
- **Transparencia**: la ventana y el selector pueden dejar ver el escritorio (de 0 a 80 %, en
  Ajustes). Con transparencia la ventana usa OpenGL y ocupa más memoria; sin ella, nada cambia.
- **Orden por color** en el selector (Alt+← →): los fondos como un arcoíris, los grises al final.
- **Modo Triángulos** en el selector (M): un mosaico que alterna la punta arriba y abajo; la elegida
  crece y se asoma hacia donde apunta.
- **Modo Rebanadas** en el selector (M): un abanico de cuñas que nacen en el borde derecho; la
  elegida se abre y ocupa casi toda la izquierda, y el abanico gira al cambiar (como «Slices» de
  skwd-wall).
- La ventana va siempre en **oscuro**, como el selector, aunque el sistema esté en claro.
- **Cada pantalla con su fondo al bloquear y al iniciar sesión**: `wallux bloqueo --por-pantalla`
  y `wallux inicio --instalar` (tema «wallux» de SDDM) ponen en cada pantalla el último fondo que
  tuvo y lo siguen al cambiar.
- README con **tabla de compatibilidad** (qué está probado y qué no) y cómo sacar el registro para
  **reportar un fallo**.

### English

- **Welcome**: the first time, the window shows how many wallpapers it found and where (or lets
  you choose the Steam folder), the picker shortcut and a checkbox to start the rotator with the
  session. Show it again in Settings → Status.
- **"Texture resolution" really saves video memory**: at "half" and "quarter" scene effects are
  also computed at that resolution (they stayed at full size). With two real scenes: from 1164 to
  644 MiB at "half" and from 1100 to 380 MiB at "quarter"; "full" looks the same as before.
- **Undo the last wallpaper**: `wallux deshacer [--pantalla N]` or "↶ Undo wallpaper" in the
  window put each screen back to the wallpaper it had before the last change (by hand, by a
  playlist or by a rule). `wallux historial` shows the last 50 changes; they survive a rotator
  restart.
- **Options like Wallpaper Engine's** (Settings → Playback, Quality and Advanced;
  `wallux opciones`, `wallux calidad`):
  - **Playback**: one action per case (another app fullscreen, maximized, focused, any window,
    another app playing audio, screen off or locked, battery, GameMode): keep running, mute, slow
    motion, pause (also because of a window on another screen) or stop and free memory.
  - **Per-app rules**, and the wallpaper pauses when the screen turns off (`wallux-render` reports
    it).
  - **Quality** low, medium, high and ultra: FPS, bloom, texture resolution and supersampling
    anti-aliasing.
  - **Advanced**: pause when video memory runs out, renderer priority, detailed log, DevTools and
    Chromium flags for web wallpapers.
  - «Reset» puts everything back to defaults.
  - Your existing automatic-pause settings are kept.
- **Scene scripts**: `getParent()` and `getChildren()` return the parent and child layers (they
  returned nothing). Icon docks, like the one in «Aesthetic Media Visualizer», no longer fail every
  frame.
- **"Wallux ASCII" takes links**: `wallux ascii <link>` (or paste it in the wallpaper's properties)
  downloads the image or video, turns it into ASCII and sets it. Direct links use `curl`; YouTube and
  other sites use `yt-dlp` if installed, at 480p and showing progress. Works in any file property.
  `wallux ascii` finds the wallpaper even if you added it under its old name.
- **"Wallux ASCII" has no petals by default**: turn on "Falling petals" in its properties, where you
  also pick how many and their color (separate from the kept color).
- **"Wallux ASCII" brightens dark files** on its own (can be turned off), and the built-in scene no
  longer shows while your file opens.
- **"Wallux ASCII" and "Imagen ASCII" are now a single wallpaper** that takes images, GIFs and
  videos, with a new look (silver plus one vivid color, falling petals, light and slow zoom). Without
  a file it draws a scene (night, smoke, planet, rain or waves). It reacts to the mouse and to music.
- **Removed the Grieta, Máquina and Ojo ASCII wallpapers**: Wallux Letras and Wallux ASCII remain.
- **Pick files in a wallpaper's properties** ("Choose…" in the window, a path in
  `wallux propiedades`), including Wallpaper Engine web wallpapers that ask for one.
- **"Wallux Letras" wallpaper** (`fondos/wallux-letras`): song lyrics typed as code, **synced to
  the song that is playing** (lyrics from LRCLIB), in an editor (with fake
  JavaScript around each line) or a terminal, with a **dark or light theme**, multiple cursors, scatter and a glow that follows the
  music; your lyrics and colors (or the cover's) in the properties.
  Ready to upload to the Wallpaper Engine Workshop.
- **Bundled wallpapers come preinstalled**: `instalar.sh` copies `fondos/` into the library (one
  you uninstall stays gone). The AUR package puts them in `/usr/share/wallux/fondos`.
- **Simpler selector**: only the main keys remain inside (arrows, Enter, Esc, `/` search,
  Tab type, Ctrl+↑↓ list, F favorite, R random, M mode and Space details), with one-line help.
  Sort, curve, animations, profile and which modes M cycles are picked in Settings → Selector on
  screen; tags and “use its colors” are on the card's back. Five modes remain (Carousel, Grid,
  Fan, Slices and Wall); Depth, Wheel, Honeycomb, Stack, Triangles, Collection, Sand and Diamonds
  were removed.
- **Shorter, smoother animations**: 550 ms transitions (was 1100) with a fast-start curve; the
  selector opens in 0.45 s (was 1.1 s). Wallpaper changes start sooner.
- **36 transitions** (was 44): removed stars, squares, kaleidoscope, rainbow, cards, slats, heart,
  bubbles and curtain; new “circle”; “slide” without bounce and a lighter “zoom”.

- **Fixes and missing pieces**: the renderer no longer grows in memory while covered; `forma:`
  measures WebM and MKV too; web wallpapers get the keyboard after a click and the right click;
  particle flocks (boids) and movement controls; a «N missing…» button on playlists (and
  `wallux workshop faltan`); automatic fit on the login screen.
- **Ideas from waywallen** (second round): change when the video ends, pause with the focused
  window and pause or mute when another app plays sound, presets for each wallpaper's properties,
  `wallux salud` and a «Status» group in Settings, canvases plus rotate and flip per screen,
  browse the Steam Workshop without an account and subscribe in Steam, and **3D glTF model
  wallpapers** (`wallux agregar model.glb`, animations included).
- **Automatic fit** (new default): every wallpaper covers the screen and looks good. If cropping
  loses little, it crops; otherwise (a wide video on the vertical screen) it is shown whole over a
  blurred, enlarged copy of itself. Scenes are cropped, as in Wallpaper Engine.
  `wallux ajustar --encaje auto` or «Automatic» in Screens.
- **Ideas from 10 other projects** (`doc/10-ideas-de-otros-proyectos.md`): scenes react to clicks
  and know what music is playing (SceneScript); new rules `program:`, `desktop:` (wallpaper per
  virtual desktop) and `theme:dark|light`; shader wallpapers (`wallux agregar waves.frag`); slow
  motion instead of pausing and playback speed; system info for web wallpapers (Lively
  compatible); `wallux captura` saves a screen's wallpaper as an image; theme colours for other
  apps (pywal-style files and a Konsole scheme); RGB lights with OpenRGB (`wallux rgb si`); a
  screensaver (`wallux salvapantallas 5`).
- **The login screen moves**: the «wallux» SDDM theme shows each screen's video wallpaper, or the
  animated (GIF) preview of a scene or web wallpaper, on top of the still image. Without
  QtMultimedia, or if the video fails, the image stays. Videos are hard-linked instead of copied
  when possible. `wallux inicio` warns if the installed theme is the old one (images only): run
  `wallux inicio --instalar` again.
- Security: in `comandos.toml`, placeholders (`%nombre%`, `%carpeta%`…) can no longer run anything
  even when the template quotes them (`"%nombre%"`): a Workshop title with `$(…)` used to run.
- **Playlist on one screen**: next to “Play” you choose all screens or one; each screen can run
  its own playlist.
- **Lock screen for a single screen**: `wallux bloqueo <id> --pantalla N` (or, in the window,
  “Set on” a screen and “More ▾ → Put on that screen's lock screen”) pins that wallpaper on that
  screen's lock screen; the others keep their desktop's. `wallux bloqueo --soltar N` releases it;
  `wallux bloqueo <id>` without a screen clears them all.
- Clearer window: “Restore desktop” also brings back the Plasma colors set by the Studio or the T
  key (before, only `wallux tema --quitar` could); choosing another wallpaper clears the old
  notice and an error's red no longer sticks to the name; opening a playlist drops the chosen
  wallpaper if it is not in it; “Play” is disabled on an empty playlist; singular “1 wallpaper”;
  Library stays highlighted in Properties and Studio.
- The selector uses much less CPU in Slices (it no longer animates the background hidden by the
  fan) and does not restart the preview if the chosen wallpaper did not change. `wallux reglas
  crear --pantalla N` warns if that screen does not exist.
- **Audio mixer**: at the top of Screens, every screen's volume and mute in one view, with
  “Mute all” and “Unmute all”.
- **Configurable selector keys** (random, favorite, mode, curve, filters, tags, search,
  arrange…; with Shift, the variant) in Settings → “Selector keys”; the help text follows the new
  keys. **Settings search** at the top of Settings (in Spanish or English).
- **Arrange the selector on screen**: press L inside the selector (↑ ↓ height, ← → size, B bar top
  or bottom, H help, 0 reset) or use Settings → “Selector on screen”. It is remembered.
- **Optimize images when adding them**: new images (also from the Studio) are scaled
  down to 3840 px on the long side and stored as JPEG (PNG if they have transparency) when that
  makes them smaller. Set it in Settings or with `wallux optimizar [si|no] [--lado N]
  [--calidad N]`; `wallux agregar --sin-optimizar` copies them as they are.
- **Hover preview**: in the library, resting the mouse on a video or GIF for half a second plays it
  in its card (on the GPU when possible); it stops when the mouse leaves. Can be turned off in
  Settings.
- **Effects and color studio** (like skwd-wall's): in “More ▾ → Studio” you stack effects on a
  wallpaper's image (brightness, contrast, saturation, hue, warmth, blur, vignette, grain,
  pixelate, sharpen, sepia, black and white, invert), reorder them and save the result as a new
  wallpaper (the original is untouched). Below, the Plasma palette taken from that wallpaper, with
  adjustable hue, saturation, contrast, warmth and light/dark; saved per wallpaper and applied to
  Plasma with one button.
- **44 transitions** (28 before), after skwd-wall's families but our own: falling sand, dune,
  hourglass, watercolor, charcoal, ink brush, photo cutouts, rotating slats, paper heart, arcade
  (CRT), polaroid, spiral, water drop, bubbles, torn paper and curtain.
- **Video preview on the GPU**: the picker decodes and downscales the video with NVDEC (NVIDIA) or
  VA-API (Intel, AMD) and only falls back to the CPU if the GPU can't. `WALLUX_VIDEO=cpu` forces
  the CPU.
- **Pinned screens**: a pinned screen is not changed by what goes to «every screen» (playlists,
  rules, setting without a screen); asking for it by number still does. In Screens or with
  `wallux fijar N` / `wallux soltar N`.
- **Commands when a wallpaper is set** (like skwd-wall's): e.g. `wal -i %imagen%` to take its
  colors. Placeholders `%ruta%`, `%imagen%`, `%carpeta%`, `%id%`, `%nombre%`, `%tipo%` and
  `%pantalla%`, already quoted. In Settings or with `wallux comandos`.
- **Battery saving**: rules can `pausar` (pause) and `reanudar` (resume) the animated wallpaper
  (e.g. `enchufado:no` → pause).
- **Rules** (like skwd-wall's): «when this happens, do that». Conditions on time, weekdays, dates,
  the sun (sunrise, day, sunset, night; from your latitude and longitude), battery, plugged in and
  number of screens, combined with and / or / not; actions: play a playlist, set a wallpaper, a
  random one or stop, on every screen or one. The rotator checks them every minute and acts only
  when a rule starts to match, so manual changes are kept. In Settings («Rules») or with
  `wallux reglas`.
- **Filtered playlists**: an own playlist can fill itself with the wallpapers that pass a filter
  (the same text as the picker search, e.g. `color:blue shape:wide -anime`) and follows installs
  and removals. In the window («Fill itself with») or with
  `wallux propia filtrar <name> «filter»` (`--quitar` makes it manual again).
- **skwd-wall-style picker (block A)**: sort by highest resolution, contrast, colorfulness,
  minimalism and most used; filters for shape (S), color (C), folder (O) and profile (P); search
  understands `width:1920..3840`, `duration:<30s`, `size:>=10MiB`, `color:blue|red`,
  `shape:tall` and `a|b`. Your own tags with a panel (E): match all or any, add to the chosen
  wallpaper or to everything shown. The card back (Space) shows resolution, size, duration and
  times set, with actions: copy image or path, open folder, regenerate thumbnail and add to a
  playlist. Type badges, library profiles in Settings, and the library refreshes itself when
  wallpapers are installed or removed. Resolution comes from `scene.json` (also inside
  `scene.pkg`) and MP4 boxes, without spawning processes.
- **New modes**: Wall, Collection (one shelf per tag, ↑ ↓ change shelf), Sand (the chosen one
  builds up from falling grains) and Diamonds; grids can be flat, arc, ribbon, S or cylinder (K).
- **Reorganized window**: the sidebar is now Library, Screens and Settings (new: shortcut,
  transparency and lock screen); Screens only has per-monitor options. “Set” is always last, next to
  its screen, and the less common actions (uninstall, remove, lock screen) live under “More ▾”. The
  whole window works from the keyboard (Tab, arrows in the grid, Enter sets the wallpaper) and empty
  states say what to do.
- **28 transitions** in the Plasma plugin (up from 9): blinds, honeycomb, pixels, swirl, cube, page
  curl, ink, fire, glitch, iris, rain, kaleidoscope, cards and more. Three follow the new image: it
  comes in first through its bright areas, its edges or its hue.
- **Transparency**: the window and the picker can let the desktop show through (0 to 80 %, in
  Settings). With transparency the window uses OpenGL and takes more memory; without it, nothing
  changes.
- **Sort by color** in the picker (Alt+← →): wallpapers as a rainbow, greys last.
- **Triangles layout** in the picker (M): a mosaic that alternates points up and down; the chosen
  one grows and leans the way it points.
- **Slices layout** in the picker (M): a fan of wedges coming out of the right edge; the chosen one
  opens up and fills most of the left, and the fan turns as you move (like skwd-wall's «Slices»).
- The window is always **dark**, like the picker, even when the system uses a light theme.
- **Each screen with its own wallpaper on the lock and login screens**: `wallux bloqueo
  --por-pantalla` and `wallux inicio --instalar` (the «wallux» SDDM theme) give each screen the
  last wallpaper it had and follow it when it changes.
- README with a **compatibility table** (what is tested and what isn't) and how to grab the log to
  **report a bug**.

## [0.3.0] — no se llegó a publicar / never released

Sus cambios salen en 0.4.0. / Its changes ship in 0.4.0.

### Español

- **Ventana** para ver, buscar y filtrar los fondos instalados de Wallpaper Engine y ponerlos en una
  pantalla o en todas.
- **Selector a pantalla completa** con atajo (Ctrl+Alt+Mayús+W): carrusel o rejilla, búsqueda,
  filtros por tipo, orden, favoritos y detalles de cada fondo.
- **Playlists** de Wallpaper Engine con su orden e intervalo, y playlists propias. El tiempo de cada
  fondo se puede cambiar en las dos.
- **Pantallas**: encaje, FPS, sonido y volumen por monitor, o un fondo extendido por todos.
- **Temas de color** de Plasma sacados del fondo.
- **Agregar** imágenes, vídeos o carpetas web como fondos, y **desinstalar** fondos.
- **Motor propio** (`wallux-render`, Vulkan): pinta escenas de Wallpaper Engine con efectos,
  partículas, texto, audio, parallax y SceneScript (en parte), y cambia de fondo con transiciones.
- **Inglés**: la ventana y el selector salen en inglés si el sistema no está en español. README en
  inglés.
- **Seguridad**: los lectores de archivos del Workshop no se fían de los tamaños que traen los
  archivos, los guiones tienen tope de pila, ffmpeg y mpv solo abren archivos locales y los
  servicios de systemd corren con permisos mínimos y tope de memoria. `cargo-deny` revisa las
  dependencias y `SECURITY.md` explica cómo avisar de fallos.
- Reversible: `wallux restaurar` devuelve el escritorio a como estaba.

### English

- **A window** to browse, search and filter installed Wallpaper Engine wallpapers and set them on
  one screen or all of them.
- **A full-screen picker** on a shortcut (Ctrl+Alt+Shift+W): carousel or grid, search, filters by
  type, sort order, favorites and per-wallpaper details.
- **Wallpaper Engine playlists** with their order and interval, plus your own playlists. How long
  each wallpaper lasts can be changed in both.
- **Screens**: scaling, FPS, sound and volume per monitor, or one wallpaper spanned across all.
- **Plasma color schemes** taken from the wallpaper.
- **Add** images, videos or web folders as wallpapers, and **uninstall** wallpapers.
- **Own engine** (`wallux-render`, Vulkan): draws Wallpaper Engine scenes with effects, particles,
  text, audio, parallax and SceneScript (partly), and switches wallpapers with transitions.
- **English**: the window and the picker are in English when the system isn't in Spanish. English
  README.
- **Security**: the Workshop file readers don't trust the sizes stored in the files, scripts have a
  stack limit, ffmpeg and mpv only open local files, and the systemd services run with minimal
  permissions and a memory cap. `cargo-deny` checks the dependencies and `SECURITY.md` explains how
  to report issues.
- Reversible: `wallux restaurar` puts the desktop back as it was.

[0.4.0]: https://github.com/Aluiscard-develop/Wallux/releases/tag/v0.4.0
