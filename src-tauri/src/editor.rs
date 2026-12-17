//! Dateien einer Sitzung fürs Chatfenster: `@`-Dateisuche beim Tippen und Dateien im Editor öffnen
//! (Pfade in Claudes Antworten sind anklickbar).
//!
//! Gesucht wird im Arbeitsverzeichnis der Sitzung. In Git-Repos liefert `git ls-files` die Dateien
//! (beachtet `.gitignore`), sonst wird der Ordner durchlaufen (ohne `node_modules`, `.git`, `target` …).
//! Speicher: höchstens `MAX_FILES` Pfade je Ordner, höchstens `MAX_CACHED` Ordner, nach `CACHE_SECS` neu gelesen.

use crate::AppState;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::State;

const MAX_FILES: usize = 50_000;
const MAX_CACHED: usize = 4;
const CACHE_SECS: u64 = 20;
const MAX_DEPTH: usize = 12;
const MAX_RESULTS: usize = 30;
const SKIP_DIRS: &[&str] = &["node_modules", ".git", "target", "dist", "build", ".next", ".worktrees", "bin", "obj", "__pycache__", ".venv", "venv"];

static FILES: Mutex<Option<HashMap<PathBuf, (Instant, Vec<String>)>>> = Mutex::new(None);

/// Arbeitsverzeichnis der Sitzung.
fn workdir(state: &AppState, id: &str) -> Result<PathBuf, String> {
    let folders = state.sessions.folders(id).ok_or("Sitzung nicht gefunden")?;
    folders.first().map(PathBuf::from).filter(|p| p.is_dir()).ok_or_else(|| "Kein Arbeitsverzeichnis".to_string())
}

/// Dateien per Git (relativ, mit `/`), None = kein Repo.
fn git_files(dir: &Path) -> Option<Vec<String>> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(["ls-files", "--cached", "--others", "--exclude-standard"]);
    crate::platform::no_console_window(&mut cmd);
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).lines().take(MAX_FILES).map(str::to_string).collect())
}

fn walk(root: &Path, dir: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > MAX_DEPTH || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() >= MAX_FILES {
            return;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        if ft.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) && !name.starts_with('.') {
                walk(root, &e.path(), depth + 1, out);
            }
        } else if ft.is_file() {
            if let Ok(rel) = e.path().strip_prefix(root) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

fn list_files(dir: &Path) -> Vec<String> {
    let mut guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    if let Some((at, files)) = map.get(dir) {
        if at.elapsed() < Duration::from_secs(CACHE_SECS) {
            return files.clone();
        }
    }
    drop(guard);
    let files = git_files(dir).unwrap_or_else(|| {
        let mut v = Vec::new();
        walk(dir, dir, 0, &mut v);
        v
    });
    let mut guard = FILES.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    map.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(CACHE_SECS));
    while map.len() >= MAX_CACHED {
        let oldest = map.iter().min_by_key(|(_, (at, _))| *at).map(|(k, _)| k.clone());
        match oldest {
            Some(k) => map.remove(&k),
            None => break,
        };
    }
    map.insert(dir.to_path_buf(), (Instant::now(), files.clone()));
    files
}

/// Unscharfe Suche: alle Zeichen der Anfrage in dieser Reihenfolge im Pfad. Höher = besser, None = kein Treffer.
fn score(path: &str, query: &str) -> Option<i64> {
    if query.is_empty() {
        return Some(-(path.len() as i64));
    }
    let p: Vec<char> = path.to_lowercase().chars().collect();
    let name_start = path.rfind('/').map(|i| path[..=i].chars().count()).unwrap_or(0);
    let mut s: i64 = 0;
    let mut pi = 0;
    let mut prev: Option<usize> = None;
    for qc in query.to_lowercase().chars() {
        while pi < p.len() && p[pi] != qc {
            pi += 1;
        }
        if pi >= p.len() {
            return None;
        }
        if prev.is_some_and(|x| x + 1 == pi) {
            s += 8; // zusammenhängend
        }
        if pi >= name_start {
            s += 4; // im Dateinamen
        }
        if pi == 0 || matches!(p[pi - 1], '/' | '.' | '-' | '_') {
            s += 6; // Wortanfang
        }
        prev = Some(pi);
        pi += 1;
    }
    Some(s * 10 - path.len() as i64)
}

