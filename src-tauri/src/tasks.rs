//! Kanban-Aufgaben. Jede gestartete Aufgabe bekommt eine eigene Claude-Sitzung,
//! bei Git-Projekten in einem eigenen Worktree (zweite Arbeitskopie auf eigenem
//! Branch), damit parallele Aufgaben sich nicht in die Quere kommen.
//!
//! Worktrees liegen in `<repo>/.worktrees/<name>` und werden lokal über
//! `.git/info/exclude` ignoriert (keine Änderung an Dateien des Repos).
//! Weil sie im Repo liegen, gilt Claudes Ordner-Vertrauen des Repos auch dort.
//!
//! Wie eine Aufgabe abgeschlossen wird (Review, Doku, Commit, Zusammenführen, Push), entscheidet jedes
//! Projekt selbst in seinen Vorgaben (CLAUDE.md, AGENTS.md …); das Cockpit führt nichts zusammen.
//! Ob ein solcher Ablauf beschrieben ist, prüft `workflow.rs` beim Start einer Aufgabe.

use crate::sessions::{claude_transcript_exists, claude_transcript_path, clean_choice, hook_settings_json, valid_mode, valid_model, SessionInfo, StartOptions};
use crate::AppState;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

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
    /// Vom Nutzer als erledigt markiert oder von Claude fertig gemeldet (`auto_done`)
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
    /// Letzte Aktion (angelegt, bearbeitet, gestartet, Status gesetzt, Aktivität der beendeten Sitzung), Unix-Sekunden.
    /// Bei laufender Sitzung ist deren `last_activity` neuer; die Oberfläche nimmt den späteren Wert.
    #[serde(default)]
    pub last_activity: u64,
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
    /// Nur ältere Aufgaben: vom früheren „Abschließen“/„Nur zusammenführen“ des Cockpits zusammengeführt (Anzeige)
    #[serde(default)]
    pub merged: bool,
    /// Von Claude fertig gemeldet (Schlusszeile `DONE_LINE`), nicht vom Nutzer erledigt. Nur solche Aufgaben
    /// öffnet eine neue Nachricht in der Sitzung wieder.
    #[serde(default)]
    pub auto_done: bool,
    /// Erledigte Aufgabe archiviert: im Kanban ausgeblendet, außer der Filter „Archiv“ ist an.
    /// Gilt nur zusammen mit `Done`; „Wieder öffnen“ hebt es auf.
    #[serde(default)]
    pub archived: bool,
    /// Angeheftet: steht in ihrer Kanban-Spalte (und mit ihrer Sitzung in der Liste) oben, abgegrenzt vom Rest
    #[serde(default)]
    pub pinned: bool,
    /// Modell und Modus für Claude beim Start (None = Standard), siehe `sessions::valid_model`/`valid_mode`
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
    /// Skill, mit dem die Aufgabe startet (Startnachricht beginnt mit `/<skill>`), siehe `skills::valid_skill`
    #[serde(default)]
    pub skill: Option<String>,
    /// Nur für die Oberfläche, beim Auflisten berechnet: Gibt es im Worktree etwas zu übernehmen
    /// (neue Commits auf dem Branch oder noch nicht committete Änderungen)?
    #[serde(default, skip_deserializing)]
    pub has_changes: bool,
}

impl Task {
    /// Offen und nie gestartet: keine Sitzung, kein Gespräch, kein Worktree – beim Löschen geht keine Arbeit verloren.
    pub fn never_started(&self) -> bool {
        self.state == TaskState::Open
            && self.session_id.is_none()
            && self.claude_id.is_none()
            && self.worktree.is_none()
            && self.folders.is_empty()
    }
}

#[derive(Default)]
pub struct TaskStore {
    pub tasks: Vec<Task>,
    path: PathBuf,
}

