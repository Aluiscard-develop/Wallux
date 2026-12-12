// Ventana de prueba de transicion.frag con el avance fijo (la usa cuadros-fijos.py).
import QtQuick
Window {
    id: v
    width: 640; height: 360; visible: true; color: "black"
    property url desde
    property url hacia
    property url shader
    property real progreso: 0
    property real efecto: 0
    Image { id: a; anchors.fill: parent; source: v.desde; fillMode: Image.PreserveAspectCrop; visible: false }
    Image { id: b; anchors.fill: parent; source: v.hacia; fillMode: Image.PreserveAspectCrop; visible: false }
    ShaderEffectSource { id: fa; sourceItem: a; hideSource: true; visible: false }
    ShaderEffectSource { id: fb; sourceItem: b; hideSource: true; visible: false }
    ShaderEffect {
        anchors.fill: parent
        property var desde: fa
        property var hacia: fb
        property real progreso: v.progreso
        property real aspecto: width / height
        property real semilla: 123.0
        property real efecto: v.efecto
        property size paso: Qt.size(1 / width, 1 / height)
        fragmentShader: v.shader
        onStatusChanged: if (status === ShaderEffect.Error) console.warn(log)
    }
}
