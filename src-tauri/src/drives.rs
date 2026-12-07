//! Projekte auf externen Laufwerken (USB-Festplatte, SD-Karte, Netzlaufwerk).
//!
//! Ob ein Ordner extern liegt, wird am Pfad erkannt – nichts muss eingestellt werden:
//! macOS `/Volumes/<Name>/…` (außer dem Startvolume), Windows jedes Laufwerk außer dem
//! Systemlaufwerk sowie `\\server\freigabe`, Linux `/media/…`, `/run/media/…`, `/mnt/…`.
//!
//! Ist das Laufwerk getrennt, gilt das Projekt als „nicht verbunden“: Die Oberfläche blendet
//! es aus, Starten meldet einen verständlichen Hinweis, Sitzungen warten (`parked` in
//! `sessions.rs`) und werden fortgesetzt, sobald das Laufwerk wieder da ist. Ein Wächter
//! prüft dafür alle paar Sekunden, ob Laufwerke dazugekommen oder verschwunden sind.

use crate::AppState;
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// Externes Laufwerk eines Pfads: Anzeigename und Einhängepunkt.
#[derive(Debug, Clone, PartialEq)]
pub struct Volume {
    pub name: String,
    pub root: PathBuf,
}

/// Liegt `path` auf einem externen Laufwerk? Dann dessen Name und Wurzel.
pub fn volume_of(path: &str) -> Option<Volume> {
    #[cfg(windows)]
    {
        volume_of_windows(path, &std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()))
    }
    #[cfg(not(windows))]
    {
        let v = volume_of_unix(path)?;
        // Unter macOS liegt auch das Startvolume in /Volumes (Verweis auf „/“), es ist nicht extern.
        if std::fs::canonicalize(&v.root).map(|p| p == Path::new("/")).unwrap_or(false) {
            return None;
        }
        Some(v)
    }
}

#[cfg_attr(windows, allow(dead_code))]
fn volume_of_unix(path: &str) -> Option<Volume> {
    let parts: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    // Wie viele Pfadteile gehören zum Einhängepunkt?
    let depth = match parts.as_slice() {
        ["Volumes", _, ..] => 2,
        ["media", _, _, ..] if cfg!(target_os = "linux") => 3, // /media/<nutzer>/<name>
        ["run", "media", _, _, ..] if cfg!(target_os = "linux") => 4,
        ["mnt", _, ..] if cfg!(target_os = "linux") => 2,
        _ => return None,
    };
    Some(Volume {
        name: parts[depth - 1].to_string(),
        root: PathBuf::from(format!("/{}", parts[..depth].join("/"))),
    })
}

#[cfg_attr(not(windows), allow(dead_code))]
fn volume_of_windows(path: &str, system_drive: &str) -> Option<Volume> {
    let raw = path.replace('/', "\\");
    // Erweiterte Pfade (`\\?\C:\…`, `\\?\UNC\server\freigabe\…`) wie normale behandeln
    let p = if let Some(rest) = raw.strip_prefix("\\\\?\\UNC\\") {
        format!("\\\\{rest}")
    } else if let Some(rest) = raw.strip_prefix("\\\\?\\") {
        rest.to_string()
    } else {
        raw.clone()
    };
    // Netzlaufwerk ohne Buchstaben: \\server\freigabe\…
    if let Some(rest) = p.strip_prefix("\\\\") {
        let mut it = rest.split('\\').filter(|s| !s.is_empty());
        let (server, share) = (it.next()?, it.next()?);
        return Some(Volume {
            name: format!("\\\\{server}\\{share}"),
            root: PathBuf::from(format!("\\\\{server}\\{share}\\")),
        });
    }
    let b = p.as_bytes();
    if b.len() < 2 || b[1] != b':' || !b[0].is_ascii_alphabetic() {
        return None;
    }
    let letter = p[..2].to_ascii_uppercase();
    if letter == system_drive.to_ascii_uppercase() {
        return None;
    }
    Some(Volume { name: letter.clone(), root: PathBuf::from(format!("{letter}\\")) })
}

/// Ist das Laufwerk gerade eingehängt?
fn mounted(v: &Volume) -> bool {
    v.root.is_dir()
}

/// Name des getrennten Laufwerks, auf dem `path` liegt (None = intern oder verbunden).
pub fn offline_volume(path: &str) -> Option<String> {
    volume_of(path).filter(|v| !mounted(v)).map(|v| v.name)
}

/// Text für Meldungen, wenn das Laufwerk eines Projekts fehlt.
pub fn offline_message(volume: &str) -> String {
    format!("Das Laufwerk „{volume}“ ist nicht verbunden. Schließ es an und versuche es dann noch einmal.")
}

/// Ordner für den Start einer Sitzung: Fehlt das Laufwerk des Arbeitsverzeichnisses, ein
/// verständlicher Fehler. Weitere Ordner auf getrennten Laufwerken werden weggelassen,
/// damit die Sitzung trotzdem startet.
pub fn usable_folders(folders: &[String]) -> Result<Vec<String>, String> {
    if let Some(v) = folders.first().and_then(|f| offline_volume(f)) {
        return Err(offline_message(&v));
    }
    Ok(folders
        .iter()
        .enumerate()
        .filter(|(i, f)| *i == 0 || offline_volume(f).is_none())
        .map(|(_, f)| f.clone())
        .collect())
}

/// Ob das Arbeitsverzeichnis erreichbar ist (keine Ordner = ja, dann gilt der Benutzerordner).
pub fn workdir_online(folders: &[String]) -> bool {
    folders.first().map(|f| offline_volume(f).is_none()).unwrap_or(true)
}

