//! Categorías de paquetes: una lista incluida y, opcionalmente, otra del usuario
//! en ~/.config/package-installer/categories.toml (la reemplaza por completo).
use crate::db::Database;
use crate::validate::valid_name;
use crate::{human_size, Catalog};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;

pub const DEFAULT_TOML: &str = include_str!("../data/categories.toml");

#[derive(Deserialize)]
struct RawFile {
    category: Vec<RawCategory>,
}

#[derive(Deserialize)]
struct RawCategory {
    id: String,
    name: String,
    #[serde(default)]
    icon: String,
    #[serde(default)]
    description: String,
    packages: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub desc_es: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub packages: Vec<Entry>,
}

#[derive(Serialize, Debug)]
pub struct PackageView {
    pub name: String,
    pub version: String,
    /// Descripción en español si la lista la trae; si no, la del repositorio.
    pub desc: String,
    pub desc_en: String,
    pub repo: String,
    pub download: u64,
    pub download_text: String,
    pub installed_size_text: String,
    pub installed: bool,
}

#[derive(Serialize, Debug)]
pub struct CategoryView {
    pub id: String,
    pub name: String,
    pub icon: String,
    pub description: String,
    pub packages: Vec<PackageView>,
}

/// Cada paquete se escribe como "nombre | descripción en español".
fn parse_entry(line: &str) -> Entry {
    match line.split_once('|') {
        Some((name, desc)) => Entry {
            name: name.trim().to_string(),
            desc_es: Some(desc.trim().to_string()).filter(|d| !d.is_empty()),
        },
        None => Entry { name: line.trim().to_string(), desc_es: None },
    }
}

pub fn parse(text: &str) -> Result<Vec<Category>, String> {
    let raw: RawFile = toml::from_str(text).map_err(|e| e.to_string())?;
    Ok(raw
        .category
        .into_iter()
        .map(|c| Category {
            id: c.id,
            name: c.name,
            icon: c.icon,
            description: c.description,
            packages: c.packages.iter().map(|l| parse_entry(l)).filter(|e| valid_name(&e.name)).collect(),
        })
        .collect())
}

fn builtin() -> Vec<Category> {
    parse(DEFAULT_TOML).expect("la lista de categorías incluida es válida")
}

/// Devuelve las categorías y, si el archivo del usuario falló, un aviso.
pub fn load(user_file: Option<&Path>) -> (Vec<Category>, Option<String>) {
    let Some(path) = user_file.filter(|p| p.exists()) else { return (builtin(), None) };
    match std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| parse(&t)) {
        Ok(cats) => (cats, None),
        Err(e) => (builtin(), Some(format!("No se pudo usar {}: {e}. Se usa la lista incluida.", path.display()))),
    }
}

/// Cruza las categorías con los repositorios: solo se muestra lo que existe.
pub fn build(cats: &[Category], db: &Database, installed: &HashSet<String>) -> (Vec<CategoryView>, Vec<String>) {
    let mut missing: Vec<String> = Vec::new();
    let mut views = Vec::new();
    for c in cats {
        let mut packages = Vec::new();
        for e in &c.packages {
            match db.get(&e.name) {
                Some(p) => packages.push(PackageView {
                    name: p.name.clone(),
                    version: p.version.clone(),
                    desc: e.desc_es.clone().unwrap_or_else(|| p.desc.clone()),
                    desc_en: p.desc.clone(),
                    repo: p.repo.clone(),
                    download: p.download_size,
                    download_text: human_size(p.download_size),
                    installed_size_text: human_size(p.installed_size),
                    installed: installed.contains(&p.name),
                }),
                None if !missing.contains(&e.name) => missing.push(e.name.clone()),
                None => {}
            }
        }
        if !packages.is_empty() {
            views.push(CategoryView { id: c.id.clone(), name: c.name.clone(), icon: c.icon.clone(), description: c.description.clone(), packages });
        }
    }
    (views, missing)
}

pub fn catalog(user_file: Option<&Path>, sync_dir: &Path, local_dir: &Path) -> Catalog {
    let (cats, warning) = load(user_file);
    match crate::db::load(sync_dir) {
        Ok(db) => {
            let installed = crate::db::installed(local_dir);
            let (categories, missing) = build(&cats, &db, &installed);
            Catalog { categories, missing, db_age_days: crate::db::age_days(sync_dir), warning, error: None }
        }
        Err(e) => Catalog { warning, error: Some(e), ..Catalog::default() },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::RepoPackage;

    #[test]
    fn la_lista_incluida_es_valida() {
        let cats = parse(DEFAULT_TOML).unwrap();
        assert!(cats.len() >= 8);
        let mut ids = HashSet::new();
        for c in &cats {
            assert!(ids.insert(c.id.clone()), "id repetido: {}", c.id);
            assert!(c.packages.len() >= 4, "{} tiene pocos paquetes", c.id);
            let mut names = HashSet::new();
            for e in &c.packages {
                assert!(names.insert(e.name.clone()), "{} repetido en {}", e.name, c.id);
                assert!(e.desc_es.is_some(), "{} sin descripción en español", e.name);
            }
        }
    }

    #[test]
    fn solo_muestra_lo_que_existe() {
        let cats = parse("[[category]]\nid='a'\nname='A'\nicon='x'\npackages=['uno | Uno','dos','Roto | x','tres | Tres']\n").unwrap();
        assert_eq!(cats[0].packages.len(), 3); // "Roto" tiene mayúscula y se descarta
        let p = |n: &str, d: &str| RepoPackage { name: n.into(), version: "1-1".into(), desc: d.into(), repo: "extra".into(), download_size: 2048, installed_size: 0 };
        let db: Database = [p("uno", "One"), p("dos", "Two")].into_iter().map(|x| (x.name.clone(), x)).collect();
        let installed: HashSet<String> = ["dos".to_string()].into();
        let (views, missing) = build(&cats, &db, &installed);
        assert_eq!(missing, vec!["tres"]);
        assert_eq!(views[0].packages[0].desc, "Uno");
        assert_eq!(views[0].packages[1].desc, "Two");
        assert!(views[0].packages[1].installed && !views[0].packages[0].installed);
        assert_eq!(views[0].packages[0].download_text, "2.0 KiB");
    }

    #[test]
    fn archivo_del_usuario_roto_usa_la_lista_incluida() {
        let f = std::env::temp_dir().join(format!("cat-roto-{}.toml", std::process::id()));
        std::fs::write(&f, "esto no es toml [").unwrap();
        let (cats, warning) = load(Some(&f));
        assert!(cats.len() >= 8 && warning.is_some());
    }
}
