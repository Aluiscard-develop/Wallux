# ADR 0008 — Bajar un enlace para «Wallux ASCII»

- **Estado:** aceptada
- **Fecha:** 2026-12-25

## Contexto

Luis quiere pasarle un enlace (por ejemplo, de YouTube) al fondo que convierte imágenes y vídeos a
ASCII. La página no puede abrirlo sola: YouTube no da el archivo del vídeo, y uno de otro sitio no se
puede leer con WebGL sin su permiso (CORS). Las fuentes en línea se habían descartado (ADR 0006,
`10-ideas-de-otros-proyectos.md`); esto es distinto: un enlace concreto que pide el usuario, no un
catálogo.

## Decisión

1. **Se baja una vez y se usa el archivo local**, en `~/.local/share/wallux/enlaces/`. El fondo no
   depende de internet después.
2. **Programas aparte, no bibliotecas**: `curl` para los enlaces directos y `yt-dlp` (opcional) para
   las páginas. `nucleo` sigue sin red y el rotador no cambia. Sin `yt-dlp`, se explica cómo
   instalarlo.
3. **Lo que decide si un enlace es directo es el contenido** (primeros bytes), no la extensión ni lo
   que diga el servidor.
4. **480p, sin sonido, en VP9/AV1/H.264**: sobra para letras de 5 px (640 columnas en 1920 px), lo
   reproduce Qt WebEngine y ocupa la mitad que 720p (2 h de vídeo: ~430 MB en vez de ~730 MB).
   Los sitios de vídeo conocidos (YouTube, Vimeo, TikTok…) van directos a `yt-dlp`, sin bajar
   antes su página con `curl`.
5. `yt-dlp` va con `--ignore-config`, sin listas ni directos, y todo con tope de 1 GB. El enlace va
   siempre detrás de `--` y sin shell.

## Consecuencias

- YouTube cambia a menudo: cuando falle, casi siempre se arregla actualizando `yt-dlp`.
- Los vídeos privados o que piden cuenta no se pueden bajar: Wallux no lee las cookies del navegador.
- Lo bajado ocupa disco hasta que se borre a mano.
