// Pruebas de pantalla.js: /usr/lib/qt6/bin/qmltestrunner -platform offscreen -input prueba/tst_pantalla.qml
import QtQuick
import QtTest
import "../wallux-fondo/contents/ui/pantalla.js" as P

TestCase {
    name: "Pantalla"

    readonly property var lista: [
        { numero: 0, nombre: "DP-1", x: 0, y: 0, ancho: 1920, alto: 1080, fuente: "a" },
        { numero: 1, nombre: "DP-2", x: 1920, y: 0, ancho: 1080, alto: 1920, fuente: "b" }
    ]

    function test_por_nombre() {
        compare(P.elegir(lista, { nombre: "DP-2", x: 0, y: 0, ancho: 1920, alto: 1080 }).fuente, "b");
    }

    function test_sin_nombre_por_posicion_y_tamano() {
        compare(P.elegir(lista, { nombre: "DP-0", x: 1920, y: 0, ancho: 1080, alto: 1920 }).fuente, "b");
    }

    function test_la_vertical_por_su_tamano() {
        compare(P.elegir(lista, { nombre: "", x: 0, y: 0, ancho: 1080, alto: 1920 }).fuente, "b");
    }

    function test_por_posicion_si_cambio_el_tamano() {
        compare(P.elegir(lista, { nombre: "X", x: 1920, y: 0, ancho: 2560, alto: 1440 }).fuente, "b");
    }

    function test_si_nada_casa_la_primera() {
        compare(P.elegir(lista, { nombre: "X", x: 9, y: 9, ancho: 1, alto: 1 }).fuente, "a");
    }

    function test_sin_lista_nada() {
        compare(P.elegir([], { nombre: "DP-1" }), null);
        compare(P.elegir(P.leer(""), { nombre: "DP-1" }), null);
        compare(P.leer("{roto").length, 0);
        compare(P.leer('[{"nombre":"DP-1"}]')[0].nombre, "DP-1");
    }
}
