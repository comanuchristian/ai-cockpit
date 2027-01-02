//! Aufräumen: Build-Ordner (Zwischenergebnisse beim Programmieren, z. B. `target` bei Rust) löschen, die niemand
//! mehr braucht. Jede Kanban-Aufgabe hat eine eigene Arbeitskopie und damit eigene Build-Ordner; ohne Aufräumen
//! sammeln sich schnell über 100 GB.
//!
//! - **Von allein** (Einstellung `autoCleanup`, Standard an): stündlich, nur in den Arbeitskopien der Aufgaben, wenn
//!   dort niemand arbeitet und seit einer Weile nichts geschah (`IDLE_DONE`, `IDLE_OPEN`).
//! - **Auf Knopfdruck** (Einstellungen → Speicherplatz): alle Build-Ordner unter den Projektordnern, Auswahl durch
//!   den Nutzer.
//!
//! Gelöscht wird nur, was sicher neu erzeugt werden kann: bekannter Name **und** passende Projektdatei daneben
//! (`kind_of`), in Git-Projekten zusätzlich nur, was Git ignoriert und wovon nichts eingecheckt ist. Bewusst nicht
//! dabei: `dist` (oft fertige Pakete), `bin`/`obj` (.NET, dort liegen manchmal lokale Datenbanken), `node_modules`.

use crate::sessions::Status;
use crate::tasks::{git, TaskState};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

const HOUR: u64 = 3600;
/// Aufgabe erledigt: so lange muss in der Arbeitskopie Ruhe sein (Sekunden)
const IDLE_DONE: u64 = HOUR;
/// Aufgabe noch nicht erledigt: länger warten, es könnte gleich weitergehen
const IDLE_OPEN: u64 = 24 * HOUR;
/// Auf Knopfdruck: kürzlich beschriebene Ordner gelten als „wird gerade gebaut“
const BUSY: u64 = 10 * 60;
/// Kleinere Ordner lohnen die Anzeige nicht
const MIN_SHOWN: u64 = 20 * 1024 * 1024;
/// So tief unter einem Projektordner suchen, höchstens so viele Ordner (Projektordner kann sehr groß sein)
const MAX_DEPTH: usize = 8;
const MAX_DIRS: usize = 200_000;
/// Zwischenablage im Build-Ordner während des Löschens; Reste räumt der nächste Lauf weg
const TRASH: &str = ".ai-cockpit-weg-";

/// Nie zwei Aufräumvorgänge gleichzeitig (Wächter und Knopfdruck)
static RUNNING: Mutex<()> = Mutex::new(());

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

// ---------- Erkennen ----------

/// Ist der Ordner ein Build-Ordner? Dann dessen Art für die Anzeige.
fn kind_of(dir: &Path) -> Option<&'static str> {
    // Verweise nie anfassen, sie können überallhin zeigen
    if !fs::symlink_metadata(dir).ok()?.is_dir() {
        return None;
    }
    let parent = dir.parent()?;
    let beside = |f: &str| parent.join(f).is_file();
    match dir.file_name()?.to_str()? {
        "target" if beside("Cargo.toml") => Some("Rust"),
        "target" if beside("pom.xml") => Some("Maven"),
        ".angular" if dir.join("cache").is_dir() || has_trash(dir) => Some("Angular"),
        "angular-cache" if is_angular_cache(dir) || has_trash(dir) => Some("Angular"),
        "build" if beside("pubspec.yaml") => Some("Flutter"),
        "build" if beside("build.gradle") || beside("build.gradle.kts") => Some("Gradle"),
        ".next" if beside("package.json") => Some("Next.js"),
        ".build" if beside("Package.swift") => Some("Swift"),
        _ => None,
    }
}

/// Rest eines abgebrochenen Löschens (App währenddessen beendet)
fn has_trash(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with(TRASH)))
}

/// Ausgelagerter Angular-Cache (`cli.cache.path`): enthält nur Ordner je Angular-Version („17.3.17“).
fn is_angular_cache(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else { return false };
    let names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n != ".DS_Store")
        .collect();
    !names.is_empty() && names.iter().all(|n| n.contains('.') && n.chars().all(|c| c.is_ascii_digit() || c == '.'))
}

