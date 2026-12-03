//! Kanban-Aufgaben. Jede gestartete Aufgabe bekommt eine eigene Claude-Sitzung,
//! bei Git-Projekten in einem eigenen Worktree (zweite Arbeitskopie auf eigenem
//! Branch), damit parallele Aufgaben sich nicht in die Quere kommen.
//!
//! Worktrees liegen in `<repo>/.worktrees/<name>` und werden lokal über
//! `.git/info/exclude` ignoriert (keine Änderung an Dateien des Repos).
//! Weil sie im Repo liegen, gilt Claudes Ordner-Vertrauen des Repos auch dort.
//!
//! „Abschließen“ läuft in Schritten: Das Cockpit schickt Claude den Auftrag für Review und
//! Commit (`finish_prompt`). Sobald Claude damit fertig ist (Sitzung erst „arbeitet“, dann
//! wieder „wartet“, siehe `on_session_status`), führt das Cockpit den Branch zusammen und pusht.
//! „Nur zusammenführen“ läuft genauso, nur dokumentiert Claude vorher (statt Review) und es wird nicht gepusht.

use crate::sessions::{claude_transcript_exists, hook_settings_json, SessionInfo, StartOptions};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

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

/// Stand von „Abschließen“ (Review → Commit → Zusammenführen → Push)
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Finish {
    /// Auftrag an Claude geschickt, Claude hat noch nicht angefangen
    Requested,
    /// Claude prüft und committet; wird es danach wieder „wartet“, folgt der Rest
    Reviewing,
}

/// Was nach Claudes Schritt passiert: „Abschließen“ (Review, zusammenführen, pushen) oder
/// „Nur zusammenführen“ (dokumentieren, zusammenführen, nicht pushen).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum FinishMode {
    #[default]
    Complete,
    Merge,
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
    #[serde(default)]
    pub finish: Option<Finish>,
    #[serde(default)]
    pub finish_mode: FinishMode,
    /// Letzter Fehler beim Abschließen (z. B. Push abgelehnt), zur Anzeige auf der Karte
    #[serde(default)]
    pub finish_error: Option<String>,
    /// Dateien mit Konflikten beim letzten Zusammenführen; die Karte bietet dann „Konflikte lösen“ an
    #[serde(default)]
    pub conflicts: Vec<String>,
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

/// Git-Aufruf vorbereiten. Unter Windows sind Pfade sonst auf 260 Zeichen begrenzt
/// („Filename too long“); `core.longpaths` hebt das für Git auf.
fn git_cmd() -> Command {
    let mut cmd = Command::new("git");
    if cfg!(windows) {
        cmd.args(["-c", "core.longpaths=true"]);
    }
    crate::platform::no_console_window(&mut cmd);
    cmd
}

