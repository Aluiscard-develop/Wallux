// Pausa automática (ideas de waywallen y de Wallpaper Engine, doc/09-ideas-de-waywallen.md): qué
// hacer con el fondo según las ventanas, el bloqueo, la pantalla apagada, la batería, GameMode y
// otras apps que suenan. Sin Qt ni estado: lo prueba prueba/tst_pausa.qml con qmltestrunner.
.pragma library

// Cuándo paran las ventanas el fondo de su pantalla, de menos a más (clave antigua «PausaVentanas»;
// manda solo en los casos que no tienen su acción propia).
var NIVELES = ["nunca", "completa", "maximizada", "foco", "cualquiera"];
// Qué hacer, de menos a más. «-todas»: también por una ventana de otra pantalla. «liberar»: parar y
// soltar la memoria (se descarga el fondo y vuelve a cargarse al seguir).
var ACCIONES = ["nada", "silenciar", "lento", "pausar", "pausar-todas", "liberar", "liberar-todas"];
var PESO = { nada: 0, silenciar: 1, lento: 2, pausar: 3, liberar: 4 };
// Cuándo cuenta una regla de aplicación.
var CUANDO = ["abierta", "foco", "maximizada", "completa"];

function nivel(texto) {
    var i = NIVELES.indexOf(texto);
    return i < 0 ? 1 : i;
}

// «pausar-todas» → «pausar»; lo desconocido es «nada».
function base(accion) {
    var b = String(accion || "nada").replace(/-todas$/, "");
    return b in PESO ? b : "nada";
}

function peso(accion) {
    return PESO[base(accion)];
}

// «a, b*, *c*» (comas o saltos de línea) → expresiones; `*` vale cualquier texto. Sin mayúsculas.
function patron(p) {
    var cuerpo = p.trim().toLowerCase().split("*").map(function (t) {
        return t.replace(/[.+?^${}()|[\]\\]/g, "\\$&");
    }).join(".*");
    return new RegExp("^" + cuerpo + "$");
}

function patrones(texto) {
    return String(texto || "").split(/[,\n]/)
        .map(function (p) { return p.trim(); })
        .filter(function (p) { return p.length > 0; })
        .map(patron);
}

// La ventana (o la app) encaja si su id o su título (o su nombre) encaja con alguno.
function excluida(lista, appId, titulo) {
    var a = String(appId || "").toLowerCase();
    var t = String(titulo || "").toLowerCase();
    return lista.some(function (re) { return re.test(a) || re.test(t); });
}

// Reglas por aplicación (como «Application rules» de Wallpaper Engine): «patrón[@cuando]=acción»
// separadas por comas, «;» o saltos de línea; p. ej. «steam_app_*@completa=liberar, krita=nada».
// Las ventanas que no cuentan («Excluidas») son reglas «=nada». Vale la primera que encaje.
function reglas(texto, excluidas) {
    var lista = [];
    String(texto || "").split(/[,;\n]/).forEach(function (r) {
        var igual = r.lastIndexOf("=");
        if (igual <= 0)
            return;
        var izquierda = r.slice(0, igual);
        var accion = r.slice(igual + 1).trim().toLowerCase();
        var arroba = izquierda.lastIndexOf("@");
        var cuando = arroba >= 0 ? izquierda.slice(arroba + 1).trim().toLowerCase() : "abierta";
        var app = (arroba >= 0 ? izquierda.slice(0, arroba) : izquierda).trim();
        if (!app || ACCIONES.indexOf(accion) < 0 || CUANDO.indexOf(cuando) < 0)
            return;
        lista.push({ re: patron(app), cuando: cuando, accion: accion });
    });
    patrones(excluidas).forEach(function (re) {
        lista.push({ re: re, cuando: "abierta", accion: "nada" });
    });
    return lista;
}

function cumple(v, cuando) {
    if (cuando === "foco")
        return !!v.activa;
    if (cuando === "maximizada")
        return !!v.maximizada || !!v.completa;
    if (cuando === "completa")
        return !!v.completa;
    return true;
}

// Acción de cada caso: la suya si se eligió; si no, la que sale del nivel antiguo.
function porCaso(cfg) {
    var n = nivel(cfg.ventanas);
    var visible = cfg.lento ? "lento" : "pausar";
    return {
        completa: cfg.completa || (n >= 1 ? "pausar" : "nada"),
        maximizada: cfg.maximizada || (n >= 2 ? visible : "nada"),
        foco: cfg.foco || (n >= 3 ? visible : "nada"),
        abierta: cfg.abierta || (n >= 4 ? visible : "nada")
    };
}

// La acción más fuerte de las que tocan a esa ventana.
function deVentana(v, casos, lista) {
    for (var i = 0; i < lista.length; i++) {
        var r = lista[i];
        if (r.re.test(String(v.appId || "").toLowerCase()) || r.re.test(String(v.titulo || "").toLowerCase()))
            return cumple(v, r.cuando) ? r.accion : "nada";
    }
    var opciones = [casos.abierta];
    if (v.activa)
        opciones.push(casos.foco);
    if (v.maximizada || v.completa)
        opciones.push(casos.maximizada);
    if (v.completa)
        opciones.push(casos.completa);
    return opciones.reduce(function (a, b) { return peso(b) > peso(a) ? b : a; }, "nada");
}

