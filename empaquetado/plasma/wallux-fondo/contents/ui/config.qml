import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Kirigami.FormLayout {
    id: raiz
    twinFormLayouts: parentLayout
    property alias formLayout: raiz

    property string cfg_Transicion: "azar"
    property int cfg_DuracionTransicion: 1100

    // Mismos nombres que Transicion.qml.
    readonly property var opciones: [
        { clave: "azar", texto: "Al azar" },
        { clave: "fundido", texto: "Fundido" },
        { clave: "prisma", texto: "Prisma (esquirlas)" },
        { clave: "polvo", texto: "Polvo" },
        { clave: "boceto", texto: "Boceto a lápiz" },
        { clave: "grieta", texto: "Grieta" },
        { clave: "barrido", texto: "Pintura corrida" },
        { clave: "carta", texto: "Carta que crece" },
        { clave: "estrellas", texto: "Estrellas" },
        { clave: "onda", texto: "Onda" },
        { clave: "persianas", texto: "Persianas que giran" },
        { clave: "panal", texto: "Panal" },
        { clave: "pixeles", texto: "Píxeles" },
        { clave: "remolino", texto: "Remolino" },
        { clave: "cubo", texto: "Cubo" },
        { clave: "pagina", texto: "Página que se dobla" },
        { clave: "tinta", texto: "Tinta" },
        { clave: "fuego", texto: "Fuego" },
        { clave: "glitch", texto: "Glitch" },
        { clave: "diafragma", texto: "Diafragma de cámara" },
        { clave: "lluvia", texto: "Lluvia" },
        { clave: "cuadros", texto: "Cuadros que se van" },
        { clave: "caleidoscopio", texto: "Caleidoscopio" },
        { clave: "luz", texto: "Luz (sigue la imagen)" },
        { clave: "neon", texto: "Neón (sigue la imagen)" },
        { clave: "arcoiris", texto: "Arcoíris (sigue la imagen)" },
        { clave: "zoom", texto: "Zoom" },
        { clave: "deslizar", texto: "Deslizar con rebote" },
        { clave: "cartas", texto: "Cartas" },
        { clave: "ninguna", texto: "Ninguna" }
    ]

    QQC2.Label {
        Kirigami.FormData.label: "Wallux:"
        text: "Elige el fondo desde la ventana de Wallux o con «wallux poner»."
        wrapMode: Text.WordWrap
    }

    QQC2.ComboBox {
        Kirigami.FormData.label: "Transición:"
        model: raiz.opciones
        textRole: "texto"
        valueRole: "clave"
        currentIndex: Math.max(0, raiz.opciones.findIndex(o => o.clave === raiz.cfg_Transicion))
        onActivated: raiz.cfg_Transicion = currentValue
    }

    QQC2.SpinBox {
        Kirigami.FormData.label: "Duración (ms):"
        from: 200
        to: 5000
        stepSize: 100
        value: raiz.cfg_DuracionTransicion
        enabled: raiz.cfg_Transicion !== "ninguna"
        onValueModified: raiz.cfg_DuracionTransicion = value
    }
}
