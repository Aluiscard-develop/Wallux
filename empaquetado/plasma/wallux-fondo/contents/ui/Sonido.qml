// Qué app suena ahora según MPRIS (el reproductor de Plasma), para «si otra app suena» de la
// pausa automática (pausa.js). Va en su archivo y se carga solo si hace falta: sin el módulo de
// Plasma, esa regla no hace nada.
import QtQuick
import org.kde.plasma.private.mpris as Mpris

Item {
    // null o { id, nombre }: id = archivo .desktop (p. ej. «spotify»), nombre = el que enseña.
    readonly property var sonando: {
        const r = modelo.currentPlayer;
        if (!r || r.playbackStatus !== Mpris.PlaybackStatus.Playing)
            return null;
        return { id: String(r.desktopEntry || ""), nombre: String(r.identity || "") };
    }

    Mpris.Mpris2Model { id: modelo }
}
