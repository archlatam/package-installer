//! Validación de lo que se pide instalar. La usa el auxiliar con privilegios,
//! así que es estricta: solo nombres que existen en los repos oficiales.
use crate::db::Database;

pub const MAX_TARGETS: usize = 60;

pub fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 100
        && !s.starts_with(['-', '.'])
        && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'@' | b'.' | b'_' | b'+' | b'-'))
}

pub fn targets(names: &[String], db: &Database) -> Result<Vec<String>, String> {
    if names.is_empty() {
        return Err("No hay paquetes seleccionados.".into());
    }
    let mut out: Vec<String> = Vec::new();
    for name in names {
        if !valid_name(name) {
            return Err(format!("Nombre de paquete no válido: {name:?}"));
        }
        if !db.contains_key(name) {
            return Err(format!("El paquete {name} no está en core, extra ni multilib."));
        }
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    if out.len() > MAX_TARGETS {
        return Err(format!("Demasiados paquetes a la vez (máximo {MAX_TARGETS})."));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::RepoPackage;

    fn db() -> Database {
        let p = |n: &str| RepoPackage { name: n.into(), version: "1-1".into(), desc: String::new(), repo: "extra".into(), download_size: 0, installed_size: 0 };
        [p("firefox"), p("gtk+2"), p("a")].into_iter().map(|x| (x.name.clone(), x)).collect()
    }

    #[test]
    fn nombres() {
        for ok in ["firefox", "gtk+2", "python-pip", "lib32-foo", "a_b.c@d"] {
            assert!(valid_name(ok), "{ok}");
        }
        for bad in ["", "-S", "--root=/x", ".oculto", "a b", "a;b", "A", "a/b", "$(x)", "ñu"] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    #[test]
    fn objetivos() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(targets(&v(&["firefox", "firefox", "a"]), &db()).unwrap(), v(&["firefox", "a"]));
        assert!(targets(&[], &db()).is_err());
        assert!(targets(&v(&["noexiste"]), &db()).is_err());
        assert!(targets(&v(&["--noconfirm"]), &db()).is_err());
        assert!(targets(&v(&["firefox", "-Rdd"]), &db()).is_err());
    }
}
