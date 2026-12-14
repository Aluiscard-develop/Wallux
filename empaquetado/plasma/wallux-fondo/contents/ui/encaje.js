// Encaje automático (DisplayMode 3): recorta si se pierde poco y, si no, el fondo va entero sobre
// una copia suya agrandada y desenfocada. Misma regla que nucleo::estado::elegir_encaje.
.pragma library

// Parte de la imagen que se puede perder al recortar (igual que PERDIDA_MAXIMA en el núcleo).
var LIMITE = 0.4;

// Parte que se pierde al recortar una fuente de proporción `p` (ancho/alto) en una pantalla `q`.
function perdida(p, q) {
    if (!(p > 0) || !(q > 0))
        return 0;
    return 1 - Math.min(p / q, q / p);
}

// Modo real (0 ajustar, 1 recortar, 2 estirar) y si va el relleno desenfocado.
function elegir(modo, p, q) {
    if (modo !== 3)
        return { modo: modo, difuso: false };
    return perdida(p, q) <= LIMITE ? { modo: 1, difuso: false } : { modo: 0, difuso: true };
}