impl TaskStore {
    pub fn load(path: PathBuf) -> TaskStore {
        let mut tasks: Vec<Task> = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        // Aufgaben aus älteren Versionen: letzte Änderung des Gesprächs, sonst Anlegezeit
        for t in tasks.iter_mut().filter(|t| t.last_activity == 0) {
            t.last_activity = t.claude_id.as_deref().and_then(transcript_time).unwrap_or(0).max(t.created_at);
        }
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

/// Wann wurde das Gespräch zuletzt fortgeschrieben (Änderungszeit der Verlaufsdatei)?
fn transcript_time(claude_id: &str) -> Option<u64> {
    let modified = fs::metadata(claude_transcript_path(claude_id)?).ok()?.modified().ok()?;
    modified.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

/// Sitzung beendet oder geschlossen: ihre letzte Aktivität an der Aufgabe festhalten.
pub fn session_ended(app: &AppHandle, session_id: &str, at: u64) {
    let state = app.state::<AppState>();
    let mut store = state.tasks.lock().unwrap();
    let Some(t) = store.tasks.iter_mut().find(|t| t.session_id.as_deref() == Some(session_id)) else { return };
    if t.last_activity >= at {
        return;
    }
    t.last_activity = at;
    if let Err(e) = store.save() {
        eprintln!("Aufgaben konnten nicht gespeichert werden: {e}");
    }
    drop(store);
    changed(app);
}

/// Schlusszeile, mit der Claude eine Aufgabe fertig meldet (verlangt in `task_prompt`).
const DONE_LINE: &str = "AUFGABE ERLEDIGT";

/// Was ein Hook-Ereignis der Sitzung für ihre Aufgabe bedeutet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TaskSignal {
    /// Claude hat die Aufgabe ausdrücklich fertig gemeldet
    Finished,
    /// Neue Nachricht an Claude: Es geht weiter
    Resumed,
}

/// Endet die Antwort mit der Schlusszeile? Nur als eigene, letzte Zeile (Hervorhebung, Haken und Punkt erlaubt):
/// Sätze wie „noch nicht erledigt“ oder Text danach (z. B. eine Frage) zählen nicht.
fn reports_done(reply: &str) -> bool {
    let Some(line) = reply.lines().rev().map(str::trim).find(|l| !l.is_empty()) else { return false };
    line.trim_matches(|c: char| c.is_whitespace() || "*_`#>.!✅✓✔\u{fe0f}".contains(c)).eq_ignore_ascii_case(DONE_LINE)
}

/// Leitet aus einem Hook-Ereignis das Signal für die Aufgabe ab. None = nichts ändern.
pub fn signal_for_event(v: &serde_json::Value) -> Option<TaskSignal> {
    let field = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("");
    match field("hook_event_name") {
        "UserPromptSubmit" => Some(TaskSignal::Resumed),
        "Stop" if reports_done(field("last_assistant_message")) => Some(TaskSignal::Finished),
        _ => None,
    }
}

/// Signal auf die Aufgabe anwenden. `true` = geändert.
fn apply_signal(t: &mut Task, signal: TaskSignal) -> bool {
    match (signal, t.state) {
        (TaskSignal::Finished, TaskState::Started) => {
            t.state = TaskState::Done;
            t.auto_done = true;
        }
        (TaskSignal::Resumed, TaskState::Done) if t.auto_done => {
            t.state = TaskState::Started;
            t.auto_done = false;
            t.archived = false;
        }
        _ => return false,
    }
    t.last_activity = now();
    true
}

/// Signal einer Sitzung an ihre Aufgabe weitergeben (Sitzungen ohne Aufgabe: nichts).
pub fn session_signal(app: &AppHandle, session_id: &str, signal: TaskSignal) {
    let state = app.state::<AppState>();
    let mut store = state.tasks.lock().unwrap();
    let Some(t) = store.tasks.iter_mut().find(|t| t.session_id.as_deref() == Some(session_id)) else { return };
    if !apply_signal(t, signal) {
        return;
    }
    if let Err(e) = store.save() {
        eprintln!("Aufgaben konnten nicht gespeichert werden: {e}");
    }
    drop(store);
    changed(app);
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

pub(crate) fn git(dir: &str, args: &[&str]) -> Result<String, String> {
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

fn task_prompt(t: &Task) -> String {
    // Mit Skill: Claude Code startet ihn direkt (`/skill Auftrag …`), der Rest der Nachricht ist sein Auftrag
    let skill = t.skill.as_deref().filter(|s| crate::skills::valid_skill(s)).map(|s| format!("/{s} ")).unwrap_or_default();
    let mut p = format!("{skill}Aufgabe aus dem Kanban-Board des AI-Cockpits: {}\n", t.title);
    if !t.description.trim().is_empty() {
        p += &format!("\n{}\n", t.description.trim());
    }
    if !crate::paste::image_paths(&t.description).is_empty() {
        p += "\nDie Beschreibung enthält Bilder (`[Bild: <pfad>]`, z. B. Screenshots). Sieh sie dir mit dem \
              Read-Werkzeug an, bevor du anfängst.\n";
    }
    if let (Some(branch), Some(base)) = (&t.branch, &t.base_branch) {
        p += &format!(
            "\nDu arbeitest in einem eigenen Git-Worktree auf dem Branch `{branch}` (abgezweigt von `{base}`){repo}. \
             Bleib in diesem Ordner. Wie die Aufgabe abgeschlossen wird (z. B. Review, Doku, Commit, \
             Zusammenführen in `{base}`, Push), richtet sich nach den Vorgaben des Projekts (CLAUDE.md, AGENTS.md o. Ä.); \
             das Cockpit führt nichts selbst zusammen. Entferne den Worktree nicht selbst, das geschieht beim \
             Löschen der Aufgabe im Cockpit. Fasse zum Schluss kurz zusammen, was du gemacht hast.",
            repo = t.repo.as_deref().map(|r| format!("; das Haupt-Repository liegt in `{r}`")).unwrap_or_default()
        );
        p += "\n";
    }
    p += &format!(
        "\nIst die Aufgabe vollständig fertig (einschließlich des Abschlusses nach den Vorgaben des Projekts), melde das \
         ausdrücklich: Schreib als allerletzte Zeile deiner Antwort, allein und wörtlich, `{DONE_LINE}`. Das Cockpit \
         setzt die Aufgabe dann auf „Erledigt“. Lass die Zeile weg, solange etwas offen ist, du auf eine Antwort oder \
         Freigabe wartest oder etwas fehlgeschlagen ist. Das gilt auch nach späteren Nachrichten in dieser Sitzung."
    );
    p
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
        // Je Aufgabe mit Worktree zwei Git-Aufrufe. Nacheinander dauerte das unter Windows (langsamer
        // Prozessstart) bei vielen Aufgaben Sekunden, und nach jedem Klick im Kanban passierte so lange
        // sichtbar nichts. Deshalb parallel, in höchstens `PARALLEL` Threads.
        const PARALLEL: usize = 8;
        let todo: Vec<&mut Task> = list.iter_mut().filter(|t| t.worktree.is_some() && !t.merged).collect();
        let per = todo.len().div_ceil(PARALLEL).max(1);
        let mut todo = todo;
        std::thread::scope(|s| {
            while !todo.is_empty() {
                let rest = todo.split_off(per.min(todo.len()));
                let chunk = std::mem::replace(&mut todo, rest);
                s.spawn(move || {
                    for t in chunk {
                        t.has_changes = has_changes(t);
                    }
                });
            }
        });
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
pub async fn create_task(
    app: AppHandle,
    project_id: String,
    title: String,
    description: String,
    model: Option<String>,
    mode: Option<String>,
    skill: Option<String>,
) -> Result<Task, String> {
    off_main(app, move |app, state| {
        let mut t = create(app, state, project_id, title, description)?;
        if model.is_some() || mode.is_some() || skill.is_some() {
            t.model = clean_choice(model, valid_model);
            t.mode = clean_choice(mode, valid_mode);
            t.skill = clean_choice(skill, crate::skills::valid_skill);
            state.tasks.lock().unwrap().put(t.clone())?;
        }
        Ok(t)
    })
    .await
}

/// Aufgabe anlegen, ohne Oberfläche (Auftrag vom Smartphone, `remote.rs`; läuft schon im Hintergrund).
pub fn create_blocking(app: &AppHandle, project_id: String, title: String, description: String) -> Result<Task, String> {
    create(app, &app.state::<AppState>(), project_id, title, description)
}

fn create(app: &AppHandle, state: &AppState, project_id: String, title: String, description: String) -> Result<Task, String> {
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
        last_activity: now(),
        state: TaskState::Open,
        session_id: None,
        claude_id: None,
        folders: vec![],
        repo: None,
        worktree: None,
        branch: None,
        base_branch: None,
        merged: false,
        auto_done: false,
        archived: false,
        pinned: false,
        model: None,
        mode: None,
        skill: None,
        has_changes: false,
    };
    state.tasks.lock().unwrap().put(t.clone())?;
    cleanup_images(state);
    changed(app);
    Ok(t)
}

#[tauri::command]
pub async fn update_task(
    app: AppHandle,
    id: String,
    title: String,
    description: String,
    model: Option<String>,
    mode: Option<String>,
    skill: Option<String>,
) -> Result<(), String> {
    off_main(app, move |app, state| {
        let mut store = state.tasks.lock().unwrap();
        let mut t = store.get(&id)?;
        t.title = title.trim().to_string();
        t.description = description.trim().to_string();
        t.model = clean_choice(model, valid_model);
        t.mode = clean_choice(mode, valid_mode);
        t.skill = clean_choice(skill, crate::skills::valid_skill);
        t.last_activity = now();
        store.put(t)?;
        drop(store);
        cleanup_images(state);
        changed(app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_task_state(app: AppHandle, id: String, task_state: TaskState) -> Result<(), String> {
    off_main(app, move |app, _| set_state_blocking(app, &id, task_state).map(|_| ())).await
}

/// Status einer Aufgabe setzen (auch vom Smartphone). Gibt die geänderte Aufgabe zurück.
pub fn set_state_blocking(app: &AppHandle, id: &str, task_state: TaskState) -> Result<Task, String> {
    let state = app.state::<AppState>();
    let mut store = state.tasks.lock().unwrap();
    let mut t = store.get(id)?;
    t.state = task_state;
    t.auto_done = false;
    t.last_activity = now();
    if task_state != TaskState::Done {
        t.archived = false;
    }
    store.put(t.clone())?;
    drop(store);
    changed(app);
    Ok(t)
}

/// Erledigte Aufgaben archivieren bzw. zurückholen (mehrere auf einmal, z. B. „Alle archivieren“).
/// Nicht erledigte Aufgaben werden übersprungen: Archiviert wird nur, was fertig ist.
#[tauri::command]
pub async fn set_tasks_archived(app: AppHandle, ids: Vec<String>, archived: bool) -> Result<(), String> {
    off_main(app, move |app, state| {
        let mut store = state.tasks.lock().unwrap();
        let mut any = false;
        for t in store.tasks.iter_mut() {
            if ids.contains(&t.id) && t.state == TaskState::Done && t.archived != archived {
                t.archived = archived;
                any = true;
            }
        }
        if any {
            store.save()?;
        }
        drop(store);
        if any {
            changed(app);
        }
        Ok(())
    })
    .await
}

/// Aufgabe anheften bzw. lösen (Kanban und Liste zeigen angeheftete oben).
#[tauri::command]
pub async fn set_task_pinned(app: AppHandle, id: String, pinned: bool) -> Result<(), String> {
    off_main(app, move |app, state| {
        let mut store = state.tasks.lock().unwrap();
        let t = store.tasks.iter_mut().find(|t| t.id == id).ok_or("Aufgabe nicht gefunden")?;
        if t.pinned == pinned {
            return Ok(());
        }
        t.pinned = pinned;
        store.save()?;
        drop(store);
        changed(app);
        Ok(())
    })
    .await
}

/// Startet die Aufgabe: Worktree anlegen (bei Git), Claude-Sitzung mit der Aufgabe starten.
/// Hat die Aufgabe schon ein Gespräch, wird es fortgesetzt.
#[tauri::command]
pub async fn start_task(app: AppHandle, id: String) -> Result<SessionInfo, String> {
    off_main(app, move |app, state| {
        let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
        start(app, state, &id)
    })
    .await
}

/// Aufgabe starten, ohne Oberfläche (z. B. Auftrag vom Smartphone, `remote.rs`).
/// Blockiert, deshalb nur aus einem Hintergrund-Thread aufrufen.
pub fn start_blocking(app: &AppHandle, id: &str) -> Result<SessionInfo, String> {
    let state = app.state::<AppState>();
    let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
    start(app, &state, id)
}

/// Startet oder setzt die Sitzung der Aufgabe fort (neue Gespräche bekommen die Aufgabe als Startnachricht).
fn start(app: &AppHandle, state: &AppState, id: &str) -> Result<SessionInfo, String> {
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
    crate::drives::usable_folders(&project_folders)?;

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
            pinned: false,
            initial_prompt: if resume.is_some() { None } else { Some(task_prompt(&t)) },
            temporary: false,
            model: t.model.clone(),
            mode: t.mode.clone(),
            claude_id: resume,
            project_id: t.project_id.clone(),
            title: format!("☰ {}", t.title),
            agent: "claude".into(),
            folders: crate::drives::usable_folders(&t.folders)?,
            cols: 120,
            rows: 36,
            events_dir: state.data_dir.join("events"),
            settings_file,
        },
    )?;
    t.session_id = Some(info.id.clone());
    t.claude_id = state.sessions.meta(&info.id).and_then(|(_, c)| c);
    t.state = TaskState::Started;
    t.auto_done = false;
    t.last_activity = now();
    t.archived = false;
    state.tasks.lock().unwrap().put(t)?;
    changed(app);
    Ok(info)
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

/// Noch nicht gestartete Aufgabe löschen (Sprachassistent, `remote::perform`; läuft schon im Hintergrund).
/// Geprüft wird unter der Sperre, damit eine eben erst gestartete Aufgabe nicht samt Worktree verschwindet.
pub fn delete_unstarted_blocking(app: &AppHandle, id: &str) -> Result<Task, String> {
    let state = app.state::<AppState>();
    let _ops = TASK_OPS.lock().unwrap_or_else(|e| e.into_inner());
    let t = state.tasks.lock().unwrap().get(id)?;
    if !t.never_started() {
        return Err("Die Aufgabe wurde schon gestartet. Bitte im Kanban-Board löschen.".into());
    }
    delete(app, &state, id)?;
    Ok(t)
}

fn delete(app: &AppHandle, state: &AppState, id: &str) -> Result<(), String> {
    let t = state.tasks.lock().unwrap().get(id)?;
    if let Some(sid) = &t.session_id {
        let _ = state.sessions.close(app, sid);
        crate::browser::forget(app, sid);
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
            description: String::new(), created_at: 0, last_activity: 0, state: TaskState::Open, session_id: None,
            claude_id: None, folders: vec![], repo: None, worktree: None, branch: None,
            base_branch: None, merged: false, auto_done: false, archived: false, pinned: false, model: None, mode: None, skill: None,
            has_changes: false,
        };
        // Nie gestartet: nur offen und ohne jede Spur einer Sitzung
        assert!(task.never_started());
        assert!(!Task { state: TaskState::Done, ..task.clone() }.never_started());
        assert!(!Task { session_id: Some("s".into()), ..task.clone() }.never_started());
        assert!(!Task { claude_id: Some("c".into()), ..task.clone() }.never_started());
        assert!(!Task { worktree: Some("/w".into()), ..task.clone() }.never_started());
        assert!(!Task { folders: vec!["/p".into()], ..task.clone() }.never_started());
        let (repo, wt, branch, _base, cwd) =
            create_worktree(&task, &sub.to_string_lossy()).unwrap().unwrap();
        assert_eq!(branch, "ai-cockpit/neue-funktion-abcdef");
        assert!(Path::new(&cwd).ends_with(".worktrees/neue-funktion-abcdef/app"));
        assert!(Path::new(&cwd).join("a.txt").exists());
        // Worktree-Ordner taucht im Haupt-Repo nicht als Änderung auf
        assert_eq!(git(&repo, &["status", "--porcelain"]).unwrap(), "");
        // Änderungen erkennen: frisch nichts, nach einer Änderung bzw. einem Commit schon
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
            description: String::new(), created_at: 0, last_activity: 0, state: TaskState::Open, session_id: None,
            claude_id: None, folders: vec![], repo: None, worktree: None, branch: None,
            base_branch: None, merged: false, auto_done: false, archived: false, pinned: false, model: None, mode: None, skill: None,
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
            description: String::new(), created_at: 0, last_activity: 0, state: TaskState::Open, session_id: None,
            claude_id: None, folders: vec![], repo: None, worktree: None, branch: None,
            base_branch: None, merged: false, auto_done: false, archived: false, pinned: false, model: None, mode: None, skill: None, has_changes: false,
        };
        let (repo, wt, _branch, base, cwd) = create_worktree(&task, &d).unwrap().unwrap();
        assert_ne!(base, "HEAD");
        assert_eq!(git(&repo, &["log", "--format=%s"]).unwrap(), "Erster Stand");
        assert!(Path::new(&cwd).join("a.txt").exists());
        assert_eq!(git(&repo, &["status", "--porcelain"]).unwrap(), "");
        git(&repo, &["worktree", "remove", &wt]).unwrap();
        let _ = fs::remove_dir_all(&dir);
    }

    fn aufgabe(state: &str) -> Task {
        serde_json::from_str(&format!(r#"{{"id":"a","projectId":"p","title":"T","createdAt":0,"state":"{state}"}}"#)).unwrap()
    }

    #[test]
    fn fertigmeldung_erkennen() {
        for ja in ["AUFGABE ERLEDIGT", "Alles gepusht.\n\n**AUFGABE ERLEDIGT**\n", "Text\r\n✅ Aufgabe erledigt.\r\n", "`AUFGABE ERLEDIGT`"] {
            assert!(reports_done(ja), "{ja}");
        }
        for nein in [
            "",
            "Aufgabe noch nicht erledigt",
            "AUFGABE ERLEDIGT?",
            "Die Zeile AUFGABE ERLEDIGT folgt später.",
            "AUFGABE ERLEDIGT\n\nSoll ich noch pushen?",
        ] {
            assert!(!reports_done(nein), "{nein}");
        }
        // Die Startnachricht verlangt genau die Zeile, die erkannt wird – auch ohne Git
        assert!(task_prompt(&aufgabe("open")).contains(&format!("`{DONE_LINE}`")));
    }

    #[test]
    fn signale_aus_hook_ereignissen() {
        let s = |v| signal_for_event(&v);
        let fertig = "Fertig.\n\nAUFGABE ERLEDIGT";
        assert_eq!(s(serde_json::json!({"hook_event_name": "Stop", "last_assistant_message": fertig})), Some(TaskSignal::Finished));
        assert_eq!(s(serde_json::json!({"hook_event_name": "Stop", "last_assistant_message": "Soll ich?"})), None);
        assert_eq!(s(serde_json::json!({"hook_event_name": "Stop"})), None);
        // Nur Claudes Antwort zählt, nicht die Nachricht des Nutzers
        assert_eq!(s(serde_json::json!({"hook_event_name": "UserPromptSubmit", "prompt": fertig})), Some(TaskSignal::Resumed));
    }

    #[test]
    fn fertigmeldung_setzt_erledigt() {
        let mut t = aufgabe("started");
        assert!(!apply_signal(&mut t, TaskSignal::Resumed));
        assert!(apply_signal(&mut t, TaskSignal::Finished));
        assert!(t.state == TaskState::Done && t.auto_done);
        assert!(!apply_signal(&mut t, TaskSignal::Finished));
        // Neue Nachricht: geht weiter, auch aus dem Archiv
        t.archived = true;
        assert!(apply_signal(&mut t, TaskSignal::Resumed));
        assert!(t.state == TaskState::Started && !t.auto_done && !t.archived);
        // Vom Nutzer erledigt: bleibt erledigt
        let mut t = aufgabe("done");
        assert!(!apply_signal(&mut t, TaskSignal::Resumed));
        assert!(t.state == TaskState::Done);
    }

    #[test]
    fn archiviert_fehlt_in_alten_daten() {
        // tasks.json aus Versionen ohne Archiv lädt weiter, Aufgaben gelten als nicht archiviert
        let t: Task = serde_json::from_str(
            r#"{"id":"a","projectId":"p","title":"T","createdAt":0,"state":"done"}"#,
        )
        .unwrap();
        assert!(!t.archived);
        let t: Task = serde_json::from_str(
            r#"{"id":"a","projectId":"p","title":"T","createdAt":0,"state":"done","archived":true}"#,
        )
        .unwrap();
        assert!(t.archived);
    }

    #[test]
    fn angeheftet_fehlt_in_alten_daten() {
        // tasks.json aus Versionen ohne Anheften lädt weiter, Aufgaben gelten als nicht angeheftet
        let t: Task = serde_json::from_str(
            r#"{"id":"a","projectId":"p","title":"T","createdAt":0,"state":"open"}"#,
        )
        .unwrap();
        assert!(!t.pinned);
        let t: Task = serde_json::from_str(
            r#"{"id":"a","projectId":"p","title":"T","createdAt":0,"state":"open","pinned":true}"#,
        )
        .unwrap();
        assert!(t.pinned);
    }

    #[test]
    fn letzte_aktion_fehlt_in_alten_daten() {
        // Ohne gespeicherte Zeit und ohne Gespräch gilt die Anlegezeit
        let file = std::env::temp_dir().join(format!("aic-tasks-{}.json", uuid::Uuid::new_v4()));
        fs::write(
            &file,
            r#"[{"id":"a","projectId":"p","title":"T","createdAt":100,"state":"done"},
                {"id":"b","projectId":"p","title":"T","createdAt":100,"lastActivity":500,"state":"done"}]"#,
        )
        .unwrap();
        let store = TaskStore::load(file.clone());
        assert_eq!(store.tasks[0].last_activity, 100);
        assert_eq!(store.tasks[1].last_activity, 500);
        let _ = fs::remove_file(&file);
    }

    #[test]
    fn slugs() {
        assert_eq!(slug("Login-Fehler beheben!"), "login-fehler-beheben");
        assert_eq!(slug("Größe ändern"), "groesse-aendern");
        assert_eq!(slug("???"), "aufgabe");
    }
}
