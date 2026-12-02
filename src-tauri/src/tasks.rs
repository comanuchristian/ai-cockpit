//! Kanban-Aufgaben. Jede gestartete Aufgabe bekommt eine eigene Claude-Sitzung,
//! bei Git-Projekten in einem eigenen Worktree (zweite Arbeitskopie auf eigenem
//! Branch), damit parallele Aufgaben sich nicht in die Quere kommen.
//!
//! Worktrees liegen in `<repo>/.worktrees/<name>` und werden lokal über
//! `.git/info/exclude` ignoriert (keine Änderung an Dateien des Repos).
//! Weil sie im Repo liegen, gilt Claudes Ordner-Vertrauen des Repos auch dort.

use crate::sessions::{claude_transcript_exists, hook_settings_json, SessionInfo, StartOptions};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, State};

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum TaskState {
    /// Noch nicht gestartet
    Open,
    /// Hat eine Sitzung (Spalte ergibt sich aus deren Status)
    Started,
    /// Vom Nutzer als erledigt markiert
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub created_at: u64,
    pub state: TaskState,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub claude_id: Option<String>,
    /// Ordner, in denen die Sitzung läuft (erster = Arbeitsverzeichnis)
    #[serde(default)]
    pub folders: Vec<String>,
    /// Git: Hauptverzeichnis des Repos, Worktree-Pfad, Branch und Ausgangs-Branch
    #[serde(default)]
    pub repo: Option<String>,
    #[serde(default)]
    pub worktree: Option<String>,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub base_branch: Option<String>,
    #[serde(default)]
    pub merged: bool,
    /// Nur für die Oberfläche, beim Auflisten berechnet: Gibt es im Worktree etwas zu übernehmen
    /// (neue Commits auf dem Branch oder noch nicht committete Änderungen)?
    #[serde(default, skip_deserializing)]
    pub has_changes: bool,
}

#[derive(Default)]
pub struct TaskStore {
    pub tasks: Vec<Task>,
    path: PathBuf,
}

impl TaskStore {
    pub fn load(path: PathBuf) -> TaskStore {
        let tasks = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        TaskStore { tasks, path }
    }

    pub fn save(&self) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(&self.tasks).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    fn get(&self, id: &str) -> Result<Task, String> {
        self.tasks.iter().find(|t| t.id == id).cloned().ok_or_else(|| "Aufgabe nicht gefunden".into())
    }

    fn put(&mut self, task: Task) -> Result<(), String> {
        match self.tasks.iter_mut().find(|t| t.id == task.id) {
            Some(t) => *t = task,
            None => self.tasks.push(task),
        }
        self.save()
    }
}

// ---------- Git ----------