fn git(dir: &str, args: &[&str]) -> Result<String, String> {
    let mut cmd = git_cmd();
    // Kein Terminal da: Git soll nicht auf eine Passworteingabe warten (Push).
    cmd.env("GIT_TERMINAL_PROMPT", "0");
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
    // Windows: Der Worktree liegt tiefer als das Repo, lange Pfade überschreiten dann schnell
    // die 260-Zeichen-Grenze. Lange Pfade im Repo dauerhaft erlauben – die Einstellung gilt
    // für alle Worktrees, also auch für Claudes eigene Git-Befehle in der Sitzung.
    if cfg!(windows) && git(&repo, &["config", "--bool", "core.longpaths"]).as_deref() != Ok("true") {
        let _ = git(&repo, &["config", "core.longpaths", "true"]);
    }
    // Reste eines früheren, abgebrochenen Versuchs (z. B. „Filename too long“ mit einer älteren Version):
    // verwaisten Worktree-Ordner entfernen und einen schon vorhandenen Branch weiterverwenden statt
    // mit „a branch named … already exists“ abzubrechen. Commits auf dem Branch bleiben so erhalten.
    // (Diese Funktion läuft nur, wenn die Aufgabe noch keinen Worktree hat.)
    let _ = git(&repo, &["worktree", "prune"]);
    if wt.exists() {
        let _ = git(&repo, &["worktree", "remove", "--force", &wt_s]);
        let _ = fs::remove_dir_all(&wt);
        let _ = git(&repo, &["worktree", "prune"]);
    }
    let branch_exists = git(&repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{branch}")]).is_ok();
    let add: Vec<&str> = if branch_exists {
        vec!["worktree", "add", &wt_s, &branch]
    } else {
        vec!["worktree", "add", "-b", &branch, &wt_s]
    };
    if let Err(e) = git(&repo, &add) {
        // Halb angelegten Worktree und Branch wieder entfernen, sonst scheitert jeder neue Versuch.
        let _ = git(&repo, &["worktree", "remove", "--force", &wt_s]);
        let _ = fs::remove_dir_all(&wt);
        let _ = git(&repo, &["worktree", "prune"]);
        // Nur einen selbst angelegten Branch löschen, einen weiterverwendeten nicht (Commits!).
        if !branch_exists {
            let _ = git(&repo, &["branch", "-D", &branch]);
        }
        return Err(format!("Worktree konnte nicht angelegt werden:\n{e}"));
    }

    // War das Arbeitsverzeichnis ein Unterordner des Repos, denselben Unterordner im Worktree nehmen.
    // Pfade vorher auflösen (macOS: /var ist ein Verweis auf /private/var).
    let real = |p: &str| fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p));
    let rel = real(workdir).strip_prefix(real(&repo)).map(|p| p.to_path_buf()).unwrap_or_default();
    let cwd = wt.join(rel).to_string_lossy().to_string();
    Ok(Some((repo, wt_s, branch, base, cwd)))
}