/// Darf der Ordner laut Git weg? `Some(true)`: ignoriert und nichts davon eingecheckt. None = kein Git-Projekt.
fn git_allows(dir: &Path) -> Option<bool> {
    let parent = dir.parent()?;
    if !parent.ancestors().any(|a| a.join(".git").exists()) {
        return None;
    }
    let (p, d) = (parent.to_string_lossy(), dir.to_string_lossy());
    let ignored = git(&p, &["check-ignore", "-q", "--", &d]).is_ok();
    Some(ignored && git(&p, &["ls-files", "--", &d]).is_ok_and(|s| s.is_empty()))
}

/// Alle Build-Ordner unter `root` (ohne hineinzusteigen). `seen` verhindert doppeltes Suchen bei Projekten, deren
/// Ordner ineinander liegen.
fn find(root: &Path, max_depth: usize, seen: &mut HashSet<PathBuf>, out: &mut Vec<PathBuf>) {
    let mut queue = std::collections::VecDeque::from([(root.to_path_buf(), 0)]);
    while let Some((dir, depth)) = queue.pop_front() {
        // Cloud-Ordner (OneDrive, Google Drive): langsam, und Code gehört dort nicht hin
        if dir.to_string_lossy().contains("/Library/CloudStorage/") || seen.len() >= MAX_DIRS || !seen.insert(dir.clone()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            // `file_type` folgt Verweisen nicht
            if !e.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            let (path, name) = (e.path(), e.file_name());
            let name = name.to_string_lossy();
            if kind_of(&path).is_some() {
                if seen.insert(path.clone()) {
                    out.push(path);
                }
            } else if depth + 1 < max_depth
                && (!name.starts_with('.') || name == ".worktrees")
                && !matches!(&*name, "node_modules" | "Library")
            {
                queue.push_back((path, depth + 1));
            }
        }
    }
}

/// Belegter Platz in Bytes. Mehrfach verknüpfte Dateien (macht Cargo viel) zählen nur einmal.
fn size_of(dir: &Path) -> u64 {
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    #[cfg(unix)]
    let mut linked = HashSet::new();
    let mut total = 0;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = fs::read_dir(&d) else { continue };
        for e in entries.flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.is_dir() {
                stack.push(e.path());
                continue;
            }
            #[cfg(unix)]
            if m.nlink() <= 1 || linked.insert((m.dev(), m.ino())) {
                total += m.blocks() * 512;
            }
            #[cfg(not(unix))]
            {
                total += m.len();
            }
        }
    }
    total
}

/// Wann wurde zuletzt gebaut? Jüngste Änderung in den oberen drei Ebenen (dort legt jeder Build etwas an).
fn last_used(dir: &Path) -> u64 {
    fn walk(dir: &Path, depth: usize, latest: &mut u64) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let Ok(m) = e.metadata() else { continue };
            let t = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            *latest = (*latest).max(t);
            if m.is_dir() && depth < 2 {
                walk(&e.path(), depth + 1, latest);
            }
        }
    }
    let mut latest = 0;
    walk(dir, 0, &mut latest);
    latest
}

// ---------- In Benutzung? ----------

/// Arbeitskopie, in der ein Pfad liegt (`…/.worktrees/<name>`), None = Hauptordner.
fn worktree_root(p: &Path) -> Option<PathBuf> {
    let mut root = PathBuf::new();
    let mut parts = p.components();
    while let Some(c) = parts.next() {
        root.push(c);
        if c == Component::Normal(".worktrees".as_ref()) {
            root.push(parts.next()?);
            return Some(root);
        }
    }
    None
}

/// Arbeitet eine Sitzung mit diesem Ordner dort, wo der Build-Ordner liegt? Sitzungen im Hauptordner betreffen die
/// Arbeitskopien darunter nicht und umgekehrt.
fn concerns(session_folder: &Path, build: &Path) -> bool {
    let owner = build.parent().unwrap_or(build);
    worktree_root(session_folder) == worktree_root(build)
        && (owner.starts_with(session_folder) || session_folder.starts_with(owner))
}

/// Ordner und Stand einer laufenden Sitzung
pub struct SessionUse {
    pub folders: Vec<String>,
    /// Arbeitet, fragt nach, startet oder ist ein offenes Terminal
    pub busy: bool,
    pub last_activity: u64,
}

impl SessionUse {
    pub fn new(folders: Vec<String>, agent: &str, status: Status, last_activity: u64) -> Option<Self> {
        let busy = match status {
            Status::Exited => return None,
            Status::Waiting => agent == "shell",
            _ => true,
        };
        Some(SessionUse { folders, busy, last_activity })
    }

