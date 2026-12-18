#!/bin/bash
# Tema «wallux» de SDDM: cada pantalla del inicio de sesión con su último fondo (vídeo, GIF o imagen).
# Lo lanza «wallux inicio --instalar|--quitar» con pkexec; también vale a mano:
#   sudo bash inicio.sh instalar <usuario>
#   sudo bash inicio.sh quitar <usuario>
#
# instalar: copia Breeze a /usr/share/sddm/themes/wallux y le cambia dos líneas (la imagen de cada
#   pantalla sale de wallux.js y encima va WalluxAnimado.qml: vídeo o GIF); crea
#   /var/lib/wallux/inicio, del usuario, donde Wallux copia los fondos (SDDM no puede leer el
#   HOME); y elige el tema en /etc/sddm.conf.d/zz-wallux.conf.
# quitar: borra esas tres cosas. El tema de antes vuelve solo: lo que se eligió en Ajustes del
#   sistema sigue en kde_settings.conf y zz-wallux.conf solo lo tapaba.
set -euo pipefail

accion="${1:-}"
usuario="${2:-}"
TEMAS=/usr/share/sddm/themes
TEMA="$TEMAS/wallux"
DATOS=/var/lib/wallux/inicio
CONF=/etc/sddm.conf.d/zz-wallux.conf
AQUI="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [[ $EUID -ne 0 ]]; then
  echo "inicio.sh: hace falta ser administrador (sudo o pkexec)" >&2
  exit 1
fi
if [[ -z "$usuario" ]] || ! id "$usuario" >/dev/null 2>&1; then
  echo "uso: inicio.sh instalar|quitar <usuario>" >&2
  exit 2
fi

case "$accion" in
  instalar)
    BREEZE="$TEMAS/breeze"
    if [[ ! -f "$BREEZE/Main.qml" ]]; then
      echo "inicio.sh: no está el tema Breeze de SDDM ($BREEZE); en Arch viene con plasma-desktop" >&2
      exit 1
    fi
    for f in wallux.js pantalla.js WalluxAnimado.qml WalluxVideo.qml encaje.js Difuso.qml; do
      [[ -f "$AQUI/$f" ]] || { echo "inicio.sh: falta $AQUI/$f" >&2; exit 1; }
    done
    nuevo="$TEMAS/.wallux.nuevo"
    rm -rf "$nuevo"
    cp -r "$BREEZE" "$nuevo"
    # Lo único de Breeze que cambia: cada pantalla pide su imagen y su fondo animado. Si Breeze
    # cambia y las líneas ya no están, mejor no instalar nada que instalar un tema a medias.
    main="$nuevo/Main.qml"
    if ! grep -q 'sceneBackgroundImage: config.background' "$main" \
       || ! grep -q 'sceneBackgroundType: config.type' "$main" \
       || ! grep -q '^import org.kde.breeze.components' "$main"; then
      rm -rf "$nuevo"
      echo "inicio.sh: esta versión de Breeze no es la esperada; no se instala el tema" >&2
      exit 1
    fi
    sed -i \
      -e 's|sceneBackgroundImage: config.background|sceneBackgroundImage: Wallux.imagen(model.name, geometry, config.background)\n                WalluxAnimado { anchors.fill: parent; entrada: Wallux.entrada(model.name, geometry) }|' \
      -e 's|sceneBackgroundType: config.type|sceneBackgroundType: Wallux.tipo(model.name, geometry, config.type)|' \
      -e 's|^import org.kde.breeze.components$|import org.kde.breeze.components\nimport "wallux.js" as Wallux|' \
      "$main"
    install -m 644 "$AQUI/wallux.js" "$AQUI/pantalla.js" "$AQUI/WalluxAnimado.qml" \
      "$AQUI/WalluxVideo.qml" "$AQUI/encaje.js" "$AQUI/Difuso.qml" "$nuevo/"
    sed -i -e 's/^Theme-Id=.*/Theme-Id=wallux/' -e 's/^Name=.*/Name=Wallux/' \
      -e '/^Name\[/d' -e '/^Description\[/d' \
      -e 's/^Description=.*/Description=Breeze con el fondo de cada pantalla (Wallux)/' \
      "$nuevo/metadata.desktop"
    install -d -m 755 /var/lib/wallux
    install -d -m 755 -o "$usuario" "$DATOS"
    if [[ ! -f "$DATOS/pantallas.js" ]]; then
      printf '.pragma library\n\nvar lista = [];\n' > "$DATOS/pantallas.js"
      chown "$usuario" "$DATOS/pantallas.js"
      chmod 644 "$DATOS/pantallas.js"
    fi
    ln -sf "$DATOS/pantallas.js" "$nuevo/pantallas.js"
    rm -rf "$TEMA"
    mv "$nuevo" "$TEMA"
    install -d -m 755 /etc/sddm.conf.d
    printf '# Lo puso Wallux (wallux inicio --instalar); «wallux inicio --quitar» lo borra.\n[Theme]\nCurrent=wallux\n' > "$CONF"
    echo "Tema «wallux» de SDDM instalado."
    ;;
  quitar)
    rm -f "$CONF"
    rm -rf "$TEMA" "$DATOS"
    rmdir /var/lib/wallux 2>/dev/null || true
    echo "Tema «wallux» de SDDM quitado."
    ;;
  *)
    echo "uso: inicio.sh instalar|quitar <usuario>" >&2
    exit 2
    ;;
esac
