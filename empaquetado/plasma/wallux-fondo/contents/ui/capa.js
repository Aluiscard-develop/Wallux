// Lo comparten Web.qml y Avisos.qml: ¿hay un icono o un widget del escritorio en ese punto
// (`escena`, en coordenadas de la ventana)? Entonces el clic es suyo y no del fondo. `propia` es
// la capa que mira el ratón, que no cuenta.
.pragma library

function ocupado(item, escena, propia) {
    for (const hijo of item.children) {
        if (hijo === propia || !hijo.visible)
            continue;
        if (hijo.hoveredItem && hijo.hoveredItem.blank !== true)
            return true;
        const dentro = hijo.contains(hijo.mapFromItem(null, escena.x, escena.y));
        if (dentro && /^(Basic)?AppletContainer|^ItemContainer|^ConfigOverlay/.test(String(hijo)))
            return true;
        if ((dentro || !hijo.clip) && ocupado(hijo, escena, propia))
            return true;
    }
    return false;
}
