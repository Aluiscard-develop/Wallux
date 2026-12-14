// Tema «wallux» de SDDM: encima de la imagen quieta de Breeze, el fondo animado de la pantalla
// (el vídeo de un fondo de vídeo de Wallpaper Engine, o la vista previa GIF de una escena o web).
// Si no hay nada animado, o QtMultimedia no está, o el archivo falla, queda la imagen de Breeze.
import QtQuick

Item {
    id: raiz

    // La entrada de pantallas.js de esta pantalla (wallux.js), o null.
    property var entrada: null

    readonly property string animado: entrada && entrada.animado ? entrada.animado : ""
    readonly property bool esVideo: /\.(mp4|m4v|webm|mkv|mov|avi|ogv)$/i.test(animado)

    Loader {
        anchors.fill: parent
        active: raiz.animado !== "" && !raiz.esVideo
        sourceComponent: AnimatedImage {
            source: raiz.animado
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
            smooth: true
            playing: true
            // Mientras carga o si falla, se ve la imagen quieta de abajo.
            visible: status === Image.Ready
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