fn search(files: &[String], query: &str) -> Vec<String> {
    let q = query.trim();
    let mut hits: Vec<(i64, &String)> = files.iter().filter_map(|f| score(f, q).map(|s| (s, f))).collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    hits.into_iter().take(MAX_RESULTS).map(|(_, f)| f.clone()).collect()
}

/// `@`-Dateisuche im Chatfenster: passende Dateien im Arbeitsverzeichnis (relativ).
#[tauri::command]
pub async fn session_files(state: State<'_, AppState>, id: String, query: String) -> Result<Vec<String>, String> {
    let dir = workdir(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || search(&list_files(&dir), &query)).await.map_err(|e| e.to_string())
}

/// Pfad aus dem Chat auflösen: absolut oder relativ zum Arbeitsverzeichnis; nur vorhandene Dateien.
fn resolve(workdir: &Path, path: &str) -> Option<PathBuf> {
    let raw = path.trim().trim_start_matches('@');
    if raw.is_empty() {
        return None;
    }
    let full = if let Some(rest) = raw.strip_prefix("~/") {
        PathBuf::from(crate::platform::home_dir()?).join(rest)
    } else if Path::new(raw).is_absolute() {
        PathBuf::from(raw)
    } else {
        workdir.join(raw)
    };
    full.is_file().then_some(full)
}

/// VS Code (Befehl `code`), falls installiert.
fn vscode() -> Option<PathBuf> {
    crate::platform::find_in_path("code").or_else(|| {
        [
            "/usr/local/bin/code",
            "/opt/homebrew/bin/code",
            "/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code",
        ]
        .iter()
        .map(PathBuf::from)
        .find(|p| p.is_file())
    })
}

/// Welche Pfade aus dem Chat vorhandene Dateien sind (die werden anklickbar). Höchstens 200 je Aufruf.
#[tauri::command]
pub fn files_exist(state: State<'_, AppState>, id: String, paths: Vec<String>) -> Vec<bool> {
    let dir = workdir(&state, &id).ok();
    paths.iter().take(200).map(|p| dir.as_deref().and_then(|d| resolve(d, p)).is_some()).collect()
}

/// Datei aus dem Chat öffnen: in VS Code an der Zeile, sonst im Standard-Texteditor.
/// Nie mit „öffnen“ des Systems – das würde Programme und Skripte ausführen.
#[tauri::command]
pub fn open_in_editor(state: State<'_, AppState>, id: String, path: String, line: Option<u32>) -> Result<(), String> {
    let dir = workdir(&state, &id)?;
    let file = resolve(&dir, &path).ok_or_else(|| format!("Datei nicht gefunden: {path}"))?;
    let mut cmd = if let Some(code) = vscode() {
        let mut c = Command::new(code);
        match line {
            Some(l) => c.arg("-g").arg(format!("{}:{l}", file.display())),
            None => c.arg(&file),
        };
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg("-t").arg(&file);
        c
    } else if cfg!(windows) {
        let mut c = Command::new("notepad.exe");
        c.arg(&file);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(&file);
        c
    };
    crate::platform::no_console_window(&mut cmd);
    cmd.spawn().map(|_| ()).map_err(|e| format!("Editor nicht gestartet: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unscharf_suchen() {
        let files: Vec<String> =
            ["src/App.tsx", "src/ChatView.tsx", "docs/ROADMAP.md", "src-tauri/src/chat.rs"].iter().map(|s| s.to_string()).collect();
        assert_eq!(search(&files, "chatv")[0], "src/ChatView.tsx");
        assert_eq!(search(&files, "roadmap"), vec!["docs/ROADMAP.md"]);
        assert!(search(&files, "xyz").is_empty());
        assert_eq!(search(&files, "").len(), 4);
    }

    #[test]
    fn pfade_aufloesen() {
        let dir = std::env::temp_dir().join(format!("aic-editor-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::write(dir.join("src/a.ts"), "x").unwrap();
        assert!(resolve(&dir, "src/a.ts").is_some());
        assert!(resolve(&dir, "@src/a.ts").is_some());
        assert!(resolve(&dir, "src").is_none(), "Ordner nicht");
        assert!(resolve(&dir, "fehlt.ts").is_none());
        let abs = dir.join("src/a.ts");
        assert!(resolve(Path::new("/"), abs.to_str().unwrap()).is_some());
        let mut v = Vec::new();
        walk(&dir, &dir, 0, &mut v);
        assert_eq!(v, vec!["src/a.ts"]);
        std::fs::remove_dir_all(&dir).ok();
    }
}
