//! Calcula qué se instalaría de verdad (con dependencias) usando `pacman -Sp`.
//! No necesita privilegios y no modifica nada.
use crate::db::Database;
use crate::human_size;
use serde::Serialize;
use std::process::{Command, Stdio};

#[derive(Serialize, Debug, PartialEq)]
pub struct PlanItem {
    pub name: String,
    pub version: String,
    pub size: u64,
    pub size_text: String,
}

#[derive(Serialize, Debug)]
pub struct Plan {
    pub items: Vec<PlanItem>,
    pub total: u64,
    pub total_text: String,
    /// `false` si pacman no pudo calcularlo y se muestran solo los elegidos.
    pub from_pacman: bool,
    pub note: Option<String>,
}

fn item(name: &str, version: &str, size: u64) -> PlanItem {
    PlanItem { name: name.into(), version: version.into(), size, size_text: human_size(size) }
}

fn finish(items: Vec<PlanItem>, from_pacman: bool, note: Option<String>) -> Plan {
    let total = items.iter().map(|i| i.size).sum();
    Plan { items, total, total_text: human_size(total), from_pacman, note }
}

fn query(names: &[String], pacman: &str) -> Result<Vec<PlanItem>, String> {
    let out = Command::new(pacman)
        .args(["-Sp", "--needed", "--noconfirm", "--print-format", "%n|%v|%s", "--"])
        .args(names)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("{pacman}: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(err.lines().next().unwrap_or("error desconocido").trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut p = line.split('|');
            let (name, version, size) = (p.next()?, p.next()?, p.next()?.trim().parse().ok()?);
            Some(item(name, version, size))
        })
        .collect())
}

pub fn plan(names: &[String], db: &Database, pacman: &str) -> Plan {
    match query(names, pacman) {
        Ok(items) => finish(items, true, None),
        Err(e) => {
            let items = names.iter().filter_map(|n| db.get(n)).map(|p| item(&p.name, &p.version, p.download_size)).collect();
            finish(items, false, Some(format!("No se pudieron calcular las dependencias ({e}). Se muestran solo los paquetes elegidos.")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fake_pacman(body: &str) -> String {
        let p = std::env::temp_dir().join(format!("fake-pacman-{}-{}", std::process::id(), body.len()));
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
    fn lee_la_salida_de_pacman() {
        let bin = fake_pacman("echo 'gtk3|3.24-1|5000000'; echo 'firefox|130-1|65000000'; echo basura");
        let p = plan(&["firefox".into()], &Database::new(), &bin);
        assert!(p.from_pacman);
        assert_eq!(p.items.len(), 2);
        assert_eq!(p.total, 70_000_000);
    }

    #[test]
    fn si_pacman_falla_usa_la_base_de_datos() {
        let bin = fake_pacman("echo 'error: algo' >&2; exit 1");
        let mut db = Database::new();
        db.insert("a".into(), crate::db::RepoPackage { name: "a".into(), version: "1-1".into(), desc: String::new(), repo: "extra".into(), download_size: 10, installed_size: 0 });
        let p = plan(&["a".into()], &db, &bin);
        assert!(!p.from_pacman);
        assert_eq!(p.items, vec![item("a", "1-1", 10)]);
        assert!(p.note.unwrap().contains("error: algo"));
    }
}