/// Laufwerksstand eines Projekts für die Oberfläche.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDrive {
    /// Mindestens ein Ordner liegt auf einem externen Laufwerk
    pub external: bool,
    /// Laufwerk des Arbeitsverzeichnisses ist getrennt (Projekt nicht nutzbar)
    pub offline: bool,
    /// Namen der externen Laufwerke des Projekts
    pub volumes: Vec<String>,
    /// Davon gerade getrennt
    pub missing: Vec<String>,
    /// Sitzungen, die auf das Laufwerk warten und danach fortgesetzt werden
    pub waiting_sessions: usize,
}

/// Stand aller Projekte mit externen Ordnern (Projekte ohne fehlen in der Liste).
#[tauri::command]
pub fn drive_status(state: State<AppState>) -> HashMap<String, ProjectDrive> {
    status(&state)
}

fn status(state: &AppState) -> HashMap<String, ProjectDrive> {
    let parked = state.sessions.parked_projects();
    let store = state.store.lock().unwrap();
    let mut out = HashMap::new();
    for n in store.nodes.iter().filter(|n| n.kind == crate::store::NodeKind::Project) {
        let mut volumes = Vec::new();
        let mut missing = Vec::new();
        for v in n.folders.iter().filter_map(|f| volume_of(f)) {
            if !volumes.contains(&v.name) {
                if !mounted(&v) {
                    missing.push(v.name.clone());
                }
                volumes.push(v.name);
            }
        }
        if volumes.is_empty() {
            continue;
        }
        out.insert(
            n.id.clone(),
            ProjectDrive {
                external: true,
                offline: !workdir_online(&n.folders),
                volumes,
                missing,
                waiting_sessions: parked.get(&n.id).copied().unwrap_or(0),
            },
        );
    }
    out
}

/// Welche externen Laufwerke der Projekte gerade eingehängt sind (für den Wächter).
fn snapshot(state: &AppState) -> BTreeMap<String, bool> {
    let store = state.store.lock().unwrap();
    let mut folders: Vec<String> = store.nodes.iter().flat_map(|n| n.folders.clone()).collect();
    drop(store);
    folders.extend(state.sessions.parked_folders());
    folders
        .iter()
        .filter_map(|f| volume_of(f))
        .map(|v| (v.name.clone(), mounted(&v)))
        .collect()
}

/// Wächter: meldet „drives-changed“, sobald ein Laufwerk kommt oder geht, und setzt
/// wartende Sitzungen fort. Prüft nur die Einhängepunkte, das ist billig.
pub fn start_watcher(app: AppHandle) {
    thread::spawn(move || {
        let mut last = BTreeMap::new();
        loop {
            let state = app.state::<AppState>();
            let now = snapshot(&state);
            if now != last {
                // Bei jeder Änderung (auch in der ersten Runde, falls das Laufwerk zwischen App-Start
                // und Wächter angeschlossen wurde) wartende Sitzungen versuchen; noch nicht
                // erreichbare stellt resume_saved_sessions wieder zurück.
                let any_online = now.values().any(|on| *on);
                last = now;
                if any_online {
                    crate::resume_parked_sessions(&app);
                }
                let _ = app.emit("drives-changed", ());
            }
            thread::sleep(Duration::from_secs(3));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mac_volumes_erkannt() {
        let v = volume_of_unix("/Volumes/Archiv/Kunde A/Webshop").unwrap();
        assert_eq!(v.name, "Archiv");
        assert_eq!(v.root, PathBuf::from("/Volumes/Archiv"));
        assert_eq!(volume_of_unix("/Users/anna/Projekte/Webshop"), None);
        assert_eq!(volume_of_unix("/Volumes"), None);
    }

    #[test]
    fn windows_laufwerke_erkannt() {
        assert_eq!(volume_of_windows(r"C:\Users\anna\Webshop", "C:"), None);
        assert_eq!(volume_of_windows(r"c:\Users\anna", "C:"), None);
        let e = volume_of_windows(r"E:\Projekte\Webshop", "C:").unwrap();
        assert_eq!(e.name, "E:");
        assert_eq!(e.root, PathBuf::from("E:\\"));
        let n = volume_of_windows(r"\\nas\daten\Webshop", "C:").unwrap();
        assert_eq!(n.name, r"\\nas\daten");
        assert_eq!(volume_of_windows("relativ", "C:"), None);
        // Erweiterte Pfade (z. B. aus canonicalize)
        assert_eq!(volume_of_windows(r"\\?\C:\Users\anna", "C:"), None);
        assert_eq!(volume_of_windows(r"\\?\D:\Webshop", "C:").unwrap().name, "D:");
        assert_eq!(volume_of_windows(r"\\?\UNC\nas\daten\x", "C:").unwrap().name, r"\\nas\daten");
    }

    #[test]
    fn getrenntes_laufwerk_blockiert_nur_das_arbeitsverzeichnis() {
        // Ein Laufwerk, das es sicher nicht gibt
        let weg = "/Volumes/ai-cockpit-test-gibt-es-nicht/Webshop".to_string();
        let intern = std::env::temp_dir().to_string_lossy().to_string();
        if cfg!(windows) {
            return;
        }
        let err = usable_folders(&[weg.clone(), intern.clone()]).unwrap_err();
        assert!(err.contains("ai-cockpit-test-gibt-es-nicht"));
        assert_eq!(usable_folders(&[intern.clone(), weg.clone()]).unwrap(), vec![intern.clone()]);
        assert!(!workdir_online(&[weg]));
        assert!(workdir_online(&[]));
    }
}