fn git(dir: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    crate::platform::no_console_window(&mut cmd);
    let out = cmd
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git nicht gefunden: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Kurzer, dateiname-tauglicher Name aus dem Titel, z. B. "login-fehler-beheben".
pub fn slug(title: &str) -> String {
    let mut s = String::new();
    for c in title.to_lowercase().chars() {
        let c = match c {
            'ä' => "ae".to_string(),
            'ö' => "oe".to_string(),
            'ü' => "ue".to_string(),
            'ß' => "ss".to_string(),
            c if c.is_ascii_alphanumeric() => c.to_string(),
            _ => "-".to_string(),
        };
        s.push_str(&c);
    }
    let s: Vec<&str> = s.split('-').filter(|p| !p.is_empty()).collect();
    let mut out = s.join("-");
    out.truncate(40);
    let out = out.trim_end_matches('-').to_string();
    if out.is_empty() { "aufgabe".into() } else { out }
}

/// Ersten Commit „Erster Stand“ anlegen (alle Dateien außer den per .gitignore ausgeschlossenen),
/// damit ein Worktree möglich ist. Ist keine Git-Identität eingerichtet, wird eine neutrale benutzt.
fn initial_commit(repo: &str) -> Result<(), String> {
    git(repo, &["add", "-A"])?;
    let has_identity = git(repo, &["config", "user.name"]).is_ok() && git(repo, &["config", "user.email"]).is_ok();
    let mut args: Vec<&str> = vec![];
    if !has_identity {
        args.extend(["-c", "user.name=AI-Cockpit", "-c", "user.email=ai-cockpit@localhost"]);
    }
    args.extend(["commit", "--allow-empty", "-q", "-m", "Erster Stand"]);
    git(repo, &args).map_err(|e| format!("Erster Commit fehlgeschlagen: {e}"))?;
    Ok(())
}

/// Legt den Worktree an. Gibt (repo, worktree, branch, base, Arbeitsordner im Worktree) zurück,
/// oder None, wenn der Ordner kein Git-Repo ist.
fn create_worktree(task: &Task, workdir: &str) -> Result<Option<(String, String, String, String, String)>, String> {
    let Ok(repo) = git(workdir, &["rev-parse", "--show-toplevel"]) else { return Ok(None) };
    let name = format!("{}-{}", slug(&task.title), &task.id[..6]);
    let branch = format!("ai-cockpit/{name}");
    let wt = Path::new(&repo).join(".worktrees").join(&name);
    let wt_s = wt.to_string_lossy().to_string();

    // .worktrees nur lokal ignorieren, ohne .gitignore des Projekts anzufassen
    if let Ok(exclude) = git(&repo, &["rev-parse", "--git-path", "info/exclude"]) {
        let path = Path::new(&repo).join(exclude);
        let cur = fs::read_to_string(&path).unwrap_or_default();
        if !cur.lines().any(|l| l.trim() == "/.worktrees/") {
            let _ = fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
            let _ = fs::write(&path, format!("{cur}{}/.worktrees/\n", if cur.ends_with('\n') || cur.is_empty() { "" } else { "\n" }));
        }
    }
    // Ein Worktree braucht mindestens einen Commit: fehlt er, automatisch anlegen
    // (erst nach dem Eintrag in info/exclude, damit .worktrees nie mitcommittet wird).
    if git(&repo, &["rev-parse", "--verify", "HEAD"]).is_err() {
        initial_commit(&repo)?;
    }
    let base = git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|_| "HEAD".into());
    git(&repo, &["worktree", "add", "-b", &branch, &wt_s])?;

    // War das Arbeitsverzeichnis ein Unterordner des Repos, denselben Unterordner im Worktree nehmen.
    // Pfade vorher auflösen (macOS: /var ist ein Verweis auf /private/var).
    let real = |p: &str| fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p));
    let rel = real(workdir).strip_prefix(real(&repo)).map(|p| p.to_path_buf()).unwrap_or_default();
    let cwd = wt.join(rel).to_string_lossy().to_string();
    Ok(Some((repo, wt_s, branch, base, cwd)))
}

fn task_prompt(t: &Task) -> String {
    let mut p = format!("Aufgabe aus dem Kanban-Board des AI-Cockpits: {}\n", t.title);
    if !t.description.trim().is_empty() {
        p += &format!("\n{}\n", t.description.trim());
    }
    if let (Some(branch), Some(base)) = (&t.branch, &t.base_branch) {
        p += &format!(
            "\nDu arbeitest in einem eigenen Git-Worktree auf dem Branch `{branch}` (abgezweigt von `{base}`). \
             Bleib in diesem Ordner. Wenn du fertig bist, committe deine Änderungen auf diesem Branch \
             und fasse kurz zusammen, was du gemacht hast. Zusammengeführt wird später im Cockpit."
        );
    }
    p
}

// ---------- Befehle ----------

fn changed(app: &AppHandle) {
    let _ = app.emit("tasks-changed", ());
}

#[tauri::command]
pub fn list_tasks(state: State<AppState>) -> Vec<Task> {
    let mut list = state.tasks.lock().unwrap().tasks.clone();
    for t in list.iter_mut() {
        t.has_changes = has_changes(t);
    }
    list
}

/// Neue Commits auf dem Aufgaben-Branch (gegenüber dem aktuellen Stand des Haupt-Repos)
/// oder offene Änderungen im Worktree? Ohne Worktree oder nach dem Zusammenführen: nein.
fn has_changes(t: &Task) -> bool {
    let (Some(repo), Some(wt), Some(branch)) = (&t.repo, &t.worktree, &t.branch) else { return false };
    if t.merged || !Path::new(wt).is_dir() {
        return false;
    }
    let ahead = git(repo, &["rev-list", "--count", &format!("HEAD..{branch}")])
        .map(|n| n != "0")
        .unwrap_or(false);
    ahead || git(wt, &["status", "--porcelain"]).map(|s| !s.is_empty()).unwrap_or(false)
}

#[tauri::command]
pub fn create_task(app: AppHandle, state: State<AppState>, project_id: String, title: String, description: String) -> Result<Task, String> {
    let title = title.trim().to_string();
    if title.is_empty() {
        return Err("Bitte einen Titel angeben.".into());
    }
    let t = Task {
        id: uuid::Uuid::new_v4().to_string(),
        project_id,
        title,
        description: description.trim().to_string(),
        created_at: now(),
        state: TaskState::Open,
        session_id: None,
        claude_id: None,
        folders: vec![],
        repo: None,
        worktree: None,
        branch: None,
        base_branch: None,
        merged: false,
        has_changes: false,
    };
    state.tasks.lock().unwrap().put(t.clone())?;
    changed(&app);
    Ok(t)
}

