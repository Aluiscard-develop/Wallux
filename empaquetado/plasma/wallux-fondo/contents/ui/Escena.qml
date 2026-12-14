// Escena de Wallpaper Engine pintada por wallux-render (Vulkan) y recibida por PipeWire.
// wallux-render escribe en NodeId el nodo de esta pantalla; si aún no hay, queda en negro.
// En pausa o tapada por una ventana a pantalla completa (`quieto`, de main.qml) se deja de
// recibir y wallux-render deja de pintar. Avisos.qml le cuenta los clics y la música.
import QtQuick
import org.kde.pipewire as PipeWire

Item {
    id: raiz
    property string archivo
    property var configuracion
    property bool quieto: false
    // 1 = normal; menos en cámara lenta (main.qml). La aplica wallux-render (Avisos.qml).
    property real velocidad: 1

    // La escena nueva ya llega (para la transición de main.qml).
    signal listo()

    readonly property int nodo: configuracion ? configuracion.NodeId : 0
    // Al cambiar de escena, wallux-render quita el nodo de antes (NodeId pasa a 0) y anota el de la
    // nueva cuando ya tiene su primer cuadro. Hasta entonces el nodo que hubiera es de la anterior.
    property bool esperando: true
    property bool vioCero: false

    onArchivoChanged: {
        esperando = true;
        vioCero = nodo === 0;
    }
    onNodoChanged: {
        if (nodo === 0)
            vioCero = true;
        else if (esperando && vioCero)
            avisar.restart();
    }
    Component.onCompleted: vioCero = nodo === 0

    // Unos cuadros para que el primero llegue por PipeWire antes de destapar.
    Timer {
        id: avisar
        interval: 150
        onTriggered: {
            raiz.esperando = false;
            raiz.listo();
        }
    }

    // Clics y música para los guiones de la escena.
    Loader {
        source: "Avisos.qml"
        active: raiz.nodo > 0
        onLoaded: {
            item.quieto = Qt.binding(() => raiz.quieto);
            item.nodo = Qt.binding(() => raiz.nodo);
            item.velocidad = Qt.binding(() => raiz.velocidad);
        }
        onStatusChanged: if (status === Loader.Error)
            console.warn("wallux: la escena no recibirá clics ni la música (falta el módulo D-Bus de Plasma)")
    }

    PipeWire.PipeWireSourceItem {
        anchors.fill: parent
        // Al quitar el nodo se corta el flujo; la última imagen queda tapada por la ventana.
        nodeId: !raiz.quieto ? raiz.nodo : 0
        visible: nodeId > 0
    }
}
