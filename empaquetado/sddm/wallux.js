// Tema «wallux» de SDDM: Breeze con el fondo de cada pantalla (imagen quieta y, encima, el
// vídeo o GIF que haya; ver WalluxAnimado.qml). La lista la escribe Wallux en
// /var/lib/wallux/inicio/pantallas.js (en el tema es un enlace a ese archivo); la elección es la
// misma que en la pantalla de bloqueo (pantalla.js, copiado del fondo «Wallux»).
.pragma library
.import "pantalla.js" as Pantalla
.import "pantallas.js" as Datos

function entrada(nombre, g) {
    return Pantalla.elegir(Datos.lista, {
        nombre: nombre, x: g.x, y: g.y, ancho: g.width, alto: g.height
    });
}

// La imagen de la pantalla, o la que tenga el tema si Wallux no puso ninguna.
function imagen(nombre, g, defecto) {
    const e = entrada(nombre, g);
    return e && e.imagen ? e.imagen : defecto;
}

// Con imagen (o fondo animado) de Wallux el fondo es de imagen aunque el tema diga color.
function tipo(nombre, g, defecto) {
    const e = entrada(nombre, g);
    return e && (e.imagen || e.animado) ? "image" : defecto;
}
