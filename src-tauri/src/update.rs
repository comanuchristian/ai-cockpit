//! Aktualisieren aus dem Quellcode.
//!
//! Die App kennt den Ort und den Fingerabdruck des Quellcodes, aus dem sie gebaut wurde
//! (von build.rs eingebettet). Weicht der aktuelle Fingerabdruck ab, gibt es ein Update:
//! 1. `npm run app:build` im Quellordner (im Hintergrund, Fortschritt per Ereignis)
//! 2. Neu starten: Ein kleines Skript wartet, bis die App beendet ist, ersetzt das
//!    .app-Paket und startet es. Die Sitzungen werden dabei gespeichert und fortgesetzt.
//!
//! Nur auf macOS (das Paket-Tauschen ist auf .app-Pakete zugeschnitten). Auf Windows
//! meldet die App nie ein Update; dort neu bauen und den Installer ausführen.
//!
//! Später kommt für die Community ein Update über GitHub Releases dazu.

use crate::source_hash::{source_files, source_hash};
use serde::Serialize;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter};

const SOURCE_DIR: &str = env!("AI_COCKPIT_SOURCE_DIR");
const BUILD_HASH: &str = env!("AI_COCKPIT_SOURCE_HASH");
const BUILT_AT: &str = env!("AI_COCKPIT_BUILT_AT");
/// So viele Zeilen der Bauausgabe bleiben für die Anzeige erhalten.
const LOG_LINES: usize = 200;
/// Aktualisieren per Button gibt es nur auf macOS.
const SUPPORTED: bool = cfg!(target_os = "macos");

#[derive(Default)]
struct BuildState {
    building: bool,
    /// Fertig gebautes .app-Paket, bereit zum Installieren
    ready: Option<PathBuf>,
    error: Option<String>,
    log: VecDeque<String>,
}

static BUILD: Mutex<BuildState> = Mutex::new(BuildState {
    building: false,
    ready: None,
    error: None,
    log: VecDeque::new(),
});

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// Entwicklungsversion: Updates laufen über `npm run app:dev`
    dev: bool,
    /// Quellordner vorhanden?
    source_found: bool,
    source_dir: String,
    available: bool,
    built_at: u64,
    /// Dateien, die seit dem Bauen geändert wurden
    changed_files: usize,
    building: bool,
    ready: bool,
    error: Option<String>,
    log: Vec<String>,
}

fn built_at() -> u64 {
    BUILT_AT.parse().unwrap_or(0)
}

fn info(available: bool, changed_files: usize) -> UpdateInfo {
    let b = BUILD.lock().unwrap();
    UpdateInfo {
        dev: cfg!(debug_assertions),
        source_found: Path::new(SOURCE_DIR).join("src-tauri").is_dir(),
        source_dir: SOURCE_DIR.to_string(),
        available,
        built_at: built_at(),
        changed_files,
        building: b.building,
        ready: b.ready.is_some(),
        error: b.error.clone(),
        log: b.log.iter().cloned().collect(),
    }
}

/// Prüft, ob sich der Quellcode seit dem Bauen geändert hat.
#[tauri::command]
pub async fn check_update() -> UpdateInfo {
    tauri::async_runtime::spawn_blocking(|| {
        let root = Path::new(SOURCE_DIR);
        if cfg!(debug_assertions) || !SUPPORTED || !root.join("src-tauri").is_dir() {
            return info(false, 0);
        }
        let available = source_hash(root) != BUILD_HASH;
        let changed = if available {
            source_files(root)
                .iter()
                .filter(|p| {
                    p.metadata()
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .is_some_and(|d| d.as_secs() > built_at())
                })
                .count()
        } else {
            0
        };
        info(available, changed)
    })
    .await
    .unwrap_or_else(|_| info(false, 0))
}

fn push_log(app: &AppHandle, line: String) {
    {
        let mut b = BUILD.lock().unwrap();
        b.log.push_back(line.clone());
        while b.log.len() > LOG_LINES {
            b.log.pop_front();
        }
    }
    let _ = app.emit("update-progress", line);
}

/// Baut die neue Version im Hintergrund (`npm run app:build`).
#[tauri::command]
pub fn start_update(app: AppHandle) -> Result<(), String> {
    if cfg!(debug_assertions) {
        return Err("In der Entwicklungsversion nicht verfügbar.".into());
    }
    if !SUPPORTED {
        return Err("Aktualisieren per Button gibt es bisher nur auf macOS.".into());
    }
    {
        let mut b = BUILD.lock().unwrap();
        if b.building {
            return Ok(());
        }
        b.building = true;
        b.ready = None;
        b.error = None;
        b.log.clear();
    }
    let _ = app.emit("update-state", ());
    thread::spawn(move || {
        let result = build(&app);
        {
            let mut b = BUILD.lock().unwrap();
            b.building = false;
            match result {
                Ok(bundle) => b.ready = Some(bundle),
                Err(e) => b.error = Some(e),
            }
        }
        let _ = app.emit("update-state", ());
    });
    Ok(())
}

