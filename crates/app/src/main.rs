mod backend;

use cxx_qt_lib::{QQmlApplicationEngine, QString, QUrl};
use cxx_qt_lib_extras::QApplication;

fn main() {
    // Estilo de Plasma si está instalado; si no, Fusion.
    if std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none() {
        let breeze = [
            "/usr/lib/qt6/qml/org/kde/desktop",
            "/usr/lib64/qt6/qml/org/kde/desktop",
            "/usr/lib/x86_64-linux-gnu/qt6/qml/org/kde/desktop",
        ]
        .iter()
        .any(|p| std::path::Path::new(p).exists());
        std::env::set_var("QT_QUICK_CONTROLS_STYLE", if breeze { "org.kde.desktop" } else { "Fusion" });
    }

    let mut app = QApplication::new();
    if let Some(app) = app.as_mut() {
        app.set_application_name(&QString::from("package-installer"));
    }
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/com/ejemplo/instalador/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
