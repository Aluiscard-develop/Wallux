// Pruebas de pausa.js: /usr/lib/qt6/bin/qmltestrunner -platform offscreen -input prueba/tst_pausa.qml
import QtQuick
import QtTest
import "../wallux-fondo/contents/ui/pausa.js" as P

TestCase {
    name: "Pausa"

    readonly property var base: ({
        ventanas: "completa", excluidas: "", bloqueo: "pausar", bateria: "nada", juego: "nada"
    })

    function cfg(cambios) {
        return Object.assign({}, base, cambios || {});
    }
    function hechos(cambios) {
        return Object.assign({ ventanas: [], bloqueado: false, bateria: false, juego: false },
                             cambios || {});
    }
    function ventana(cambios) {
        return Object.assign({ appId: "org.kde.dolphin", titulo: "Inicio", completa: false,
                               maximizada: false, minimizada: false }, cambios || {});
    }

    function test_sin_nada_no_para() {
        compare(P.decidir(cfg(), hechos()), { pausar: false, oculto: false, silenciar: false, lento: false, liberar: false });
    }

    function test_pantalla_completa_para_sin_foto() {
        const r = P.decidir(cfg(), hechos({ ventanas: [ventana({ completa: true })] }));
        compare(r, { pausar: true, oculto: true, silenciar: false, lento: false, liberar: false });
    }

    function test_minimizada_no_cuenta() {
        const r = P.decidir(cfg(), hechos({ ventanas: [ventana({ completa: true, minimizada: true })] }));
        verify(!r.pausar);
    }

    function test_nunca_ignora_las_ventanas() {
        const r = P.decidir(cfg({ ventanas: "nunca" }), hechos({ ventanas: [ventana({ completa: true })] }));
        verify(!r.pausar);
    }

    function test_niveles() {
        const max = [ventana({ maximizada: true })];
        const normal = [ventana()];
        verify(!P.decidir(cfg(), hechos({ ventanas: max })).pausar);
        compare(P.decidir(cfg({ ventanas: "maximizada" }), hechos({ ventanas: max })),
                { pausar: true, oculto: false, silenciar: false, lento: false, liberar: false });
        verify(!P.decidir(cfg({ ventanas: "maximizada" }), hechos({ ventanas: normal })).pausar);
        verify(P.decidir(cfg({ ventanas: "cualquiera" }), hechos({ ventanas: normal })).pausar);
    }

    function test_nivel_desconocido_es_pantalla_completa() {
        compare(P.nivel("otro"), 1);
        compare(P.nivel(undefined), 1);
    }

    function test_completa_tapa_aunque_haya_otras() {
        const r = P.decidir(cfg({ ventanas: "cualquiera" }),
                            hechos({ ventanas: [ventana(), ventana({ completa: true })] }));
        compare(r, { pausar: true, oculto: true, silenciar: false, lento: false, liberar: false });
    }

    function test_excluidas_por_app_o_titulo_con_comodin() {
        const juego = ventana({ appId: "steam_app_431960", titulo: "Wallpaper Engine", completa: true });
        verify(!P.decidir(cfg({ excluidas: "steam_app_*" }), hechos({ ventanas: [juego] })).pausar);
        verify(!P.decidir(cfg({ excluidas: "otra,\n *ENGINE " }), hechos({ ventanas: [juego] })).pausar);
        verify(P.decidir(cfg({ excluidas: "steam" }), hechos({ ventanas: [juego] })).pausar);
        // Los caracteres especiales van tal cual, no como expresión regular.
        verify(!P.excluida(P.patrones("a.b"), "axb", ""));
        verify(P.excluida(P.patrones("a.b"), "A.B", ""));
    }

    function test_bloqueo() {
        compare(P.decidir(cfg(), hechos({ bloqueado: true })),
                { pausar: true, oculto: true, silenciar: false, lento: false, liberar: false });
        verify(!P.decidir(cfg({ bloqueo: "nada" }), hechos({ bloqueado: true })).pausar);
    }

    function test_bateria_y_juego() {
        compare(P.decidir(cfg({ bateria: "pausar" }), hechos({ bateria: true })),
                { pausar: true, oculto: false, silenciar: false, lento: false, liberar: false });
        compare(P.decidir(cfg({ juego: "silenciar" }), hechos({ juego: true })),
                { pausar: false, oculto: false, silenciar: true, lento: false, liberar: false });
        verify(!P.decidir(cfg({ bateria: "pausar" }), hechos()).pausar);
    }

    function test_con_algo_visible_hay_foto() {
        // Con batería y pantalla completa a la vez manda la batería: si se cierra la ventana, el
        // fondo sigue parado con su foto, sin pasar por negro.
        const r = P.decidir(cfg({ bateria: "pausar" }),
                            hechos({ bateria: true, ventanas: [ventana({ completa: true })] }));
        compare(r, { pausar: true, oculto: false, silenciar: false, lento: false, liberar: false });
    }

    function test_parado_no_se_silencia() {
        const r = P.decidir(cfg({ bateria: "silenciar" }),
                            hechos({ bateria: true, ventanas: [ventana({ completa: true })] }));
        compare(r, { pausar: true, oculto: true, silenciar: false, lento: false, liberar: false });
    }

    function test_soltar_espera_y_parar_no() {
        const nada = { pausar: false, oculto: false, silenciar: false, lento: false, liberar: false };
        const oculto = { pausar: true, oculto: true, silenciar: false, lento: false, liberar: false };
        const visible = { pausar: true, oculto: false, silenciar: false, lento: false, liberar: false };
        const mudo = { pausar: false, oculto: false, silenciar: true, lento: false, liberar: false };
        verify(!P.suelta(nada, oculto));
        verify(!P.suelta(nada, mudo));
        verify(!P.suelta(visible, oculto));
        verify(P.suelta(oculto, nada));
        verify(P.suelta(mudo, nada));
        verify(P.suelta(oculto, visible));
    }

    function test_camara_lenta_en_vez_de_pausa() {
        const max = [ventana({ maximizada: true })];
        compare(P.decidir(cfg({ ventanas: "maximizada", lento: true, liberar: false }), hechos({ ventanas: max })),
                { pausar: false, oculto: false, silenciar: false, lento: true, liberar: false });
        compare(P.decidir(cfg({ bateria: "pausar", lento: true, liberar: false }), hechos({ bateria: true })),
                { pausar: false, oculto: false, silenciar: false, lento: true, liberar: false });
        // Lo que no se ve se para igual: no hay nada que mirar a cámara lenta.
        compare(P.decidir(cfg({ lento: true, liberar: false }), hechos({ ventanas: [ventana({ completa: true })] })),
                { pausar: true, oculto: true, silenciar: false, lento: false, liberar: false });
        compare(P.decidir(cfg({ lento: true, liberar: false }), hechos({ bloqueado: true })),
                { pausar: true, oculto: true, silenciar: false, lento: false, liberar: false });
        // Volver a la velocidad normal espera el retardo, como seguir tras una pausa.
        const lento = { pausar: false, oculto: false, silenciar: false, lento: true, liberar: false };
        const nada = { pausar: false, oculto: false, silenciar: false, lento: false, liberar: false };
        verify(P.suelta(lento, nada));
        verify(!P.suelta(nada, lento));
    }

    function test_foco_para_con_la_ventana_activa() {
        const activa = [ventana({ activa: true })];
        const otra = [ventana()];
        verify(!P.decidir(cfg({ ventanas: "maximizada" }), hechos({ ventanas: activa })).pausar);
        verify(P.decidir(cfg({ ventanas: "foco" }), hechos({ ventanas: activa })).pausar);
        verify(!P.decidir(cfg({ ventanas: "foco" }), hechos({ ventanas: otra })).pausar);
        verify(P.decidir(cfg({ ventanas: "foco" }), hechos({ ventanas: [ventana({ maximizada: true })] })).pausar);
        // Una activa pero excluida no cuenta.
        verify(!P.decidir(cfg({ ventanas: "foco", excluidas: "org.kde.dolphin" }),
                          hechos({ ventanas: activa })).pausar);
    }

    function test_otra_app_suena() {
        const spotify = { id: "spotify", nombre: "Spotify" };
        compare(P.decidir(cfg({ sonido: "silenciar" }), hechos({ sonando: spotify })),
                { pausar: false, oculto: false, silenciar: true, lento: false, liberar: false });
        verify(P.decidir(cfg({ sonido: "pausar" }), hechos({ sonando: spotify })).pausar);
        // Sin nada sonando, o con la regla en «nada», no hace nada.
        verify(!P.decidir(cfg({ sonido: "silenciar" }), hechos()).silenciar);
        verify(!P.decidir(cfg(), hechos({ sonando: spotify })).silenciar);
        // Excepciones por id o por nombre, con comodín.
        verify(!P.decidir(cfg({ sonido: "silenciar", sonidoExcluido: "spotify" }),
                          hechos({ sonando: spotify })).silenciar);
        verify(!P.decidir(cfg({ sonido: "silenciar", sonidoExcluido: "spot*" }),
                          hechos({ sonando: { id: "", nombre: "Spotify" } })).silenciar);
    }

    // --- Una acción por caso, como Wallpaper Engine ---------------------------------------------

    readonly property var nada: ({ pausar: false, oculto: false, silenciar: false, lento: false, liberar: false })

    function test_accion_propia_de_cada_caso() {
        const max = [ventana({ maximizada: true })];
        compare(P.decidir(cfg({ maximizada: "silenciar" }), hechos({ ventanas: max })),
                Object.assign({}, nada, { silenciar: true }));
        compare(P.decidir(cfg({ maximizada: "lento" }), hechos({ ventanas: max })),
                Object.assign({}, nada, { lento: true }));
        // La propia manda sobre el nivel antiguo.
        verify(!P.decidir(cfg({ ventanas: "maximizada", maximizada: "nada" }), hechos({ ventanas: max })).pausar);
        verify(!P.decidir(cfg({ completa: "nada" }), hechos({ ventanas: [ventana({ completa: true })] })).pausar);
        verify(P.decidir(cfg({ foco: "pausar" }), hechos({ ventanas: [ventana({ activa: true })] })).pausar);
        verify(P.decidir(cfg({ abierta: "pausar" }), hechos({ ventanas: [ventana()] })).pausar);
    }

    function test_vale_la_accion_mas_fuerte() {
        // Activa y maximizada a la vez: pausar gana a silenciar.
        const v = [ventana({ activa: true, maximizada: true })];
        compare(P.decidir(cfg({ foco: "silenciar", maximizada: "pausar" }), hechos({ ventanas: v })),
                Object.assign({}, nada, { pausar: true }));
    }

    function test_otra_pantalla_solo_con_todas() {
        const fuera = [ventana({ maximizada: true, aqui: false })];
        verify(!P.decidir(cfg({ maximizada: "pausar" }), hechos({ ventanas: fuera })).pausar);
        // Parada por otra pantalla, esta sigue viéndose: con foto.
        compare(P.decidir(cfg({ maximizada: "pausar-todas" }), hechos({ ventanas: fuera })),
                Object.assign({}, nada, { pausar: true }));
        compare(P.decidir(cfg({ completa: "pausar-todas" }), hechos({ ventanas: [ventana({ completa: true, aqui: false })] })),
                Object.assign({}, nada, { pausar: true }));
    }

    function test_liberar_suelta_la_memoria() {
        compare(P.decidir(cfg({ completa: "liberar" }), hechos({ ventanas: [ventana({ completa: true })] })),
                { pausar: true, oculto: true, silenciar: false, lento: false, liberar: true });
        compare(P.decidir(cfg({ maximizada: "liberar" }), hechos({ ventanas: [ventana({ maximizada: true })] })),
                { pausar: true, oculto: false, silenciar: false, lento: false, liberar: true });
        const libre = { pausar: true, oculto: true, silenciar: false, lento: false, liberar: true };
        verify(P.suelta(libre, nada));
        verify(!P.suelta(nada, libre));
    }

    function test_sin_camara_lenta_es_pausa() {
        const max = [ventana({ maximizada: true })];
        compare(P.decidir(cfg({ maximizada: "lento", puedeLento: false }), hechos({ ventanas: max })),
                Object.assign({}, nada, { pausar: true }));
        // Lo que tapa la pantalla entera no va lento: se para.
        compare(P.decidir(cfg({ completa: "lento" }), hechos({ ventanas: [ventana({ completa: true })] })),
                Object.assign({}, nada, { pausar: true, oculto: true }));
    }

    function test_pantalla_apagada() {
        compare(P.decidir(cfg({ apagada: "liberar" }), hechos({ apagada: true })),
                { pausar: true, oculto: true, silenciar: false, lento: false, liberar: true });
        verify(!P.decidir(cfg({ apagada: "nada" }), hechos({ apagada: true })).pausar);
        verify(!P.decidir(cfg({ apagada: "pausar" }), hechos()).pausar);
        compare(P.decidir(cfg({ bloqueo: "liberar" }), hechos({ bloqueado: true })).liberar, true);
    }

    function test_reglas_por_aplicacion() {
        const juego = ventana({ appId: "steam_app_431960", titulo: "Juego", completa: true });
        const krita = ventana({ appId: "org.kde.krita", titulo: "Lienzo", maximizada: true, activa: true });
        // Una regla cambia lo que hace esa app y las demás siguen con lo general.
        compare(P.decidir(cfg({ reglas: "steam_app_*=liberar" }), hechos({ ventanas: [juego] })).liberar, true);
        verify(!P.decidir(cfg({ maximizada: "pausar", reglas: "*krita=nada" }), hechos({ ventanas: [krita] })).pausar);
        verify(P.decidir(cfg({ maximizada: "pausar", reglas: "*krita=nada" }),
                         hechos({ ventanas: [ventana({ maximizada: true })] })).pausar);
        // Con «@cuando» solo cuenta en ese caso.
        verify(!P.decidir(cfg({ completa: "nada", reglas: "*krita@completa=pausar" }), hechos({ ventanas: [krita] })).pausar);
        verify(P.decidir(cfg({ reglas: "*krita@foco=pausar" }), hechos({ ventanas: [krita] })).pausar);
        // Separadores, mayúsculas y reglas mal escritas.
        compare(P.reglas("A=pausar; b@foco = silenciar\nmal, c@nunca=pausar, d=quizas", "").length, 2);
        compare(P.reglas("", "x, y").length, 2);
        verify(P.decidir(cfg({ reglas: "ORG.KDE.DOLPHIN=pausar" }), hechos({ ventanas: [ventana()] })).pausar);
        // Ya compiladas, valen las de `lista` y no se vuelve a leer el texto.
        verify(P.decidir(cfg({ lista: P.reglas("*=pausar", ""), reglas: "*=nada" }),
                         hechos({ ventanas: [ventana()] })).pausar);
    }
}