/// Ziel-Branch fürs Pushen: der Upstream, sonst `origin`. Ohne Remote kein Push.
/// Gibt eine Meldung für die Oberfläche zurück.
fn push(repo: &str, target: &str) -> Result<String, String> {
    if target.is_empty() || target == "HEAD" {
        return Ok("Nicht gepusht (kein Branch ausgecheckt).".into());
    }
    if git(repo, &["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]).is_ok() {
        git(repo, &["push"]).map_err(|e| format!("Push fehlgeschlagen: {e}"))?;
        return Ok(format!("„{target}“ gepusht."));
    }
    let remotes = git(repo, &["remote"])?;
    if remotes.lines().any(|r| r.trim() == "origin") {
        git(repo, &["push", "-u", "origin", target]).map_err(|e| format!("Push fehlgeschlagen: {e}"))?;
        return Ok(format!("„{target}“ nach origin gepusht."));
    }
    Ok("Nicht gepusht (kein Remote eingerichtet).".into())
}

fn task_prompt(t: &Task) -> String {
    let mut p = format!("Aufgabe aus dem Kanban-Board des AI-Cockpits: {}\n", t.title);
    if !t.description.trim().is_empty() {
        p += &format!("\n{}\n", t.description.trim());
    }
    if !crate::paste::image_paths(&t.description).is_empty() {
        p += "\nDie Beschreibung enthält Bilder (`[Bild: <pfad>]`, z. B. Screenshots). Sieh sie dir mit dem \
              Read-Werkzeug an, bevor du anfängst.\n";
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

/// Gemeinsamer Doku-Teil für „Abschließen“ und „Nur zusammenführen“: Claude soll alles festhalten, was in der
/// Sitzung entstanden ist, nach den Vorgaben des Projekts. Eine Zeile (siehe `finish_prompt`).
const DOC_INSTRUCTION: &str = "Dokumentiere alles, was in dieser Sitzung gemacht wurde, nach den Vorgaben des Projekts \
     (CLAUDE.md, README, AGENTS.md o. Ä.: z. B. Roadmap/Changelog, Bedienungs- und Technik-Doku, Kommentare): neue \
     Funktionen, geänderte Abläufe, Entscheidungen samt Begründung, offene Punkte und bekannte Grenzen. Gibt es keine \
     Vorgaben, ergänze die vorhandene Doku (sonst das README) knapp. Ist schon alles dokumentiert, ändere nichts.";

/// Auftrag für „Nur zusammenführen“: dokumentieren und committen, danach führt das Cockpit zusammen.
/// Eine Zeile, weil er bei laufender Sitzung ins Terminal getippt wird.
fn merge_prompt(t: &Task) -> String {
    let branch = t.branch.as_deref().unwrap_or("diesem Branch");
    format!(
        "Die Aufgabe „{}“ wird gleich ins Haupt-Repository übernommen. 1) {DOC_INSTRUCTION} \
         2) Committe alles auf `{branch}`, bis `git status` sauber ist. Rückfragen nur mit AskUserQuestion; \
         solange etwas offen ist, nicht committen. Nicht selbst mergen oder pushen: Sobald du fertig bist, \
         führt das Cockpit den Branch automatisch zusammen. Fasse zum Schluss kurz zusammen, was du dokumentiert hast.",
        t.title
    )
}

/// Auftrag für den Abschluss: Review, Probleme beheben, committen. Eine Zeile, weil er bei
/// laufender Sitzung ins Terminal getippt wird (ein Zeilenumbruch würde ihn vorzeitig absenden).
fn finish_prompt(t: &Task) -> String {
    match (&t.branch, &t.base_branch) {
        (Some(branch), Some(base)) => format!(
            "Abschluss der Aufgabe „{}“. 1) Führe ein vollständiges Review aller Änderungen dieses Branches durch \
             (`git diff {base}...HEAD` und nicht committete Änderungen): Fehler, Randfälle, Sicherheit, Tests, \
             Dokumentation. 2) Behebe gefundene Probleme und lass vorhandene Tests und Builds laufen. \
             3) {DOC_INSTRUCTION} 4) Committe alles auf `{branch}`, bis `git status` sauber ist. Rückfragen nur mit AskUserQuestion; \
             solange etwas offen ist, nicht committen. Nicht selbst mergen oder pushen: Sobald du fertig bist, \
             führt das Cockpit den Branch automatisch ins Haupt-Repository zusammen und pusht. \
             Fasse zum Schluss kurz zusammen, was das Review ergeben hat.",
            t.title
        ),
        _ => format!(
            "Abschluss der Aufgabe „{}“. Führe ein vollständiges Review deiner Änderungen durch (Fehler, Randfälle, \
             Sicherheit, Tests, Dokumentation), behebe gefundene Probleme und lass vorhandene Tests und Builds \
             laufen. {DOC_INSTRUCTION} Rückfragen nur mit AskUserQuestion. Fasse zum Schluss kurz zusammen, was das Review ergeben hat.",
            t.title
        ),
    }
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

// ---------- Befehle ----------

/// Führt Git-lastige Arbeit außerhalb des Haupt-Threads aus. Synchrone Tauri-Befehle laufen
/// auf dem Haupt-Thread, der auch das Fenster zeichnet: Unter Windows dauern Git-Aufrufe
/// (Worktree anlegen, `git status` je Aufgabe) oft Sekunden, das Fenster meldete dann
/// „Keine Rückmeldung“. So bleibt die Oberfläche bedienbar, während Git arbeitet.
async fn off_main<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&AppHandle, &AppState) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        f(&app, &state)
    })
    .await
    .map_err(|e| format!("Interner Fehler: {e}"))?
}

/// Verhindert, dass dieselbe Aufgabe doppelt gestartet wird (z. B. Doppelklick), seit die
/// Befehle parallel im Hintergrund laufen: Starten/Löschen nacheinander abarbeiten.
static TASK_OPS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn changed(app: &AppHandle) {
    let _ = app.emit("tasks-changed", ());
}

