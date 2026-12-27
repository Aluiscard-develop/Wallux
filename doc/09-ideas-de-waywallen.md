# Ideas de waywallen

Revisión del 2026-12-12 de [waywallen](https://github.com/waywallen/waywallen) (commit `28092f5`,
versión 0.6.3), del autor del plugin de Wallpaper Engine para KDE. Licencia **MIT**: se pueden tomar
ideas y trozos citando el origen, como con skwd-wall en R19. Aquí se rehacen en Wallux, en español y
con sus reglas; no se copia código tal cual.

waywallen es un daemon con tokio, SQLite (sea-orm), plugins en Lua, API por WebSocket y una
interfaz en Qt/C++. Pinta en su propio proceso y lo manda al escritorio con un protocolo propio
(`waywallen-display`). Es otra arquitectura: lo que sirve son sus **reglas**, no su estructura.

## Lo que Wallux ya tiene (no hace falta copiar)

| waywallen | Wallux |
|---|---|
| Aleatorio por rondas sin repetir, evitando el actual al empezar ronda (`playback/queue.rs`) | La «bolsa» de `nucleo::reproductor`, con el azar inyectado |
| Pausa con ventana a pantalla completa | `Tapado.qml` → `quieto` en `main.qml` (escena, vídeo y web) |
| Música que suena por MPRIS | `Musica.qml` |
| Vídeo con decodificación por hardware (`vulkan → vaapi → sw`) | `ffmpeg -hwaccel auto` en `wallux-render/src/video.rs` |
| CLI que controla el daemon (`waywallen-switch`) | `wallux siguiente/anterior/ir/estado/poner …` |
| Varias pantallas, FPS, encaje | R14 |

## Propuestas, por orden de valor

Las cuatro se hicieron el 2026-12-12 (Fernando dio el visto bueno); qué quedó y qué falta probar,
en `estado-implementacion.md` (W1–W4). Cambios frente a lo de abajo: la regla de W1 va en
`ui/pausa.js` (se decide en el fondo de Plasma, que es donde se ven las ventanas) y no en `nucleo`;
no hay condición «ventana con foco»; las reglas van en la configuración del fondo «Wallux», como las
transiciones.

### W1 — Pausa automática con más condiciones (valor alto, coste medio)

waywallen (`wallframe/routing/auto_replay.rs`, `settings/schema.rs`) decide la pausa con una tabla
**condición → acción**:

| Condición | Ámbito | Acción por defecto |
|---|---|---|
| Alguna ventana sin minimizar | esta pantalla o todas | nada |
| Ventana con foco | esta pantalla o todas | nada |
| Ventana maximizada | esta pantalla o todas | nada |
| Ventana a pantalla completa | esta pantalla o todas | pausar |
| Pantalla bloqueada | todas | parar |
| Sesión inactiva (cambio de usuario) | todas | parar |
| GameMode activo | todas | nada |
| Con batería | todas | nada |

Acciones: nada, pausar, parar (soltar el fondo) o **silenciar**. Dos detalles buenos:

- **Retardo al reanudar** (`resume_delay_ms`): cada condición guarda su propio plazo; al
  desaparecer, la pausa sigue hasta que vence. Evita que el fondo arranque y pare al cambiar de
  ventana con Alt+Tab.
- **Ventanas excluidas** por id de aplicación o título (exacto o patrón): no cuentan para la pausa
  (p. ej., un widget o un reproductor que se quiere ver encima).

Cómo encajaría en Wallux sin romper sus reglas:

- **Regla pura en `nucleo`** (`pausa_auto.rs`): `Hechos` (banderas de ventanas de la pantalla,
  bloqueo, batería, GameMode) + política + reloj inyectado → `Efecto { pausar, silenciar }` y el
  próximo plazo. Se prueba con casos borde sin D-Bus ni hora real.
- **Ventanas**: `Tapado.qml` ya recorre `TasksModel`; añadir `IsMaximized`, `IsActive` y el
  `appId` para las exclusiones cuesta poco y no toca Rust.
