//! Popup „Neu in Version X“: merkt sich, welche Version zuletzt gestartet wurde.
//!
//! Nach einem Update (egal ob per Button, Installer oder `install.sh`) ist die laufende Version neuer als die
//! gemerkte – dann zeigt die Oberfläche einmalig die Neuerungen seit der gemerkten Version (`src/whatsnew.ts`).
//! Bei einer Neuinstallation gibt es nichts zu zeigen. Gemerkt wird in `last-version.txt` im Datenordner.
//! Versionen bis 0.1.7 kannten die Datei noch nicht: Fehlt sie, aber es gibt schon Daten (`projects.json`),
//! war es ein Update von einer dieser Versionen.

use crate::AppState;
use serde::Serialize;
use std::path::Path;
use tauri::State;

const FILE: &str = "last-version.txt";
const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(Serialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WhatsNew {
    /// Laufende Version
    pub current: String,
    /// Neuerungen zeigen, die nach dieser Version kamen; `None` = nichts zeigen
    pub since: Option<String>,
}

pub(crate) fn parse_version(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

fn check(data_dir: &Path, current: &str) -> WhatsNew {
    let since = match std::fs::read_to_string(data_dir.join(FILE)) {
        Ok(last) => {
            let last = last.trim().to_string();
            (parse_version(current) > parse_version(&last)).then_some(last)
        }
        // Daten vorhanden, Datei fehlt: Update von einer Version ohne diese Datei
        Err(_) if data_dir.join("projects.json").exists() => Some("0.1.7".to_string()),
        // Neuinstallation: gleich als gesehen merken
        Err(_) => {
            let _ = mark(data_dir, current);
            None
        }
    };
    WhatsNew { current: current.to_string(), since }
}

fn mark(data_dir: &Path, version: &str) -> Result<(), String> {
    std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    std::fs::write(data_dir.join(FILE), version).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn whats_new(state: State<'_, AppState>) -> WhatsNew {
    check(&state.data_dir, CURRENT)
}

/// Popup geschlossen: laufende Version als gesehen merken.
#[tauri::command]
pub fn whats_new_seen(state: State<'_, AppState>) -> Result<(), String> {
    mark(&state.data_dir, CURRENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("aic-whatsnew-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn neuinstallation_zeigt_nichts() {
        let d = tmp("neu");
        assert_eq!(check(&d, "0.1.8").since, None);
        assert_eq!(std::fs::read_to_string(d.join(FILE)).unwrap(), "0.1.8");
    }

    #[test]
    fn update_von_alter_version_ohne_datei() {
        let d = tmp("alt");
        std::fs::write(d.join("projects.json"), "[]").unwrap();
        assert_eq!(check(&d, "0.1.8").since.as_deref(), Some("0.1.7"));
    }

    #[test]
    fn update_und_gesehen() {
        let d = tmp("upd");
        mark(&d, "0.1.8").unwrap();
        assert_eq!(check(&d, "0.1.8").since, None);
        assert_eq!(check(&d, "0.1.10").since.as_deref(), Some("0.1.8"));
        mark(&d, "0.1.10").unwrap();
        assert_eq!(check(&d, "0.1.10").since, None);
        // Zurück auf eine ältere Version: nichts zeigen
        assert_eq!(check(&d, "0.1.9").since, None);
    }
}