/// Eingefügte Bilder löschen, die keine Aufgabe mehr erwähnt (siehe `paste.rs`).
/// Schonfrist ein Tag: Bilder in noch nicht gespeicherten Beschreibungen sollen bleiben.
fn cleanup_images(state: &AppState) {
    let store = state.tasks.lock().unwrap();
    crate::paste::cleanup_task_images(
        &crate::paste::task_image_dir(&state.data_dir),
        store.tasks.iter().map(|t| t.description.as_str()),
        std::time::Duration::from_secs(24 * 60 * 60),
    );
}

#[tauri::command]
pub async fn list_tasks(app: AppHandle) -> Result<Vec<Task>, String> {
    off_main(app, |_, state| {
        let mut list = state.tasks.lock().unwrap().tasks.clone();
        for t in list.iter_mut() {
            t.has_changes = has_changes(t);
        }
        Ok(list)
    })
    .await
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
        finish: None,
        finish_mode: FinishMode::Complete,
        finish_error: None,
        conflicts: vec![],
        has_changes: false,
    };
    state.tasks.lock().unwrap().put(t.clone())?;
    cleanup_images(&state);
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
    cleanup_images(&state);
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
pub async fn start_task(app: AppHandle, id: String) -> Result<SessionInfo, String> {
    off_main(app, move |app, state| {
        let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
        start(app, state, &id, None)
    })
    .await
}

/// Aufgabe starten, ohne Oberfläche (z. B. Auftrag vom Smartphone, `remote.rs`).
/// Blockiert, deshalb nur aus einem Hintergrund-Thread aufrufen.
pub fn start_blocking(app: &AppHandle, id: &str) -> Result<SessionInfo, String> {
    let state = app.state::<AppState>();
    let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
    start(app, &state, id, None)
}

