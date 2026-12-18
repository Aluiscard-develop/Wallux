import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Kirigami.FormLayout {
    id: raiz
    twinFormLayouts: parentLayout
    property alias formLayout: raiz

    property string cfg_Transicion: "azar"
    property int cfg_DuracionTransicion: 1100
    property string cfg_PausaVentanas: "completa"
    property string cfg_Excluidas: ""
    property string cfg_AlBloquear: "pausar"
    property string cfg_ConBateria: "nada"
    property string cfg_ConJuego: "nada"
    property string cfg_AlSonar: "nada"
    property string cfg_SonidoExcluido: ""
    property bool cfg_TecladoWeb: true
    property int cfg_RetardoReanudar: 1000
    property int cfg_DesenfoquePausa: 0
    property int cfg_Velocidad: 100
    property string cfg_EnVezDePausa: "pausar"
    property int cfg_VelocidadLenta: 25

    // Mismos nombres que pausa.js.
    readonly property var niveles: [
        { clave: "nunca", texto: "Nunca" },
        { clave: "completa", texto: "Con una ventana a pantalla completa" },
        { clave: "maximizada", texto: "Con una ventana maximizada o a pantalla completa" },
        { clave: "foco", texto: "Con una ventana activa en esta pantalla (o maximizada)" },
        { clave: "cualquiera", texto: "Con cualquier ventana abierta" }
    ]
    readonly property var acciones: [
        { clave: "nada", texto: "Nada" },
        { clave: "pausar", texto: "Pausar" },
        { clave: "silenciar", texto: "Solo silenciar" }
    ]
    function indice(lista, clave) {
        return Math.max(0, lista.findIndex(o => o.clave === clave));
    }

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
        { clave: "arena", texto: "Arena que cae" },
        { clave: "duna", texto: "Duna (viento)" },
        { clave: "reloj", texto: "Reloj de arena" },
        { clave: "acuarela", texto: "Acuarela" },
        { clave: "carboncillo", texto: "Carboncillo" },
        { clave: "pincel", texto: "Pincel de tinta" },
        { clave: "recortes", texto: "Recortes de fotos" },
        { clave: "lamas", texto: "Lamas que giran" },
        { clave: "corazon", texto: "Corazón de papel" },
        { clave: "arcade", texto: "Arcade (televisor de tubo)" },
        { clave: "polaroid", texto: "Polaroid" },
        { clave: "espiral", texto: "Espiral" },
        { clave: "gota", texto: "Gota de agua" },
        { clave: "burbujas", texto: "Burbujas" },
        { clave: "rasgado", texto: "Papel rasgado" },
        { clave: "telon", texto: "Telón" },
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

    QQC2.SpinBox {
        Kirigami.FormData.label: "Velocidad de vídeos y escenas (%):"
        from: 10
        to: 400
        stepSize: 10
        value: raiz.cfg_Velocidad
        onValueModified: raiz.cfg_Velocidad = value
    }

    Item {
        Kirigami.FormData.isSection: true
        Kirigami.FormData.label: "Pausa automática"
    }

    QQC2.ComboBox {
        Kirigami.FormData.label: "Parar el fondo:"
        model: raiz.niveles
        textRole: "texto"
        valueRole: "clave"
        currentIndex: raiz.indice(raiz.niveles, raiz.cfg_PausaVentanas)
        onActivated: raiz.cfg_PausaVentanas = currentValue
    }

    QQC2.TextField {
        Kirigami.FormData.label: "Ventanas que no cuentan:"
        placeholderText: "p. ej. org.kde.konsole, *Picture-in-Picture*"
        text: raiz.cfg_Excluidas
        enabled: raiz.cfg_PausaVentanas !== "nunca"
        onTextEdited: raiz.cfg_Excluidas = text
        QQC2.ToolTip.text: "Id de la aplicación o título, separados por comas; * vale cualquier texto."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.CheckBox {
        Kirigami.FormData.label: "Pantalla bloqueada:"
        text: "Pausar"
        checked: raiz.cfg_AlBloquear === "pausar"
        onToggled: raiz.cfg_AlBloquear = checked ? "pausar" : "nada"
    }

    QQC2.ComboBox {
        Kirigami.FormData.label: "Con batería:"
        model: raiz.acciones
        textRole: "texto"
        valueRole: "clave"
        currentIndex: raiz.indice(raiz.acciones, raiz.cfg_ConBateria)
        onActivated: raiz.cfg_ConBateria = currentValue
    }

    QQC2.ComboBox {
        Kirigami.FormData.label: "Con GameMode:"
        model: raiz.acciones
        textRole: "texto"
        valueRole: "clave"
        currentIndex: raiz.indice(raiz.acciones, raiz.cfg_ConJuego)
        onActivated: raiz.cfg_ConJuego = currentValue
    }

    QQC2.ComboBox {
        Kirigami.FormData.label: "Si otra app suena:"
        model: raiz.acciones
        textRole: "texto"
        valueRole: "clave"
        currentIndex: raiz.indice(raiz.acciones, raiz.cfg_AlSonar)
        onActivated: raiz.cfg_AlSonar = currentValue
        QQC2.ToolTip.text: "Música o vídeo que enseña el reproductor de Plasma (Spotify, Strawberry, el navegador…)."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.TextField {
        Kirigami.FormData.label: "Apps que no cuentan:"
        placeholderText: "p. ej. spotify, *firefox*"
        text: raiz.cfg_SonidoExcluido
        enabled: raiz.cfg_AlSonar !== "nada"
        onTextEdited: raiz.cfg_SonidoExcluido = text
        QQC2.ToolTip.text: "Id de la aplicación o su nombre, separados por comas; * vale cualquier texto."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.CheckBox {
        Kirigami.FormData.label: "Fondos web:"
        text: "Teclado para la página tras un clic en ella"
        checked: raiz.cfg_TecladoWeb
        onToggled: raiz.cfg_TecladoWeb = checked
        QQC2.ToolTip.text: "Al pulsar en un fondo web (no en un icono), las teclas van a la página hasta que pulses Esc o en otra cosa."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.CheckBox {
        Kirigami.FormData.label: "En vez de pausar:"
        text: "Cámara lenta (vídeos y escenas)"
        checked: raiz.cfg_EnVezDePausa === "lento"
        onToggled: raiz.cfg_EnVezDePausa = checked ? "lento" : "pausar"
        QQC2.ToolTip.text: "Con una ventana encima, batería o GameMode el fondo sigue moviéndose despacio. A pantalla completa o con la pantalla bloqueada se para igual."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.SpinBox {
        Kirigami.FormData.label: "Velocidad lenta (%):"
        from: 5
        to: 90
        stepSize: 5
        value: raiz.cfg_VelocidadLenta
        enabled: raiz.cfg_EnVezDePausa === "lento"
        onValueModified: raiz.cfg_VelocidadLenta = value
    }

    QQC2.SpinBox {
        Kirigami.FormData.label: "Esperar al seguir (ms):"
        from: 0
        to: 10000
        stepSize: 250
        value: raiz.cfg_RetardoReanudar
        onValueModified: raiz.cfg_RetardoReanudar = value
    }

    QQC2.Slider {
        Kirigami.FormData.label: "Desenfocar en pausa:"
        from: 0
        to: 100
        stepSize: 5
        value: raiz.cfg_DesenfoquePausa
        onMoved: raiz.cfg_DesenfoquePausa = value
    }
}
