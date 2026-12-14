// Vídeo del fondo en el inicio de sesión: en bucle, sin sonido, recortado como el escritorio.
import QtQuick
import QtMultimedia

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

    VideoOutput {
        id: salida
        anchors.fill: parent
        fillMode: VideoOutput.PreserveAspectCrop
        // Hasta el primer cuadro (o si falla) se ve la imagen quieta de abajo.
        visible: !raiz.fallo && reproductor.playbackState === MediaPlayer.PlayingState
                 && reproductor.mediaStatus !== MediaPlayer.LoadingMedia
                 && reproductor.mediaStatus !== MediaPlayer.InvalidMedia
    }
}
