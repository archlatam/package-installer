import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Ventana que muestra la instalación en vivo. Al terminar: "Listo" en verde
// y botón "Cerrar" en verde (o "Error" en rojo si falló).
ApplicationWindow {
    id: w

    property bool running: false
    property bool done: false
    property bool ok: false
    property string message: ""
    property var names: []
    property string mode: "install"   // "install" o "upgrade"

    readonly property color okColor: "#2e9e5b"
    readonly property color errColor: "#d64545"

    signal closedFinished(bool ok)

    width: 780
    height: 500
    modality: Qt.ApplicationModal
    title: running ? (mode === "upgrade" ? "Actualizando el sistema…" : "Instalando paquetes…")
                   : (mode === "upgrade" ? "Actualización" : "Instalación")

    function start(list, kind) {
        mode = kind || "install"
        names = list
        log.clear()
        message = ""
        ok = false
        done = false
        running = true
        show()
        raise()
    }
    function append(line) {
        log.append(line)
    }
    function finish(success, text) {
        ok = success
        message = text
        running = false
        done = true
    }

    onClosing: close => {
        if (running) close.accepted = false
        else closedFinished(ok)
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        RowLayout {
            spacing: 12
            BusyIndicator {
                running: w.running
                visible: w.running
                Layout.preferredWidth: 36
                Layout.preferredHeight: 36
            }
            Label {
                id: stateLabel
                font.pixelSize: 26
                font.bold: true
                text: w.running ? (w.mode === "upgrade" ? "Actualizando…" : "Instalando…") : (w.ok ? "Listo" : "Error")
                color: w.running ? w.palette.windowText : (w.ok ? w.okColor : w.errColor)
            }
            Item { Layout.fillWidth: true }
        }

        Label {
            Layout.fillWidth: true
            text: w.done ? w.message : "No cierres esta ventana hasta que termine."
            wrapMode: Text.WordWrap
            opacity: 0.8
        }
        Label {
            Layout.fillWidth: true
            text: (w.mode === "upgrade" ? "" : "Paquetes: ") + w.names.join(", ")
            elide: Text.ElideRight
            opacity: 0.6
        }

        ScrollView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            TextArea {
                id: log
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.Wrap
                font.family: "monospace"
                background: Rectangle { color: w.palette.base; border.color: w.palette.mid }
                onTextChanged: cursorPosition = length
            }
        }

        RowLayout {
            Item { Layout.fillWidth: true }
            Button {
                id: closeButton
                text: "Cerrar"
                enabled: w.done
                onClicked: w.close()
                background: Rectangle {
                    implicitWidth: 130
                    implicitHeight: 38
                    radius: 4
                    border.width: w.ok && closeButton.enabled ? 0 : 1
                    border.color: w.palette.mid
                    color: !closeButton.enabled ? w.palette.mid
                         : !w.ok ? (closeButton.down ? w.palette.dark : w.palette.button)
                         : closeButton.down ? Qt.darker(w.okColor, 1.2)
                         : closeButton.hovered ? Qt.lighter(w.okColor, 1.1) : w.okColor
                }
                contentItem: Label {
                    text: closeButton.text
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                    color: !closeButton.enabled ? w.palette.dark : (w.ok ? "white" : w.palette.buttonText)
                }
            }
        }
    }
}
