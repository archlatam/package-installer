import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import com.ejemplo.instalador

ApplicationWindow {
    id: win
    width: 1120
    height: 700
    visible: true
    title: "Instalador de paquetes"

    readonly property color okColor: "#2e9e5b"
    readonly property color warnColor: "#c98a00"
    readonly property color errColor: "#d64545"

    // Datos
    property var cats: []
    property var meta: ({})
    property var updates: ({ items: [], count: 0, checked: false })
    property int section: 1
    property var selected: ({})
    property int selectedCount: Object.keys(selected).length
    property var focusedPkg: null
    property var plan: ({ items: [] })
    readonly property var emptyPkg: ({ name: "", desc: "", desc_en: "", version: "", repo: "", download_text: "", installed_size_text: "", installed: false })
    readonly property var fp: focusedPkg ? focusedPkg : emptyPkg
    // Actualizaciones pendientes (0 si todavía no se sabe o hubo error)
    readonly property int pending: (updates.checked && !updates.error) ? updates.count : 0

    // Barra lateral: sistema, categorías de Arch y secciones futuras (sin acción todavía).
    readonly property var nav: {
        const items = [{ kind: "update", group: "Sistema", name: "Actualizar sistema", badge: win.pending, description: "", packages: [] }]
        for (const c of cats)
            items.push({ kind: "cat", group: "Repositorios de Arch", name: c.name, badge: 0, description: c.description, packages: c.packages })
        items.push({ kind: "future", group: "Próximamente", name: "Flatpak", badge: 0, description: "Aplicaciones Flatpak (Flathub).", packages: [] })
        items.push({ kind: "future", group: "Próximamente", name: "AUR", badge: 0, description: "Paquetes del repositorio de usuarios de Arch (AUR).", packages: [] })
        return items
    }
    readonly property var current: nav[Math.min(section, nav.length - 1)]
    readonly property bool searching: search.text.trim() !== ""
    readonly property bool showingPackages: searching || current.kind === "cat"
    readonly property var shown: {
        const q = search.text.trim().toLowerCase()
        if (q === "") return current.kind === "cat" ? current.packages : []
        const seen = {}
        const out = []
        for (const c of cats)
            for (const p of c.packages)
                if (!seen[p.name] && (p.name.includes(q) || p.desc.toLowerCase().includes(q) || p.desc_en.toLowerCase().includes(q))) {
                    seen[p.name] = true
                    out.push(p)
                }
        return out
    }

    function goTo(index) {
        search.clear()
        section = index
    }
    function reload() {
        const r = JSON.parse(installer.catalog())
        meta = r
        cats = r.categories || []
        if (section >= nav.length) section = 1
        focusedPkg = null
    }
    function toggle(name) {
        const s = Object.assign({}, selected)
        if (s[name]) delete s[name]
        else s[name] = true
        selected = s
    }
    function askInstall() {
        const r = JSON.parse(installer.plan(JSON.stringify(Object.keys(selected))))
        plan = r.items ? r : { items: [], error: r.error }
        confirm.open()
        confirm.standardButton(Dialog.Ok).enabled = !r.error && (r.items.length > 0 || !r.from_pacman)
    }
    function startInstall() {
        const names = Object.keys(selected)
        progress.start(names, "install")
        installer.install(JSON.stringify(names))
    }
    function startUpgrade() {
        progress.start(["Actualización completa del sistema"], "upgrade")
        installer.upgrade()
    }

    Component.onCompleted: {
        reload()
        installer.check()
    }

    // Busca actualizaciones cada 30 minutos mientras la app esté abierta.
    Timer {
        interval: 1800000
        running: true
        repeat: true
        onTriggered: if (!installer.running && !installer.checking) installer.check()
    }

    Installer {
        id: installer
        onOutput: line => progress.append(line)
        onFinished: (ok, code, message) => progress.finish(ok, message)
        onUpdates: json => win.updates = JSON.parse(json)
    }

    ProgressWindow {
        id: progress
        transientParent: win
        onClosedFinished: ok => {
            if (ok && mode === "install") win.selected = ({})
            win.reload()
            installer.check()
        }
    }

    header: ToolBar {
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 8
            Label { text: "Instalador de paquetes"; font.bold: true; font.pixelSize: 16 }
            Item { Layout.fillWidth: true }
            TextField {
                id: search
                placeholderText: "Buscar en todas las categorías…"
                Layout.preferredWidth: 300
            }
            ToolButton {
                text: "Recargar"
                icon.name: "view-refresh"
                display: AbstractButton.TextBesideIcon
                enabled: !installer.running
                onClicked: { win.reload(); if (!installer.checking) installer.check() }
            }
        }
    }

    footer: ToolBar {
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 6
            anchors.rightMargin: 8
            // Estado de las actualizaciones: siempre visible, lleva a la sección al pulsar.
            ToolButton {
                id: updateStatus
                onClicked: win.goTo(0)
                contentItem: Label {
                    text: installer.checking && !win.updates.checked ? "Buscando actualizaciones…"
                        : win.updates.error ? "No se pudo comprobar las actualizaciones"
                        : !win.updates.checked ? ""
                        : win.pending === 0 ? "Sistema al día"
                        : win.pending + (win.pending === 1 ? " actualización pendiente" : " actualizaciones pendientes")
                    color: win.updates.error ? win.errColor
                         : win.pending > 0 ? win.warnColor
                         : win.updates.checked ? win.okColor : win.palette.windowText
                    font.bold: win.pending > 0
                }
            }
            Item { Layout.fillWidth: true }
            Label { text: win.selectedCount === 0 ? "Nada seleccionado" : win.selectedCount + " seleccionado(s)" }
            Button {
                text: "Limpiar selección"
                enabled: win.selectedCount > 0
                onClicked: win.selected = ({})
            }
            Button {
                text: "Instalar"
                highlighted: true
                enabled: win.selectedCount > 0 && !installer.running
                onClicked: win.askInstall()
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Avisos
        Rectangle {
            Layout.fillWidth: true
            visible: !!meta.error
            color: win.errColor
            implicitHeight: errText.implicitHeight + 16
            Label {
                id: errText
                anchors.fill: parent
                anchors.margins: 8
                color: "white"
                wrapMode: Text.WordWrap
                text: (meta.error || "") + " — Actualiza el sistema para descargar las bases de datos."
            }
        }
        Rectangle {
            Layout.fillWidth: true
            visible: !!meta.warning
            color: win.warnColor
            implicitHeight: warnText.implicitHeight + 16
            Label { id: warnText; anchors.fill: parent; anchors.margins: 8; color: "white"; wrapMode: Text.WordWrap; text: meta.warning || "" }
        }
        Rectangle {
            Layout.fillWidth: true
            visible: win.pending > 0 && (win.showingPackages)
            color: win.warnColor
            implicitHeight: 40
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 8
                Label {
                    Layout.fillWidth: true
                    color: "white"
                    elide: Text.ElideRight
                    text: "Hay " + win.pending + (win.pending === 1 ? " actualización pendiente" : " actualizaciones pendientes") + ". Conviene actualizar el sistema antes de instalar paquetes nuevos."
                }
                Button { text: "Ver actualizaciones"; onClicked: win.goTo(0) }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Barra lateral
            ListView {
                id: navList
                Layout.preferredWidth: 220
                Layout.fillHeight: true
                clip: true
                model: win.nav
                delegate: Column {
                    id: navItem
                    required property var modelData
                    required property int index
                    width: ListView.view.width
                    Label {
                        // Encabezado de grupo: se dibuja en el propio elemento para no
                        // depender de section.delegate, que reutiliza mal el texto.
                        visible: navItem.index === 0 || win.nav[navItem.index - 1].group !== navItem.modelData.group
                        text: navItem.modelData.group
                        font.bold: true
                        opacity: 0.6
                        leftPadding: 12
                        topPadding: 10
                        bottomPadding: 4
                    }
                    ItemDelegate {
                        id: navButton
                        width: parent.width
                        highlighted: !win.searching && navItem.index === win.section
                        opacity: navItem.modelData.kind === "future" ? 0.6 : 1
                        onClicked: win.goTo(navItem.index)
                        contentItem: RowLayout {
                            spacing: 8
                            Label {
                                Layout.fillWidth: true
                                elide: Text.ElideRight
                                text: navItem.modelData.name
                                font.bold: navItem.modelData.kind === "update" && navItem.modelData.badge > 0
                                color: navButton.highlighted ? navButton.palette.highlightedText : navButton.palette.text
                            }
                            Rectangle {
                                visible: navItem.modelData.badge > 0
                                color: win.warnColor
                                radius: height / 2
                                implicitHeight: 20
                                implicitWidth: Math.max(20, badgeText.implicitWidth + 12)
                                Label {
                                    id: badgeText
                                    anchors.centerIn: parent
                                    text: navItem.modelData.badge
                                    color: "white"
                                    font.bold: true
                                    font.pixelSize: 12
                                }
                            }
                        }
                    }
                }
            }
            Rectangle { Layout.fillHeight: true; implicitWidth: 1; color: win.palette.mid }

            // Zona central
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Lista de paquetes
                ListView {
                    id: pkgList
                    anchors.fill: parent
                    clip: true
                    visible: win.showingPackages
                    model: win.shown
                    header: Label {
                        width: ListView.view.width
                        padding: 12
                        wrapMode: Text.WordWrap
                        opacity: 0.7
                        text: win.searching ? win.shown.length + " resultado(s)" : win.current.description
                    }
                    delegate: ItemDelegate {
                        id: row
                        required property var modelData
                        width: ListView.view.width
                        highlighted: win.focusedPkg !== null && win.focusedPkg.name === modelData.name
                        onClicked: win.focusedPkg = modelData
                        contentItem: RowLayout {
                            spacing: 10
                            CheckBox {
                                enabled: !row.modelData.installed
                                checked: row.modelData.installed || !!win.selected[row.modelData.name]
                                onToggled: win.toggle(row.modelData.name)
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 0
                                Label { text: row.modelData.name; font.bold: true; elide: Text.ElideRight; Layout.fillWidth: true }
                                Label { text: row.modelData.desc; elide: Text.ElideRight; opacity: 0.7; Layout.fillWidth: true }
                            }
                            Label {
                                visible: row.modelData.installed
                                text: "Instalado"
                                color: win.okColor
                                font.bold: true
                            }
                            Label { text: row.modelData.download_text; opacity: 0.6; Layout.preferredWidth: 70; horizontalAlignment: Text.AlignRight }
                        }
                    }
                }

                // Sección «Actualizar sistema»
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 20
                    spacing: 12
                    visible: !win.searching && win.current.kind === "update"

                    RowLayout {
                        spacing: 12
                        BusyIndicator {
                            running: installer.checking
                            visible: installer.checking
                            Layout.preferredWidth: 32
                            Layout.preferredHeight: 32
                        }
                        Label {
                            font.pixelSize: 24
                            font.bold: true
                            text: installer.checking && !win.updates.checked ? "Buscando actualizaciones…"
                                : win.updates.error ? "No se pudo comprobar"
                                : win.pending === 0 ? "El sistema está al día"
                                : win.pending + (win.pending === 1 ? " actualización pendiente" : " actualizaciones pendientes")
                            color: win.updates.error ? win.errColor
                                 : (win.updates.checked && win.pending === 0) ? win.okColor : win.palette.windowText
                        }
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: !!win.updates.error
                        text: win.updates.error || ""
                        wrapMode: Text.WordWrap
                        color: win.errColor
                    }
                    Label {
                        Layout.fillWidth: true
                        visible: win.updates.checked && win.updates.source === "pacman" && !win.updates.error
                        text: "Comprobación aproximada: solo conoce la última sincronización de pacman. Instala pacman-contrib para una detección exacta (checkupdates)."
                        wrapMode: Text.WordWrap
                        color: win.warnColor
                    }
                    ListView {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        model: win.updates.items
                        delegate: RowLayout {
                            required property var modelData
                            width: ListView.view.width
                            spacing: 10
                            Label { text: modelData.name; font.bold: true; Layout.fillWidth: true; elide: Text.ElideRight }
                            Label { text: modelData.from; opacity: 0.6 }
                            Label { text: "→"; opacity: 0.6 }
                            Label { text: modelData.to }
                        }
                    }
                    RowLayout {
                        Button {
                            text: "Buscar de nuevo"
                            enabled: !installer.checking && !installer.running
                            onClicked: installer.check()
                        }
                        Item { Layout.fillWidth: true }
                        Button {
                            text: "Actualizar sistema"
                            highlighted: true
                            enabled: win.pending > 0 && !installer.running
                            onClicked: upgradeConfirm.open()
                        }
                    }
                }

                // Secciones sin acción todavía (Flatpak, AUR)
                ColumnLayout {
                    anchors.centerIn: parent
                    width: parent.width - 80
                    visible: !win.searching && win.current.kind === "future"
                    spacing: 10
                    Label { Layout.alignment: Qt.AlignHCenter; text: win.current.name; font.pixelSize: 26; font.bold: true }
                    Label { Layout.alignment: Qt.AlignHCenter; text: "Próximamente"; font.pixelSize: 16; color: win.warnColor }
                    Label {
                        Layout.fillWidth: true
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                        opacity: 0.7
                        text: win.current.description + " Esta sección todavía no tiene acciones."
                    }
                }
            }
            Rectangle { Layout.fillHeight: true; implicitWidth: 1; color: win.palette.mid; visible: detail.visible }

            // Detalle del paquete
            Pane {
                id: detail
                Layout.preferredWidth: 330
                Layout.fillHeight: true
                visible: win.showingPackages
                ColumnLayout {
                    anchors.fill: parent
                    spacing: 10
                    Label {
                        Layout.fillWidth: true
                        visible: win.focusedPkg === null
                        text: "Elige un paquete de la lista para ver su descripción."
                        wrapMode: Text.WordWrap
                        opacity: 0.6
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        visible: win.focusedPkg !== null
                        spacing: 10
                        Label { text: win.fp.name; font.pixelSize: 24; font.bold: true; Layout.fillWidth: true; elide: Text.ElideRight }
                        Label { text: win.fp.desc; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        Label {
                            visible: win.fp.desc_en !== "" && win.fp.desc_en !== win.fp.desc
                            text: "Descripción del repositorio: " + win.fp.desc_en
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                            font.italic: true
                            opacity: 0.6
                        }
                        GridLayout {
                            columns: 2
                            columnSpacing: 12
                            rowSpacing: 4
                            Label { text: "Versión"; opacity: 0.6 }
                            Label { text: win.fp.version }
                            Label { text: "Repositorio"; opacity: 0.6 }
                            Label { text: win.fp.repo }
                            Label { text: "Descarga"; opacity: 0.6 }
                            Label { text: win.fp.download_text }
                            Label { text: "Ocupa instalado"; opacity: 0.6 }
                            Label { text: win.fp.installed_size_text }
                            Label { text: "Estado"; opacity: 0.6 }
                            Label { text: win.fp.installed ? "Instalado" : "No instalado"; color: win.fp.installed ? win.okColor : win.palette.windowText }
                        }
                        Button {
                            visible: !win.fp.installed
                            text: win.selected[win.fp.name] ? "Quitar de la selección" : "Añadir a la selección"
                            onClicked: win.toggle(win.fp.name)
                        }
                    }
                    Item { Layout.fillHeight: true }
                }
            }
        }
    }

    // Confirmación de instalación: qué se instalará y cuánto se descarga
    Dialog {
        id: confirm
        title: "Confirmar instalación"
        modal: true
        anchors.centerIn: parent
        width: 560
        height: Math.min(win.height - 60, 230 + (win.plan.items ? win.plan.items.length : 0) * 24)
        standardButtons: Dialog.Ok | Dialog.Cancel
        Component.onCompleted: {
            standardButton(Dialog.Ok).text = "Aceptar"
            standardButton(Dialog.Cancel).text = "Cancelar"
        }
        onAccepted: win.startInstall()

        contentItem: ColumnLayout {
            spacing: 8
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: win.plan.error ? win.errColor : win.palette.windowText
                font.bold: true
                text: win.plan.error ? win.plan.error
                    : win.plan.items.length === 0 ? "Todo lo seleccionado ya está instalado."
                    : "Se instalarán " + win.plan.items.length + " paquete(s) — descarga de " + win.plan.total_text + ":"
            }
            ListView {
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                model: win.plan.items
                delegate: RowLayout {
                    required property var modelData
                    width: ListView.view.width
                    Label { text: modelData.name; font.bold: Object.keys(win.selected).indexOf(modelData.name) >= 0; Layout.fillWidth: true; elide: Text.ElideRight }
                    Label { text: modelData.version; opacity: 0.6 }
                    Label { text: modelData.size_text; opacity: 0.6; Layout.preferredWidth: 80; horizontalAlignment: Text.AlignRight }
                }
            }
            Label {
                Layout.fillWidth: true
                visible: !!win.plan.note
                text: win.plan.note || ""
                wrapMode: Text.WordWrap
                color: win.warnColor
            }
            Label {
                Layout.fillWidth: true
                visible: win.pending > 0
                text: "Hay " + win.pending + " actualizaciones pendientes: conviene actualizar el sistema antes de instalar paquetes nuevos."
                wrapMode: Text.WordWrap
                color: win.warnColor
            }
            Label {
                Layout.fillWidth: true
                text: "Al aceptar se te pedirá la contraseña de administrador."
                wrapMode: Text.WordWrap
                opacity: 0.7
            }
        }
    }

    // Confirmación de actualización completa
    Dialog {
        id: upgradeConfirm
        title: "Actualizar el sistema"
        modal: true
        anchors.centerIn: parent
        width: 520
        standardButtons: Dialog.Ok | Dialog.Cancel
        Component.onCompleted: {
            standardButton(Dialog.Ok).text = "Aceptar"
            standardButton(Dialog.Cancel).text = "Cancelar"
        }
        onAccepted: win.startUpgrade()

        contentItem: ColumnLayout {
            spacing: 10
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                font.bold: true
                text: "Se actualizarán " + win.pending + (win.pending === 1 ? " paquete" : " paquetes") + " (pacman -Syu)."
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                color: win.warnColor
                text: "Antes de actualizar conviene leer las noticias de Arch Linux (archlinux.org/news): a veces una actualización pide pasos manuales."
            }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                opacity: 0.7
                text: "Al aceptar se te pedirá la contraseña de administrador. No apagues el equipo mientras se actualiza."
            }
        }
    }
}