fn build(app: &AppHandle) -> Result<PathBuf, String> {
    let shell = crate::platform::login_shell();
    // Login-Shell für PATH (npm); Rust-Werkzeuge sicherheitshalber dazuladen.
    let script = r#"[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"; npm install --no-audit --no-fund && npm run app:build"#;
    push_log(app, format!("$ npm install && npm run app:build   (in {SOURCE_DIR})"));
    let mut child = Command::new(shell)
        .args(["-l", "-c", script])
        .current_dir(SOURCE_DIR)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Bauen nicht startbar: {e}"))?;

    // Ausgabe zeilenweise weiterreichen (stdout und stderr)
    let readers: Vec<_> = [
        child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    .map(|r| {
        let app = app.clone();
        thread::spawn(move || {
            for line in BufReader::new(r).lines().map_while(Result::ok) {
                // Fortschrittsbalken von cargo nutzen \r – nur die letzte Fassung zeigen
                let line = line.rsplit('\r').next().unwrap_or("").trim_end().to_string();
                if !line.is_empty() {
                    push_log(&app, line);
                }
            }
        })
    })
    .collect();
    let status = child.wait().map_err(|e| e.to_string())?;
    for r in readers {
        let _ = r.join();
    }
    if !status.success() {
        return Err("Das Bauen ist fehlgeschlagen. Details stehen in der Ausgabe.".into());
    }
    let bundle = Path::new(SOURCE_DIR).join("src-tauri/target/release/bundle/macos/AI-Cockpit.app");
    if !bundle.is_dir() {
        return Err(format!("Gebaute App nicht gefunden: {}", bundle.display()));
    }
    push_log(app, "✓ Neue Version gebaut.".into());
    Ok(bundle)
}

/// Das .app-Paket, aus dem die laufende App stammt (…/AI-Cockpit.app).
fn current_bundle() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.ancestors()
        .find(|p| p.extension().is_some_and(|e| e == "app"))
        .map(Path::to_path_buf)
        .ok_or_else(|| "Die App läuft nicht aus einem .app-Paket.".into())
}

/// Beendet die App, ersetzt das .app-Paket durch die neue Version und startet sie.
#[tauri::command]
pub fn install_update(app: AppHandle) -> Result<(), String> {
    let src = BUILD.lock().unwrap().ready.clone().ok_or("Es ist noch keine neue Version gebaut.")?;
    let dest = current_bundle()?;
    // Wartet aufs Ende der App, tauscht das Paket (mit Rückfallebene) und startet neu.
    let script = r#"
pid="$1"; src="$2"; dest="$3"
while kill -0 "$pid" 2>/dev/null; do sleep 0.3; done
rm -rf "$dest.alt"
if mv "$dest" "$dest.alt" && ditto "$src" "$dest"; then
  rm -rf "$dest.alt"
else
  rm -rf "$dest"; mv "$dest.alt" "$dest"
fi
open "$dest"
"#;
    Command::new("/bin/sh")
        .args(["-c", script, "ai-cockpit-update"])
        .arg(std::process::id().to_string())
        .arg(&src)
        .arg(&dest)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Neustart nicht möglich: {e}"))?;
    // Regulär beenden: Sitzungen werden gespeichert und nach dem Neustart fortgesetzt.
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerabdruck() {
        let root = std::env::temp_dir().join(format!("aic-hash-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("src/a.ts"), "1").unwrap();
        std::fs::write(root.join("package.json"), "{}").unwrap();
        let h1 = source_hash(&root);
        assert_eq!(h1, source_hash(&root), "stabil");
        std::fs::write(root.join("src/.DS_Store"), "x").unwrap();
        std::fs::write(root.join("README.md"), "egal").unwrap();
        assert_eq!(h1, source_hash(&root), "versteckte und fremde Dateien zählen nicht");
        std::fs::write(root.join("src/a.ts"), "2").unwrap();
        assert_ne!(h1, source_hash(&root), "Änderung erkannt");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn eingebetteter_stand_passt_zum_quellcode() {
        // Direkt nach dem Bauen der Tests ist der Quellcode unverändert.
        assert_eq!(source_hash(Path::new(SOURCE_DIR)), BUILD_HASH);
    }
}
