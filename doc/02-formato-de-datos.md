# Formato de datos

## Playlists propias

`~/.config/wallux/playlists.toml`. Las crea y edita la ventana; también se pueden escribir a mano.

```toml
[[playlist]]
nombre = "Noches"
intervalo_min = 30          # 1–1440
orden = "aleatorio"         # aleatorio | secuencial
pantalla = 1                # opcional: solo en esa pantalla (sin ella, en todas)
# extender = true           # opcional: cada fondo abarca todas las pantallas (sin «pantalla»)
fondos = ["2799397646", "1616446193", "3336571356"]   # ids del Workshop
```

Las playlists de Wallpaper Engine no se tocan: si cambias su intervalo u orden en Wallux, se
guarda aquí y tapa lo que diga su `config.json` (`wallux intervalo <playlist> --original` lo quita).

```toml
[[we]]
nombre = "Fondoslinux"      # playlist de Wallpaper Engine
intervalo_min = 10          # 1–1440
orden = "secuencial"
```

Reglas:

- `nombre` único entre las propias. Si coincide con una de Wallpaper Engine, en la CLI se elige con
  `--propia`/`--we`.
- Un id que ya no está instalado se conserva (por si vuelve) y se salta al reproducir.
- Se escribe de forma atómica (archivo temporal + renombrar).

## Configuración

`~/.config/wallux/config.toml`, todo opcional:

```toml
steam = "~/.local/share/Steam"   # o WALLUX_STEAM
pantallas = "todas"              # todas | 0 | 1 …  (dónde pone el fondo por defecto)
```

## Fondos ocultos

`~/.config/wallux/ocultos.toml`: fondos del Workshop que desinstalaste y que Steam aún no ha
borrado, y fondos incluidos con Wallpaper Engine que ocultaste. No salen en la biblioteca, el selector ni las playlists. Cuando la carpeta desaparece, el
id se borra solo de la lista. `wallux mostrar <id>` lo devuelve.

```toml
ocultos = ["2799397646"]
```

## Selector

`~/.config/wallux/selector.toml`: lo que el selector recuerda entre usos. Lo escribe el selector;
se puede borrar sin perder nada más.

```toml
modo = "rejilla"        # "carrusel", "rejilla", "profundidad", "abanico", "rueda", "panal" o "pila"
orden = "recientes"     # "lista", "nombre", "instalados" o "recientes"
entrada = "azar"        # al abrir: "azar", "subir", "cascada", "barajar", "espiral", "repartir" o "acercar"
al_poner = "ninguna"    # al poner: "ninguna" (solo la transición del escritorio), "azar", "expandir", "destello", "cortina", "circulo" o "persiana"
favoritos = ["2799397646"]
recientes = ["2799397646"]  # puestos desde el selector, el último primero (máximo 100)
```

## Pantalla de bloqueo

`~/.local/state/wallux/bloqueo.toml` (ADR 0005): lo que había en `kscreenlockerrc` antes del primer
`wallux bloqueo`. Existe solo mientras la pantalla de bloqueo es de Wallux; `wallux bloqueo --quitar`
o `wallux restaurar` lo devuelven y lo borran. Una clave que no estaba se omite (y se borra al
devolverla).

```toml
plugin = "org.kde.image"                       # [Greeter] WallpaperPlugin
imagen = "file:///usr/share/wallpapers/x.png"  # [Greeter][Wallpaper][org.kde.image][General] Image
vista = "file:///usr/share/wallpapers/x.png"   # … PreviewImage
sigue = true                                   # cambia con la pantalla principal (--igual)
por_pantalla = true                            # cada pantalla con su último fondo (--por-pantalla)

[[fijos]]                                      # wallux bloqueo <id> --pantalla N: no sigue al escritorio
pantalla = 1
fondo = "2829472561"
```

Con `--por-pantalla` el greeter usa el fondo «Wallux» y su clave `PorPantalla` (en
`[Greeter][Wallpaper][com.github.aluiscard.wallux][General]`) lleva la lista en JSON. Cada ventana
del greeter elige la suya con `ui/pantalla.js`: por nombre de salida, luego por posición y tamaño,
luego por tamaño, luego por posición y, si nada casa, la primera.

