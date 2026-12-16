//! Auxiliar que se ejecuta con privilegios (vía pkexec).
//!
//! Solo acepta nombres de paquetes y los comprueba contra las bases de datos
//! de core/extra/multilib antes de llamar a pacman. La única opción admitida
//! es `--system-upgrade` (exacta). No lee variables de entorno para decidir rutas.
use pi_core::{db, validate};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

const PACMAN: &str = "/usr/bin/pacman";

fn fail(code: u8, msg: &str) -> ExitCode {
    eprintln!("pi-helper: {msg}");
    ExitCode::from(code)
}

/// Ejecuta pacman con entorno mínimo (solo el idioma, si tiene una forma segura).
fn run_pacman(mode: &[&str], names: &[String]) -> ExitCode {
    let lang = std::env::var("LANG")
        .ok()
        .filter(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'@' | b'-')))
        .unwrap_or_else(|| "C".into());
    let mut cmd = Command::new(PACMAN);
    cmd.args(mode).args(["--noconfirm", "--noprogressbar", "--color", "never"]);
    if !names.is_empty() {
        cmd.arg("--").args(names);
    }
    let status = cmd.env_clear().env("PATH", "/usr/bin").env("LANG", lang).stdin(Stdio::null()).status();
    match status {
        Ok(s) if s.success() => {
            println!("==> Listo.");
            ExitCode::SUCCESS
        }
        Ok(s) => ExitCode::from(s.code().filter(|c| (1..=125).contains(c)).unwrap_or(1) as u8),
        Err(e) => fail(1, &format!("no se pudo ejecutar {PACMAN}: {e}")),
    }
}

fn main() -> ExitCode {
    let requested: Vec<String> = std::env::args().skip(1).collect();

    // Única opción admitida, y solo exactamente así: actualización completa.
    if requested == ["--system-upgrade"] {
        println!("==> Actualizando el sistema (pacman -Syu)");
        return run_pacman(&["-Syu"], &[]);
    }

    let database = match db::load(Path::new(db::SYNC_DIR)) {
        Ok(d) => d,
        Err(e) => return fail(2, &e),
    };
    let names = match validate::targets(&requested, &database) {
        Ok(n) => n,
        Err(e) => return fail(2, &e),
    };
    println!("==> Instalando: {}", names.join(", "));
    run_pacman(&["-S", "--needed"], &names)
}
