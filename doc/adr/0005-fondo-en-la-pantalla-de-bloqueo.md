# ADR 0005 — Fondo de Wallux en la pantalla de bloqueo

- **Estado:** aceptada
- **Fecha:** 2026-12-12

## Contexto

waywallen pinta también la pantalla de bloqueo (idea W2 de `09-ideas-de-waywallen.md`). En KDE el
greeter (`kscreenlocker_greet`) acepta plugins de fondo: lee `kscreenlockerrc`, grupo `[Greeter]`,
clave `WallpaperPlugin`, y la configuración de cada plugin en `[Greeter][Wallpaper][<plugin>][General]`.
Es otro archivo de KDE que Wallux tocaría, así que tiene que poder deshacerse como el resto.

Las escenas no se pueden mostrar ahí: `wallux-render` las manda por PipeWire a los escritorios de
Plasma y anota el nodo en `appletsrc`. El greeter es otro proceso y no lee ese archivo.

## Decisión

1. **`wallux bloqueo <id>`** pone un fondo; **`--igual`** pone el de la pantalla principal y, desde
   entonces, cada vez que Wallux (o el rotador) cambia el fondo de la pantalla 0, también cambia la
   de bloqueo; **`--quitar`** la deja como estaba.
2. **Vídeo**, con el fondo «Wallux», sin sonido, sin pausa automática ni transición. **Escena y
   web**, con el fondo de imagen de KDE (`org.kde.image`) y la vista previa del fondo. Sin vista
   previa no se puede, y se avisa.
3. **Respaldo antes del primer cambio** en `~/.local/state/wallux/bloqueo.toml`: el plugin y la
   imagen de `org.kde.image` que había. `--quitar` y `wallux restaurar` los devuelven y borran lo
   que Wallux escribió en el grupo de su plugin. Probado en la PC: el archivo queda igual byte a byte.
4. Se escribe con `kwriteconfig6`/`kreadconfig6` (`kde::bloqueo`), detrás de un trait con doble para
   las pruebas. Qué claves se ponen lo decide `nucleo::bloqueo`.

## Consecuencias

- El rotador no carga nada nuevo: solo lanza `kwriteconfig6` al cambiar de fondo, y solo si la
  pantalla de bloqueo sigue al escritorio.
- Una escena se ve quieta en la pantalla de bloqueo (o animada si su vista previa es un GIF).
- Sin comprobar: que el greeter cargue el fondo «Wallux» desde `~/.local/share/plasma/wallpapers`.
  Se prueba sin bloquear con `/usr/lib/kscreenlocker_greet --testing`. Si fallara, `wallux bloqueo
  --quitar` lo devuelve, y el greeter sigue dejando desbloquear aunque no pinte el fondo.
