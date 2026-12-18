// Una imagen quieta (o un GIF animado). Lo usa la pantalla de bloqueo con «cada pantalla con su
// fondo» para las escenas y la web, que van con su vista previa.
import QtQuick
import "encaje.js" as Encaje

Item {
    id: raiz
    property string archivo
    property var configuracion
    property bool quieto: false
    readonly property int modo: configuracion ? configuracion.DisplayMode : 3
    readonly property var encaje: Encaje.elegir(modo,
        imagen.sourceSize.height > 0 ? imagen.sourceSize.width / imagen.sourceSize.height : 0,
        height > 0 ? width / height : 0)

    signal listo()

    Difuso {
        anchors.fill: parent
        fuente: imagen
        zona: Qt.rect((imagen.width - imagen.paintedWidth) / 2, (imagen.height - imagen.paintedHeight) / 2,
                      imagen.paintedWidth, imagen.paintedHeight)
        activo: raiz.encaje.difuso
    }

    AnimatedImage {
        id: imagen
        anchors.fill: parent
        source: raiz.archivo
        asynchronous: true
        cache: false
        playing: !raiz.quieto
        fillMode: raiz.encaje.modo === 1 ? Image.PreserveAspectCrop
                : raiz.encaje.modo === 2 ? Image.Stretch : Image.PreserveAspectFit
        onStatusChanged: if (status === Image.Ready || status === Image.Error)
            raiz.listo()
    }
}
