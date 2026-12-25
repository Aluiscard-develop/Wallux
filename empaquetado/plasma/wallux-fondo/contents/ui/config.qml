import QtQuick
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami
import "pausa.js" as Pausa

Kirigami.FormLayout {
    id: raiz
    twinFormLayouts: parentLayout
    property alias formLayout: raiz

    property string cfg_Transicion: "azar"
    property int cfg_DuracionTransicion: 550
    property string cfg_PausaVentanas: "completa"
    property string cfg_Excluidas: ""
    property string cfg_AlCompleta: ""
    property string cfg_AlMaximizar: ""
    property string cfg_AlFoco: ""
    property string cfg_AlAbierta: ""
    property string cfg_ReglasApps: ""
    property string cfg_AlApagar: "pausar"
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
    readonly property var accionesVentana: [
        { clave: "nada", texto: "Seguir" },
        { clave: "silenciar", texto: "Silenciar" },
        { clave: "lento", texto: "Cámara lenta" },
        { clave: "pausar", texto: "Pausar esta pantalla" },
        { clave: "pausar-todas", texto: "Pausar (también si es en otra pantalla)" },
        { clave: "liberar", texto: "Parar y liberar memoria" },
        { clave: "liberar-todas", texto: "Parar y liberar (también en otra pantalla)" }
    ]
    readonly property var acciones: [
        { clave: "nada", texto: "Seguir" },
        { clave: "silenciar", texto: "Silenciar" },
        { clave: "lento", texto: "Cámara lenta" },
        { clave: "pausar", texto: "Pausar" },
        { clave: "liberar", texto: "Parar y liberar memoria" }
    ]
    readonly property var accionesOculto: [
        { clave: "nada", texto: "Seguir" },
        { clave: "pausar", texto: "Pausar" },
        { clave: "liberar", texto: "Parar y liberar memoria" }
    ]
    // Lo que hace hoy cada caso (si no tiene acción propia, la que sale de la clave antigua).
    readonly property var casos: Pausa.porCaso({
        ventanas: cfg_PausaVentanas, lento: cfg_EnVezDePausa === "lento",
        completa: cfg_AlCompleta, maximizada: cfg_AlMaximizar, foco: cfg_AlFoco, abierta: cfg_AlAbierta
    })
    function indice(lista, clave) {
        return Math.max(0, lista.findIndex(o => o.clave === clave));
    }

    // Mismos nombres que Transicion.qml.
    readonly property var opciones: [
        { clave: "azar", texto: "Al azar" },
        { clave: "fundido", texto: "Fundido" },
        { clave: "circulo", texto: "Círculo" },
        { clave: "prisma", texto: "Prisma (esquirlas)" },
        { clave: "polvo", texto: "Polvo" },
        { clave: "boceto", texto: "Boceto a lápiz" },
        { clave: "grieta", texto: "Grieta" },
        { clave: "barrido", texto: "Pintura corrida" },
        { clave: "carta", texto: "Carta que crece" },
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
        { clave: "luz", texto: "Luz (sigue la imagen)" },
        { clave: "neon", texto: "Neón (sigue la imagen)" },
        { clave: "zoom", texto: "Zoom" },
        { clave: "deslizar", texto: "Deslizar" },
        { clave: "arena", texto: "Arena que cae" },
        { clave: "duna", texto: "Duna (viento)" },
        { clave: "reloj", texto: "Reloj de arena" },
        { clave: "acuarela", texto: "Acuarela" },
        { clave: "carboncillo", texto: "Carboncillo" },
        { clave: "pincel", texto: "Pincel de tinta" },
        { clave: "recortes", texto: "Recortes de fotos" },
        { clave: "arcade", texto: "Arcade (televisor de tubo)" },
        { clave: "polaroid", texto: "Polaroid" },
        { clave: "espiral", texto: "Espiral" },
        { clave: "gota", texto: "Gota de agua" },
        { clave: "rasgado", texto: "Papel rasgado" },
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
        from: 150
        to: 3000
        stepSize: 50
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

    Repeater {
        model: [
            { clave: "completa", texto: "Otra app a pantalla completa:" },
            { clave: "maximizada", texto: "Otra app maximizada:" },
            { clave: "foco", texto: "Otra app con el foco:" },
            { clave: "abierta", texto: "Cualquier ventana abierta:" }
        ]
        delegate: QQC2.ComboBox {
            required property var modelData
            Kirigami.FormData.label: modelData.texto
            model: raiz.accionesVentana
            textRole: "texto"
            valueRole: "clave"
            currentIndex: raiz.indice(raiz.accionesVentana, raiz.casos[modelData.clave])
            onActivated: {
                if (modelData.clave === "completa") raiz.cfg_AlCompleta = currentValue;
                else if (modelData.clave === "maximizada") raiz.cfg_AlMaximizar = currentValue;
                else if (modelData.clave === "foco") raiz.cfg_AlFoco = currentValue;
                else raiz.cfg_AlAbierta = currentValue;
            }
        }
    }

    QQC2.TextField {
        Kirigami.FormData.label: "Reglas por aplicación:"
        placeholderText: "p. ej. steam_app_*@completa=liberar, krita=nada"
        text: raiz.cfg_ReglasApps
        onTextEdited: raiz.cfg_ReglasApps = text
        QQC2.ToolTip.text: "app[@abierta|foco|maximizada|completa]=acción (nada, silenciar, lento, pausar, pausar-todas, liberar, liberar-todas), separadas por comas. La app es su id o el título; * vale cualquier texto."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.TextField {
        Kirigami.FormData.label: "Ventanas que no cuentan:"
        placeholderText: "p. ej. org.kde.konsole, *Picture-in-Picture*"
        text: raiz.cfg_Excluidas
        onTextEdited: raiz.cfg_Excluidas = text
        QQC2.ToolTip.text: "Id de la aplicación o título, separados por comas; * vale cualquier texto."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.ComboBox {
        Kirigami.FormData.label: "Pantalla apagada:"
        model: raiz.accionesOculto
        textRole: "texto"
        valueRole: "clave"
        currentIndex: raiz.indice(raiz.accionesOculto, raiz.cfg_AlApagar)
        onActivated: raiz.cfg_AlApagar = currentValue
        QQC2.ToolTip.text: "Cuando la pantalla se apaga para ahorrar energía. Lo avisa wallux-render."
        QQC2.ToolTip.visible: hovered
    }

    QQC2.ComboBox {
        Kirigami.FormData.label: "Pantalla bloqueada:"
        model: raiz.accionesOculto
        textRole: "texto"
        valueRole: "clave"
        currentIndex: raiz.indice(raiz.accionesOculto, raiz.cfg_AlBloquear)
        onActivated: raiz.cfg_AlBloquear = currentValue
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
        visible: raiz.cfg_EnVezDePausa === "lento"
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
