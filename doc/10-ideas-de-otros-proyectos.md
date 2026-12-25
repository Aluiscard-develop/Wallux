# Ideas de otros proyectos de fondos animados

Revisión del 2026-12-14 de diez proyectos conocidos, para ver qué le faltaba a Wallux. Solo se
tomaron **ideas**; el código es de Wallux. Lo que ya tenía (transiciones, pausa automática, varias
pantallas, bloqueo y SDDM, audio, playlists, reglas, Estudio…) no se repite aquí.

| Proyecto | Qué se tomó | En Wallux |
|---|---|---|
| Wallpaper Engine (Windows) | Clic y música en escenas (SceneScript), salvapantallas, luces RGB | R35, R42, R41 |
| Lively Wallpaper | Reglas por programa, shaders, datos del sistema (`livelySystemInformation`), salvapantallas | R36, R37, R39, R42 |
| linux-wallpaperengine | Captura del fondo (`--screenshot`) | R40 (`wallux captura`) |
| Smart Video Wallpaper Reborn (KDE) | Velocidad, cámara lenta en vez de pausa, fondo según claro/oscuro | R38, R36 |
| Plash (macOS) | Interactuar con el fondo | R35 (escenas; las webs ya lo hacían) |
| pywal (y skwd-wall) | Colores del fondo en la terminal y otras apps | R41 |
| skwd-wall | Fondo por escritorio virtual (B15, lo último que faltaba) | R36 (`escritorio:N`) |
| Hidamari, Komorebi, swww, mpvpaper | Nada nuevo: vídeo, web, transiciones y opciones de mpv ya estaban | — |

## Lo que no se tomó

- **Página web en vivo como fondo (Hidamari, Plash)**: depende de internet, como Wallhaven, YouTube,
  Unsplash y Bing, que Luis ya descartó. (YouTube, solo para bajar un enlace concreto a «Wallux
  ASCII»: ADR 0008, 2026-12-25.)
- **Búsqueda con IA y fuentes en línea**: descartadas antes (ADR 0006).
- **Fondos de aplicación (Lively: Unity, Godot)**: son programas; no encajan con «ligero».

## Límites conocidos

- Clics en escenas: el rectángulo de la capa no tiene en cuenta su giro ni las «hitbox» de las
  marionetas.
- Música en escenas: los colores de la carátula solo si es un archivo (`file://`; Spotify da una
  dirección web y Wallux no baja nada).
- Cámara lenta: solo vídeos y escenas; las webs se pausan como antes.
- Salvapantallas: usa «mostrar el escritorio» de KWin, así que los iconos del escritorio se ven.
- Shaders: sin texturas (`iChannel0…3`) ni pases múltiples de Shadertoy.
