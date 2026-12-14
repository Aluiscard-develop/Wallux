// Vídeo en bucle con QtMultimedia (decodifica por hardware si el sistema puede).
import QtQuick
import QtMultimedia
import "encaje.js" as Encaje

Item {
    id: raiz
    property string archivo
    property var configuracion
    // En pausa o tapado por una ventana a pantalla completa.
    property bool quieto: false
    onQuietoChanged: quieto ? reproductor.pause() : reproductor.play()
    // Sigue moviéndose, pero callado (pausa automática con «silenciar»).
    property bool silenciado: false
    // 1 = normal; menos en cámara lenta (main.qml).
    property real velocidad: 1
    // Extendido por todas las pantallas no hay bandas: cada una pinta su trozo del mismo vídeo.
    readonly property bool extendido: configuracion ? configuracion.SpanScreens === true : false
    readonly property int modo: {
        const m = configuracion ? configuracion.DisplayMode : 3;
        return extendido && (m === 0 || m === 3) ? 1 : m;
    }
    // Con el encaje automático, según la proporción del vídeo y la de la pantalla.
    readonly property var encaje: Encaje.elegir(modo,
        salida.sourceRect.height > 0 ? salida.sourceRect.width / salida.sourceRect.height : 0,
        height > 0 ? width / height : 0)

    // El vídeo nuevo ya pinta (para la transición de main.qml).
    signal listo()

    MediaPlayer {
        id: reproductor
        source: raiz.archivo
        loops: MediaPlayer.Infinite
        videoOutput: salida
        // Con velocidad 0 se queda en el cuadro: es una pausa.
        playbackRate: Math.max(0.01, raiz.velocidad)
        audioOutput: AudioOutput {
            muted: raiz.silenciado || (raiz.configuracion ? raiz.configuracion.MuteAudio : true)
            volume: raiz.configuracion ? raiz.configuracion.Volume / 100 : 1
        }
        onSourceChanged: if (!raiz.quieto) play()
        Component.onCompleted: if (!raiz.quieto) play()
        onMediaStatusChanged: {
            if (mediaStatus === MediaPlayer.BufferedMedia) {
                raiz.casar(60);
                avisar.restart();
            }
            else if (mediaStatus === MediaPlayer.InvalidMedia)
                raiz.listo();
        }
    }

    // Extendido, cada pantalla tiene su reproductor: se guían por el reloj para ir a la par.
    function casar(margen) {
        // A otra velocidad el reloj ya no sirve de guía.
        if (!extendido || !reproductor.seekable || reproductor.duration <= 0 || raiz.velocidad !== 1)
            return;
        const toca = Date.now() % reproductor.duration;
        if (Math.abs(toca - reproductor.position) > margen)
            reproductor.position = toca;
    }

    Timer {
        interval: 20000
        repeat: true
        running: raiz.extendido
        onTriggered: raiz.casar(250)
    }

    // El primer cuadro decodificado tarda algo más que el aviso de «listo para reproducir».
    Timer {
        id: avisar
        interval: 120
        onTriggered: raiz.listo()
    }

    Difuso {
        anchors.fill: parent
        fuente: salida
        zona: salida.contentRect
        activo: raiz.encaje.difuso
    }

    VideoOutput {
        id: salida
        anchors.fill: parent
        fillMode: raiz.encaje.modo === 1 ? VideoOutput.PreserveAspectCrop
                : raiz.encaje.modo === 2 ? VideoOutput.Stretch : VideoOutput.PreserveAspectFit
    }
}
