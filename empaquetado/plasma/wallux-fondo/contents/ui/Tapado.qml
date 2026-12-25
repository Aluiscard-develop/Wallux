// Las ventanas de esta pantalla, en este escritorio virtual y actividad, para la pausa automática
// (pausa.js decide con ellas). Va en su archivo y se carga aparte: si falta el módulo de tareas de
// Plasma, el fondo sigue sin pausa por ventanas.
import QtQuick
import QtQuick.Window
import org.kde.taskmanager as TaskManager

Item {
    // [{ appId, titulo, completa, maximizada, minimizada, activa, aqui }]; `aqui`: en esta pantalla.
    property var ventanas: []
    // También las de las otras pantallas (alguna regla «-todas»); si no, solo las de esta.
    property bool todas: false
    onTodasChanged: revisar()
    // Aquí y no en TasksModel: fuera de un Item, `Screen` es siempre la pantalla principal.
    readonly property rect pantalla: Qt.rect(Screen.virtualX, Screen.virtualY, Screen.width, Screen.height)

    TaskManager.VirtualDesktopInfo { id: escritorios }
    TaskManager.ActivityInfo { id: actividades }

    TaskManager.TasksModel {
        id: tareas
        filterByScreen: !todas
        screenGeometry: pantalla
        filterByVirtualDesktop: true
        virtualDesktop: escritorios.currentDesktop
        filterByActivity: true
        activity: actividades.currentActivity
        groupMode: TaskManager.TasksModel.GroupDisabled

        onCountChanged: revisar()
        onDataChanged: revisar()
        Component.onCompleted: revisar()
    }

    function mismaPantalla(g) {
        return !!g && g.x === pantalla.x && g.y === pantalla.y
            && g.width === pantalla.width && g.height === pantalla.height;
    }

    function revisar() {
        const R = TaskManager.AbstractTasksModel;
        const lista = [];
        for (let i = 0; i < tareas.count; i++) {
            const fila = tareas.index(i, 0);
            // Las que aún arrancan no son ventanas todavía.
            if (tareas.data(fila, R.IsWindow) !== true)
                continue;
            lista.push({
                appId: String(tareas.data(fila, R.AppId) || ""),
                titulo: String(tareas.data(fila, Qt.DisplayRole) || ""),
                completa: tareas.data(fila, R.IsFullScreen) === true,
                maximizada: tareas.data(fila, R.IsMaximized) === true,
                minimizada: tareas.data(fila, R.IsMinimized) === true,
                activa: tareas.data(fila, R.IsActive) === true,
                aqui: !todas || mismaPantalla(tareas.data(fila, R.ScreenGeometry))
            });
        }
        // Solo avisa si algo cambió: el título de una ventana cambia a menudo.
        if (JSON.stringify(lista) !== JSON.stringify(ventanas))
            ventanas = lista;
    }
}
