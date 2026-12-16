//! Puente entre la interfaz QML y el núcleo en Rust.
use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::QString;
use pi_core::{categories, db, plan as planner, updates, validate};
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(bool, running)]
        #[qproperty(bool, checking)]
        type Installer = super::InstallerRust;

        /// Categorías y paquetes (JSON).
        #[qinvokable]
        fn catalog(self: &Installer) -> QString;
        /// Qué se instalaría con las dependencias (JSON). Recibe una lista JSON de nombres.
        #[qinvokable]
        fn plan(self: &Installer, names_json: &QString) -> QString;
        /// Instala en segundo plano pidiendo la contraseña de administrador.
        #[qinvokable]
        fn install(self: Pin<&mut Installer>, names_json: &QString);

        /// Actualización completa del sistema (pacman -Syu) pidiendo la contraseña.
        #[qinvokable]
        fn upgrade(self: Pin<&mut Installer>);
        /// Busca actualizaciones pendientes en segundo plano; el resultado llega por `updates`.
        #[qinvokable]
        fn check(self: Pin<&mut Installer>);

        /// Resultado de la búsqueda de actualizaciones (JSON).
        #[qsignal]
        fn updates(self: Pin<&mut Installer>, json: QString);
        /// Una línea de salida de la instalación.
        #[qsignal]
        fn output(self: Pin<&mut Installer>, line: QString);
        #[qsignal]
        fn finished(self: Pin<&mut Installer>, ok: bool, code: i32, message: QString);
    }

    impl cxx_qt::Threading for Installer {}
}

#[derive(Default)]
pub struct InstallerRust {
    running: bool,
    checking: bool,
}

// Las variables PI_* son solo para pruebas y desarrollo.
fn env_path(var: &str, default: &str) -> PathBuf {
    std::env::var_os(var).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(default))
}

fn user_categories_file() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("package-installer/categories.toml"))
}

fn parse_names(json: &QString) -> Result<Vec<String>, String> {
    serde_json::from_str(&json.to_string()).map_err(|e| format!("Lista de paquetes no válida: {e}"))
}

/// Auxiliar con privilegios: PI_HELPER, junto al ejecutable, o instalado en el sistema.
fn helper_path() -> PathBuf {
    if let Some(p) = std::env::var_os("PI_HELPER") {
        return PathBuf::from(p);
    }
    if let Some(sibling) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("pi-helper"))) {
        if sibling.exists() {
            return sibling;
        }
    }
    PathBuf::from("/usr/lib/package-installer/pi-helper")
}

fn json_error(e: impl std::fmt::Display) -> QString {
    QString::from(&serde_json::json!({ "error": e.to_string() }).to_string())
}

/// Lee la salida del auxiliar y la envía a la interfaz línea por línea.
fn pump<R: Read + Send + 'static>(stream: R, thread: cxx_qt::CxxQtThread<qobject::Installer>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut reader = BufReader::new(stream);
        let mut buf = Vec::new();
        while reader.read_until(b'\n', &mut buf).unwrap_or(0) > 0 {
            let text = String::from_utf8_lossy(&buf).into_owned();
            buf.clear();
            // pacman puede usar '\r' para reescribir una línea.
            for part in text.split(['\n', '\r']).filter(|p| !p.trim().is_empty()) {
                let line = part.to_string();
                let _ = thread.queue(move |installer| installer.output(QString::from(&line)));
            }
        }
    })
}

