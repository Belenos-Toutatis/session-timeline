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
        let path = prefs_path();
        // Cap : un fichier pathologiquement gros (un autre process qui écrit
        // dans le home, un disque qui se remplit) ferait exploser la RAM
        // avant que serde rejette le contenu.
        if let Ok(meta) = std::fs::metadata(&path) {
            if meta.len() > MAX_PREFS_BYTES {
                eprintln!(
                    "prefs.json fait {} octets, ignoré (cap : {} octets)",
                    meta.len(), MAX_PREFS_BYTES
                );
                return Self::default();
            }
        }
        match std::fs::read_to_string(&path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(config_dir());
        if let Ok(s) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(prefs_path(), s);
        }
    }
}
