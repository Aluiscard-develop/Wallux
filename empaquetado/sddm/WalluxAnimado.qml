// Tema «wallux» de SDDM: encima de la imagen quieta de Breeze, el fondo de la pantalla con el
// encaje automático del escritorio (encaje.js y Difuso.qml son los del fondo de Plasma: instalar.sh los copia):
// si al recortar se pierde poco, recorta; si no, va entero sobre una copia suya desenfocada.
// Encima va lo animado (el vídeo de un fondo de vídeo, o la vista previa GIF de una escena o web)
// o, si no hay, la imagen quieta. Si QtMultimedia no está o algo falla, queda la imagen de Breeze.
import QtQuick
import "encaje.js" as Encaje

Item {
    id: raiz

    // La entrada de pantallas.js de esta pantalla (wallux.js), o null.
    property var entrada: null

    readonly property string animado: entrada && entrada.animado ? entrada.animado : ""
    readonly property string quieta: entrada && entrada.imagen ? entrada.imagen : ""
    readonly property bool esVideo: /\.(mp4|m4v|webm|mkv|mov|avi|ogv)$/i.test(animado)
    readonly property string imagen: animado !== "" && !esVideo ? animado : quieta

    Loader {
        anchors.fill: parent
        active: raiz.imagen !== "" && !raiz.esVideo
        sourceComponent: Item {
            readonly property var eleccion: Encaje.elegir(3,
                foto.sourceSize.width / Math.max(1, foto.sourceSize.height),
                width / Math.max(1, height))

            Difuso {
                anchors.fill: parent
                fuente: foto
                activo: parent.eleccion.difuso && foto.status === Image.Ready
                zona: Qt.rect((foto.width - foto.paintedWidth) / 2, (foto.height - foto.paintedHeight) / 2,
                              foto.paintedWidth, foto.paintedHeight)
            }

            AnimatedImage {
                id: foto
                anchors.fill: parent
                source: raiz.imagen
                fillMode: parent.eleccion.modo === 1 ? Image.PreserveAspectCrop : Image.PreserveAspectFit
                asynchronous: true
                cache: false
                smooth: true
                playing: true
                // Mientras carga o si falla, se ve la imagen quieta de abajo.
                visible: status === Image.Ready
            }
        }
    }

    // El vídeo va en otro archivo: si falta QtMultimedia, solo este Loader falla.
    Loader {
        anchors.fill: parent
        active: raiz.esVideo
        onActiveChanged: elegir()
        Component.onCompleted: elegir()
        function elegir() {
            if (active)
                setSource("WalluxVideo.qml", { fuente: raiz.animado });
        }
        onStatusChanged: if (status === Loader.Error)
            console.warn("wallux: sin QtMultimedia no hay vídeo en el inicio de sesión; queda la imagen")
    }
}
