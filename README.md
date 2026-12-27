<p align="center"><img src="media/icono.svg" width="128" alt="Icono de Wallux"></p>

# Wallux

**Tus fondos de Wallpaper Engine, en tu escritorio Linux.** Ligero, hecho en Rust, para KDE Plasma 6.
*Your Wallpaper Engine wallpapers on your Linux desktop. Lightweight, written in Rust, for KDE Plasma 6.*

[Read this in English](README.en.md)

> Estado: **MVP terminado** (hitos R0–R13). Detalle y medidas en
> [`doc/estado-implementacion.md`](doc/estado-implementacion.md). Antes se llamaba `wegestor`: al
> instalar Wallux se migran tus datos y se quita la versión anterior.

Wallpaper Engine (Steam + Proton) no puede poner fondos en el escritorio de Linux. Wallux sí: los
pinta con su propio renderizador (Vulkan) y los gestiona, sin instalar ningún otro plugin.

- **Ventana** para ver los fondos instalados con miniatura, buscarlos por nombre, tipo y etiqueta,
  y ponerlos en una pantalla o en todas.
- **Selector a pantalla completa** con **Ctrl+Alt+Mayús+W** (o el atajo que elijas en
  «Ajustes» o con `wallux atajo Meta+F9`): ← → para elegir, ↑ ↓ para cambiar de
  lista, Enter lo pone en la pantalla donde estás, Mayús+Enter en todas, Esc cierra. M cambia
  de modo (carrusel, rejilla, profundidad, abanico, rueda, panal, pila, triángulos y rebanadas), A la animación con que
  llegan las tarjetas (al azar si no eliges) y Mayús+A una
  animación propia al poner el fondo (por defecto ninguna: se ve solo la transición del escritorio). La
  tarjeta elegida muestra unos segundos de su vídeo (o su GIF animado) al quedarte en ella. `/` busca (título o etiqueta; `-palabra` excluye), Tab filtra por
  tipo, Alt+← → cambia el orden, R salta a uno al azar, F marca favorito, Mayús+F muestra solo
  favoritos, Espacio da la vuelta a la tarjeta para ver sus datos y T pone los colores del fondo
  elegido en todo Plasma (Mayús+T, en claro).
- **Icono en la bandeja** (junto al reloj y el volumen): `wallux bandeja`, o «Icono en la
  bandeja» con clic derecho en Wallux del menú. Clic: abre Wallux; rueda: fondo siguiente o
  anterior; menú: el selector, Pantallas, siguiente/anterior, pausar o reanudar, «Arrancar con la
  sesión» y «Quitar de la bandeja».
- **Temas de color** sacados del fondo: `wallux tema <id> [--claro]`; `wallux tema --quitar` o
  `wallux restaurar` devuelven tu esquema de antes.
- **Playlists** de Wallpaper Engine reproducidas **con su orden e intervalo**, y **playlists propias** creadas desde la ventana. Cuánto dura cada fondo
  se cambia en cualquiera de las dos (`wallux intervalo Fondoslinux 10`); en las de Wallpaper
  Engine se guarda en Wallux, sin tocar su `config.json`, y vale al momento si está sonando. Cada
  pantalla puede llevar la suya a la vez, o una extendida por todas:
  `wallux propia ajustar Noches --pantalla 1` (o `todas`, `extendida`).
- **Pantallas como en Wallpaper Engine:** cada monitor con su resolución y orientación, y cómo
  encaja el fondo (ajustar, rellenar o estirar, con vista previa), FPS, sonido y volumen; o un fondo
  extendido por todas. `wallux pantallas`, `wallux ajustar --pantalla 1 --encaje recortar --fps 30`.
- **Opciones como las de Wallpaper Engine** (Ajustes → Reproducción, Calidad y Avanzado, o
  `wallux opciones`):
  - **Reproducción**: qué hace el fondo con otra app a pantalla completa, maximizada, con el foco o
    con sonido, con la pantalla apagada o bloqueada, con batería o GameMode. Puede seguir,
    silenciarse, ir a cámara lenta, pausarse (en esa pantalla o por una ventana de cualquiera) o
    pararse y **liberar la memoria**.
  - **Reglas por aplicación** (`steam_app_*@completa=liberar, krita=nada`).
  - **Calidad**: baja, media, alta o ultra (`wallux calidad media`), o a tu gusto con FPS,
    resplandor, resolución de las texturas y suavizado de bordes.
  - **Avanzado**: pausar si se acaba la memoria de la gráfica, prioridad del renderizador, registro
    con detalle, inspector y opciones de Chromium para los fondos web.
  - `wallux opciones --de-fabrica` lo deja todo como venía.
  - La pausa espera un momento antes de seguir y, si quieres, desenfoca el fondo mientras dura.