    fn concerns(&self, build: &Path) -> bool {
        self.folders.iter().any(|f| concerns(Path::new(f), build))
    }
}

/// Programme, Bibliotheken und Arbeitsverzeichnisse aller laufenden Prozesse (z. B. eine aus `target` gestartete App).
/// None = nicht feststellbar. Windows braucht das nicht: Benutzte Dateien lassen sich dort nicht verschieben (`remove`).
#[cfg(unix)]
fn open_paths() -> Option<Vec<String>> {
    let out = std::process::Command::new("lsof").args(["-nP", "-w", "-F", "n", "-d", "txt,cwd"]).output().ok()?;
    let v: Vec<String> =
        String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.strip_prefix('n')).map(str::to_string).collect();
    (!v.is_empty()).then_some(v)
}

#[cfg(not(unix))]
fn open_paths() -> Option<Vec<String>> {
    Some(Vec::new())
}

fn is_open(dir: &Path, open: &[String]) -> bool {
    // lsof nennt aufgelöste Pfade (macOS: /tmp → /private/tmp)
    let real = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    open.iter().any(|p| Path::new(p).starts_with(&real))
}

/// Warum der Ordner gerade nicht gelöscht werden soll (None = frei). Für den Knopfdruck.
fn busy_reason(dir: &Path, used_at: u64, sessions: &[SessionUse], open: &[String]) -> Option<&'static str> {
    if sessions.iter().any(|s| s.busy && s.concerns(dir)) {
        Some("Sitzung läuft")
    } else if is_open(dir, open) {
        Some("Programm läuft")
    } else if used_at + BUSY > now() {
        Some("gerade gebaut")
    } else {
        None
    }
}

/// Darf der Wächter diesen Ordner löschen?
fn idle(dir: &Path, used_at: u64, task_at: u64, done: bool, sessions: &[SessionUse], open: &[String], now: u64) -> bool {
    let mine: Vec<&SessionUse> = sessions.iter().filter(|s| s.concerns(dir)).collect();
    let latest = mine.iter().map(|s| s.last_activity).chain([used_at, task_at]).max().unwrap_or(0);
    !mine.iter().any(|s| s.busy) && latest + if done { IDLE_DONE } else { IDLE_OPEN } <= now && !is_open(dir, open)
}

// ---------- Löschen ----------

/// Löscht den Ordner. Erst kommt der Inhalt in einen Unterordner (geht in Millisekunden, ein neuer Build fängt danach
/// sauber an), dann wird gelöscht. Ist etwas davon in Benutzung (Windows), kommt alles zurück.
fn remove(dir: &Path) -> Result<(), String> {
    let trash = dir.join(format!("{TRASH}{}", uuid::Uuid::new_v4()));
    let names: Vec<_> = fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name()).collect();
    fs::create_dir(&trash).map_err(|e| e.to_string())?;
    for (i, n) in names.iter().enumerate() {
        if let Err(e) = fs::rename(dir.join(n), trash.join(n)) {
            for n in &names[..i] {
                let _ = fs::rename(trash.join(n), dir.join(n));
            }
            let _ = fs::remove_dir(&trash);
            return Err(format!("wird gerade benutzt ({e})"));
        }
    }
    fs::remove_dir_all(&trash).map_err(|e| e.to_string())?;
    // Nur wenn leer – hat inzwischen ein Build begonnen, bleibt der Ordner
    let _ = fs::remove_dir(dir);
    Ok(())
}

// ---------- Ergebnis merken ----------

/// Letztes automatisches Aufräumen (`cleanup.json`), für die Anzeige in den Einstellungen
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LastCleanup {
    /// Unix-Sekunden, 0 = noch nie
    pub at: u64,
    pub freed: u64,
    /// Insgesamt automatisch freigegeben
    pub total: u64,
}

