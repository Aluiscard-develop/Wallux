// Plugin puente de Wallux (ADR 0003). No pinta escenas: las recibe ya pintadas de wallux-render
// por PipeWire. Vídeo y web los reproduce él mismo. Cada tipo va en su archivo y se carga aparte,
// así si falta un módulo de Qt (p. ej. QtWebEngine) solo falla ese tipo.
//
// Al cambiar de fondo: se congela lo que se ve (Transicion.qml), se carga el nuevo debajo y, cuando
// ya pinta (o pasados unos segundos), se destapa con la transición elegida en la configuración.
//
// Pausa («Pausado», wallux pausar): se saca una foto de lo que se ve, se deja encima (desenfocada
// si se pidió) y el fondo de debajo se para (ni pinta ni suena). Mientras está en pausa no se cambia
// de fondo; al seguir, sí.
//
// Pausa automática (pausa.js, con las ventanas de Tapado.qml y el bloqueo, la batería y GameMode de
// Sistema.qml): si el fondo no se ve (pantalla completa, pantalla bloqueada) se para sin foto; si se
// ve (ventana maximizada, batería…), como la pausa de arriba. También puede solo callarlo. Al
// desaparecer la causa, espera «RetardoReanudar» antes de seguir (Alt+Tab no lo arranca y lo para).
import QtQuick
import QtQuick.Effects
import org.kde.plasma.plasmoid
import "pausa.js" as Pausa
import "pantalla.js" as PorPantalla