- **Bloqueo, batería y GameMode**: `org.freedesktop.ScreenSaver.ActiveChanged`,
  `org.freedesktop.UPower` `OnBattery` y `com.feralinteractive.GameMode` `ClientCount`. Irían en
  `wallux-render` (ya usa zbus) o en QML; **nunca en el rotador** (subiría su RSS).
- Ajustes en «Pantallas» de la ventana y en `wallux ajustar`; entran en el respaldo como el resto.

Sin comprobar: si Plasma 6 sigue pintando el fondo detrás de la pantalla de bloqueo (si no lo hace,
la condición de bloqueo no ahorra nada).

### W2 — Fondo de Wallux en la pantalla de bloqueo (valor medio, coste medio)

waywallen tiene un papel de pantalla `LockScreen` con sus propias reglas de pausa (allí no cuentan
las ventanas ni el propio bloqueo). En KDE la pantalla de bloqueo acepta plugins de fondo
(`kscreenlockerrc`, grupo `[Greeter]`). Wallux podría poner ahí el fondo «Wallux» con el mismo
respaldo y `wallux restaurar`. Necesita decisión y un ADR: es otro archivo de KDE que se toca.
Hecho (ADR 0005) y, el 2026-12-13, con el fondo de cada pantalla, también en SDDM (ADR 0007, W5).

### W3 — Salida `--json` en la CLI (valor medio, coste bajo)

`waywallen-switch --json display list`. En Wallux, `fondos`, `playlists`, `pantallas` y `estado`
con `--json` dejarían usar Wallux desde scripts y widgets sin leer texto en español. Pura, con
pruebas en `nucleo`/`wallux`.

### W4 — Efecto al pausar (valor bajo, coste medio)

waywallen puede desenfocar el último cuadro al pausar (`PauseEffectConfig`, radio acotado). En
Wallux sería una capa en `main.qml` sobre el fondo quieto; sin coste en reposo.

## Segunda tanda (2026-12-14, waywallen 52b80a6)

Luis pidió «aplica todo» a las 8 ideas ofrecidas. Hechas en la rama `claude/project-thread-ge4cas`
(estado R44–R50):

1. **Cambiar al terminar el vídeo** (`al_terminar` por playlist).
2. **Pausa por ventana con foco** y ventanas excluidas (nivel «foco» de la pausa automática).
3. **Silenciar o pausar al sonar otra app**, con excepciones (MPRIS).
4. **Preajustes de propiedades** por fondo.
5. **Página de estado**: `wallux salud` y grupo «Estado» (como `waywallen-switch status`).
6. **Lienzos**, girar y voltear (los `canvas` de waywallen, en la medida de Plasma).
7. **Workshop desde Wallux**: waywallen inicia sesión en Steam y usa `QueryFiles` con su token;
   Wallux no guarda credenciales: busca en la página pública, pide los datos a
   `GetPublishedFileDetails` (sin clave) y deja la suscripción al cliente de Steam.
8. **Modelos glTF**: waywallen tiene un renderizador aparte (`waywallen-gltf-renderer`); en Wallux
   va como fondo web con un visor WebGL2 propio, así sirve en el plugin de Wallpaper Engine y en el
   fondo «Wallux» sin otro proceso. Falta: luces y cámaras del propio modelo, mapas de normales y
   oclusión, morphs, y vista previa al agregarlo.

## Lo que no se copia

- **tokio, SQLite, WebSocket y plugins Lua**: van contra «el rotador no lanza hilos ni runtimes
  que no necesite» y su ~4 MB.
- **Fuentes en línea** (Wallhaven, Pixiv, Sketchfab; el Workshop sí, ver arriba): necesitan red; `nucleo` es puro y Wallux es
  un gestor de la biblioteca local. Wallhaven se probó y se retiró (ADR 0006): da imágenes quietas,
  no fondos animados.
- **Bandeja**: hecha después, a petición del usuario (P-06, R67).
- **Registro a archivo con rotación** (`logging/`): los servicios de Wallux van a journald, que ya
  rota.
- **Flatpak y AppImage**: el camino elegido es la Release y AUR (versión 0.3.0).
