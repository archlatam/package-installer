//! Lectura directa de las bases de datos de pacman (sin libalpm).
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek};
use std::path::Path;
use std::time::SystemTime;

pub const SYNC_DIR: &str = "/var/lib/pacman/sync";
pub const LOCAL_DIR: &str = "/var/lib/pacman/local";
/// Repositorios oficiales de Arch, en orden de prioridad.
/// (CachyOS añade los suyos, que aquí se ignoran a propósito.)
pub const OFFICIAL_REPOS: [&str; 3] = ["core", "extra", "multilib"];

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct RepoPackage {
    pub name: String,
    pub version: String,
    pub desc: String,
    pub repo: String,
    pub download_size: u64,
    pub installed_size: u64,
}

pub type Database = HashMap<String, RepoPackage>;

fn open(path: &Path) -> io::Result<Box<dyn Read>> {
    let mut file = File::open(path)?;
    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)?;
    file.rewind()?;
    match magic {
        [0x1f, 0x8b, ..] => Ok(Box::new(flate2::read::GzDecoder::new(file))),
        [0x28, 0xb5, 0x2f, 0xfd] => Ok(Box::new(zstd::Decoder::new(file)?)),
        _ => Err(io::Error::new(io::ErrorKind::InvalidData, "formato de base de datos no reconocido")),
    }
}

/// Interpreta el archivo `desc` de un paquete (secciones `%CLAVE%`).
pub fn parse_desc(text: &str, repo: &str) -> Option<RepoPackage> {
    let mut fields: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut key: Option<&str> = None;
    for line in text.lines() {
        let line = line.trim_end();
        if line.len() > 2 && line.starts_with('%') && line.ends_with('%') {
            let k = &line[1..line.len() - 1];
            fields.entry(k).or_default();
            key = Some(k);
        } else if line.is_empty() {
            key = None;
        } else if let Some(k) = key {
            fields.get_mut(k)?.push(line);
        }
    }
    let first = |k: &str| fields.get(k).and_then(|v| v.first()).copied();
    let number = |k: &str| first(k).and_then(|v| v.parse().ok()).unwrap_or(0);
    Some(RepoPackage {
        name: first("NAME")?.to_string(),
        version: first("VERSION")?.to_string(),
        desc: fields.get("DESC").map(|v| v.join(" ")).unwrap_or_default(),
        repo: repo.to_string(),
        download_size: number("CSIZE"),
        installed_size: number("ISIZE"),
    })
}

fn read_repo(path: &Path, repo: &str, db: &mut Database) -> io::Result<()> {
    let mut archive = tar::Archive::new(open(path)?);
    for entry in archive.entries()? {
        let mut entry = entry?;
        if entry.path()?.file_name().is_none_or(|n| n != "desc") {
            continue;
        }
        let mut text = String::new();
        entry.read_to_string(&mut text)?;
        if let Some(pkg) = parse_desc(&text, repo) {
            // Si un paquete está en dos repos gana el primero, como en pacman.
            db.entry(pkg.name.clone()).or_insert(pkg);
        }
    }
    Ok(())
}

pub fn load(sync_dir: &Path) -> Result<Database, String> {
    let mut db = Database::new();
    let mut found = false;
    for repo in OFFICIAL_REPOS {
        let path = sync_dir.join(format!("{repo}.db"));
        if !path.exists() {
            continue;
        }
        read_repo(&path, repo, &mut db).map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
        found = true;
    }
    if found {
        Ok(db)
    } else {
        Err(format!("No hay bases de datos de core ni extra en {}", sync_dir.display()))
    }
}

/// Nombres de los paquetes instalados (directorios `nombre-versión-rel`).
pub fn installed(local_dir: &Path) -> HashSet<String> {
    let Ok(read) = fs::read_dir(local_dir) else { return HashSet::new() };
    read.flatten()
        .filter(|e| e.path().is_dir())
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let mut parts = name.rsplitn(3, '-');
            let (_rel, _ver, pkg) = (parts.next()?, parts.next()?, parts.next()?);
            Some(pkg.to_string())
        })
        .collect()
}

/// Días desde la modificación más reciente de las bases de datos oficiales.
/// Es una estimación: pacman fija la fecha del archivo a la del servidor.
pub fn age_days(sync_dir: &Path) -> Option<u64> {
    let newest = OFFICIAL_REPOS
        .iter()
        .filter_map(|r| fs::metadata(sync_dir.join(format!("{r}.db"))).ok()?.modified().ok())
        .max()?;
    Some(SystemTime::now().duration_since(newest).ok()?.as_secs() / 86_400)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const DESC: &str = "%NAME%\nfirefox\n\n%VERSION%\n130.0-1\n\n%DESC%\nStandalone web browser\nfrom mozilla.org\n\n%CSIZE%\n65000000\n\n%ISIZE%\n260000000\n\n%DEPENDS%\ngtk3\n";

    #[test]
    fn interpreta_desc() {
        let p = parse_desc(DESC, "extra").unwrap();
        assert_eq!((p.name.as_str(), p.version.as_str()), ("firefox", "130.0-1"));
        assert_eq!(p.desc, "Standalone web browser from mozilla.org");
        assert_eq!((p.download_size, p.installed_size), (65_000_000, 260_000_000));
        assert!(parse_desc("%DESC%\nsin nombre\n", "x").is_none());
    }

    fn write_db(dir: &Path, repo: &str, pkgs: &[(&str, &str)], zstd_format: bool) {
        let mut tar_bytes = Vec::new();
        {
            let mut b = tar::Builder::new(&mut tar_bytes);
            for (name, version) in pkgs {
                let desc = format!("%NAME%\n{name}\n\n%VERSION%\n{version}\n\n%DESC%\nprueba {name}\n");
                let mut h = tar::Header::new_gnu();
                h.set_size(desc.len() as u64);
                h.set_mode(0o644);
                h.set_cksum();
                b.append_data(&mut h, format!("{name}-{version}/desc"), desc.as_bytes()).unwrap();
            }
            b.finish().unwrap();
        }
        let mut f = File::create(dir.join(format!("{repo}.db"))).unwrap();
        if zstd_format {
            f.write_all(&zstd::encode_all(&tar_bytes[..], 3).unwrap()).unwrap();
        } else {
            let mut e = flate2::write::GzEncoder::new(f, flate2::Compression::fast());
            e.write_all(&tar_bytes).unwrap();
            e.finish().unwrap();
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pi-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lee_gzip_y_zstd_con_prioridad() {
        let d = temp("db");
        write_db(&d, "core", &[("bash", "5.2-1"), ("dup", "1-1")], false);
        write_db(&d, "extra", &[("firefox", "130-1"), ("dup", "2-1")], true);
        write_db(&d, "cachyos", &[("solo-cachy", "1-1")], false);
        let db = load(&d).unwrap();
        assert_eq!(db["bash"].repo, "core");
        assert_eq!(db["firefox"].repo, "extra");
        assert_eq!(db["dup"].repo, "core");
        assert!(!db.contains_key("solo-cachy"));
        assert!(age_days(&d).unwrap() < 1);
        assert!(load(&temp("vacio")).is_err());
    }

    #[test]
    fn paquetes_instalados() {
        let d = temp("local");
        for dir in ["firefox-130.0-1", "lib-foo-bar-2.0-3", "otro-1-1"] {
            fs::create_dir(d.join(dir)).unwrap();
        }
        fs::write(d.join("ALPM_DB_VERSION"), "9").unwrap();
        let i = installed(&d);
        assert!(i.contains("firefox") && i.contains("lib-foo-bar") && i.contains("otro"));
        assert_eq!(i.len(), 3);
    }
}
