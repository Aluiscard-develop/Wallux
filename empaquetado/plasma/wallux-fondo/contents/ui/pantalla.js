// Qué entrada de «cada pantalla con su fondo» le toca a una pantalla (pantalla de bloqueo y tema
// de SDDM «wallux»; Wallux escribe la lista, ver nucleo::bloqueo::Pantalla). Se busca por nombre
// de salida (DP-1), luego por posición y tamaño, luego por tamaño (la vertical se reconoce sola),
// luego por posición; si nada casa, la primera. SDDM en X11 puede dar otros nombres que Wayland
// (con NVIDIA, DP-0 en vez de DP-1), por eso no basta con el nombre.
.pragma library

// lista: [{ nombre, x, y, ancho, alto, … }]; p: { nombre, x, y, ancho, alto }
function elegir(lista, p) {
    if (!Array.isArray(lista) || lista.length === 0)
        return null;
    const igual = (a, b) => a !== undefined && a !== null && a === b;
    const pos = e => igual(e.x, p.x) && igual(e.y, p.y);
    const tam = e => igual(e.ancho, p.ancho) && igual(e.alto, p.alto);
    return lista.find(e => igual(e.nombre, p.nombre) && !!p.nombre)
        || lista.find(e => pos(e) && tam(e))
        || lista.find(tam)
        || lista.find(pos)
        || lista[0];
}

// La lista guardada como texto JSON en la configuración; [] si no hay o no se entiende.
function leer(texto) {
    if (!texto)
        return [];
    try {
        const l = JSON.parse(texto);
        return Array.isArray(l) ? l : [];
    } catch (e) {
        console.warn("wallux: PorPantalla no es JSON:", e);
        return [];
    }
}
