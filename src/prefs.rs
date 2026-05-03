use crate::i18n::Lang;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Prefs {
    pub from_date: Option<NaiveDate>,
    pub to_date: Option<NaiveDate>,
    pub lang: Option<Lang>,
}

fn config_dir() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            let home = std::env::var("HOME").unwrap_or_else(|_| "/root".into());
            PathBuf::from(home).join(".config")
        });
    base.join("session-timeline")
}

fn prefs_path() -> PathBuf { config_dir().join("prefs.json") }

const MAX_PREFS_BYTES: u64 = 1 * 1024 * 1024;

impl Prefs {
    pub fn load() -> Self {
        use std::io::Read;
        // Cap appliqué directement à l'I/O via `take` : un check métadonnées
        // séparé serait TOCTOU (le fichier peut grossir entre les deux
        // syscalls, et `read_to_string` pré-alloue à partir de la nouvelle
        // taille).
        let Ok(f) = std::fs::File::open(prefs_path()) else { return Self::default(); };
        let mut s = String::new();
        if f.take(MAX_PREFS_BYTES + 1).read_to_string(&mut s).is_err() {
            return Self::default();
        }
        if s.len() as u64 > MAX_PREFS_BYTES {
            eprintln!("prefs.json dépasse {} octets, ignoré", MAX_PREFS_BYTES);
            return Self::default();
        }
        serde_json::from_str(&s).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(prefs_path(), s);
        }
    }
}