fn run_helper(args: &[String], ok_msg: &str, thread: &cxx_qt::CxxQtThread<qobject::Installer>) -> (bool, i32, String) {
    let helper = helper_path();
    if !helper.exists() {
        return (
            false,
            127,
            format!(
                "No se encontró el auxiliar pi-helper en {}. Compila todo con «cargo build --release» (no solo la app) o instala con ./install.sh.",
                helper.display()
            ),
        );
    }
    let mut cmd = match std::env::var("PI_PRIVILEGE_CMD") {
        Ok(runner) if runner.is_empty() => Command::new(&helper),
        Ok(runner) => {
            let mut c = Command::new(runner);
            c.arg(&helper);
            c
        }
        Err(_) => {
            let mut c = Command::new("pkexec");
            c.arg(&helper);
            c
        }
    };
    cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (false, 127, "No se encontró pkexec o el auxiliar pi-helper. Instala polkit y revisa la instalación.".into())
        }
        Err(e) => return (false, 127, format!("No se pudo iniciar la instalación: {e}")),
    };
    let readers = [
        pump(child.stdout.take().expect("stdout"), thread.clone()),
        pump(child.stderr.take().expect("stderr"), thread.clone()),
    ];
    let status = child.wait();
    for r in readers {
        let _ = r.join();
    }
    match status.map(|s| s.code()) {
        Ok(Some(0)) => (true, 0, ok_msg.into()),
        Ok(Some(126)) => (false, 126, "Se canceló la autenticación.".into()),
        Ok(Some(127)) => (false, 127, "No se obtuvo autorización o falta el auxiliar pi-helper.".into()),
        Ok(Some(c)) => (false, c, format!("La operación falló (código {c}). Revisa el registro.")),
        Ok(None) => (false, -1, "El proceso fue interrumpido.".into()),
        Err(e) => (false, -1, e.to_string()),
    }
}

impl qobject::Installer {
    fn catalog(&self) -> QString {
        let catalog = categories::catalog(
            user_categories_file().as_deref(),
            &env_path("PI_SYNC_DIR", db::SYNC_DIR),
            &env_path("PI_LOCAL_DIR", db::LOCAL_DIR),
        );
        QString::from(&serde_json::to_string(&catalog).unwrap_or_default())
    }

    fn plan(&self, names_json: &QString) -> QString {
        let result = parse_names(names_json).and_then(|names| {
            let database = db::load(&env_path("PI_SYNC_DIR", db::SYNC_DIR))?;
            let names = validate::targets(&names, &database)?;
            Ok(planner::plan(&names, &database, "pacman"))
        });
        match result {
            Ok(plan) => QString::from(&serde_json::to_string(&plan).unwrap_or_default()),
            Err(e) => json_error(e),
        }
    }

    fn install(self: Pin<&mut Self>, names_json: &QString) {
        match parse_names(names_json) {
            Ok(n) if !n.is_empty() => self.start_job(n, "La instalación terminó correctamente."),
            Ok(_) => self.finished(false, 2, QString::from("No hay paquetes seleccionados.")),
            Err(e) => self.finished(false, 2, QString::from(&e)),
        }
    }

    fn upgrade(self: Pin<&mut Self>) {
        self.start_job(
            vec!["--system-upgrade".to_string()],
            "La actualización terminó correctamente. Si se actualizó el kernel o los controladores, reinicia el equipo.",
        );
    }

    fn check(mut self: Pin<&mut Self>) {
        if *self.checking() {
            return;
        }
        self.as_mut().set_checking(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let json = serde_json::to_string(&updates::check()).unwrap_or_default();
            let _ = thread.queue(move |mut installer| {
                installer.as_mut().set_checking(false);
                installer.updates(QString::from(&json));
            });
        });
    }

    /// Lanza el auxiliar con privilegios en segundo plano y reenvía su salida.
    fn start_job(mut self: Pin<&mut Self>, args: Vec<String>, ok_msg: &'static str) {
        if *self.running() {
            return;
        }
        self.as_mut().set_running(true);
        let thread = self.qt_thread();
        std::thread::spawn(move || {
            let (ok, code, message) = run_helper(&args, ok_msg, &thread);
            let _ = thread.queue(move |mut installer| {
                installer.as_mut().set_running(false);
                installer.finished(ok, code, QString::from(&message));
            });
        });
    }
}
