# ADR 0007 — Fondo de cada pantalla al bloquear y al iniciar sesión

- **Estado:** aceptada
- **Fecha:** 2026-12-13

## Contexto

Luis pidió que cada pantalla tenga su propio fondo en la pantalla de bloqueo y en el inicio de
sesión: el último que tuvo esa pantalla. ADR 0005 pone uno solo para todas.

- **Pantalla de bloqueo.** `kscreenlockerrc` guarda un solo plugin y una sola configuración para
  todas las pantallas. Pero el greeter abre una ventana por pantalla y cada una carga el plugin, que
  sabe dónde está (`Screen.name`, `Screen.virtualX`…).
- **Inicio de sesión.** SDDM corre como otro usuario, no puede leer el `HOME` y sus archivos son de
  root. Breeze pinta el fondo de cada pantalla con `config.background`, el mismo para todas.

## Decisión

1. **`wallux bloqueo --por-pantalla`**: el greeter usa el fondo «Wallux» con la lista de pantallas
   en `PorPantalla` (JSON; formato en `02-formato-de-datos.md`). El plugin elige la suya con
   `ui/pantalla.js`. Vídeo tal cual; escenas y web, su vista previa (tipo `imagen`, `Imagen.qml`).
   En el escritorio `PorPantalla` está vacía y nada cambia. Mismo respaldo que ADR 0005.
2. **`wallux inicio --instalar`** lanza con `pkexec` `empaquetado/sddm/inicio.sh`, que copia
   Breeze a `/usr/share/sddm/themes/wallux` y cambia dos líneas de `Main.qml` (la imagen y el tipo
   de fondo salen de `wallux.js`, que usa el mismo `pantalla.js`). Si la versión de Breeze no trae
   esas líneas, no instala nada. Crea `/var/lib/wallux/inicio`, del usuario, y elige el tema en
   `/etc/sddm.conf.d/zz-wallux.conf`.
3. Con eso, poner al día el inicio no necesita root: `nucleo::inicio` copia ahí las vistas previas
   y reescribe `pantallas.js`, con permisos 644 (el rotador corre con `UMask=0077`).
4. Cada vez que Wallux pone un fondo (o nota un cambio hecho a mano), si el bloqueo va por
   pantalla o existe la carpeta del inicio, lee los escritorios y pone al día los dos. El nombre de
   cada salida sale de `kscreen-doctor -j`, cruzando por posición.
5. **Deshacer**: `wallux bloqueo --quitar` y `wallux restaurar` devuelven la pantalla de bloqueo;
   `wallux inicio --quitar` borra tema, carpeta y `zz-wallux.conf`, y vuelve el tema elegido en
   Ajustes del sistema (sigue en `kde_settings.conf`; el nuestro solo lo tapaba). `restaurar` no
   puede quitar el tema de SDDM sin contraseña: lo avisa.

## Consecuencias

- El rotador no carga nada nuevo. Solo si se pidió, al cambiar de fondo hace una llamada más a
  plasmashell, lanza `kscreen-doctor` y `kwriteconfig6` y copia una imagen.
- ~~SDDM muestra una imagen quieta~~ (2026-12-14): encima de la imagen de Breeze,
  `WalluxAnimado.qml` pone el vídeo del fondo (QtMultimedia, en bucle y sin sonido) o anima el GIF
  de la vista previa. Las escenas no se renderizan en SDDM (el renderizador corre en la sesión del
  usuario): van con su vista previa. El vídeo se enlaza (enlace duro) si es legible para todos y
  está en el mismo disco; si no, se copia; nunca se cambian los permisos del original.
- En X11 con NVIDIA, SDDM puede llamar a las salidas de otra forma que Wayland (`DP-0` frente a
  `DP-1`) y no aplicar la rotación de la pantalla vertical. Por eso `pantalla.js` prueba también
  posición y tamaño; si nada casa, sale el fondo de la primera pantalla.
- Si una actualización de `plasma-desktop` cambia Breeze, el tema «wallux» se queda con la copia
  vieja hasta volver a ejecutar `wallux inicio --instalar`.
- Sin comprobar en la PC: el greeter con `kscreenlocker_greet --testing` y SDDM real.
- Seguridad: `pantallas.js` es del usuario y el greeter lo carga como JavaScript, así que ese
  usuario puede cambiar lo que dibuja el inicio de sesión (corre como `sddm`, no como root, y el
  JavaScript de QML no lanza procesos). En una PC de una sola persona no cambia nada; en una
  compartida, cualquiera con ese usuario podría disfrazar el inicio de los demás: allí mejor no
  instalarlo. Wallux solo escribe JSON serializado (`texto_lista`).