- **Pantalla de bloqueo** con tu fondo: clic derecho en una tarjeta → «Poner en la pantalla de
  bloqueo», o «Igual que la pantalla principal» en «Ajustes»; también `wallux bloqueo <id>`, o `wallux bloqueo --igual` para que
  cambie con la pantalla principal (también con la playlist). Los vídeos se ven tal cual; escenas y
  web, con su vista previa. `wallux bloqueo --quitar` (o `restaurar`) la deja como estaba.
  Con varias pantallas, `wallux bloqueo --por-pantalla` pone en cada una el último fondo que tuvo
  y la sigue al cambiar.
- **Inicio de sesión (SDDM)** con el fondo de cada pantalla: `wallux inicio --instalar` (pide la
  contraseña de administrador) instala el tema «wallux», que es Breeze con la vista previa del
  último fondo de cada pantalla; se pone al día solo al cambiar de fondo. `wallux inicio --quitar`
  vuelve al tema de antes.
- **Desinstalar fondos** desde la ventana (menú de la tarjeta o botón, con confirmación) o con
  `wallux desinstalar <id>`: los del Workshop se ocultan y se abre su página de Steam para
  desuscribirte; tus proyectos propios van a la papelera; los que trae Wallpaper Engine se
  ocultan (`wallux mostrar <id>` los devuelve).
- **Más automático**: reglas por hora, día, sol, batería, **programa abierto** (`programa:krita`),
  **escritorio virtual** (`escritorio:2`, un fondo por escritorio) o **tema claro u oscuro**;
  **cámara lenta** en vez de pausa; **salvapantallas** (`wallux salvapantallas 5`).
- **Más tipos y extras**: **shaders** GLSL (`wallux agregar ondas.frag`, estilo Shadertoy), escenas
  que **responden al clic** y a la **música**, **datos del sistema** para fondos web (compatibles
  con Lively), `wallux captura`, **colores del fondo en la terminal y Konsole** y **luces RGB**
  con OpenRGB (`wallux rgb si`).
- **Reversible**: «Restaurar escritorio» (o `wallux restaurar`) devuelve el fondo y los ajustes
  que había antes de usarlo, fuera cual fuera.

Ligero: rotador de ~4 MB y 0 % de CPU en reposo; la ventana (~50 MB) y el selector (~65 MB) se
cierran del todo. Sin telemetría, sin red salvo lo que pidas
(Workshop, letras de canciones, bajar un enlace), y nunca escribe en los archivos de Wallpaper Engine.

La ventana y el selector siguen el idioma del sistema: en español si está en español y en inglés
si no. La CLI y sus mensajes, por ahora, solo en español.

## Requisitos

- KDE Plasma 6 (probado en Wayland, CachyOS) y una gráfica con Vulkan. Si usabas
  `wallpaper-engine-kde-plugin`, puedes conservarlo (`wallux motor plugin`) o quitarlo.
- Wallpaper Engine de Steam (app 431960). Wallux lo encuentra solo en `~/.local/share/Steam`,
  `~/.steam`, Steam Flatpak o Snap, y en cualquier biblioteca de otro disco. Si aun así no lo ve,
  indica la carpeta en `~/.config/wallux/config.toml` (`steam = "~/ruta"`) o en `WALLUX_STEAM`.
- Rust estable (para compilar; el instalador avisa si falta).

### Compatibilidad

| | Estado |
|---|---|
| KDE Plasma 6, Wayland | Probado (CachyOS) |
| KDE Plasma 6, X11 | Debería funcionar; sin probar |
| KDE Plasma 5 u otros escritorios (GNOME, Hyprland…) | No: Wallux usa el scripting de Plasma 6 |
| NVIDIA (driver propietario) | Probado (RTX 2060 Super) |
| AMD e Intel (Mesa, Vulkan) | Debería funcionar; sin probar en hardware real (sí con lavapipe) |
| Fondos de vídeo y web | Probados |
| Escenas | La mayoría; marionetas y modelos 3D, en parte |
| Fondos de tipo «application» | No: son programas de Windows |
| Steam nativo, Flatpak o Snap; bibliotecas en otro disco | Se detectan solos |
| Varias pantallas, también verticales | Probado con dos (una vertical) |
| Plugin `wallpaper-engine-kde-plugin` | Opcional: Wallux puede usarlo o su propio motor |

