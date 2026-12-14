// Lo que necesitan los guiones de una escena (SceneScript) y no llega por PipeWire: los clics en
// el escritorio y la música que suena. Se los cuenta a wallux-render por D-Bus (`Clic`, `Medio`).
// Va en su archivo y se carga aparte (Escena.qml): sin el módulo D-Bus de Plasma, la escena se ve
// igual, solo que sus botones no responden.
import QtQuick
import QtQuick.Window
import org.kde.plasma.workspace.dbus as DBus
import "capa.js" as Capa

Item {
    id: raiz
    // En pausa o tapada no se cuenta nada.
    property bool quieto: false
    // Nodo de PipeWire de la escena y su velocidad (Velocidad en wallux-render).
    property int nodo: 0
    property real velocidad: 1
    onVelocidadChanged: avisarVelocidad()
    onNodoChanged: avisarVelocidad()
    function avisarVelocidad() {
        if (nodo <= 0)
            return;
        DBus.SessionBus.asyncCall({
            service: "com.github.aluiscard.WalluxRender", path: "/",
            iface: "com.github.aluiscard.WalluxRender", member: "Velocidad",
            arguments: [new DBus.uint32(nodo), new DBus.double(velocidad)]
        }, () => {}, () => {});
    }

    function llamar(metodo, a, b) {
        DBus.SessionBus.asyncCall({
            service: "com.github.aluiscard.WalluxRender", path: "/",
            iface: "com.github.aluiscard.WalluxRender", member: metodo,
            arguments: [new DBus.string(a), new DBus.string(b)]
        }, () => {}, () => {});
    }

    Loader {
        id: musica
        source: "Musica.qml"
        onLoaded: item.todo()
    }

    Connections {
        target: musica.item
        function onAviso(tipo, datos) {
            if (!raiz.quieto)
                raiz.llamar("Medio", tipo, JSON.stringify(datos));
        }
    }

    // Como en Web.qml: encima de todo, sin quedarse el ratón; solo cuenta el botón izquierdo
    // donde no hay un icono ni un widget.
    Item {
        id: capa
        parent: raiz.Window.window ? raiz.Window.window.contentItem : raiz
        anchors.fill: parent
        visible: raiz.visible && !raiz.quieto
        z: 100000
        property bool apretado: false

        function contar(tipo, p) {
            raiz.llamar("Clic", tipo, (Screen.virtualX + p.x) + " " + (Screen.virtualY + p.y));
        }

        PointHandler {
            acceptedButtons: Qt.LeftButton
            onActiveChanged: {
                const p = point.scenePosition;
                if (active && !Capa.ocupado(capa.parent, p, capa)) {
                    capa.apretado = true;
                    capa.contar("apretar", p);
                } else if (!active && capa.apretado) {
                    capa.apretado = false;
                    capa.contar("soltar", p);
                }
            }
        }
    }
}
