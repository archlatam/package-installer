//! Núcleo del instalador: lee las bases de datos de pacman, las categorías
//! y valida lo que se va a instalar. No depende de Qt.
pub mod categories;
pub mod db;
pub mod plan;
pub mod updates;
pub mod validate;

use serde::Serialize;

pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Lo que la interfaz necesita para dibujar la lista.
#[derive(Serialize, Default)]
pub struct Catalog {
    pub categories: Vec<categories::CategoryView>,
    /// Paquetes de la lista que no existen en los repositorios configurados.
    pub missing: Vec<String>,
    /// Antigüedad de la base de datos más reciente, en días.
    pub db_age_days: Option<u64>,
    /// Problema con categories.toml del usuario (se usó la lista incluida).
    pub warning: Option<String>,
    /// No se pudo leer la base de datos de pacman.
    pub error: Option<String>,
}