// ventanas: [{ appId, titulo, completa, maximizada, minimizada, activa, aqui }]; `aqui` (si falta,
// sí): la ventana está en la pantalla de este fondo. → causas { accion, oculta, ventana }.
function porVentanas(ventanas, cfg) {
    var casos = porCaso(cfg);
    // Ya compiladas (main.qml las prepara al cambiar la configuración, no en cada ventana nueva).
    var lista = cfg.lista || reglas(cfg.reglas, cfg.excluidas);
    var causas = [];
    (ventanas || []).forEach(function (v) {
        if (v.minimizada)
            return;
        var accion = deVentana(v, casos, lista);
        var aqui = v.aqui !== false;
        if (base(accion) === "nada" || (!aqui && !/-todas$/.test(accion)))
            return;
        // Lo que tapa la pantalla entera esconde el fondo: no hay nada que ver a cámara lenta.
        var oculta = aqui && !!v.completa && peso(accion) >= PESO.lento;
        causas.push({ accion: oculta && base(accion) === "lento" ? "pausar" : base(accion),
                      oculta: oculta, ventana: true });
    });
    return causas;
}

// Qué hacer porque otra app suena (MPRIS): la acción de `cfg.sonido`, salvo que esa app sea una
// de `cfg.sonidoExcluido` (mismos patrones que las ventanas, con su id o su nombre).
function porSonido(cfg, sonando) {
    if (!sonando || !cfg.sonido)
        return "nada";
    return excluida(patrones(cfg.sonidoExcluido), sonando.id, sonando.nombre) ? "nada" : cfg.sonido;
}

// cfg: { ventanas (nivel antiguo), completa, maximizada, foco, abierta (acciones; vacío = el
//        nivel), reglas, excluidas (o `lista`, ya pasadas por reglas()), bloqueo, apagada, bateria, juego, sonido, sonidoExcluido,
//        lento: cámara lenta en vez de pausa (clave antigua), puedeLento: el fondo sabe ir lento }
// hechos: { ventanas, bloqueado, apagada, bateria, juego, sonando: null o { id, nombre } }
// → { pausar, oculto, silenciar, lento, liberar }. `oculto`: el fondo no se ve (pantalla completa,
// bloqueo o pantalla apagada), así que se para sin foto encima; si no, main.qml deja una foto
// mientras está parado. `lento`: en vez de esa pausa, el fondo sigue despacio (idea de Smart Video
// Wallpaper). `liberar`: además de parar, se descarga.
function decidir(cfg, hechos) {
    var causas = porVentanas(hechos.ventanas, cfg);
    var lento = function (a) { return cfg.lento && base(a) === "pausar" ? "lento" : a; };
    if (hechos.bloqueado && peso(cfg.bloqueo) >= PESO.pausar)
        causas.push({ accion: base(cfg.bloqueo), oculta: true });
    if (hechos.apagada && peso(cfg.apagada) >= PESO.pausar)
        causas.push({ accion: base(cfg.apagada), oculta: true });
    [hechos.bateria ? cfg.bateria : "nada", hechos.juego ? cfg.juego : "nada",
     porSonido(cfg, hechos.sonando)].forEach(function (a) {
        if (base(a) !== "nada")
            causas.push({ accion: lento(base(a)), oculta: false });
    });
    // Sin cámara lenta (fondos web e imágenes), «lento» es pausar.
    causas.forEach(function (c) {
        if (c.accion === "lento" && cfg.puedeLento === false)
            c.accion = "pausar";
    });
    var para = function (c) { return peso(c.accion) >= PESO.pausar; };
    var tapada = causas.some(function (c) { return para(c) && c.oculta && c.ventana; });
    var pausar = causas.some(para);
    // Con algo que para y deja ver el fondo hay foto; las ventanas no se ven tras una a pantalla
    // completa, pero la batería sí manda: al cerrar la ventana sigue parado sin pasar por negro.
    var visible = causas.some(function (c) { return para(c) && !c.oculta && !(c.ventana && tapada); });
    return {
        pausar: pausar,
        oculto: pausar && !visible,
        silenciar: !pausar && causas.some(function (c) { return c.accion === "silenciar"; }),
        lento: !pausar && causas.some(function (c) { return c.accion === "lento"; }),
        liberar: causas.some(function (c) { return c.accion === "liberar"; })
    };
}

// ¿Pasar de `antes` a `ahora` suelta algo? Eso espera el retardo; parar o silenciar va al momento.
function suelta(antes, ahora) {
    return (antes.pausar && !ahora.pausar) || (antes.silenciar && !ahora.silenciar)
        || (antes.pausar && antes.oculto && !ahora.oculto) || (!!antes.lento && !ahora.lento)
        || (!!antes.liberar && !ahora.liberar);
}
