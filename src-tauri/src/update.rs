//! Aktualisieren aus dem Quellcode.
//!
//! Die App kennt den Ort und den Fingerabdruck des Quellcodes, aus dem sie gebaut wurde
//! (von build.rs eingebettet). Weicht der aktuelle Fingerabdruck ab, gibt es ein Update:
//! 1. `npm run app:build` im Quellordner (im Hintergrund, Fortschritt per Ereignis)
//! 2. Neu starten: Ein kleines Skript wartet, bis die App beendet ist, ersetzt das
//!    .app-Paket und startet es. Die Sitzungen werden dabei gespeichert und fortgesetzt.
//!
//! So läuft es auf macOS (das Paket-Tauschen ist auf .app-Pakete zugeschnitten).
//!
//! **Windows** aktualisiert über GitHub-Releases, wie dort üblich:
//! 1. Prüfen: `https://github.com/<repo>/releases/latest` leitet auf `…/tag/vX.Y.Z` um;
//!    ist die Version neuer als die laufende, gibt es ein Update.
//! 2. „Herunterladen“ lädt `AI-Cockpit-Windows-Setup.exe` dieses Releases in den Temp-Ordner.
//! 3. „Jetzt neu starten“: Ein PowerShell-Skript wartet aufs Ende der App, führt den Installer
//!    still aus (`/S`, Installation pro Benutzer, ohne Admin-Rechte) und startet die App neu.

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
/// Windows: Update über GitHub-Releases statt aus dem Quellcode.
const RELEASE_MODE: bool = cfg!(windows);
const GITHUB_REPO: &str = "comanuchristian/ai-cockpit";
const WIN_SETUP: &str = "AI-Cockpit-Windows-Setup.exe";
/// So lange gilt eine Release-Prüfung (die Oberfläche fragt auch bei jedem Fensterwechsel).
const RELEASE_CHECK_SECS: u64 = 15 * 60;

#[derive(Default)]
struct BuildState {
    building: bool,
    /// Fertig gebautes .app-Paket, bereit zum Installieren
    ready: Option<PathBuf>,
    error: Option<String>,
    log: VecDeque<String>,
}