fn load_last(data_dir: &Path) -> LastCleanup {
    fs::read_to_string(data_dir.join("cleanup.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_last(data_dir: &Path, l: &LastCleanup) {
    let (path, tmp) = (data_dir.join("cleanup.json"), data_dir.join("cleanup.json.tmp"));
    if let Ok(json) = serde_json::to_string_pretty(l) {
        if let Err(e) = fs::write(&tmp, json).and_then(|_| fs::rename(&tmp, &path)) {
            eprintln!("cleanup.json konnte nicht gespeichert werden: {e}");
        }
    }
}

// ---------- Wächter ----------

fn enabled(app: &AppHandle) -> bool {
    app.state::<AppState>().settings.lock().unwrap()["autoCleanup"] != false
}

/// Ein automatischer Durchgang über die Arbeitskopien der Aufgaben.
fn auto_run(app: &AppHandle) {
    let state = app.state::<AppState>();
    // (Arbeitskopie, letzte Aktion der Aufgabe, erledigt?)
    let trees: Vec<(String, u64, bool)> = {
        let store = state.tasks.lock().unwrap();
        store
            .tasks
            .iter()
            .filter_map(|t| Some((t.worktree.clone()?, t.last_activity, t.state == TaskState::Done)))
            .collect()
    };
    let _running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    let mut freed = 0;
    for (tree, task_at, done) in trees {
        // Nur echte Arbeitskopien des Cockpits, nie ein Hauptordner
        if worktree_root(Path::new(&tree)).as_deref() != Some(Path::new(&tree)) {
            continue;
        }
        let mut dirs = Vec::new();
        find(Path::new(&tree), MAX_DEPTH, &mut HashSet::new(), &mut dirs);
        for dir in dirs {
            // Billiges zuerst; Sitzungen und Prozesse je Ordner frisch, denn das Löschen davor kann Minuten dauern
            let used_at = last_used(&dir);
            let sessions = state.sessions.uses();
            if !idle(&dir, used_at, task_at, done, &sessions, &[], now()) || git_allows(&dir) != Some(true) {
                continue;
            }
            let size = size_of(&dir);
            let Some(open) = open_paths() else { continue };
            // Inzwischen ausgeschaltet oder wieder in Gebrauch?
            if !enabled(app) || !idle(&dir, last_used(&dir), task_at, done, &state.sessions.uses(), &open, now()) {
                continue;
            }
            match remove(&dir) {
                Ok(()) => freed += size,
                Err(e) => eprintln!("Aufräumen von {} nicht möglich: {e}", dir.display()),
            }
        }
    }
    if freed > 0 {
        let total = load_last(&state.data_dir).total + freed;
        save_last(&state.data_dir, &LastCleanup { at: now(), freed, total });
        let _ = app.emit("cleanup-changed", ());
    }
}

/// Läuft dauerhaft: kurz nach dem Start und dann stündlich aufräumen.
pub fn start_watcher(app: AppHandle) {
    std::thread::spawn(move || {
        // Erst die App und ihre fortgesetzten Sitzungen in Ruhe starten lassen
        std::thread::sleep(Duration::from_secs(120));
        loop {
            if enabled(&app) {
                auto_run(&app);
            }
            std::thread::sleep(Duration::from_secs(HOUR));
        }
    });
}

// ---------- Befehle ----------

/// Gefundener Build-Ordner für die Liste in den Einstellungen
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildDir {
    pub path: String,
    /// „Rust“, „Angular“ …
    pub kind: String,
    pub size: u64,
    /// Unix-Sekunden
    pub last_used: u64,
    /// Liegt in einer Arbeitskopie (Aufgabe)
    pub worktree: bool,
    /// Warum er gerade nicht gelöscht werden kann
    pub busy: Option<String>,
}

fn project_folders(state: &AppState) -> Vec<PathBuf> {
    let store = state.store.lock().unwrap();
    store.nodes.iter().flat_map(|n| n.folders.iter().map(PathBuf::from)).collect()
}

fn scan(roots: &[PathBuf], sessions: &[SessionUse]) -> Vec<BuildDir> {
    let (mut seen, mut dirs) = (HashSet::new(), Vec::new());
    // Kürzeste Pfade zuerst: Darunter liegende Projektordner sind dann schon durchsucht
    let mut roots = roots.to_vec();
    roots.sort_by_key(|r| r.components().count());
    for r in &roots {
        find(r, MAX_DEPTH, &mut seen, &mut dirs);
    }
    let open = open_paths().unwrap_or_default();
    // Größen messen dauert am längsten: auf mehrere Threads verteilt
    let (next, found) = (Mutex::new(dirs.into_iter()), Mutex::new(Vec::new()));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some(dir) = next.lock().unwrap().next() else { break };
                let size = size_of(&dir);
                if size < MIN_SHOWN || git_allows(&dir) == Some(false) {
                    continue;
                }
                let used_at = last_used(&dir);
                found.lock().unwrap().push(BuildDir {
                    path: dir.to_string_lossy().into_owned(),
                    kind: kind_of(&dir).unwrap_or("").into(),
                    size,
                    last_used: used_at,
                    worktree: worktree_root(&dir).is_some(),
                    busy: busy_reason(&dir, used_at, sessions, &open).map(str::to_string),
                });
            });
        }
    });
    let mut list = found.into_inner().unwrap_or_default();
    list.sort_by(|a, b| b.size.cmp(&a.size));
    list
}

