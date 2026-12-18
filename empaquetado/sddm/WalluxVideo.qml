// Vídeo del fondo en el inicio de sesión: en bucle, sin sonido, con el encaje automático del
// escritorio (recorta si se pierde poco; si no, entero sobre una copia desenfocada).
import QtQuick
import QtMultimedia
import "encaje.js" as Encaje

Item {
    id: raiz

    property string fuente: ""
    property bool fallo: false

    MediaPlayer {
        id: reproductor
        source: raiz.fuente
        loops: MediaPlayer.Infinite
        videoOutput: salida
        // Sin audioOutput: no suena nada.
        // play() antes de que cargue no siempre arranca: se pide al quedar cargado.
        onMediaStatusChanged: if (mediaStatus === MediaPlayer.LoadedMedia)
            play()
        onErrorOccurred: (error, texto) => {
            console.warn("wallux: el vídeo del inicio de sesión falló:", texto);
            raiz.fallo = true;
        }
    }

    readonly property var eleccion: Encaje.elegir(3,
        salida.sourceRect.width / Math.max(1, salida.sourceRect.height),
        width / Math.max(1, height))

    Difuso {
        anchors.fill: parent
        fuente: salida
        activo: raiz.eleccion.difuso && salida.visible
        zona: salida.contentRect
    }

    VideoOutput {
        id: salida
        anchors.fill: parent
        fillMode: raiz.eleccion.modo === 1 ? VideoOutput.PreserveAspectCrop : VideoOutput.PreserveAspectFit
        // Hasta el primer cuadro (o si falla) se ve la imagen quieta de abajo.
        visible: !raiz.fallo && reproductor.playbackState === MediaPlayer.PlayingState
                 && reproductor.mediaStatus !== MediaPlayer.LoadingMedia
                 && reproductor.mediaStatus !== MediaPlayer.InvalidMedia
    }
}
