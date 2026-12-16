//! Detección de actualizaciones pendientes. No necesita privilegios.
//!
//! Usa `checkupdates` (pacman-contrib) si existe: sincroniza una copia aparte de las
//! bases de datos, así que es exacto y no toca el sistema. Si no está, usa `pacman -Qu`,
//! que solo conoce la última sincronización.
use serde::Serialize;
use std::process::{Command, Stdio};

#[derive(Serialize, Debug, PartialEq, Clone)]
pub struct Update {
    pub name: String,
    pub from: String,
    pub to: String,
}

#[derive(Serialize, Debug, Default)]
pub struct UpdateInfo {
    pub items: Vec<Update>,
    pub count: usize,
    /// Ya se hizo al menos una comprobación.
    pub checked: bool,
    /// "checkupdates" (exacta) o "pacman" (según la última sincronización).
    pub source: String,
    pub error: Option<String>,
}

/// Interpreta "nombre versión-actual -> versión-nueva".
pub fn parse_line(line: &str) -> Option<Update> {
    let mut p = line.split_whitespace();
    let (name, from, arrow, to) = (p.next()?, p.next()?, p.next()?, p.next()?);
    (arrow == "->" && !line.contains("[ignored]")).then(|| Update { name: name.into(), from: from.into(), to: to.into() })
}

fn in_path(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

pub fn check() -> UpdateInfo {
    if in_path("checkupdates") {
        run("checkupdates", &[], "checkupdates")
    } else {
        run("pacman", &["-Qu"], "pacman")
    }
}

pub fn run(program: &str, args: &[&str], source: &str) -> UpdateInfo {
    let fail = |msg: String| UpdateInfo { checked: true, source: source.into(), error: Some(msg), ..UpdateInfo::default() };
    let out = match Command::new(program).args(args).stdin(Stdio::null()).output() {
        Ok(o) => o,
        Err(e) => return fail(format!("{program}: {e}")),
    };
    let stderr = String::from_utf8_lossy(&out.stderr);
    let code = out.status.code();
    // checkupdates: 0 = hay, 2 = no hay. pacman -Qu: 0 = hay, 1 = no hay (sin error).
    let ok = code == Some(0)
        || (source == "checkupdates" && code == Some(2))
        || (source == "pacman" && code == Some(1) && stderr.trim().is_empty());
    if !ok {
        let first = stderr.lines().map(str::trim).find(|l| !l.is_empty());
        return fail(first.map(String::from).unwrap_or_else(|| format!("{program} terminó con código {code:?}")));
    }
    let items: Vec<Update> = String::from_utf8_lossy(&out.stdout).lines().filter_map(parse_line).collect();
    UpdateInfo { count: items.len(), items, checked: true, source: source.into(), error: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn script(name: &str, body: &str) -> String {
        let p = std::env::temp_dir().join(format!("fake-upd-{}-{name}", std::process::id()));
        std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        // Evita «Text file busy»: otro test puede hacer fork mientras el archivo aún está abierto.
        for _ in 0..200 {
            match std::process::Command::new(&p).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status() {
                Err(e) if e.raw_os_error() == Some(26) => std::thread::sleep(std::time::Duration::from_millis(5)),
                _ => break,
            }
        }
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn lineas() {
        let u = parse_line("linux 6.1.1-1 -> 6.1.2-1").unwrap();
        assert_eq!((u.name.as_str(), u.from.as_str(), u.to.as_str()), ("linux", "6.1.1-1", "6.1.2-1"));
        assert!(parse_line("basura").is_none());
        assert!(parse_line("a 1 -> 2 [ignored]").is_none());
    }

    #[test]
    fn checkupdates_con_y_sin_actualizaciones() {
        let hay = run(&script("hay", "echo 'a 1-1 -> 2-1'; echo 'b 1-1 -> 1-2'; exit 0"), &[], "checkupdates");
        assert_eq!((hay.count, hay.checked, hay.error.is_none()), (2, true, true));
        let nada = run(&script("nada", "exit 2"), &[], "checkupdates");
        assert_eq!((nada.count, nada.error.is_none()), (0, true));
    }

    #[test]
    fn errores() {
        let e = run(&script("err", "echo 'error: sin red' >&2; exit 1"), &[], "checkupdates");
        assert_eq!(e.error.as_deref(), Some("error: sin red"));
        assert!(run("/no/existe", &[], "pacman").error.is_some());
        // pacman -Qu sin actualizaciones sale con 1 y sin mensaje: no es un error
        let q = run(&script("qu", "exit 1"), &[], "pacman");
        assert!(q.error.is_none() && q.count == 0);
        let q2 = run(&script("qu2", "echo 'error: db' >&2; exit 1"), &[], "pacman");
        assert!(q2.error.is_some());
    }
}
