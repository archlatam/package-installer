use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("com.ejemplo.instalador").qml_files(["qml/Main.qml", "qml/ProgressWindow.qml"]),
    )
    .files(["src/backend.rs"])
    .build();
}
