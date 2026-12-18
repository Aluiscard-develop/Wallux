// Pausa automática (idea de waywallen, doc/09-ideas-de-waywallen.md): qué hacer con el fondo según
// las ventanas de su pantalla, el bloqueo, la batería y GameMode. Sin Qt ni estado: lo prueba
// prueba/tst_pausa.qml con qmltestrunner.
.pragma library

// Cuándo paran las ventanas el fondo de su pantalla, de menos a más.
// «foco»: además, la ventana activa de esta pantalla (idea de waywallen).
var NIVELES = ["nunca", "completa", "maximizada", "foco", "cualquiera"];
// Qué hacer con la batería o con GameMode.
var ACCIONES = ["nada", "pausar", "silenciar"];

function nivel(texto) {
    var i = NIVELES.indexOf(texto);
    return i < 0 ? 1 : i;
}

// «a, b*, *c*» (comas o saltos de línea) → expresiones; `*` vale cualquier texto. Sin mayúsculas.
function patrones(texto) {
    return String(texto || "").split(/[,\n]/)
        .map(function (p) { return p.trim().toLowerCase(); })
        .filter(function (p) { return p.length > 0; })
        .map(function (p) {
            var cuerpo = p.split("*").map(function (t) {
                return t.replace(/[.+?^${}()|[\]\\]/g, "\\$&");
            }).join(".*");
            return new RegExp("^" + cuerpo + "$");
        });
}

// La ventana no cuenta si su aplicación o su título encaja con alguno.
function excluida(lista, appId, titulo) {
    var a = String(appId || "").toLowerCase();
    var t = String(titulo || "").toLowerCase();
    return lista.some(function (re) { return re.test(a) || re.test(t); });
}

// ventanas: [{ appId, titulo, completa, maximizada, minimizada, activa }] de esta pantalla.
// → { completa: hay una a pantalla completa que para; otra: para alguna que deja ver el fondo }.
function porVentanas(ventanas, cual, excluidas) {
    var n = nivel(cual);
    var lista = patrones(excluidas);
    var r = { completa: false, otra: false };
    (ventanas || []).forEach(function (v) {
        if (v.minimizada || excluida(lista, v.appId, v.titulo))
            return;
        if (v.completa && n >= 1)
            r.completa = true;
        else if ((v.maximizada && n >= 2) || (v.activa && n >= 3) || n >= 4)
            r.otra = true;
    });
    return r;
}

// Qué hacer porque otra app suena (MPRIS): la acción de `cfg.sonido`, salvo que esa app sea una
// de `cfg.sonidoExcluido` (mismos patrones que las ventanas, con su id o su nombre).
function porSonido(cfg, sonando) {
    if (!sonando || !cfg.sonido)
        return "nada";
    return excluida(patrones(cfg.sonidoExcluido), sonando.id, sonando.nombre) ? "nada" : cfg.sonido;
}

// cfg: { ventanas, excluidas, bloqueo: "nada"|"pausar", bateria, juego, sonido: una de ACCIONES,
//        sonidoExcluido, lento: cámara lenta en vez de pausa (solo vídeos y escenas, main.qml) }
// hechos: { ventanas, bloqueado, bateria, juego, sonando: null o { id, nombre } }
// → { pausar, oculto, silenciar, lento }. `oculto`: el fondo no se ve (pantalla completa o
// bloqueo), así que se para sin foto encima; si no, main.qml deja una foto mientras está parado.
// `lento`: en vez de esa pausa con foto, el fondo sigue moviéndose despacio (idea de Smart Video
// Wallpaper). Lo que no se ve se para igual.
function decidir(cfg, hechos) {
    var v = porVentanas(hechos.ventanas, cfg.ventanas, cfg.excluidas);
    var bloqueo = !!hechos.bloqueado && cfg.bloqueo === "pausar";
    var bateria = !!hechos.bateria ? cfg.bateria : "nada";
    var juego = !!hechos.juego ? cfg.juego : "nada";
    var sonido = porSonido(cfg, hechos.sonando);
    var visible = (v.otra && !v.completa) || bateria === "pausar" || juego === "pausar"
        || sonido === "pausar";
    var lento = visible && !v.completa && !bloqueo && !!cfg.lento;
    var pausar = !lento && (visible || v.completa || bloqueo);
    return {
        pausar: pausar,
        oculto: pausar && !visible,
        silenciar: !pausar && (bateria === "silenciar" || juego === "silenciar"
                               || sonido === "silenciar"),
        lento: lento
    };
}

// ¿Pasar de `antes` a `ahora` suelta algo? Eso espera el retardo; parar o silenciar va al momento.
function suelta(antes, ahora) {
    return (antes.pausar && !ahora.pausar) || (antes.silenciar && !ahora.silenciar)
        || (antes.pausar && antes.oculto && !ahora.oculto) || (!!antes.lento && !ahora.lento);
}
