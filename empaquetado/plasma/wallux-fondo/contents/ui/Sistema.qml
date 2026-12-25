// Bloqueo de pantalla, pantalla apagada, batería y GameMode, para la pausa automática (pausa.js). El módulo D-Bus de
// Plasma no escucha señales, así que se pregunta cada pocos segundos, y solo lo que alguna regla
// usa. Va en su archivo y se carga aparte: sin el módulo, no hay pausa por estas causas.
import QtQuick
import QtQuick.Window
import org.kde.plasma.workspace.dbus as DBus

Item {
    id: raiz
    property bool verBloqueo: false
    // La pantalla apagada (DPMS) la cuenta wallux-render: sin él, cuenta como encendida.
    property bool verApagada: false
    property bool verBateria: false
    property bool verJuego: false

    property bool bloqueado: false
    property bool apagada: false
    property bool bateria: false
    property bool juego: false

    onVerBloqueoChanged: if (!verBloqueo) bloqueado = false
    onVerApagadaChanged: if (!verApagada) apagada = false
    onVerBateriaChanged: if (!verBateria) bateria = false
    onVerJuegoChanged: if (!verJuego) juego = false

    // Sin el servicio (GameMode sin instalar, UPower parado) la respuesta es un error: cuenta como no.
    function preguntar(bus, mensaje, hecho) {
        bus.asyncCall(mensaje, r => hecho(r.value), () => hecho(false));
    }

    function propiedad(servicio, ruta, interfaz, nombre) {
        return {
            service: servicio, path: ruta, iface: "org.freedesktop.DBus.Properties", member: "Get",
            arguments: [new DBus.string(interfaz), new DBus.string(nombre)]
        };
    }

    function revisar() {
        if (verBloqueo)
            preguntar(DBus.SessionBus, {
                service: "org.freedesktop.ScreenSaver", path: "/ScreenSaver",
                iface: "org.freedesktop.ScreenSaver", member: "GetActive"
            }, v => raiz.bloqueado = v === true);
        if (verApagada)
            preguntar(DBus.SessionBus, {
                service: "com.github.aluiscard.WalluxRender", path: "/",
                iface: "com.github.aluiscard.WalluxRender", member: "Apagadas"
            }, v => {
                let lista = [];
                try { lista = JSON.parse(String(v || "[]")); } catch (e) {}
                raiz.apagada = Array.isArray(lista) && lista.indexOf(Screen.name) >= 0;
            });
        if (verBateria)
            preguntar(DBus.SystemBus, propiedad("org.freedesktop.UPower", "/org/freedesktop/UPower",
                                                "org.freedesktop.UPower", "OnBattery"),
                      v => raiz.bateria = v === true);
        if (verJuego)
            preguntar(DBus.SessionBus, propiedad("com.feralinteractive.GameMode",
                                                 "/com/feralinteractive/GameMode",
                                                 "com.feralinteractive.GameMode", "ClientCount"),
                      v => raiz.juego = Number(v) > 0);
    }

    // Que wallux-render calle (o no) la escena que manda por ese nodo.
    function silenciarEscena(nodo, si) {
        DBus.SessionBus.asyncCall({
            service: "com.github.aluiscard.WalluxRender", path: "/",
            iface: "com.github.aluiscard.WalluxRender", member: "Silencio",
            arguments: [new DBus.uint32(nodo), new DBus.bool(si)]
        }, () => {}, e => console.warn("wallux: no se pudo callar la escena:", e.error.message));
    }

    // Que wallux-render suelte (o vuelva a cargar) la escena de ese nodo.
    function liberarEscena(nodo, si) {
        DBus.SessionBus.asyncCall({
            service: "com.github.aluiscard.WalluxRender", path: "/",
            iface: "com.github.aluiscard.WalluxRender", member: "Liberar",
            arguments: [new DBus.uint32(nodo), new DBus.bool(si)]
        }, () => {}, e => console.warn("wallux: no se pudo liberar la escena:", e.error.message));
    }

    Timer {
        interval: 3000
        repeat: true
        triggeredOnStart: true
        running: raiz.verBloqueo || raiz.verApagada || raiz.verBateria || raiz.verJuego
        onTriggered: raiz.revisar()
    }
}