/// Startet oder setzt die Sitzung der Aufgabe fort. `prompt`: Nachricht beim Fortsetzen
/// (neue Gespräche bekommen immer die Aufgabe selbst).
fn start(app: &AppHandle, state: &AppState, id: &str, prompt: Option<String>) -> Result<SessionInfo, String> {
    let mut t = state.tasks.lock().unwrap().get(id)?;
    // Läuft schon: nichts tun
    if let Some(sid) = &t.session_id {
        if let Some((info, _)) = state.sessions.meta(sid) {
            if info.status != crate::sessions::Status::Exited {
                return Ok(info);
            }
            let _ = state.sessions.close(app, sid);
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
            initial_prompt: if resume.is_some() { prompt } else { Some(task_prompt(&t)) },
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
    // Abschluss-Stand ggf. inzwischen gesetzt: aus dem Speicher übernehmen, nicht überschreiben
    let mut store = state.tasks.lock().unwrap();
    if let Ok(cur) = store.get(id) {
        t.finish = cur.finish;
        t.finish_error = cur.finish_error;
    }
    store.put(t)?;
    drop(store);
    changed(app);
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
pub async fn resolve_conflicts(app: AppHandle, id: String, files: Vec<String>) -> Result<(), String> {
    off_main(app, move |app, state| resolve(app, state, &id, &files)).await
}

fn resolve(app: &AppHandle, state: &AppState, id: &str, files: &[String]) -> Result<(), String> {
    let t = state.tasks.lock().unwrap().get(id)?;
    let repo = t.repo.clone().ok_or("Diese Aufgabe hat keinen Worktree.")?;
    let target = git(&repo, &["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|_| "main".into());
    let prompt = conflict_prompt(&target, files);
    let info = {
        let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
        start(app, state, id, None)?
    };
    set_conflicts(app, state, id, vec![]);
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

/// „Nur zusammenführen“: Claude dokumentiert die Sitzung und committet; ist Claude fertig, führt
/// `on_session_status` → `complete` den Branch zusammen (ohne Push).
#[tauri::command]
pub async fn merge_task(app: AppHandle, id: String) -> Result<(), String> {
    off_main(app, move |app, state| {
        let t = state.tasks.lock().unwrap().get(&id)?;
        if t.worktree.is_none() {
            return Err("Diese Aufgabe hat keinen Worktree.".into());
        }
        let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
        request(app, state, &id, FinishMode::Merge, merge_prompt(&t))
    })
    .await
}

fn set_conflicts(app: &AppHandle, state: &AppState, id: &str, files: Vec<String>) {
    let mut store = state.tasks.lock().unwrap();
    if let Ok(mut t) = store.get(id) {
        t.conflicts = files;
        let _ = store.put(t);
    }
    drop(store);
    changed(app);
}

/// Führt zusammen und räumt auf. Gibt (Repo, Ziel-Branch) zurück.
fn merge(app: &AppHandle, state: &AppState, id: &str) -> Result<(String, String), String> {
    let mut t = state.tasks.lock().unwrap().get(id)?;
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
    let mut cmd = git_cmd();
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
        let _ = state.sessions.close(app, sid);
    }
    let _ = git(&repo, &["worktree", "remove", &wt]);
    let _ = git(&repo, &["branch", "-d", &branch]);
    t.merged = true;
    t.state = TaskState::Done;
    t.worktree = None;
    t.folders = vec![];
    t.session_id = None;
    t.finish = None;
    t.finish_error = None;
    t.conflicts = vec![];
    state.tasks.lock().unwrap().put(t)?;
    changed(app);
    Ok((repo, target))
}

/// „Abschließen“: Claude bekommt den Auftrag für Review und Commit. Ist Claude damit fertig,
/// führt `on_session_status` zusammen und pusht (ohne Worktree: nur als erledigt markieren).
#[tauri::command]
pub async fn finish_task(app: AppHandle, id: String) -> Result<(), String> {
    off_main(app, move |app, state| {
        let t = state.tasks.lock().unwrap().get(&id)?;
        let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
        request(app, state, &id, FinishMode::Complete, finish_prompt(&t))
    })
    .await
}

/// Schickt Claude den Auftrag für Abschließen bzw. „Nur zusammenführen“ und merkt sich den Stand.
fn request(app: &AppHandle, state: &AppState, id: &str, mode: FinishMode, prompt: String) -> Result<(), String> {
    use crate::sessions::Status;
    let mut t = state.tasks.lock().unwrap().get(id)?;
    if t.merged {
        return Err("Diese Aufgabe ist schon zusammengeführt.".into());
    }
    if t.finish.is_some() {
        return Err("Für diese Aufgabe läuft schon ein Abschluss bzw. eine Übernahme.".into());
    }
    let running = t
        .session_id
        .as_deref()
        .and_then(|sid| state.sessions.meta(sid))
        .map(|(info, _)| info)
        .filter(|info| info.status != Status::Exited);
    if let Some(info) = &running {
        if info.status != Status::Waiting {
            return Err("Claude ist in dieser Sitzung noch beschäftigt oder wartet auf eine Antwort. \
                        Bitte erst weitermachen, wenn die Sitzung fertig ist."
                .into());
        }
    }
    // Stand vor dem Absenden setzen, damit der Statuswechsel nicht verpasst wird.
    t.finish = Some(Finish::Requested);
    t.finish_mode = mode;
    t.finish_error = None;
    t.conflicts = vec![];
    state.tasks.lock().unwrap().put(t)?;
    changed(app);

    let result = match running {
        Some(info) => type_into(state, &info.id, &prompt),
        None => start(app, state, id, Some(prompt)).map(|_| ()),
    };
    if let Err(e) = result {
        set_finish(app, state, id, None, Some(e.clone()));
        return Err(e);
    }
    Ok(())
}

/// Abschluss abbrechen (die Sitzung selbst läuft weiter).
#[tauri::command]
pub fn cancel_finish(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    set_finish(&app, &state, &id, None, None);
    Ok(())
}

fn set_finish(app: &AppHandle, state: &AppState, id: &str, finish: Option<Finish>, error: Option<String>) {
    let mut store = state.tasks.lock().unwrap();
    if let Ok(mut t) = store.get(id) {
        t.finish = finish;
        t.finish_error = error;
        let _ = store.put(t);
    }
    drop(store);
    changed(app);
}

/// Nachricht in eine laufende Claude-Sitzung tippen und absenden. Als „Einfügen“ (bracketed
/// paste) und Enter etwas später, damit Claude Code den Text nicht als Tastendrücke deutet.
fn type_into(state: &AppState, session_id: &str, text: &str) -> Result<(), String> {
    state.sessions.write(session_id, &format!("\x1b[200~{text}\x1b[201~"))?;
    let sessions = state.sessions.clone();
    let sid = session_id.to_string();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(400));
        let _ = sessions.write(&sid, "\r");
    });
    Ok(())
}

/// Vom Sitzungskern bei jedem Statuswechsel aufgerufen: treibt „Abschließen“ voran.
pub fn on_session_status(app: &AppHandle, session_id: &str, status: crate::sessions::Status) {
    use crate::sessions::Status;
    let state = app.state::<AppState>();
    let mut store = state.tasks.lock().unwrap();
    let Some(t) = store
        .tasks
        .iter_mut()
        .find(|t| t.session_id.as_deref() == Some(session_id) && t.finish.is_some())
    else {
        return;
    };
    let id = t.id.clone();
    let mut finalize = false;
    match (t.finish, status) {
        (Some(Finish::Requested), Status::Working) => t.finish = Some(Finish::Reviewing),
        (Some(Finish::Reviewing), Status::Waiting) => {
            t.finish = None;
            finalize = true;
        }
        (_, Status::Exited) => {
            t.finish = None;
            t.finish_error = Some(match t.finish_mode {
                FinishMode::Complete => "Die Sitzung wurde beendet, bevor der Abschluss fertig war.".into(),
                FinishMode::Merge => "Die Sitzung wurde beendet, bevor das Zusammenführen fertig war.".into(),
            });
        }
        _ => return,
    }
    let _ = store.save();
    drop(store);
    changed(app);
    if finalize {
        let app = app.clone();
        // Git (vor allem Push) kann dauern: nicht im Thread der Statusüberwachung.
        std::thread::spawn(move || complete(&app, &id));
    }
}

/// Letzter Schritt von „Abschließen“ bzw. „Nur zusammenführen“: zusammenführen (und beim Abschließen
/// pushen), Ergebnis als Mitteilung.
fn complete(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    let Ok(t) = state.tasks.lock().unwrap().get(id) else { return };
    let merging = t.finish_mode == FinishMode::Merge;
    let (done_title, fail_title) = if merging { ("Zusammengeführt", "Zusammenführen nicht möglich") } else { ("Abgeschlossen", "Abschließen nicht möglich") };
    let result = if t.worktree.is_some() {
        merge(app, &state, id).map(|(repo, target)| {
            let pushed = if merging { Ok(String::new()) } else { push(&repo, &target) };
            (format!("In „{target}“ zusammengeführt."), pushed)
        })
    } else {
        let mut store = state.tasks.lock().unwrap();
        let mut done = t.clone();
        done.state = TaskState::Done;
        let r = store.put(done);
        drop(store);
        changed(app);
        r.map(|_| ("Review fertig, als erledigt markiert.".to_string(), Ok(String::new())))
    };
    match result {
        Ok((msg, Ok(pushed))) => {
            notify(app, &format!("{done_title}: {}", t.title), format!("{msg} {pushed}").trim());
        }
        Ok((msg, Err(e))) => {
            set_finish(app, &state, id, None, Some(e.clone()));
            notify(app, &format!("Abgeschlossen, Push fehlgeschlagen: {}", t.title), &format!("{msg}\n{e}"));
        }
        Err(e) => {
            // Konflikte lesbar melden und merken; die Karte bietet dann „Konflikte lösen“ an.
            let e = match e.strip_prefix(MERGE_CONFLICT) {
                Some(files) => {
                    let files: Vec<String> = files.lines().map(String::from).collect();
                    let text = format!(
                        "Konflikte beim Zusammenführen in: {}. Über „Konflikte lösen“ kann Claude sie lösen, danach erneut {}.",
                        files.join(", "),
                        if merging { "übernehmen" } else { "abschließen" }
                    );
                    set_conflicts(app, &state, id, files);
                    text
                }
                None => e,
            };
            set_finish(app, &state, id, None, Some(e.clone()));
            notify(app, &format!("{fail_title}: {}", t.title), &e);
        }
    }
}

/// Aufgabe löschen. Mit Worktree: Sitzung beenden, Worktree und Branch verwerfen.
#[tauri::command]
pub async fn delete_task(app: AppHandle, id: String) -> Result<(), String> {
    off_main(app, move |app, state| {
        let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
        delete(app, state, &id)
    })
    .await
}

fn delete(app: &AppHandle, state: &AppState, id: &str) -> Result<(), String> {
    let t = state.tasks.lock().unwrap().get(id)?;
    if let Some(sid) = &t.session_id {
        let _ = state.sessions.close(app, sid);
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
    cleanup_images(state);
    changed(app);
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
            base_branch: None, merged: false, finish: None, finish_mode: FinishMode::Complete, finish_error: None,
            conflicts: vec![],
            has_changes: false,
        };
        let (repo, wt, branch, _base, cwd) =
            create_worktree(&task, &sub.to_string_lossy()).unwrap().unwrap();
        assert_eq!(branch, "ai-cockpit/neue-funktion-abcdef");
        assert!(Path::new(&cwd).ends_with(".worktrees/neue-funktion-abcdef/app"));
        assert!(Path::new(&cwd).join("a.txt").exists());
        // Worktree-Ordner taucht im Haupt-Repo nicht als Änderung auf
        assert_eq!(git(&repo, &["status", "--porcelain"]).unwrap(), "");
        // „Nur zusammenführen“ nur, wenn es etwas gibt: frisch nichts, nach einem Commit schon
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
    fn pushen() {
        let dir = std::env::temp_dir().join(format!("aic-push-{}", uuid::Uuid::new_v4()));
        let remote = dir.join("remote.git");
        let local = dir.join("local");
        fs::create_dir_all(&local).unwrap();
        let (r, l) = (remote.to_string_lossy().to_string(), local.to_string_lossy().to_string());
        git(&dir.to_string_lossy(), &["init", "-q", "--bare", &r]).unwrap();
        git(&l, &["init", "-q", "-b", "main"]).unwrap();
        fs::write(local.join("a.txt"), "x").unwrap();
        git(&l, &["add", "."]).unwrap();
        git(&l, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "init"]).unwrap();
        // Ohne Remote: nichts tun
        assert!(push(&l, "main").unwrap().contains("kein Remote"));
        // Mit origin, ohne Upstream: setzt Upstream
        git(&l, &["remote", "add", "origin", &r]).unwrap();
        assert!(push(&l, "main").unwrap().contains("origin"));
        assert_eq!(git(&r, &["rev-parse", "main"]).unwrap(), git(&l, &["rev-parse", "HEAD"]).unwrap());
        // Mit Upstream: einfacher Push
        fs::write(local.join("b.txt"), "y").unwrap();
        git(&l, &["add", "."]).unwrap();
        git(&l, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "b"]).unwrap();
        assert!(push(&l, "main").unwrap().starts_with("„main“ gepusht"));
        assert_eq!(git(&r, &["rev-parse", "main"]).unwrap(), git(&l, &["rev-parse", "HEAD"]).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn worktree_trotz_resten_eines_abgebrochenen_versuchs() {
        let dir = std::env::temp_dir().join(format!("aic-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let d = dir.to_string_lossy().to_string();
        git(&d, &["init", "-q"]).unwrap();
        fs::write(dir.join("a.txt"), "x").unwrap();
        git(&d, &["add", "."]).unwrap();
        git(&d, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "init"]).unwrap();
        let task = Task {
            id: "abcdef123".into(), project_id: "p".into(), title: "Rest".into(),
            description: String::new(), created_at: 0, state: TaskState::Open, session_id: None,
            claude_id: None, folders: vec![], repo: None, worktree: None, branch: None,
            base_branch: None, merged: false, finish: None, finish_mode: FinishMode::Complete, finish_error: None,
            conflicts: vec![],
            has_changes: false,
        };
        // Übrig vom gescheiterten Versuch: Branch und halber Worktree-Ordner
        git(&d, &["branch", "ai-cockpit/rest-abcdef"]).unwrap();
        fs::create_dir_all(dir.join(".worktrees/rest-abcdef/halb")).unwrap();
        let (_repo, wt, branch, _base, _cwd) = create_worktree(&task, &d).unwrap().unwrap();
        assert_eq!(branch, "ai-cockpit/rest-abcdef");
        assert!(Path::new(&wt).join("a.txt").exists());
        assert!(!Path::new(&wt).join("halb").exists());
        let _ = fs::remove_dir_all(&dir);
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
            base_branch: None, merged: false, has_changes: false, finish: None, finish_error: None,
            finish_mode: FinishMode::Complete, conflicts: vec![],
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
    fn abschluss_auftrag_einzeilig() {
        let mut t = Task {
            id: "x".into(), project_id: "p".into(), title: "T".into(), description: String::new(),
            created_at: 0, state: TaskState::Started, session_id: None, claude_id: None, folders: vec![],
            repo: None, worktree: None, branch: Some("ai-cockpit/t".into()), base_branch: Some("main".into()),
            merged: false, finish: None, finish_mode: FinishMode::Complete, finish_error: None, conflicts: vec![],
            has_changes: false,
        };
        let p = finish_prompt(&t);
        assert!(!p.contains('\n') && p.contains("main...HEAD") && p.contains("ai-cockpit/t"));
        t.branch = None;
        assert!(!finish_prompt(&t).contains('\n'));
    }

    #[test]
    fn uebernehmen_auftrag_dokumentiert() {
        let t = Task {
            id: "x".into(), project_id: "p".into(), title: "T".into(), description: String::new(),
            created_at: 0, state: TaskState::Started, session_id: None, claude_id: None, folders: vec![],
            repo: None, worktree: None, branch: Some("ai-cockpit/t".into()), base_branch: Some("main".into()),
            merged: false, finish: None, finish_mode: FinishMode::Merge, finish_error: None, conflicts: vec![],
            has_changes: false,
        };
        let p = merge_prompt(&t);
        assert!(!p.contains('\n') && p.contains("Dokumentiere") && p.contains("ai-cockpit/t"));
        assert!(finish_prompt(&t).contains("Dokumentiere"));
        // Ältere tasks.json ohne die neuen Felder lassen sich weiter laden
        let alt = r#"{"id":"a","projectId":"p","title":"T","createdAt":0,"state":"started"}"#;
        let t: Task = serde_json::from_str(alt).unwrap();
        assert_eq!(t.finish_mode, FinishMode::Complete);
        assert!(t.conflicts.is_empty());
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Login-Fehler beheben!"), "login-fehler-beheben");
        assert_eq!(slug("Größe ändern"), "groesse-aendern");
        assert_eq!(slug("???"), "aufgabe");
    }
}