/// Build-Ordner aller Projekte suchen und messen (kann bei vielen GB etwas dauern).
#[tauri::command]
pub async fn cleanup_scan(app: AppHandle) -> Result<Vec<BuildDir>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        scan(&project_folders(&state), &state.sessions.uses())
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Debug, Default, Serialize)]
pub struct CleanupResult {
    pub freed: u64,
    /// Nicht gelöscht, mit Grund
    pub errors: Vec<String>,
}

/// Darf dieser Pfad aus der Oberfläche gelöscht werden? Alles noch einmal geprüft, nicht nur der Liste vertraut.
fn check_request(dir: &Path, roots: &[PathBuf]) -> Result<(), String> {
    let clean = dir.is_absolute() && !dir.components().any(|c| matches!(c, Component::ParentDir));
    if !clean || !roots.iter().any(|r| dir.starts_with(r) && dir != r) || kind_of(dir).is_none() {
        return Err("kein Build-Ordner eines Projekts".into());
    }
    if git_allows(dir) == Some(false) {
        return Err("enthält eingecheckte oder nicht ignorierte Dateien".into());
    }
    Ok(())
}

/// Ausgewählte Build-Ordner löschen.
#[tauri::command]
pub async fn cleanup_delete(app: AppHandle, paths: Vec<String>) -> Result<CleanupResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let _running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        let roots = project_folders(&state);
        let mut res = CleanupResult::default();
        for p in paths {
            let dir = Path::new(&p);
            // Schon weg (z. B. vom Wächter): nichts zu tun
            if !dir.exists() {
                continue;
            }
            let done = check_request(dir, &roots).and_then(|_| {
                let size = size_of(dir);
                let open = open_paths().unwrap_or_default();
                match busy_reason(dir, last_used(dir), &state.sessions.uses(), &open) {
                    Some(r) => Err(r.to_string()),
                    None => remove(dir).map(|_| size),
                }
            });
            match done {
                Ok(size) => res.freed += size,
                Err(e) => res.errors.push(format!("{p}: {e}")),
            }
        }
        res
    })
    .await
    .map_err(|e| e.to_string())
}