WallpaperItem {
    id: raiz

    // Pantalla de bloqueo con «cada pantalla con su fondo» (wallux bloqueo --por-pantalla): la
    // lista trae el fondo de cada una y aquí se elige el de la pantalla donde está esta ventana.
    // En el escritorio la lista está vacía y manda WallpaperSource.
    readonly property var deEstaPantalla: PorPantalla.elegir(
        PorPantalla.leer(raiz.configuration.PorPantalla || ""),
        { nombre: Screen.name, x: Screen.virtualX, y: Screen.virtualY,
          ancho: Screen.width, alto: Screen.height })
    readonly property string pedida: deEstaPantalla && deEstaPantalla.fuente
        ? deEstaPantalla.fuente : (raiz.configuration.WallpaperSource || "")
    // La que está cargada; va detrás de `pedida` mientras se congela la imagen de antes.
    property string mostrada: ""
    readonly property int corte: mostrada.lastIndexOf("+")
    readonly property string tipo: corte > 0 ? mostrada.slice(corte + 1).toLowerCase() : ""
    readonly property string archivo: corte > 0 ? mostrada.slice(0, corte) : ""
    property bool arrancado: false

    function cambiar() {
        if (pedida === mostrada || parada)
            return;
        // Al arrancar Plasma, o con la transición apagada, el fondo aparece sin más.
        if (!arrancado || !transicion.congelar()) {
            mostrada = pedida;
            return;
        }
        // Un cuadro para que la foto salga con lo de antes; luego se cambia debajo.
        cambio.restart();
    }

    onPedidaChanged: cambiar()
    Component.onCompleted: {
        mostrada = pedida;
        arrancado = true;
        aplicarAuto();
    }

    Timer {
        id: cambio
        // Dos cuadros a 60 Hz: basta para que la foto salga con lo de antes.
        interval: 32
        onTriggered: {
            espera.restart();
            raiz.mostrada = raiz.pedida;
            // Fondo vacío o de un tipo que no se conoce: no hay nada que esperar.
            if (!cargador.item) {
                espera.stop();
                transicion.empezar();
            }
        }
    }

    // Si el fondo nuevo no avisa de que ya pinta en 2 s, se destapa igual (mejor tarde que
    // congelado).
    Timer {
        id: espera
        interval: 2000
        onTriggered: transicion.empezar()
    }

    Rectangle {
        anchors.fill: parent
        color: "black"
    }

    readonly property bool pausado: raiz.configuration.Pausado === true

    readonly property var reglas: ({
        ventanas: raiz.configuration.PausaVentanas || "completa",
        completa: raiz.configuration.AlCompleta || "",
        maximizada: raiz.configuration.AlMaximizar || "",
        foco: raiz.configuration.AlFoco || "",
        abierta: raiz.configuration.AlAbierta || "",
        reglas: raiz.configuration.ReglasApps || "",
        excluidas: raiz.configuration.Excluidas || "",
        bloqueo: raiz.configuration.AlBloquear || "pausar",
        apagada: raiz.configuration.AlApagar || "pausar",
        bateria: raiz.configuration.ConBateria || "nada",
        juego: raiz.configuration.ConJuego || "nada",
        sonido: raiz.configuration.AlSonar || "nada",
        sonidoExcluido: raiz.configuration.SonidoExcluido || "",
        // La cámara lenta solo la saben hacer los vídeos y las escenas.
        lento: raiz.configuration.EnVezDePausa === "lento" && (tipo === "video" || tipo === "scene"),
        puedeLento: tipo === "video" || tipo === "scene"
    })
    readonly property var reglasCompiladas: Pausa.reglas(reglas.reglas, reglas.excluidas)
    // Alguna regla mira también las ventanas de las otras pantallas.
    readonly property bool todasLasPantallas: [reglas.completa, reglas.maximizada, reglas.foco,
        reglas.abierta, reglas.reglas].some(a => String(a).indexOf("-todas") >= 0)
    readonly property var deseo: Pausa.decidir(Object.assign({ lista: reglasCompiladas }, reglas), {
        ventanas: vigia.status === Loader.Ready ? vigia.item.ventanas : [],
        bloqueado: sistema.status === Loader.Ready && sistema.item.bloqueado,
        apagada: sistema.status === Loader.Ready && sistema.item.apagada,
        bateria: sistema.status === Loader.Ready && sistema.item.bateria,
        juego: sistema.status === Loader.Ready && sistema.item.juego,
        sonando: sonido.status === Loader.Ready ? sonido.item.sonando : null
    })
    // Lo que se aplica: va detrás de `deseo` el tiempo del retardo al soltar.
    property var auto: ({ pausar: false, oculto: false, silenciar: false, lento: false, liberar: false })
    // Velocidad de vídeos y escenas: la del fondo y, en cámara lenta, además la lenta.
    readonly property real velocidad: {
        const normal = raiz.configuration.Velocidad === undefined ? 100 : raiz.configuration.Velocidad;
        const lenta = raiz.configuration.VelocidadLenta === undefined ? 25 : raiz.configuration.VelocidadLenta;
        return Math.max(0, Math.min(400, normal)) / 100 * (auto.lento ? Math.max(0, Math.min(100, lenta)) / 100 : 1);
    }
    readonly property bool tapado: auto.pausar && auto.oculto
    readonly property bool parada: pausado || (auto.pausar && !auto.oculto)
    // Ya hay foto encima: el fondo puede pararse.
    property bool detenido: false
    readonly property bool quieto: detenido || tapado
    property bool foto: false
    // «Liberar»: ya parado (con su foto si se ve), el fondo se descarga; al seguir se carga de nuevo.
    readonly property bool liberado: auto.liberar && quieto
    property bool vieneDeLiberado: false
    onLiberadoChanged: if (liberado) vieneDeLiberado = true

    onDeseoChanged: aplicarAuto()

    function aplicarAuto() {
        if (JSON.stringify(deseo) === JSON.stringify(auto)) {
            soltar.stop();
            return;
        }
        if (Pausa.suelta(auto, deseo)) {
            if (!soltar.running)
                soltar.restart();
            return;
        }
        soltar.stop();
        ponerAuto();
    }

    function ponerAuto() {
        // De parado sin foto a parado con foto: antes se deja pintar, o la foto saldría negra.
        if (tapado && deseo.pausar && !deseo.oculto) {
            auto = { pausar: false, oculto: false, silenciar: false, lento: false, liberar: false };
            repintar.restart();
            return;
        }
        auto = deseo;
    }

    Timer {
        id: soltar
        interval: Math.max(0, Math.min(60000, raiz.configuration.RetardoReanudar === undefined
            ? 1000 : raiz.configuration.RetardoReanudar))
        onTriggered: raiz.ponerAuto()
    }

    Timer {
        id: repintar
        interval: 500
        onTriggered: raiz.aplicarAuto()
    }

    onParadaChanged: {
        if (parada) {
            quieta.sourceItem = caja;
            quieta.scheduleUpdate();
            foto = true;
            seguir.stop();
            parar.restart();
        } else {
            parar.stop();
            detenido = false;
            seguir.restart();
            cambiar();
        }
    }

    // Un cuadro para que la foto salga antes de pararlo.
    Timer {
        id: parar
        interval: 100
        onTriggered: raiz.detenido = true
    }

    // Al seguir, la foto se quita cuando el fondo ya vuelve a pintar (si se descargó, tarda más en
    // volver).
    Timer {
        id: seguir
        interval: raiz.vieneDeLiberado ? 1500 : 400
        onTriggered: {
            raiz.foto = false;
            raiz.vieneDeLiberado = false;
            quieta.sourceItem = null;
        }
    }

    Loader {
        id: vigia
        source: "Tapado.qml"
        onLoaded: item.todas = Qt.binding(() => raiz.todasLasPantallas)
        onStatusChanged: if (status === Loader.Error)
            console.warn("wallux: sin pausa por ventanas (falta org.kde.taskmanager)")
    }

    // Solo con «si otra app suena» puesto: MPRIS no se mira si no hace falta.
    Loader {
        id: sonido
        active: raiz.reglas.sonido !== "nada"
        source: "Sonido.qml"
        onStatusChanged: if (status === Loader.Error)
            console.warn("wallux: sin pausa por sonido (falta org.kde.plasma.private.mpris)")
    }

    Loader {
        id: sistema
        source: "Sistema.qml"
        onLoaded: {
            item.verBloqueo = Qt.binding(() => raiz.reglas.bloqueo !== "nada");
            item.verApagada = Qt.binding(() => raiz.reglas.apagada !== "nada");
            item.verBateria = Qt.binding(() => raiz.reglas.bateria !== "nada");
            item.verJuego = Qt.binding(() => raiz.reglas.juego !== "nada");
        }
        onStatusChanged: if (status === Loader.Error)
            console.warn("wallux: sin pausa por bloqueo, batería ni GameMode",
                         "(falta org.kde.plasma.workspace.dbus)")
    }

    // Callar la escena es cosa de wallux-render: se le dice por D-Bus qué nodo va sin sonido. Al
    // cambiar de nodo se suelta el de antes (PipeWire reusa los números).
    readonly property int nodoEscena: tipo === "scene" ? (raiz.configuration.NodeId || 0) : 0
    property int nodoCallado: 0
    readonly property bool callarEscena: auto.silenciar && nodoEscena > 0
    onCallarEscenaChanged: avisarSilencio()
    onNodoEscenaChanged: avisarSilencio()
    function avisarSilencio() {
        if (sistema.status !== Loader.Ready)
            return;
        const nuevo = callarEscena ? nodoEscena : 0;
        if (nuevo === nodoCallado)
            return;
        if (nodoCallado > 0)
            sistema.item.silenciarEscena(nodoCallado, false);
        if (nuevo > 0)
            sistema.item.silenciarEscena(nuevo, true);
        nodoCallado = nuevo;
    }

    // Liberar una escena: wallux-render suelta su memoria de la gráfica y la vuelve a cargar al
    // seguir (sale con otro nodo).
    property int nodoLiberado: 0
    readonly property int liberarNodo: liberado && nodoEscena > 0 ? nodoEscena : 0
    onLiberarNodoChanged: avisarLiberado()
    function avisarLiberado() {
        if (sistema.status !== Loader.Ready || liberarNodo === nodoLiberado)
            return;
        if (nodoLiberado > 0)
            sistema.item.liberarEscena(nodoLiberado, false);
        if (liberarNodo > 0)
            sistema.item.liberarEscena(liberarNodo, true);
        nodoLiberado = liberarNodo;
    }

    // Extendido por todas las pantallas («SpanScreens»): vídeo y web ocupan el rectángulo que las
    // abarca a todas y aquí se ve solo el trozo de esta. Las escenas las reparte wallux-render.
    // Con un lienzo («Lienzo», `wallux lienzo 0 1`), solo las pantallas elegidas: «x,y,w,h;…».
    // Girada o volteada, la pantalla no se extiende.
    readonly property int giro: [0, 90, 180, 270].indexOf(raiz.configuration.Giro) >= 0
        ? raiz.configuration.Giro : 0
    readonly property string voltear: raiz.configuration.Voltear || ""
    readonly property bool tumbada: giro === 90 || giro === 270
    readonly property bool extendido: raiz.configuration.SpanScreens === true
        && (tipo === "video" || tipo === "web") && Qt.application.screens.length > 1
        && giro === 0 && voltear === ""
    readonly property var cajasLienzo: {
        const texto = String(raiz.configuration.Lienzo || "");
        const cajas = texto.split(";").map(c => c.split(",").map(Number))
            .filter(c => c.length === 4 && c.every(n => isFinite(n)) && c[2] > 0 && c[3] > 0);
        if (cajas.length > 1)
            return cajas;
        return Qt.application.screens.map(p => [p.virtualX, p.virtualY, p.width, p.height]);
    }
    readonly property rect conjunto: {
        if (!extendido)
            return Qt.rect(0, 0, vista.width, vista.height);
        let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
        for (const c of cajasLienzo) {
            x0 = Math.min(x0, c[0]);
            y0 = Math.min(y0, c[1]);
            x1 = Math.max(x1, c[0] + c[2]);
            y1 = Math.max(y1, c[1] + c[3]);
        }
        return Qt.rect(x0 - Screen.virtualX, y0 - Screen.virtualY, x1 - x0, y1 - y0);
    }

    Item {
        id: caja
        anchors.fill: parent
        clip: raiz.extendido || raiz.giro !== 0

        // Girada 90° o 270°, el fondo se monta con los lados cambiados y se gira para llenarla.
        Item {
            id: vista
            anchors.centerIn: parent
            width: raiz.tumbada ? parent.height : parent.width
            height: raiz.tumbada ? parent.width : parent.height
            rotation: raiz.giro
            transform: Scale {
                origin.x: vista.width / 2
                origin.y: vista.height / 2
                xScale: raiz.voltear.indexOf("h") >= 0 ? -1 : 1
                yScale: raiz.voltear.indexOf("v") >= 0 ? -1 : 1
            }

            Loader {
                id: cargador
                x: raiz.conjunto.x
                y: raiz.conjunto.y
                width: raiz.conjunto.width
                height: raiz.conjunto.height
                active: !raiz.liberado
                source: raiz.tipo === "scene" ? "Escena.qml"
                      : raiz.tipo === "video" ? "Video.qml"
                      : raiz.tipo === "web" ? "Web.qml"
                      : raiz.tipo === "imagen" ? "Imagen.qml" : ""
                onLoaded: {
                    item.archivo = Qt.binding(() => raiz.archivo);
                    item.configuracion = Qt.binding(() => raiz.configuration);
                    item.quieto = Qt.binding(() => raiz.quieto);
                    if ("silenciado" in item)
                        item.silenciado = Qt.binding(() => raiz.auto.silenciar);
                    if ("velocidad" in item)
                        item.velocidad = Qt.binding(() => raiz.velocidad);
                }
                onStatusChanged: if (status === Loader.Error)
                    console.warn("wallux: no se pudo cargar", source, "(¿falta un módulo de Qt?)")
            }
        }
    }

    Connections {
        target: cargador.item
        ignoreUnknownSignals: true
        function onListo() {
            if (espera.running) {
                espera.stop();
                transicion.empezar();
            }
        }
    }

    ShaderEffectSource {
        id: quieta
        anchors.fill: parent
        live: false
        visible: raiz.foto
    }

    // «DesenfoquePausa» (0–100): la foto de la pausa se desenfoca poco a poco; al seguir, se aclara.
    readonly property int desenfoque: Math.max(0, Math.min(100, raiz.configuration.DesenfoquePausa || 0))
    MultiEffect {
        anchors.fill: parent
        source: quieta
        visible: raiz.foto && raiz.desenfoque > 0
        autoPaddingEnabled: false
        blurEnabled: true
        blurMax: 64
        blur: raiz.foto && raiz.parada ? raiz.desenfoque / 100 : 0
        Behavior on blur {
            NumberAnimation { duration: 400; easing.type: Easing.OutCubic }
        }
    }

    Transicion {
        id: transicion
        anchors.fill: parent
        fuente: caja
        efecto: raiz.configuration.Transicion || "azar"
        duracion: raiz.configuration.DuracionTransicion === undefined
            ? 550 : raiz.configuration.DuracionTransicion
    }
}