#[tauri::command]
pub fn update_task(app: AppHandle, state: State<AppState>, id: String, title: String, description: String) -> Result<(), String> {
    let mut store = state.tasks.lock().unwrap();
    let mut t = store.get(&id)?;
    t.title = title.trim().to_string();
    t.description = description.trim().to_string();
    store.put(t)?;
    drop(store);
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn set_task_state(app: AppHandle, state: State<AppState>, id: String, task_state: TaskState) -> Result<(), String> {
    let mut store = state.tasks.lock().unwrap();
    let mut t = store.get(&id)?;
    t.state = task_state;
    store.put(t)?;
    drop(store);
    changed(&app);
    Ok(())
}

/// Startet die Aufgabe: Worktree anlegen (bei Git), Claude-Sitzung mit der Aufgabe starten.
/// Hat die Aufgabe schon ein Gespräch, wird es fortgesetzt.
#[tauri::command]
pub fn start_task(app: AppHandle, state: State<AppState>, id: String) -> Result<SessionInfo, String> {
    let mut t = state.tasks.lock().unwrap().get(&id)?;
    // Läuft schon: nichts tun
    if let Some(sid) = &t.session_id {
        if let Some((info, _)) = state.sessions.meta(sid) {
            if info.status != crate::sessions::Status::Exited {
                return Ok(info);
            }
            let _ = state.sessions.close(&app, sid);
        }
    }
    let project_folders = state
        .store
        .lock()
        .unwrap()
        .project(&t.project_id)
        .map(|p| p.folders.clone())
        .ok_or("Projekt nicht gefunden")?;
    let workdir = project_folders.first().cloned().ok_or("Bitte zuerst einen Ordner mit dem Projekt verknüpfen.")?;

    if t.folders.is_empty() {
        t.folders = match create_worktree(&t, &workdir)? {
            Some((repo, wt, branch, base, cwd)) => {
                t.repo = Some(repo);
                t.worktree = Some(wt);
                t.branch = Some(branch);
                t.base_branch = Some(base);
                std::iter::once(cwd).chain(project_folders.iter().skip(1).cloned()).collect()
            }
            // Kein Git: direkt im Projektordner
            None => project_folders.clone(),
        };
    }

    let resume = t.claude_id.clone().filter(|c| claude_transcript_exists(c));
    let settings_file = state.data_dir.join("claude-hooks.json");
    fs::create_dir_all(&state.data_dir).map_err(|e| e.to_string())?;
    fs::write(&settings_file, hook_settings_json()).map_err(|e| e.to_string())?;
    let info = state.sessions.start(
        app.clone(),
        StartOptions {
            id: None,
            started_at: None,
            last_activity: None,
            snoozed_until: 0,
            initial_prompt: if resume.is_some() { None } else { Some(task_prompt(&t)) },
            temporary: false,
            claude_id: resume,
            project_id: t.project_id.clone(),
            title: format!("☰ {}", t.title),
            agent: "claude".into(),
            folders: t.folders.clone(),
            cols: 120,
            rows: 36,
            events_dir: state.data_dir.join("events"),
            settings_file,
        },
    )?;
    t.session_id = Some(info.id.clone());
    t.claude_id = state.sessions.meta(&info.id).and_then(|(_, c)| c);
    t.state = TaskState::Started;
    state.tasks.lock().unwrap().put(t)?;
    changed(&app);
    Ok(info)
}

/// Fehlerkennung für die Oberfläche: Konflikte beim Zusammenführen. Danach folgen die
/// betroffenen Dateien, eine pro Zeile. Die Oberfläche bietet dann `resolve_conflicts` an.
pub const MERGE_CONFLICT: &str = "MERGE_CONFLICT:";

/// Auftrag an Claude, den Stand des Ziel-Branches in den Aufgaben-Branch zu holen und
/// die Konflikte zu lösen. Eine Zeile, damit sie als eine Eingabe im Terminal ankommt.
fn conflict_prompt(target: &str, files: &[String]) -> String {
    format!(
        "Das Zusammenführen dieser Aufgabe in „{target}“ scheitert an Konflikten in: {}. \
         Bitte hol den aktuellen Stand mit `git merge {target}` in deinen Branch, löse die Konflikte so, \
         dass die Änderungen beider Seiten erhalten bleiben, prüf, ob alles noch baut und funktioniert, \
         und committe dann. Kurze Rückmeldung, wenn du fertig bist.",
        files.join(", ")
    )
}

/// Claude in der Sitzung der Aufgabe die Konflikte lösen lassen. Läuft die Sitzung nicht,
/// wird sie gestartet bzw. fortgesetzt; der Auftrag geht raus, sobald Claude bereit ist.
#[tauri::command]
pub fn resolve_conflicts(app: AppHandle, state: State<AppState>, id: String, files: Vec<String>) -> Result<(), String> {
    let t = state.tasks.lock().unwrap().get(&id)?;
    let repo = t.repo.clone().ok_or("Diese Aufgabe hat keinen Worktree.")?;
    let target = git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|_| "main".into());
    let prompt = conflict_prompt(&target, &files);
    let info = start_task(app, state.clone(), id)?;
    let sessions = state.sessions.clone();
    std::thread::spawn(move || {
        use crate::sessions::Status;
        // Bis zu 10 Minuten warten, bis Claude auf eine Eingabe wartet. Nie in eine offene
        // Rückfrage hineinschreiben; kommt Claude nicht dorthin, entfällt der Auftrag.
        let mut ready = false;
        for _ in 0..1200 {
            match sessions.meta(&info.id).map(|(i, _)| i.status) {
                Some(Status::Waiting) => {
                    ready = true;
                    break;
                }
                Some(Status::Exited) | None => return,
                _ => std::thread::sleep(std::time::Duration::from_millis(500)),
            }
        }
        if !ready {
            return;
        }
        let _ = sessions.write(&info.id, &prompt);
        std::thread::sleep(std::time::Duration::from_millis(300));
        let _ = sessions.write(&info.id, "\r");
    });
    Ok(())
}

