// Relleno del encaje automático: la misma imagen, agrandada hasta cubrir la pantalla, desenfocada
// y algo más oscura, detrás del fondo entero. Se copia a un cuarto de tamaño: el desenfoque lo
// tapa y cuesta menos.
import QtQuick
import QtQuick.Effects

Item {
    id: raiz
    // Lo que se copia y la parte suya con la imagen (sin las bandas).
    property Item fuente
    property rect zona
    property bool activo: false
    readonly property bool hay: activo && fuente !== null && zona.width > 1 && zona.height > 1
    visible: hay
    clip: true

    ShaderEffectSource {
        id: copia
        sourceItem: raiz.hay ? raiz.fuente : null
        sourceRect: raiz.zona
        textureSize: Qt.size(Math.max(1, Math.round(raiz.zona.width / 4)),
                             Math.max(1, Math.round(raiz.zona.height / 4)))
        live: true
        visible: false
    }

    MultiEffect {
        readonly property real escala: raiz.hay
            ? Math.max(raiz.width / raiz.zona.width, raiz.height / raiz.zona.height) : 1
        width: raiz.zona.width * escala
        height: raiz.zona.height * escala
        anchors.centerIn: parent
        source: copia
        autoPaddingEnabled: false
        blurEnabled: true
        blur: 1.0
        blurMax: 64
        brightness: -0.25
        saturation: 0.15
    }
}