/// Letzte Release-Prüfung: (Zeitpunkt, neueste Version, z. B. "0.1.2")
static LATEST: Mutex<Option<(u64, String)>> = Mutex::new(None);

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
    /// "source" (macOS: aus dem Quellcode bauen) oder "release" (Windows: Installer von GitHub)
    mode: &'static str,
    /// Laufende Version, z. B. "0.1.1"
    version: String,
    /// Neueste Version auf GitHub (nur "release"), None = noch unbekannt/offline
    latest: Option<String>,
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
        mode: if RELEASE_MODE { "release" } else { "source" },
        version: env!("CARGO_PKG_VERSION").to_string(),
        latest: LATEST.lock().unwrap().as_ref().map(|(_, v)| v.clone()),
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
        if RELEASE_MODE {
            if cfg!(debug_assertions) {
                return info(false, 0);
            }
            let latest = latest_release();
            let available = latest.as_deref().is_some_and(|v| newer(v, env!("CARGO_PKG_VERSION")));
            return info(available, 0);
        }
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
    if !SUPPORTED && !RELEASE_MODE {
        return Err("Aktualisieren per Button gibt es auf diesem System nicht.".into());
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
        let result = if RELEASE_MODE { download(&app) } else { build(&app) };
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

// ---------- Windows: GitHub-Releases ----------

/// Versionsnummer "v1.2.3" / "1.2.3" als vergleichbare Zahlenfolge.
fn parse_version(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// Ist `latest` neuer als `current`?
fn newer(latest: &str, current: &str) -> bool {
    parse_version(latest) > parse_version(current)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Neueste Version auf GitHub (zwischengespeichert). Liest nur die Umleitung von
/// `/releases/latest` auf `/releases/tag/vX.Y.Z` – ohne die API und deren Anfragegrenze.
fn latest_release() -> Option<String> {
    if let Some((at, v)) = LATEST.lock().unwrap().clone() {
        if now_secs().saturating_sub(at) < RELEASE_CHECK_SECS {
            return Some(v);
        }
    }
    let url = format!("https://github.com/{GITHUB_REPO}/releases/latest");
    // curl.exe liegt seit Windows 10 (1803) im System.
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-m", "15", "-o", if cfg!(windows) { "NUL" } else { "/dev/null" }, "-w", "%{redirect_url}", &url])
        .stdin(Stdio::null());
    crate::platform::no_console_window(&mut cmd);
    let out = cmd.output().ok()?;
    let redirect = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let tag = redirect.rsplit_once("/tag/")?.1.trim();
    if parse_version(tag).iter().all(|n| *n == 0) {
        return None;
    }
    let v = tag.trim_start_matches('v').to_string();
    *LATEST.lock().unwrap() = Some((now_secs(), v.clone()));
    Some(v)
}

/// Lädt den Windows-Installer der neuesten Version in den Temp-Ordner.
fn download(app: &AppHandle) -> Result<PathBuf, String> {
    let version = latest_release().ok_or("Keine Verbindung zu GitHub (offline?).")?;
    let url = format!("https://github.com/{GITHUB_REPO}/releases/download/v{version}/{WIN_SETUP}");
    let dest = std::env::temp_dir().join(format!("AI-Cockpit-{version}-Setup.exe"));
    push_log(app, format!("Lade Version {version} herunter …"));
    push_log(app, url.clone());
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-L", "--fail", "-m", "600", "-o"])
        .arg(&dest)
        .arg(&url)
        .stdin(Stdio::null());
    crate::platform::no_console_window(&mut cmd);
    let out = cmd.output().map_err(|e| format!("curl nicht startbar: {e}"))?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&dest);
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if !err.is_empty() {
            push_log(app, err);
        }
        return Err("Download fehlgeschlagen. Details stehen in der Ausgabe.".into());
    }
    let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if size < 1_000_000 {
        let _ = std::fs::remove_file(&dest);
        return Err(format!("Der Download ist unvollständig ({size} Bytes)."));
    }
    push_log(app, format!("✓ Version {version} heruntergeladen ({:.1} MB).", size as f64 / 1e6));
    Ok(dest)
}

/// Text für ein PowerShell-Literal in einfachen Anführungszeichen.
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

/// Windows: Wartet aufs Ende der App, installiert still und startet die neue Version.
fn install_windows(app: &AppHandle, setup: &Path) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let script = format!(
        "$p = {pid}; while (Get-Process -Id $p -ErrorAction SilentlyContinue) {{ Start-Sleep -Milliseconds 300 }}; \
         Start-Process -FilePath {setup} -ArgumentList '/S' -Wait; \
         Start-Process -FilePath {exe}",
        pid = std::process::id(),
        setup = ps_quote(&setup.to_string_lossy()),
        exe = ps_quote(&exe.to_string_lossy()),
    );
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-WindowStyle", "Hidden", "-Command", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::platform::no_console_window(&mut cmd);
    cmd.spawn().map_err(|e| format!("Neustart nicht möglich: {e}"))?;
    app.exit(0);
    Ok(())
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
    let src = BUILD.lock().unwrap().ready.clone().ok_or("Es ist noch keine neue Version bereit.")?;
    if RELEASE_MODE {
        return install_windows(&app, &src);
    }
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
# Symbol neu einlesen lassen: Sonst zeigen Mitteilungen und Dock ein altes, zwischengespeichertes Symbol.
touch "$dest"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$dest" 2>/dev/null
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
    fn versionen_vergleichen() {
        assert!(newer("0.1.2", "0.1.1"));
        assert!(newer("v0.2.0", "0.1.9"));
        assert!(newer("0.10.0", "0.9.0"), "zahlenweise, nicht als Text");
        assert!(!newer("0.1.1", "0.1.1"));
        assert!(!newer("v0.1.0", "0.1.1"));
        assert_eq!(ps_quote("C:\\Users\\O'Neil\\a.exe"), "'C:\\Users\\O''Neil\\a.exe'");
    }

    #[test]
    fn eingebetteter_stand_passt_zum_quellcode() {
        // Direkt nach dem Bauen der Tests ist der Quellcode unverändert.
        assert_eq!(source_hash(Path::new(SOURCE_DIR)), BUILD_HASH);
    }
}
