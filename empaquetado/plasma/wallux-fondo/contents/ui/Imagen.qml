// Una imagen quieta (o un GIF animado). Lo usa la pantalla de bloqueo con «cada pantalla con su
// fondo» para las escenas y la web, que van con su vista previa.
import QtQuick

Item {
    id: raiz
    property string archivo
    property var configuracion
    property bool quieto: false
    readonly property int modo: configuracion ? configuracion.DisplayMode : 1

    signal listo()

    AnimatedImage {
        anchors.fill: parent
        source: raiz.archivo
        asynchronous: true
        cache: false
        playing: !raiz.quieto
        fillMode: raiz.modo === 1 ? Image.PreserveAspectCrop
                : raiz.modo === 2 ? Image.Stretch : Image.PreserveAspectFit
        onStatusChanged: if (status === Image.Ready || status === Image.Error)
            raiz.listo()
    }
}