```json
[{"numero": 0, "nombre": "DP-1", "x": 0, "y": 0, "ancho": 1920, "alto": 1080,
  "fuente": "file:///…/mi%20video.mp4+video"},
 {"numero": 1, "nombre": "DP-2", "x": 1920, "y": 0, "ancho": 1080, "alto": 1920,
  "fuente": "file:///…/preview.gif+imagen"}]
```

## Inicio de sesión (SDDM)

ADR 0007. `/var/lib/wallux/inicio/` (del usuario, la crea `wallux inicio --instalar`): por cada
pantalla, una copia de la vista previa (`<pantalla>-<id>-imagen.<ext>`, permisos 644) y, en los
fondos de vídeo, el vídeo (`<pantalla>-<id>-video.<ext>`: enlace duro si ya es legible para todos y
está en el mismo disco, si no copia 644; más de 1 GiB no se pone); y `pantallas.js`, la misma lista
de arriba con `imagen` (la quieta) y `animado` (vídeo, o la misma vista previa si es GIF) en vez de
`fuente`. El tema `/usr/share/sddm/themes/wallux` (Breeze con dos líneas cambiadas y
`WalluxAnimado.qml`/`WalluxVideo.qml`, que ponen el vídeo o el GIF encima) la lee por un enlace;
`/etc/sddm.conf.d/zz-wallux.conf` lo elige. `wallux inicio --quitar` borra las tres cosas.

## Tema de color

`~/.local/state/wallux/tema.toml`: el esquema de color de Plasma que había antes del primer tema
de Wallux. Existe solo mientras hay un tema de Wallux puesto; `wallux tema --quitar` o
`wallux restaurar` aplican ese esquema y lo borran. Los esquemas de Wallux son
`~/.local/share/color-schemes/WalluxA.colors` y `WalluxB.colors` (se alternan).

```toml
esquema = "BreezeDark"
```

## Fondos agregados

`~/.local/share/wallux/fondos/<id>/` (o `$XDG_DATA_HOME/wallux/fondos`). Los crea `wallux agregar`
o el botón «Agregar fondo…»: copia del original más un `project.json` escrito por Wallux (mismo
formato que el de Wallpaper Engine, con `"wallux": {"origen": …}`). El id es `wallux-<título>`
(`-2`, `-3`… si se repite), así nunca choca con un id del Workshop.

- Imagen (png, jpg, webp, gif, bmp): `index.html` con la imagen incrustada (`data:`) y
  `preview.<ext>`; tipo `web`.
- Vídeo (mp4, webm, mkv, mov, avi, m4v): `video.<ext>`; tipo `video`.
- Carpeta con `index.html`: se copia entera; tipo `web`.
- Carpeta con `project.json`: se copia entera y se conserva su tipo.

Desinstalar uno lo manda a la papelera, como un proyecto propio.

## Enlaces bajados

`~/.local/share/wallux/enlaces/`: lo que se baja de un enlace (`wallux ascii`, `wallux propiedades` o
la ventana). La propiedad guarda la ruta de ese archivo, no el enlace. `<nombre>-<huella>.<ext>` si
el enlace era directo; `<título>-<id>.<ext>` si lo bajó `yt-dlp`; `.part`, a medias. Wallux no borra
nada de aquí: se puede vaciar a mano (el fondo que use uno vuelve a su escena).

## Estado del rotador

`~/.local/state/wallux/estado.json`. Interno: playlists en curso (una para
todas las pantallas o una por pantalla), posición, historial y la copia de
la configuración del plugin para restaurar. No se edita a mano.

## Protocolo del socket

`$XDG_RUNTIME_DIR/wallux.sock`, un objeto JSON por línea.

- Petición: `{"id": 1, "accion": "reproducir", "playlist": "Noches", "origen": "propia"}`
- Respuesta: `{"id": 1, "ok": true, "datos": {...}}` o `{"id": 1, "ok": false, "error": "..."}`
- Acciones: `estado`, `poner` (fondo, pantalla), `reproducir`, `siguiente`, `anterior`, `detener`,
  `recargar` (tras editar playlists).