/// Branch der Aufgabe ins Haupt-Repo zusammenführen und Worktree aufräumen.
#[tauri::command]
pub fn merge_task(app: AppHandle, state: State<AppState>, id: String) -> Result<String, String> {
    let mut t = state.tasks.lock().unwrap().get(&id)?;
    let (Some(repo), Some(wt), Some(branch)) = (t.repo.clone(), t.worktree.clone(), t.branch.clone()) else {
        return Err("Diese Aufgabe hat keinen Worktree.".into());
    };
    if !git(&wt, &["status", "--porcelain"])?.is_empty() {
        return Err("Im Worktree gibt es noch nicht committete Änderungen. Bitte Claude in der Sitzung bitten, alles zu committen.".into());
    }
    if git(&repo, &["log", "--oneline", &format!("HEAD..{branch}")])?.is_empty() {
        return Err("Auf dem Branch gibt es keine neuen Commits, nichts zusammenzuführen.".into());
    }
    let target = git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_default();
    let msg = format!("Kanban-Aufgabe zusammengeführt: {}", t.title);
    let mut cmd = Command::new("git");
    crate::platform::no_console_window(&mut cmd);
    let out = cmd
        .arg("-C")
        .arg(&repo)
        .args(["merge", "--no-ff", "-m", &msg, &branch])
        .output()
        .map_err(|e| format!("git nicht gefunden: {e}"))?;
    if !out.status.success() {
        // Git meldet Konflikte auf stdout, andere Fehler auf stderr: beides auswerten.
        let conflicts = git(&repo, &["diff", "--name-only", "--diff-filter=U"]).unwrap_or_default();
        let _ = git(&repo, &["merge", "--abort"]);
        if !conflicts.is_empty() {
            return Err(format!("{MERGE_CONFLICT}{conflicts}"));
        }
        let detail = [out.stderr, out.stdout]
            .iter()
            .map(|b| String::from_utf8_lossy(b).trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!("Zusammenführen nicht möglich (nichts geändert):\n{detail}"));
    }
    // Aufräumen: Sitzung beenden, Worktree und Branch entfernen
    if let Some(sid) = &t.session_id {
        let _ = state.sessions.close(&app, sid);
    }
    let _ = git(&repo, &["worktree", "remove", &wt]);
    let _ = git(&repo, &["branch", "-d", &branch]);
    t.merged = true;
    t.state = TaskState::Done;
    t.worktree = None;
    t.folders = vec![];
    t.session_id = None;
    state.tasks.lock().unwrap().put(t)?;
    changed(&app);
    Ok(format!("In „{target}“ zusammengeführt."))
}

