# ADR 0006 — Buscar y agregar fondos de Wallhaven

- **Estado:** retirada (2026-12-13)
- **Fecha:** 2026-12-13

> **Retirada.** Se implementó tal como dice abajo y se quitó el mismo día, después de probarla en
> la PC: Wallhaven da imágenes quietas, no fondos animados, que es lo que Wallux gestiona. Los fondos
> ya agregados desde ahí son fondos propios normales y se desinstalan como cualquier otro (menú de
> la tarjeta → «Desinstalar…», o `wallux desinstalar <id> --si`). El código está en la historia de
> git (commit fd91ef1 y siguientes) por si algún día vuelve.

## Contexto

waywallen trae fuentes en línea (Wallhaven, Pixiv, Sketchfab); en `09-ideas-de-waywallen.md` se
habían dejado fuera porque necesitan red y Wallux es un gestor de la biblioteca local. Luis quiere
poder buscar fondos en Wallhaven desde la ventana y agregarlos como cualquier otro fondo propio.

Hay que cuidar tres cosas: `nucleo` es puro (sin red), el rotador no debe cargar nada más (~4 MB) y
una dirección o un archivo que vienen de internet no son de fiar.

## Decisión

1. **Crate aparte, `crates/wallhaven`**: arma la búsqueda, lee la respuesta y baja miniaturas e
   imágenes. No sabe de Slint ni de Plasma. **Solo lo enlaza `wallux-ventana`**; el rotador y
   `wallux` no.
2. **La red va detrás del trait `wallhaven::Red`**. En la ventana es `Curl`: lanza el programa
   `curl` con `Command` (sin shell), `--proto =https` también en las redirecciones, TLS 1.2 o más,
   tiempo máximo y `--max-filesize`, y comprueba el tope otra vez al final. Las pruebas pasan un
   doble y nunca salen a la red. Se usa `curl` para no meter una pila HTTP/TLS en el binario.
3. **Solo SFW y sin clave de API**: `purity=100` siempre, y además se descarta cualquier resultado
   que no diga `sfw`. No hay cuenta ni secretos que guardar.
4. **Nada se pide fuera de `https://…wallhaven.cc`**: las direcciones de la respuesta se comprueban
   antes de usarlas (sin usuario ni puerto), los ids y semillas deben ser alfanuméricos, y lo bajado
   tiene que empezar como un PNG o un JPEG.
5. **Agregar** baja la imagen a la caché de miniaturas, la pasa a `nucleo::agregar::agregar` con el
   título del fondo y la etiqueta «Wallhaven», y borra el temporal. Desde ahí es un fondo propio
   más (`~/.local/share/wallux/fondos/wallux-…`): se pone, se rota y se desinstala igual.
6. Topes: búsqueda 512 KB, miniatura 2 MB (`MAX_MINIATURA`), imagen 64 MB (`MAX_IMAGEN`).

## Consecuencias

- La ventana se conecta a la red **solo** cuando el usuario busca en la sección «Wallhaven» o
  agrega un fondo de ahí. Sin `curl` instalado, la sección avisa y el resto sigue igual.
- Ni el rotador ni la ventana cambian su consumo mientras no se abra la sección.
- Sin probar contra la API real desde el entorno de desarrollo (no llega a wallhaven.cc): se prueba
  en la PC de Luis.