Si lo pruebas en algo marcado «sin probar», cuéntalo en un issue (funcione o no).

## Instalación

```bash
git clone https://github.com/Aluiscard-develop/Wallux
cd Wallux
empaquetado/instalar.sh                          # binarios en ~/.local/bin, lanzadores y atajo
systemctl --user enable --now wallux           # opcional: para que las playlists avancen solas
```

Para actualizar: `git pull` y vuelve a ejecutar `empaquetado/instalar.sh` (respeta tu atajo y
reinicia el rotador si estaba en marcha).

### Desinstalar

```bash
empaquetado/desinstalar.sh          # restaura el escritorio y quita Wallux; conserva tus playlists
empaquetado/desinstalar.sh --todo   # además borra playlists propias, ocultos y ajustes
```

No toca Wallpaper Engine.

## Uso desde la terminal

```bash
wallux fondos --buscar neon --tipo video --etiqueta Anime
wallux playlists -d
wallux poner 2799397646 --pantalla 1
wallux reproducir Fondoslinux [--we|--propia] [--pantalla N]
wallux siguiente | anterior | detener | estado
wallux intervalo Fondoslinux 10 [--orden secuencial]   # --original vuelve al de Wallpaper Engine
wallux atajo Meta+F9                             # atajo del selector; --quitar, --original
wallux bandeja                                 # icono en la bandeja del sistema
wallux propia crear Noches && wallux propia anadir Noches 2799397646 1616446193
wallux desinstalar 2799397646                  # Workshop: oculta y abre Steam; propio: --si
wallux mostrar 2799397646                      # si al final no te desuscribiste
wallux agregar ~/Imágenes/playa.jpg --etiqueta Playa   # imagen, vídeo o carpeta web a Wallux
wallux workshop                                # abre el Workshop en Steam para suscribirte
wallux deshacer                                # vuelve al fondo de antes del último cambio
wallux historial                               # los últimos cambios de fondo
wallux restaurar
wallux bloqueo --igual                         # la pantalla de bloqueo, como la principal
wallux bloqueo --por-pantalla                  # cada pantalla de bloqueo con su último fondo
wallux inicio --instalar                       # lo mismo en el inicio de sesión (SDDM)
wallux pantallas --json                        # fondos, playlists, pantallas y estado también en JSON
```

## Fondos incluidos

Fondos web originales en `fondos/`, cada uno un único `index.html` sin subrecursos (no depende de
`file://`). `instalar.sh` los deja ya en la biblioteca (uno que desinstales no vuelve); desde AUR
están en `/usr/share/wallux/fondos` y se agregan con `wallux agregar /usr/share/wallux/fondos/<carpeta>`.
A mano, con `wallux agregar fondos/<carpeta>` o «Agregar fondo…»; en Wallpaper Engine
se abren con «Abrir desde archivo» y sus opciones salen en las propiedades. En un navegador se
prueban con parámetros, por ejemplo `index.html?paleta=rojo`.

- `wallux-imagen-ascii` («Wallux ASCII»): tu **imagen, GIF o vídeo** como ASCII, en plata con un solo
  color vivo (o con los suyos), con pétalos que caen si los enciendes (cuántos y de qué color), luz y zoom lento. Sin archivo pinta una escena:
  noche, humo, planeta con anillo, lluvia de símbolos u ondas, con seis paletas. Reacciona al ratón y
  a la música. El archivo se elige en las propiedades del fondo («Elegir…») o con
  `wallux ascii ~/Vídeos/algo.mp4` (o `wallux propiedades wallux-wallux-ascii imagen …`; si lo
  agregaste antes del cambio de nombre, su id es `wallux-wallux-imagen-ascii`).
  También vale un **enlace**: pégalo en las propiedades o usa
  `wallux ascii 'https://www.youtube.com/watch?v=…'` (entre comillas), que lo baja, lo convierte y
  lo pone. Los enlaces directos a una imagen o un vídeo van sin nada más; YouTube y otros sitios
  necesitan `yt-dlp` y `deno` (`sudo pacman -S yt-dlp deno`). Se guarda en
  `~/.local/share/wallux/enlaces/`, solo la imagen (480p, sin sonido) y para tu uso; en la
  terminal se ve cuánto lleva.
  `python3 incrustar.py foto.jpg` lo mete dentro del `index.html`.