/// Aufgabe löschen. Mit Worktree: Sitzung beenden, Worktree und Branch verwerfen.
#[tauri::command]
pub fn delete_task(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    let t = state.tasks.lock().unwrap().get(&id)?;
    if let Some(sid) = &t.session_id {
        let _ = state.sessions.close(&app, sid);
    }
    if let (Some(repo), Some(wt)) = (&t.repo, &t.worktree) {
        let _ = git(repo, &["worktree", "remove", "--force", wt]);
        if let Some(b) = &t.branch {
            let _ = git(repo, &["branch", "-D", b]);
        }
    }
    let mut store = state.tasks.lock().unwrap();
    store.tasks.retain(|x| x.id != id);
    store.save()?;
    drop(store);
    changed(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worktree_im_unterordner() {
        let dir = std::env::temp_dir().join(format!("aic-test-{}", uuid::Uuid::new_v4()));
        let sub = dir.join("app");
        fs::create_dir_all(&sub).unwrap();
        let d = dir.to_string_lossy().to_string();
        git(&d, &["init", "-q"]).unwrap();
        fs::write(sub.join("a.txt"), "x").unwrap();
        git(&d, &["add", "."]).unwrap();
        git(&d, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "init"]).unwrap();
        let task = Task {
            id: "abcdef123".into(), project_id: "p".into(), title: "Neue Funktion".into(),
            description: String::new(), created_at: 0, state: TaskState::Open, session_id: None,
            claude_id: None, folders: vec![], repo: None, worktree: None, branch: None,
            base_branch: None, merged: false, has_changes: false,
        };
        let (repo, wt, branch, _base, cwd) =
            create_worktree(&task, &sub.to_string_lossy()).unwrap().unwrap();
        assert_eq!(branch, "ai-cockpit/neue-funktion-abcdef");
        assert!(Path::new(&cwd).ends_with(".worktrees/neue-funktion-abcdef/app"));
        assert!(Path::new(&cwd).join("a.txt").exists());
        // Worktree-Ordner taucht im Haupt-Repo nicht als Änderung auf
        assert_eq!(git(&repo, &["status", "--porcelain"]).unwrap(), "");
        // „Übernehmen“ nur, wenn es etwas gibt: frisch nichts, nach einem Commit schon
        let mut t = task.clone();
        t.repo = Some(repo.clone());
        t.worktree = Some(wt.clone());
        t.branch = Some(branch.clone());
        assert!(!has_changes(&t));
        fs::write(Path::new(&cwd).join("b.txt"), "neu").unwrap();
        assert!(has_changes(&t), "offene Änderung zählt");
        git(&wt, &["add", "-A"]).unwrap();
        git(&wt, &["-c", "user.name=T", "-c", "user.email=t@t", "commit", "-qm", "b"]).unwrap();
        assert!(has_changes(&t), "neuer Commit zählt");
        git(&repo, &["worktree", "remove", &wt]).unwrap();
        let _ = fs::remove_dir_all(&dir);
        // Kein Git-Ordner → None
        let plain = std::env::temp_dir().join(format!("aic-plain-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&plain).unwrap();
        assert!(create_worktree(&task, &plain.to_string_lossy()).unwrap().is_none());
        let _ = fs::remove_dir_all(&plain);
    }

    #[test]
    fn worktree_ohne_commit() {
        let dir = std::env::temp_dir().join(format!("aic-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let d = dir.to_string_lossy().to_string();
        git(&d, &["init", "-q"]).unwrap();
        fs::write(dir.join("a.txt"), "x").unwrap();
        let task = Task {
            id: "abcdef123".into(), project_id: "p".into(), title: "Erste Aufgabe".into(),
            description: String::new(), created_at: 0, state: TaskState::Open, session_id: None,
            claude_id: None, folders: vec![], repo: None, worktree: None, branch: None,
            base_branch: None, merged: false, has_changes: false,
        };
        let (repo, wt, _branch, base, cwd) = create_worktree(&task, &d).unwrap().unwrap();
        assert_ne!(base, "HEAD");
        assert_eq!(git(&repo, &["log", "--format=%s"]).unwrap(), "Erster Stand");
        assert!(Path::new(&cwd).join("a.txt").exists());
        assert_eq!(git(&repo, &["status", "--porcelain"]).unwrap(), "");
        git(&repo, &["worktree", "remove", &wt]).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Login-Fehler beheben!"), "login-fehler-beheben");
        assert_eq!(slug("Größe ändern"), "groesse-aendern");
        assert_eq!(slug("???"), "aufgabe");
    }
}
