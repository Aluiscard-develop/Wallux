#!/usr/bin/env python3
"""Pinta transicion.frag con el avance fijo (10 %, 25 %, … 85 %) y guarda un cuadro por paso.

A diferencia de probar-transiciones.py, no depende del reloj: sirve para comparar efectos cuadro a
cuadro aunque la pantalla virtual sea lenta. Uso (en un servidor, con Xvfb):
    QSG_RHI_BACKEND=opengl xvfb-run -a python3 cuadros-fijos.py a.png b.png salida/ 9,10,11
Los números son los índices de los efectos (los de `nombres` en Transicion.qml).
"""
import pathlib
import sys

from PySide6.QtCore import QTimer, QUrl
from PySide6.QtGui import QGuiApplication
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickWindow

PASOS = [0.1, 0.25, 0.4, 0.55, 0.7, 0.85]
SHADER = pathlib.Path(__file__).resolve().parent.parent / "wallux-fondo/contents/shaders/transicion.frag.qsb"


def main():
    if len(sys.argv) < 5:
        sys.exit(__doc__)
    desde, hacia, salida = (pathlib.Path(a).resolve() for a in sys.argv[1:4])
    efectos = [int(x) for x in sys.argv[4].split(",")]
    salida.mkdir(parents=True, exist_ok=True)
    app = QGuiApplication(sys.argv[:1])
    motor = QQmlApplicationEngine()
    motor.load(QUrl.fromLocalFile(str(pathlib.Path(__file__).resolve().parent / "fijo.qml")))
    if not motor.rootObjects():
        sys.exit("no se pudo cargar fijo.qml")
    ventana = motor.rootObjects()[0]
    ventana.setProperty("desde", QUrl.fromLocalFile(str(desde)))
    ventana.setProperty("hacia", QUrl.fromLocalFile(str(hacia)))
    ventana.setProperty("shader", QUrl.fromLocalFile(str(SHADER)))
    cola = [(e, p) for e in efectos for p in PASOS]

    def siguiente():
        if not cola:
            app.quit()
            return
        efecto, paso = cola[0]
        ventana.setProperty("efecto", efecto)
        ventana.setProperty("progreso", paso)
        QTimer.singleShot(150, foto)

    def foto():
        efecto, paso = cola.pop(0)
        QQuickWindow.grabWindow(ventana).save(str(salida / f"e{efecto:02d}_{int(paso * 100):03d}.png"))
        siguiente()

    QTimer.singleShot(800, siguiente)
    app.exec()


if __name__ == "__main__":
    main()