/// Ergebnis des letzten automatischen Aufräumens
#[tauri::command]
pub fn cleanup_last(app: AppHandle) -> LastCleanup {
    load_last(&app.state::<AppState>().data_dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new() -> Tmp {
            let d = std::env::temp_dir().join(format!("aic-cleanup-{}", uuid::Uuid::new_v4()));
            fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn file(&self, p: &str) -> PathBuf {
            let f = self.0.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(&f, "x".repeat(5000)).unwrap();
            f
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn findet_nur_echte_build_ordner() {
        let t = Tmp::new();
        for f in [
            "app/Cargo.toml", "app/target/debug/x",
            "ziel/target/wichtig.txt",                     // ohne Cargo.toml: irgendein Ordner
            "web/angular.json", "web/.angular/cache/17/x",
            "angular-cache/17.3.17/angular-webpack/x",
            "fremd/angular-cache/notizen/x",
            "mobil/pubspec.yaml", "mobil/build/x",
            "rest/.angular/.ai-cockpit-weg-1/x",
            "doku/build/handbuch.pdf",
            "web/dist/paket.zip",
            "web/node_modules/p/Cargo.toml", "web/node_modules/p/target/x",
            ".worktrees/a/app/Cargo.toml", ".worktrees/a/app/target/x",
        ] {
            t.file(f);
        }
        #[cfg(unix)]
        {
            t.file("verweis/Cargo.toml");
            std::os::unix::fs::symlink(t.0.join("doku"), t.0.join("verweis/target")).unwrap();
        }
        let (mut seen, mut out) = (HashSet::new(), Vec::new());
        find(&t.0, MAX_DEPTH, &mut seen, &mut out);
        // Zweiter Projektordner innerhalb des ersten: nichts doppelt
        find(&t.0.join("app"), MAX_DEPTH, &mut seen, &mut out);
        let mut rel: Vec<String> =
            out.iter().map(|p| p.strip_prefix(&t.0).unwrap().to_string_lossy().replace('\\', "/")).collect();
        rel.sort();
        assert_eq!(rel, [".worktrees/a/app/target", "angular-cache", "app/target", "mobil/build", "rest/.angular", "web/.angular"]);
    }

    #[test]
    fn git_schuetzt_eingechecktes() {
        let t = Tmp::new();
        t.file("Cargo.toml");
        let target = t.file("target/x").parent().unwrap().to_path_buf();
        let d = t.0.to_string_lossy().to_string();
        assert_eq!(git_allows(&target), None);
        git(&d, &["init", "-q"]).unwrap();
        assert_eq!(git_allows(&target), Some(false), "nicht ignoriert");
        fs::write(t.0.join(".gitignore"), "/target/\n").unwrap();
        assert_eq!(git_allows(&target), Some(true));
        git(&d, &["add", "-f", "target/x"]).unwrap();
        assert_eq!(git_allows(&target), Some(false), "trotz .gitignore eingecheckt");
    }

    #[test]
    fn loeschen_und_pruefen() {
        let t = Tmp::new();
        t.file("app/Cargo.toml");
        let target = t.file("app/target/debug/x").parent().unwrap().parent().unwrap().to_path_buf();
        fs::hard_link(target.join("debug/x"), target.join("debug/y")).unwrap();
        #[cfg(unix)]
        assert_eq!(size_of(&target), 8192, "verknüpfte Datei zählt einmal");
        assert!(last_used(&target) + 60 > now());
        let roots = [t.0.clone()];
        assert!(check_request(&target, &roots).is_ok());
        assert!(check_request(&t.0.join("app"), &roots).is_err());
        assert!(check_request(&t.0.join("app/../app/target"), &roots).is_err());
        assert!(check_request(&target, &[t.0.join("anderes")]).is_err());
        remove(&target).unwrap();
        assert!(!target.exists());
        assert!(t.0.join("app/Cargo.toml").exists());
    }

    #[test]
    fn sitzungen_nach_arbeitskopie_getrennt() {
        let c = |s: &str, b: &str| concerns(Path::new(s), Path::new(b));
        assert!(c("/r", "/r/src-tauri/target"));
        assert!(c("/r/src-tauri/src", "/r/src-tauri/target"));
        assert!(!c("/r/web", "/r/src-tauri/target"));
        assert!(!c("/r", "/r/.worktrees/a/target"));
        assert!(!c("/r/.worktrees/a", "/r/target"));
        assert!(!c("/r/.worktrees/a", "/r/.worktrees/ab/target"));
        assert!(c("/r/.worktrees/a", "/r/.worktrees/a/src-tauri/target"));
    }

    #[test]
    fn waechter_wartet_auf_ruhe() {
        let dir = Path::new("/r/.worktrees/a/target");
        let now = 100 * HOUR;
        let s = |agent: &str, status, at| SessionUse::new(vec!["/r/.worktrees/a".into()], agent, status, at);
        let go = |used, task, done, s: Option<SessionUse>, open: &[String]| {
            idle(dir, used, task, done, &s.into_iter().collect::<Vec<_>>(), open, now)
        };
        let alt = now - 2 * HOUR;
        assert!(go(alt, alt, true, None, &[]));
        assert!(!go(alt, alt, false, None, &[]), "offene Aufgabe: erst nach einem Tag");
        assert!(go(now - 25 * HOUR, 0, false, None, &[]));
        assert!(!go(now - 60, alt, true, None, &[]), "gerade gebaut");
        assert!(!go(alt, now - 60, true, None, &[]), "gerade erledigt");
        assert!(go(alt, alt, true, s("claude", Status::Waiting, alt), &[]), "fertige Sitzung stört nicht");
        assert!(!go(alt, alt, true, s("claude", Status::Waiting, now - 60), &[]));
        for st in [Status::Working, Status::NeedsInput, Status::Starting] {
            assert!(!go(alt, alt, true, s("claude", st, 0), &[]));
        }
        assert!(!go(alt, alt, true, s("shell", Status::Waiting, 0), &[]), "offenes Terminal");
        assert!(s("claude", Status::Exited, now).is_none());
        assert!(!go(alt, alt, true, None, &["/r/.worktrees/a/target/debug/app".into()]), "App läuft daraus");
    }
}