- `wallux-letras`: letras de canciones que se escriben como código (estilo «kinetic lyrics»),
  sincronizadas con lo que suena (integración de medios de Wallpaper Engine o MPRIS en Wallux; la
  letra con tiempos sale de LRCLIB), en un editor (IDE) con JavaScript de mentira alrededor de cada
  verso (if, for, async, eventos, try/catch) o en una terminal, con tema oscuro o claro: un cursor más cuando un verso se repite, letras que se
  dispersan, panel de terminal en los instrumentales y brillo con la música. Sin música, hora y
  fecha en ASCII. En horizontal la ventana ocupa casi toda la pantalla. Tu propia letra
  (versos separados por `/`) y tus colores en las propiedades, p. ej.
  `index.html?modo=terminal&letra=uno dos / tres`.

## Problemas frecuentes

| Síntoma | Qué hacer |
|---|---|
| «no hay sesión de D-Bus» o «plasmashell no está en marcha» | Wallux habla con Plasma: ejecútalo dentro de tu sesión de KDE Plasma 6, no por SSH ni desde otra sesión. |
| `wallux fondos` dice «0 de 0 fondos» | No encontró Wallpaper Engine: indica la carpeta de Steam con `WALLUX_STEAM` o `steam = "…"` en `~/.config/wallux/config.toml`. |
| El fondo no cambia en el escritorio | Comprueba que el renderizador está en marcha: `systemctl --user status wallux-render`. Con el plugin de Wallpaper Engine, su «modo global» debe estar apagado. |
| Un fondo web se ve en blanco | Con Wallux hace falta `qt6-webengine`. Si usas el plugin de Wallpaper Engine, es un fallo suyo con Qt 6.14: aplica `sudo parches/plugin-web.sh` (`sudo parches/plugin-web.sh deshacer` lo revierte) y reinicia Plasma. |
| La playlist no avanza sola | El rotador no está en marcha: `systemctl --user enable --now wallux`; `wallux estado` lo confirma. |
| El atajo no abre el selector | Otra acción lo usa: elige otro con `wallux atajo Meta+F9` o en «Ajustes». |
| Me gustaba más el fondo de antes | `wallux deshacer` (o «↶ Deshacer fondo» en la ventana); `--pantalla N` solo en esa. `wallux historial` enseña los últimos 50. |
| Quiero dejarlo todo como antes | `wallux restaurar` (o «Restaurar escritorio» en la ventana). |
| Quiero reportar un fallo | Abre un issue con lo que hiciste, tu distribución y tu gráfica, y adjunta el registro de hoy: `journalctl --user -u wallux -u wallux-render --since today > wallux.log`. Wallux no guarda registros propios: todo va a journald. |

Los mensajes de error de la CLI terminan con código 2 si es algo que puedes corregir (un nombre o
una opción) y 3 si falló el sistema (D-Bus, permisos, disco).

## Desarrollo

```bash
cargo fmt --all --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

| Documento | Contenido |
|---|---|
| [`doc/00-vision-y-principios.md`](doc/00-vision-y-principios.md) | Qué es, para quién, qué queda fuera |
| [`doc/01-arquitectura.md`](doc/01-arquitectura.md) | Datos de WE, control del plugin, diseño |
| [`doc/02-formato-de-datos.md`](doc/02-formato-de-datos.md) | Playlists propias, config, protocolo |
| [`doc/05-roadmap-mvp.md`](doc/05-roadmap-mvp.md) | Hitos |
| [`doc/06-preguntas-abiertas.md`](doc/06-preguntas-abiertas.md) | Dudas por cerrar |
| [`doc/estado-implementacion.md`](doc/estado-implementacion.md) | Qué está hecho, cómo se verificó y medidas |
| [`doc/adr/`](doc/adr/) | Decisiones de arquitectura |

## Licencia

[MIT](LICENSE).

Wallpaper Engine es una marca de sus autores. Este proyecto no está afiliado con ellos, no incluye ni
redistribuye fondos y solo lee los archivos que ya tienes instalados.
