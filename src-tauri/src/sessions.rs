//! Sitzungen: Jede Sitzung ist ein Pseudo-Terminal (PTY), in dem ein Agent
//! (z. B. Claude Code) oder eine Shell läuft. Der Status kommt aus den Hooks
//! von Claude Code, die Ereignisse in eine Datei pro Sitzung schreiben.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

/// Maximale Größe des Verlaufs pro Sitzung. Bewusst begrenzt, damit der
/// Speicher nicht unkontrolliert wächst (siehe Warp-Problem in docs/).
const SCROLLBACK_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Gestartet, noch kein Ereignis vom Agenten
    Starting,
    /// Agent arbeitet
    Working,
    /// Agent ist mit seiner Antwort fertig und wartet auf die nächste Eingabe
    Waiting,
    /// Agent braucht eine Entscheidung (z. B. Berechtigung)
    NeedsInput,
    /// Prozess beendet
    Exited,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub agent: String,
    pub status: Status,
    pub started_at: u64,
    /// Zuletzt angefasst: Statuswechsel oder Eingabe
    pub last_activity: u64,
    /// Archivier-Vorschlag bis zu diesem Zeitpunkt zurückgestellt
    #[serde(default)]
    pub snoozed_until: u64,
    /// Angeheftet: steht in der Liste und im Kanban oben, abgegrenzt von den anderen
    #[serde(default)]
    pub pinned: bool,
    /// Temporäres Terminal (per Button ein- und ausklappbar): erscheint nicht in der
    /// Übersicht, nicht in Menüleiste/Dock und wird nicht über einen Neustart gerettet.
    pub temporary: bool,
    /// Offene Rückfrage von Claude (Werkzeug `AskUserQuestion`) mit ihren Antwortmöglichkeiten
    #[serde(default)]
    pub questions: Vec<Question>,
    /// Werkzeug, das Claude gerade ausführen will (für Erlaubnis-Abfragen im Chatfenster)
    #[serde(default)]
    pub pending_tool: Option<PendingTool>,
    /// Beim Start gewähltes Modell (`--model`), None = Standard von Claude Code
    #[serde(default)]
    pub model: Option<String>,
    /// Beim Start gewählter Modus (`--permission-mode`), None = Standard
    #[serde(default)]
    pub mode: Option<String>,
}

/// Werkzeugaufruf, der auf Erlaubnis warten kann: Name und Kurzfassung (z. B. der Befehl).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PendingTool {
    pub name: String,
    pub detail: String,
}

/// Modelle, die man beim Start wählen kann (Kurznamen von Claude Code) – oder ein voller Modellname.
pub fn valid_model(m: &str) -> bool {
    matches!(m, "fable" | "opus" | "sonnet" | "haiku" | "opusplan")
        || (m.starts_with("claude-")
            && m.len() <= 60
            && m.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '-' | '.' | '[' | ']')))
}

/// Modi von Claude Code (`--permission-mode`, Stand 2.1.348).
pub fn valid_mode(m: &str) -> bool {
    matches!(m, "manual" | "acceptEdits" | "auto" | "plan" | "dontAsk" | "bypassPermissions")
}

/// Leere oder unbekannte Werte verwerfen (nie ungeprüft an Claude übergeben).
pub fn clean_choice(v: Option<String>, ok: fn(&str) -> bool) -> Option<String> {
    v.map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && ok(s))
}

/// Kurzfassung eines Werkzeugaufrufs aus Name und Eingabe (Befehl, Datei, Suchmuster …), höchstens 300 Zeichen.
pub fn tool_detail(input: &serde_json::Value) -> String {
    let s = ["command", "file_path", "notebook_path", "pattern", "url", "query", "skill", "description", "prompt"]
        .iter()
        .find_map(|k| input.get(*k).and_then(|v| v.as_str()))
        .unwrap_or("");
    let one_line = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() > 300 {
        format!("{}…", one_line.chars().take(300).collect::<String>())
    } else {
        one_line
    }
}

/// Leitet aus einem Hook-Ereignis das wartende Werkzeug ab: Some(Some) = gesetzt, Some(None) = vorbei, None = bleibt.
fn pending_for_event(v: &serde_json::Value) -> Option<Option<PendingTool>> {
    let field = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("");
    match field("hook_event_name") {
        "PreToolUse" => Some(Some(PendingTool {
            name: field("tool_name").to_string(),
            detail: v.get("tool_input").map(tool_detail).unwrap_or_default(),
        })),
        "PostToolUse" | "Stop" | "UserPromptSubmit" | "SessionStart" | "SessionEnd" => Some(None),
        _ => None,
    }
}

/// Eine Frage aus `AskUserQuestion`, wie sie Claude im Terminal zur Auswahl stellt.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    #[serde(default)]
    pub question: String,
    /// Kurzes Stichwort zur Frage (z. B. „Methode“)
    #[serde(default)]
    pub header: String,
    /// Mehrfachauswahl (sonst genau eine Antwort)
    #[serde(default)]
    pub multi_select: bool,
    #[serde(default)]
    pub options: Vec<QuestionOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct QuestionOption {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub description: String,
}

/// Was über einen Neustart der App hinweg gespeichert wird (sessions.json).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedSession {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub agent: String,
    pub started_at: u64,
    pub last_activity: u64,
    /// Gesprächs-ID von Claude Code, für `claude --resume <id>`
    #[serde(default)]
    pub claude_id: Option<String>,
    #[serde(default)]
    pub snoozed_until: u64,
    #[serde(default)]
    pub pinned: bool,
    /// Eigene Ordner der Sitzung (z. B. Worktree einer Aufgabe); leer = die des Projekts
    #[serde(default)]
    pub folders: Vec<String>,
    /// Gewähltes Modell bzw. Modus, beim Fortsetzen wieder mitgegeben
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub mode: Option<String>,
}

struct Session {
    info: SessionInfo,
    claude_id: Option<String>,
    /// Ordner dieser Sitzung (erster = Arbeitsverzeichnis), z. B. ein Worktree
    folders: Vec<String>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    child: Box<dyn Child + Send + Sync>,
    scrollback: VecDeque<u8>,
}

#[derive(Clone)]
pub struct Sessions {
    inner: Arc<Mutex<HashMap<String, Session>>>,
    /// Datei, in der die offenen Sitzungen für den nächsten Start stehen
    saved_file: PathBuf,
    /// Gesetzt, während die App beendet wird: Dann bleiben die Sitzungen
    /// gespeichert, obwohl ihre Prozesse enden.
    shutting_down: Arc<AtomicBool>,
    /// Sitzungen, deren Laufwerk beim Fortsetzen getrennt war (siehe drives.rs). Sie bleiben in
    /// sessions.json und werden gestartet, sobald das Laufwerk wieder verbunden ist.
    parked: Arc<Mutex<Vec<SavedSession>>>,
}

#[derive(Clone, Serialize)]
struct OutputEvent<'a> {
    id: &'a str,
    data: String,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Hook-Konfiguration für Claude Code. Jeder Hook hängt das Ereignis (JSON von
/// stdin) an die Datei aus $AI_COCKPIT_EVENTS an. Ohne diese Variable passiert
/// nichts, damit Sitzungen außerhalb des Cockpits unberührt bleiben.
///
/// `enableAllProjectMcpServers`: MCP-Server aus der `.mcp.json` des Projekts ohne Rückfrage
/// nutzen. Claude merkt sich die Freigabe je Ordner, fragt also in jedem neuen Worktree einer
/// Kanban-Aufgabe erneut („New MCP server found in this project“). Die Ordner hat der Nutzer
/// selbst dem Projekt zugeordnet; die Vertrauensfrage zum Ordner bleibt davon unberührt.
pub fn hook_settings_json() -> String {
    let cmd = crate::platform::hook_command();
    let hook = serde_json::json!([{ "hooks": [{ "type": "command", "command": cmd }] }]);
    let mut hooks = serde_json::Map::new();
    for ev in [
        "SessionStart",
        "UserPromptSubmit",
        "PreToolUse",
        "PostToolUse",
        "Stop",
        "Notification",
        "SessionEnd",
    ] {
        hooks.insert(ev.to_string(), hook.clone());
    }
    serde_json::json!({ "hooks": hooks, "enableAllProjectMcpServers": true }).to_string()
}

/// Werkzeuge, mit denen Claude dich etwas fragt und auf die Antwort wartet.
const QUESTION_TOOLS: [&str; 2] = ["AskUserQuestion", "ExitPlanMode"];

/// Wie viel vom Ende der Ausgabe beim Start nach der Vertrauensfrage durchsucht wird.
const TRUST_SCAN_BYTES: usize = 16 * 1024;

/// Textstellen der Vertrauensfrage von Claude Code (Startordner und `--add-dir`-Ordner),
/// kleingeschrieben und mit einfachen Leerzeichen.
const TRUST_PHRASES: [&str; 3] = ["one you trust", "do you trust", "trust this folder"];

/// Zeigt die Terminalausgabe die Vertrauensfrage von Claude Code?
fn shows_trust_prompt(raw: &[u8]) -> bool {
    let norm = screen_text(raw);
    TRUST_PHRASES.iter().any(|p| norm.contains(p))
}

/// Nächster Schritt, um die Frage „Adding a new directory … Yes, add it“ zu einem
/// `--add-dir`-Ordner selbst zu beantworten. Claude stellt sie in jeder Sitzung neu für
/// Ordner, die nicht als vertrauenswürdig gespeichert sind; die Ordner hat der Nutzer
/// aber bewusst mit dem Projekt verknüpft. Erst „↓“ auf „Yes, add it“, dann Enter,
/// sobald die Auswahl dort steht. `screen` = Ausgabe seit dem letzten Schritt.
#[derive(Debug, PartialEq)]
enum AddDirStep {
    Down,
    Enter,
}

fn add_dir_step(screen: &[u8]) -> Option<AddDirStep> {
    let norm = screen_text(screen);
    if !norm.contains("yes, add it") {
        return None;
    }
    if norm.contains("❯ yes, add it") {
        return Some(AddDirStep::Enter);
    }
    // Frage neu gezeigt oder Hinweis, dass die Eingabe nicht ankam (zu früh getippt)
    (norm.contains("adding a new directory") || norm.contains("to add it, press")).then_some(AddDirStep::Down)
}

/// Bildschirmtext ohne Steuersequenzen, kleingeschrieben, Leerraum zusammengefasst.
/// Steuersequenzen (Farben, Cursorsprünge) zählen als Leerraum, damit Wörter getrennt bleiben.
fn screen_text(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.next() {
                // CSI: ESC [ Parameter … Endzeichen
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                // OSC: ESC ] … BEL oder ESC
                Some(']') => {
                    for c in chars.by_ref() {
                        if c == '\x07' || c == '\x1b' {
                            break;
                        }
                    }
                }
                _ => {}
            }
            plain.push(' ');
        } else {
            plain.extend(c.to_lowercase());
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Leitet aus einem Hook-Ereignis die offenen Fragen ab:
/// Some(Liste) = neu setzen (leer = keine Frage mehr offen), None = bleibt.
fn questions_for_event(v: &serde_json::Value) -> Option<Vec<Question>> {
    let is_ask = v.get("hook_event_name").and_then(|x| x.as_str()) == Some("PreToolUse")
        && v.get("tool_name").and_then(|x| x.as_str()) == Some("AskUserQuestion");
    if is_ask {
        let list = v
            .pointer("/tool_input/questions")
            .and_then(|q| serde_json::from_value::<Vec<Question>>(q.clone()).ok())
            .unwrap_or_default();
        return Some(list);
    }
    // Jedes andere Ereignis, das nicht selbst eine Rückfrage ist, beendet die Frage
    // (Antwort gegeben, abgebrochen, neue Eingabe …).
    match status_for_event(v) {
        Some(st) if st != Status::NeedsInput => Some(Vec::new()),
        _ => None,
    }
}

/// Meldet das Terminal nur etwas von selbst (Fokus gewonnen/verloren, Maus/Scrollen, Antwort auf eine
/// Abfrage des Programms)? Solche Daten kommen schon beim Anklicken einer Sitzung und sind keine Aktion.
fn is_terminal_report(data: &str) -> bool {
    if data.starts_with("\x1b]") || data.starts_with("\x1bP") {
        return true; // Antworten auf Farb- bzw. Zustandsabfragen
    }
    let Some(rest) = data.strip_prefix("\x1b[") else { return false };
    rest == "I"
        || rest == "O"
        || rest.starts_with(['<', '?', '>'])
        || rest.starts_with('M')
        // Cursorposition „<Zeile>;<Spalte>R“ und Gerätestatus „0n“
        || (rest.starts_with(|c: char| c.is_ascii_digit()) && rest.ends_with(['R', 'n']))
}

/// Leitet aus einem Hook-Ereignis den Status ab. None = Status bleibt.
fn status_for_event(v: &serde_json::Value) -> Option<Status> {
    let field = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("");
    match field("hook_event_name") {
        "SessionStart" | "Stop" => Some(Status::Waiting),
        // PostToolUse: Werkzeug fertig, z. B. nach erteilter Erlaubnis → arbeitet weiter.
        "UserPromptSubmit" | "PostToolUse" => Some(Status::Working),
        // Rückfrage mit Auswahl oder Plan zur Freigabe: Claude wartet auf dich.
        "PreToolUse" if QUESTION_TOOLS.contains(&field("tool_name")) => Some(Status::NeedsInput),
        "PreToolUse" => Some(Status::Working),
        // Mitteilungen gibt es für Erlaubnis-Abfragen, aber auch als bloße Erinnerung
        // nach 60 s Leerlauf. Nur Ersteres ist eine Entscheidung.
        "Notification" => match field("notification_type") {
            "permission_prompt" | "elicitation_dialog" => Some(Status::NeedsInput),
            "" if !field("message").contains("waiting for your input") => Some(Status::NeedsInput),
            _ => None,
        },
        "SessionEnd" => Some(Status::Exited),
        _ => None,
    }
}

pub struct StartOptions {
    /// Bei fortgesetzten Sitzungen die bisherige ID, sonst None (neue ID)
    pub id: Option<String>,
    pub started_at: Option<u64>,
    /// Bei fortgesetzten Sitzungen: wann zuletzt angefasst (sonst jetzt)
    pub last_activity: Option<u64>,
    pub snoozed_until: u64,
    /// Angeheftet (beim Fortsetzen übernommen)
    pub pinned: bool,
    pub claude_id: Option<String>,
    pub project_id: String,
    pub title: String,
    pub agent: String,
    pub folders: Vec<String>,
    /// Erste Nachricht an Claude (z. B. die Aufgabe aus dem Kanban-Board)
    pub initial_prompt: Option<String>,
    /// Temporäres Terminal (siehe `SessionInfo::temporary`)
    pub temporary: bool,
    /// Modell und Modus für Claude (werden geprüft, siehe `valid_model`/`valid_mode`)
    pub model: Option<String>,
    pub mode: Option<String>,
    pub cols: u16,
    pub rows: u16,
    pub events_dir: PathBuf,
    pub settings_file: PathBuf,
}

/// Prüft, ob Claude Code zu dieser Gesprächs-ID schon einen Verlauf gespeichert
/// hat (~/.claude/projects/<ordner>/<id>.jsonl). Nur dann lässt sie sich fortsetzen.
/// Umgebungsvariablen, die eine umgebende Claude-Sitzung setzt (z. B. wenn die App
/// aus Claude heraus gestartet wurde). Erben neue Sitzungen sie, hält Claude sie für
/// Unter-Sitzungen und speichert keinen Verlauf – dann ist kein `--resume` möglich.
pub(crate) fn inherited_claude_vars() -> Vec<String> {
    std::env::vars()
        .map(|(k, _)| k)
        .filter(|k| {
            k.starts_with("CLAUDE_CODE_")
                || matches!(k.as_str(), "CLAUDECODE" | "CLAUDE_PID" | "CLAUDE_EFFORT" | "AI_AGENT")
        })
        .collect()
}

/// Höchstlänge eines Sitzungsnamens (Zeichen); gleicher Wert wie `maxLength` in `SessionTitle.tsx`.
pub const MAX_TITLE_CHARS: usize = 120;

/// Bereinigt einen neuen Sitzungsnamen: Steuerzeichen (Zeilenumbrüche, Tabs …) werden zu
/// Leerzeichen, Leerraum wird zusammengefasst, die Länge auf `MAX_TITLE_CHARS` begrenzt.
/// `None`, wenn nichts übrig bleibt.
fn clean_title(raw: &str) -> Option<String> {
    let spaced: String = raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let joined = spaced.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = joined.chars().take(MAX_TITLE_CHARS).collect();
    let cut = cut.trim_end().to_string();
    (!cut.is_empty()).then_some(cut)
}

/// Startbefehl einer Sitzung: Claude Code mit `claude_args` oder eine Shell.
#[cfg(not(windows))]
fn session_command(claude: bool, claude_args: &[String]) -> CommandBuilder {
    let mut cmd = CommandBuilder::new(crate::platform::login_shell());
    // Login-Shell, damit PATH & Co. wie im normalen Terminal gesetzt sind.
    cmd.arg("-l");
    if claude {
        cmd.arg("-i");
        cmd.arg("-c");
        // "$@" übergibt die Argumente unverändert, ohne Quoting-Probleme.
        cmd.arg(r#"exec claude "$@""#);
        cmd.arg("claude");
        cmd.args(claude_args);
    }
    cmd
}

/// Windows: Claude direkt starten (PATH kommt von Windows), Terminal = PowerShell.
#[cfg(windows)]
fn session_command(claude: bool, claude_args: &[String]) -> CommandBuilder {
    if claude {
        // Ohne cmd.exe (claude.cmd von npm zerlegt sonst Pfade mit Leerzeichen, s. claude_launch)
        let (program, pre) = crate::platform::claude_launch();
        let mut cmd = CommandBuilder::new(program);
        cmd.args(pre);
        cmd.args(claude_args);
        cmd
    } else {
        let mut cmd = CommandBuilder::new(crate::platform::windows_terminal_shell());
        cmd.arg("-NoLogo");
        cmd
    }
}

pub(crate) fn claude_transcript_exists(claude_id: &str) -> bool {
    claude_transcript_path(claude_id).is_some()
}

/// Pfad der Verlaufsdatei eines Claude-Gesprächs, falls vorhanden.
pub(crate) fn claude_transcript_path(claude_id: &str) -> Option<PathBuf> {
    let base = std::env::var("CLAUDE_CONFIG_DIR")
        .ok()
        .map(PathBuf::from)
        .or_else(|| crate::platform::home_dir().map(|h| PathBuf::from(h).join(".claude")))
        .map(|p| p.join("projects"))?;
    let file = format!("{claude_id}.jsonl");
    fs::read_dir(base)
        .ok()?
        .flatten()
        .map(|d| d.path().join(&file))
        .find(|p| p.is_file())
}

impl Sessions {
    pub fn new(saved_file: PathBuf) -> Self {
        Sessions {
            inner: Arc::default(),
            saved_file,
            shutting_down: Arc::default(),
            parked: Arc::default(),
        }
    }

    /// Sitzung zurückstellen, bis ihr Laufwerk wieder da ist.
    pub fn park(&self, s: SavedSession) {
        let mut p = self.parked.lock().unwrap();
        p.retain(|x| x.id != s.id);
        p.push(s);
    }

    /// Alle wartenden Sitzungen herausnehmen (zum erneuten Fortsetzen; noch nicht
    /// erreichbare werden dabei wieder zurückgestellt).
    pub fn take_parked(&self) -> Vec<SavedSession> {
        std::mem::take(&mut *self.parked.lock().unwrap())
    }

    /// Anzahl wartender Sitzungen je Projekt.
    pub fn parked_projects(&self) -> HashMap<String, usize> {
        let mut m = HashMap::new();
        for s in self.parked.lock().unwrap().iter() {
            *m.entry(s.project_id.clone()).or_insert(0) += 1;
        }
        m
    }

    /// Eigene Ordner wartender Sitzungen (z. B. Worktrees), damit der Wächter ihre Laufwerke kennt.
    pub fn parked_folders(&self) -> Vec<String> {
        self.parked.lock().unwrap().iter().flat_map(|s| s.folders.clone()).collect()
    }

    /// Liest die beim letzten Beenden offenen Sitzungen.
    pub fn load_saved(&self) -> Vec<SavedSession> {
        fs::read_to_string(&self.saved_file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Speichert alle nicht beendeten Sitzungen (atomar über eine temporäre Datei).
    fn save(&self) {
        if self.shutting_down.load(Ordering::SeqCst) {
            return;
        }
        let list: Vec<SavedSession> = {
            let map = self.inner.lock().unwrap();
            let mut v: Vec<_> = map
                .values()
                .filter(|s| s.info.status != Status::Exited && !s.info.temporary)
                .map(|s| SavedSession {
                    id: s.info.id.clone(),
                    project_id: s.info.project_id.clone(),
                    title: s.info.title.clone(),
                    agent: s.info.agent.clone(),
                    started_at: s.info.started_at,
                    last_activity: s.info.last_activity,
                    claude_id: s.claude_id.clone(),
                    folders: s.folders.clone(),
                    snoozed_until: s.info.snoozed_until,
                    pinned: s.info.pinned,
                    model: s.info.model.clone(),
                    mode: s.info.mode.clone(),
                })
                .collect();
            // Wartende Sitzungen (Laufwerk getrennt) nicht vergessen
            v.extend(self.parked.lock().unwrap().iter().filter(|p| !map.contains_key(&p.id)).cloned());
            v.sort_by_key(|s| s.started_at);
            v
        };
        if let Some(dir) = self.saved_file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let tmp = self.saved_file.with_extension("json.tmp");
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            if fs::write(&tmp, json).is_ok() {
                let _ = fs::rename(&tmp, &self.saved_file);
            }
        }
    }

    pub fn start(&self, app: AppHandle, opt: StartOptions) -> Result<SessionInfo, String> {
        let id = opt.id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        // Claude-Gespräch: vorhandenes fortsetzen, sonst mit fester ID neu beginnen,
        // damit es sich nach einem Neustart wiederfinden lässt.
        let resume = opt
            .claude_id
            .as_deref()
            .filter(|c| claude_transcript_exists(c))
            .map(str::to_string);
        let claude_id = if opt.agent == "claude" {
            Some(resume.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string()))
        } else {
            None
        };
        let pty = native_pty_system();
        let pair = pty
            .openpty(PtySize {
                rows: opt.rows.max(5),
                cols: opt.cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| e.to_string())?;

        fs::create_dir_all(&opt.events_dir).map_err(|e| e.to_string())?;
        let events_file = opt.events_dir.join(format!("{id}.jsonl"));
        fs::write(&events_file, b"").map_err(|e| e.to_string())?;

        let cid = claude_id.clone().unwrap_or_default();
        // Schritte, mit denen die Frage zu --add-dir-Ordnern selbst beantwortet werden darf
        let add_dir_budget = if opt.agent == "claude" { opt.folders.len().saturating_sub(1) * 4 } else { 0 };
        // Argumente für Claude (ohne das Programm selbst)
        let mut claude_args: Vec<String> = vec![
            "--settings".into(),
            opt.settings_file.to_string_lossy().to_string(),
            "--name".into(),
            opt.title.clone(),
            if resume.is_some() { "--resume" } else { "--session-id" }.into(),
            cid,
        ];
        for extra in opt.folders.iter().skip(1) {
            claude_args.push("--add-dir".into());
            claude_args.push(extra.clone());
        }
        let model = clean_choice(opt.model.clone(), valid_model);
        let mode = clean_choice(opt.mode.clone(), valid_mode);
        if let Some(m) = &model {
            claude_args.push("--model".into());
            claude_args.push(m.clone());
        }
        if let Some(m) = &mode {
            claude_args.push("--permission-mode".into());
            claude_args.push(m.clone());
        }
        // Startnachricht (Aufrufer geben beim Fortsetzen nur dann eine mit, wenn sie neu ist,
        // z. B. den Abschluss einer Kanban-Aufgabe).
        if let Some(p) = &opt.initial_prompt {
            claude_args.push("--".into());
            claude_args.push(p.clone());
        }
        let mut cmd = session_command(opt.agent == "claude", &claude_args);
        let cwd = opt
            .folders
            .first()
            .cloned()
            .or_else(crate::platform::home_dir)
            .unwrap_or_else(|| "/".into());
        cmd.cwd(&cwd);
        for k in inherited_claude_vars() {
            cmd.env_remove(k);
        }
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("AI_COCKPIT", "1");
        cmd.env("AI_COCKPIT_SESSION", &id);
        cmd.env("AI_COCKPIT_EVENTS", events_file.to_string_lossy().to_string());

        let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
        let writer = pair.master.take_writer().map_err(|e| e.to_string())?;

        let t = now();
        let is_claude = opt.agent == "claude";
        let info = SessionInfo {
            id: id.clone(),
            project_id: opt.project_id,
            title: opt.title,
            agent: opt.agent,
            status: Status::Starting,
            started_at: opt.started_at.unwrap_or(t),
            last_activity: opt.last_activity.unwrap_or(t),
            snoozed_until: opt.snoozed_until,
            pinned: opt.pinned,
            temporary: opt.temporary,
            questions: Vec::new(),
            pending_tool: None,
            model: if is_claude { model } else { None },
            mode: if is_claude { mode } else { None },
        };
        self.inner.lock().unwrap().insert(
            id.clone(),
            Session {
                info: info.clone(),
                claude_id,
                folders: opt.folders.clone(),
                writer,
                master: pair.master,
                child,
                scrollback: VecDeque::new(),
            },
        );

        // Ausgabe lesen: in den begrenzten Verlauf schreiben und an die Oberfläche senden.
        {
            let sessions = self.clone();
            let app = app.clone();
            let id = id.clone();
            // Zusatzordner-Frage selbst beantworten (nur mit --add-dir-Ordnern), begrenzt
            // auf wenige Schritte je Ordner; danach wie jede Vertrauensfrage als Rückfrage.
            let mut add_dir_steps_left = add_dir_budget;
            // Ausgabe seit dem letzten eigenen Schritt (begrenzt)
            let mut since_step: Vec<u8> = Vec::new();
            thread::spawn(move || {
                let mut buf = [0u8; 16384];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let chunk = &buf[..n];
                            let mut trust_prompt = false;
                            let mut step = None;
                            if let Some(s) = sessions.inner.lock().unwrap().get_mut(&id) {
                                s.scrollback.extend(chunk);
                                let over = s.scrollback.len().saturating_sub(SCROLLBACK_BYTES);
                                if over > 0 {
                                    s.scrollback.drain(..over);
                                }
                                // Vertrauensfrage beim Start: Claude meldet sich erst nach
                                // der Antwort per Hook, also hier am Bildschirm erkennen.
                                if s.info.status == Status::Starting && s.info.agent == "claude" {
                                    if add_dir_steps_left > 0 {
                                        since_step.extend_from_slice(chunk);
                                        let over = since_step.len().saturating_sub(TRUST_SCAN_BYTES);
                                        if over > 0 {
                                            since_step.drain(..over);
                                        }
                                        step = add_dir_step(&since_step);
                                    }
                                    if step.is_none() {
                                        let from = s.scrollback.len().saturating_sub(TRUST_SCAN_BYTES);
                                        let tail: Vec<u8> = s.scrollback.range(from..).copied().collect();
                                        // Zusatzordner-Frage, solange sie selbst beantwortet wird, nicht melden
                                        trust_prompt = shows_trust_prompt(&tail)
                                            && (add_dir_steps_left == 0 || !screen_text(&tail).contains("yes, add it"));
                                    }
                                } else {
                                    add_dir_steps_left = 0;
                                    since_step = Vec::new();
                                }
                            }
                            if let Some(step) = step {
                                add_dir_steps_left -= 1;
                                since_step.clear();
                                // Claude verwirft Tasten, die direkt beim Erscheinen der Frage
                                // kommen; deshalb kurz warten (eigener Faden, Lesen läuft weiter).
                                let (wait, keys) = match step {
                                    AddDirStep::Down => (Duration::from_millis(800), "\x1b[B"),
                                    AddDirStep::Enter => (Duration::from_millis(250), "\r"),
                                };
                                let sessions = sessions.clone();
                                let id = id.clone();
                                thread::spawn(move || {
                                    thread::sleep(wait);
                                    let _ = sessions.send(&id, keys, false);
                                });
                            }
                            if trust_prompt {
                                sessions.set_status(&app, &id, Status::NeedsInput);
                            }
                            let _ = app.emit(
                                "pty-output",
                                OutputEvent { id: &id, data: B64.encode(chunk) },
                            );
                        }
                    }
                }
                sessions.set_status(&app, &id, Status::Exited);
            });
        }

        // Hook-Ereignisse beobachten (einfaches Polling der Datei).
        {
            let sessions = self.clone();
            let app = app.clone();
            let id = id.clone();
            thread::spawn(move || {
                let mut pos: u64 = 0;
                let mut pending = String::new();
                loop {
                    thread::sleep(Duration::from_millis(400));
                    if !sessions.inner.lock().unwrap().contains_key(&id) {
                        let _ = fs::remove_file(&events_file);
                        break;
                    }
                    let Ok(mut f) = fs::File::open(&events_file) else { continue };
                    if f.seek(SeekFrom::Start(pos)).is_err() {
                        continue;
                    }
                    let mut new = String::new();
                    if let Ok(n) = f.read_to_string(&mut new) {
                        pos += n as u64;
                    }
                    if new.is_empty() {
                        continue;
                    }
                    pending.push_str(&new);
                    // Hook-Payloads können mehrzeilig sein: aufeinanderfolgende
                    // JSON-Objekte mit dem Stream-Deserializer lesen.
                    let mut consumed = 0;
                    let mut last = None;
                    let mut new_claude_id = None;
                    let mut questions = None;
                    let mut tool = None;
                    let mut task_signal = None;
                    let mut stream =
                        serde_json::Deserializer::from_str(&pending).into_iter::<serde_json::Value>();
                    while let Some(Ok(v)) = stream.next() {
                        consumed = stream.byte_offset();
                        // Nach /clear beginnt Claude ein neues Gespräch mit neuer ID.
                        if let Some(cid) = v.get("session_id").and_then(|x| x.as_str()) {
                            new_claude_id = Some(cid.to_string());
                        }
                        if let Some(st) = status_for_event(&v) {
                            last = Some(st);
                        }
                        if let Some(q) = questions_for_event(&v) {
                            questions = Some(q);
                        }
                        if let Some(p) = pending_for_event(&v) {
                            tool = Some(p);
                        }
                        if let Some(s) = crate::tasks::signal_for_event(&v) {
                            task_signal = Some(s);
                        }
                    }
                    pending.drain(..consumed);
                    if let Some(p) = tool {
                        sessions.set_pending_tool(&id, p);
                    }
                    if let Some(cid) = new_claude_id {
                        sessions.set_claude_id(&id, cid);
                    }
                    if let Some(q) = questions {
                        sessions.set_questions(&app, &id, q, last.is_none());
                    }
                    // Vor dem Status, damit die Karte nicht kurz in „Prüfen“ springt
                    if let Some(s) = task_signal {
                        crate::tasks::session_signal(&app, &id, s);
                    }
                    if let Some(st) = last {
                        sessions.set_status(&app, &id, st);
                    }
                }
            });
        }

        self.save();
        let _ = app.emit("sessions-changed", ());
        crate::indicators::refresh(&app);
        Ok(info)
    }

    fn set_claude_id(&self, id: &str, cid: String) {
        let changed = {
            let mut map = self.inner.lock().unwrap();
            match map.get_mut(id) {
                Some(s) if s.claude_id.as_deref() != Some(cid.as_str()) => {
                    s.claude_id = Some(cid);
                    true
                }
                _ => false,
            }
        };
        if changed {
            self.save();
        }
    }

    fn set_status(&self, app: &AppHandle, id: &str, status: Status) {
        let mut map = self.inner.lock().unwrap();
        if let Some(s) = map.get_mut(id) {
            // Ein beendeter Prozess bleibt beendet.
            if s.info.status == Status::Exited {
                return;
            }
            // Nur hochgefahren (z. B. nach einem Neustart der App fortgesetzt) ist keine Aktion:
            // Die letzte Aktivität bleibt dann die gespeicherte.
            let only_started = s.info.status == Status::Starting && matches!(status, Status::Waiting | Status::Exited);
            s.info.status = status;
            if !only_started {
                s.info.last_activity = now();
            }
            if status == Status::Exited {
                s.info.questions.clear();
                s.info.pending_tool = None;
            }
            let info = s.info.clone();
            drop(map);
            // Selbst beendete Sitzungen nicht mehr fortsetzen.
            if status == Status::Exited {
                self.save();
                crate::tasks::session_ended(app, id, info.last_activity);
            }
            let _ = app.emit("session-status", info);
            crate::indicators::refresh(app);
        }
    }

    /// Wartendes Werkzeug merken (gemeldet wird es mit dem folgenden Statuswechsel).
    fn set_pending_tool(&self, id: &str, tool: Option<PendingTool>) {
        if let Some(s) = self.inner.lock().unwrap().get_mut(id) {
            s.info.pending_tool = tool;
        }
    }

    /// Text als Nachricht an Claude schicken: als „Einfügen“ (Bracketed Paste), damit Zeilenumbrüche nicht
    /// vorzeitig abschicken, danach Enter. Steuerzeichen werden entfernt. Blockiert kurz (300 ms),
    /// deshalb aus einem eigenen Faden aufrufen.
    pub fn submit_text(&self, id: &str, text: &str) -> Result<(), String> {
        // Nie zwei Nachrichten gleichzeitig tippen (sonst mischen sich Text und Enter)
        static SENDING: Mutex<()> = Mutex::new(());
        let _guard = SENDING.lock().unwrap_or_else(|e| e.into_inner());
        self.write(id, &format!("\x1b[200~{}\x1b[201~", crate::remote::clean_text(text)))?;
        thread::sleep(Duration::from_millis(300));
        self.write(id, "\r")
    }

    /// Offene Rückfragen setzen. `emit`: Änderung sofort melden (sonst kommt
    /// sie mit dem folgenden Statuswechsel).
    fn set_questions(&self, app: &AppHandle, id: &str, questions: Vec<Question>, emit: bool) {
        let mut map = self.inner.lock().unwrap();
        let Some(s) = map.get_mut(id) else { return };
        if s.info.questions == questions {
            return;
        }
        s.info.questions = questions;
        let info = s.info.clone();
        drop(map);
        if emit {
            let _ = app.emit("session-status", info);
        }
    }

    /// Angaben und Claude-Gesprächs-ID einer Sitzung (fürs Archivieren).
    pub fn meta(&self, id: &str) -> Option<(SessionInfo, Option<String>)> {
        let map = self.inner.lock().unwrap();
        map.get(id).map(|s| (s.info.clone(), s.claude_id.clone()))
    }

    /// Prozess-ID der Sitzung (Claude bzw. Shell im PTY), falls sie läuft.
    pub fn pid(&self, id: &str) -> Option<u32> {
        self.inner.lock().unwrap().get(id).and_then(|s| s.child.process_id())
    }

    /// Eigene Ordner einer Sitzung (Arbeitsverzeichnis zuerst).
    pub fn folders(&self, id: &str) -> Option<Vec<String>> {
        self.inner.lock().unwrap().get(id).map(|s| s.folders.clone())
    }

    /// Ordner und Stand aller laufenden Sitzungen, auch temporärer Terminals (fürs Aufräumen, `cleanup.rs`).
    pub fn uses(&self) -> Vec<crate::cleanup::SessionUse> {
        let map = self.inner.lock().unwrap();
        map.values()
            .filter_map(|s| crate::cleanup::SessionUse::new(s.folders.clone(), &s.info.agent, s.info.status, s.info.last_activity))
            .collect()
    }

    /// Archivier-Vorschlag für diese Sitzung bis `until` zurückstellen.
    pub fn snooze(&self, app: &AppHandle, id: &str, until: u64) {
        let info = {
            let mut map = self.inner.lock().unwrap();
            let Some(s) = map.get_mut(id) else { return };
            s.info.snoozed_until = until;
            s.info.clone()
        };
        self.save();
        let _ = app.emit("session-status", info);
    }

    /// Sitzung anheften bzw. lösen (gespeichert, übersteht Neustarts).
    pub fn set_pinned(&self, app: &AppHandle, id: &str, pinned: bool) -> Result<(), String> {
        let info = {
            let mut map = self.inner.lock().unwrap();
            let s = map.get_mut(id).ok_or("Sitzung nicht gefunden")?;
            if s.info.pinned == pinned {
                return Ok(());
            }
            s.info.pinned = pinned;
            s.info.clone()
        };
        self.save();
        let _ = app.emit("session-status", info);
        Ok(())
    }

    pub fn list(&self) -> Vec<SessionInfo> {
        let mut v: Vec<_> = self
            .inner
            .lock()
            .unwrap()
            .values()
            .filter(|s| !s.info.temporary)
            .map(|s| s.info.clone())
            .collect();
        v.sort_by_key(|s| s.started_at);
        v
    }

    /// Temporäres Terminal behalten: wird zu einer normalen Sitzung mit neuem Titel.
    pub fn keep(&self, app: &AppHandle, id: &str, title: String) -> Result<SessionInfo, String> {
        let info = {
            let mut map = self.inner.lock().unwrap();
            let s = map.get_mut(id).ok_or("Sitzung nicht gefunden")?;
            s.info.temporary = false;
            s.info.title = title;
            s.info.clone()
        };
        self.save();
        let _ = app.emit("sessions-changed", ());
        crate::indicators::refresh(app);
        Ok(info)
    }

    /// Sitzung umbenennen. Der Titel wird gespeichert und beim Fortsetzen nach einem
    /// Neustart auch an Claude weitergegeben (`--name`).
    pub fn rename(&self, app: &AppHandle, id: &str, title: &str) -> Result<SessionInfo, String> {
        let title = clean_title(title).ok_or("Der Name darf nicht leer sein")?;
        let info = {
            let mut map = self.inner.lock().unwrap();
            let s = map.get_mut(id).ok_or("Sitzung nicht gefunden")?;
            s.info.title = title;
            s.info.clone()
        };
        self.save();
        let _ = app.emit("sessions-changed", ());
        crate::indicators::refresh(app);
        Ok(info)
    }

    /// Eingabe des Nutzers. Zählt als Aktion, außer es sind nur automatische Meldungen des Terminals.
    pub fn write(&self, id: &str, data: &str) -> Result<(), String> {
        self.send(id, data, !is_terminal_report(data))
    }

    fn send(&self, id: &str, data: &str, action: bool) -> Result<(), String> {
        let mut map = self.inner.lock().unwrap();
        let s = map.get_mut(id).ok_or("Sitzung nicht gefunden")?;
        if action {
            s.info.last_activity = now();
        }
        s.writer.write_all(data.as_bytes()).map_err(|e| e.to_string())?;
        s.writer.flush().map_err(|e| e.to_string())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> Result<(), String> {
        let map = self.inner.lock().unwrap();
        let s = map.get(id).ok_or("Sitzung nicht gefunden")?;
        s.master
            .resize(PtySize { rows: rows.max(5), cols: cols.max(20), pixel_width: 0, pixel_height: 0 })
            .map_err(|e| e.to_string())
    }

    pub fn buffer(&self, id: &str) -> Result<String, String> {
        let map = self.inner.lock().unwrap();
        let s = map.get(id).ok_or("Sitzung nicht gefunden")?;
        let (a, b) = s.scrollback.as_slices();
        let mut all = Vec::with_capacity(a.len() + b.len());
        all.extend_from_slice(a);
        all.extend_from_slice(b);
        Ok(B64.encode(all))
    }

    /// Beendet den Prozess und entfernt die Sitzung aus der Liste.
    pub fn close(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let removed = self.inner.lock().unwrap().remove(id);
        let last_activity = removed.map(|mut s| {
            let _ = s.child.kill();
            s.info.last_activity
        });
        self.save();
        // Die Aufgabe merkt sich, wann zuletzt etwas geschah (die Sitzung ist jetzt weg)
        if let Some(at) = last_activity {
            crate::tasks::session_ended(app, id, at);
        }
        let _ = app.emit("sessions-changed", ());
        crate::indicators::refresh(app);
        Ok(())
    }

    /// Beim Beenden der App: Stand speichern, dann alle Prozesse beenden.
    /// Die Sitzungen bleiben in sessions.json und werden beim nächsten Start fortgesetzt.
    pub fn kill_all(&self) {
        self.save();
        self.shutting_down.store(true, Ordering::SeqCst);
        for (_, mut s) in self.inner.lock().unwrap().drain() {
            let _ = s.child.kill();
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn hook_settings_aktivieren_projekt_mcp() {
        let v: serde_json::Value = serde_json::from_str(&super::hook_settings_json()).unwrap();
        assert_eq!(v["enableAllProjectMcpServers"], true);
        assert!(v["hooks"]["Stop"].is_array());
    }


    #[test]
    fn sitzungsname_bereinigen() {
        assert_eq!(clean_title("  Kunde A  "), Some("Kunde A".into()));
        assert_eq!(clean_title("Zeile 1\nZeile 2\t x"), Some("Zeile 1 Zeile 2 x".into()));
        assert_eq!(clean_title(" \n\t "), None);
        assert_eq!(clean_title(""), None);
        let lang = "ä".repeat(MAX_TITLE_CHARS + 10);
        assert_eq!(clean_title(&lang).unwrap().chars().count(), MAX_TITLE_CHARS);
    }
    use super::*;
    use serde_json::json;

    fn st(v: serde_json::Value) -> Option<Status> {
        status_for_event(&v)
    }

    #[test]
    fn terminal_meldungen_sind_keine_eingabe() {
        for d in ["\x1b[I", "\x1b[O", "\x1b[<64;10;5M", "\x1b[?1;2c", "\x1b[12;40R", "\x1b[0n", "\x1b]11;rgb:0/0/0\x07"] {
            assert!(is_terminal_report(d), "{d:?}");
        }
        for d in ["a", "\r", "\x1b", "\x1b[A", "\x1b[1;5C", "\x1b[3~", "\x1b[Z", "\x1b[200~Text\x1b[201~"] {
            assert!(!is_terminal_report(d), "{d:?}");
        }
    }

    #[test]
    fn arbeit_und_fertig() {
        assert_eq!(st(json!({"hook_event_name": "UserPromptSubmit"})), Some(Status::Working));
        assert_eq!(st(json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"})), Some(Status::Working));
        assert_eq!(st(json!({"hook_event_name": "Stop"})), Some(Status::Waiting));
    }

    #[test]
    fn rueckfrage_per_werkzeug() {
        assert_eq!(st(json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion"})), Some(Status::NeedsInput));
        assert_eq!(st(json!({"hook_event_name": "PreToolUse", "tool_name": "ExitPlanMode"})), Some(Status::NeedsInput));
        // Nach der Antwort geht es weiter
        assert_eq!(st(json!({"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"})), Some(Status::Working));
    }

    #[test]
    fn fragen_mit_auswahl() {
        let ask = json!({
            "hook_event_name": "PreToolUse",
            "tool_name": "AskUserQuestion",
            "tool_input": {"questions": [
                {"question": "Welche Farbe?", "header": "Farbe", "multiSelect": false,
                 "options": [{"label": "Rot", "description": "warm"}, {"label": "Blau", "description": "kühl"}]},
                {"question": "Welche Extras?", "header": "Extras", "multiSelect": true,
                 "options": [{"label": "A", "description": ""}, {"label": "B"}]}
            ]}
        });
        let q = questions_for_event(&ask).unwrap();
        assert_eq!(q.len(), 2);
        assert_eq!(q[0].options[1].label, "Blau");
        assert!(!q[0].multi_select);
        assert!(q[1].multi_select);
        assert_eq!(q[1].options[1].description, "");
        // Antwort gegeben oder neue Eingabe: Frage erledigt
        assert_eq!(questions_for_event(&json!({"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"})), Some(vec![]));
        assert_eq!(questions_for_event(&json!({"hook_event_name": "UserPromptSubmit"})), Some(vec![]));
        // Erlaubnis-Abfrage oder Leerlauf-Erinnerung ändern nichts
        assert_eq!(questions_for_event(&json!({"hook_event_name": "Notification", "notification_type": "permission_prompt"})), None);
        assert_eq!(questions_for_event(&json!({"hook_event_name": "Notification", "notification_type": "idle_prompt"})), None);
    }

    #[test]
    fn mitteilungen() {
        assert_eq!(st(json!({"hook_event_name": "Notification", "notification_type": "permission_prompt"})), Some(Status::NeedsInput));
        assert_eq!(st(json!({"hook_event_name": "Notification", "notification_type": "idle_prompt"})), None);
        assert_eq!(st(json!({"hook_event_name": "Notification", "message": "Claude is waiting for your input"})), None);
        assert_eq!(st(json!({"hook_event_name": "Notification", "message": "Claude needs your permission to use Bash"})), Some(Status::NeedsInput));
    }

    #[test]
    fn vertrauensfrage_beim_start() {
        // Zusatzordner (--add-dir), Wörter durch Cursorsprünge und Farben getrennt
        let add_dir = "\x1b[1mAdding a new directory:\x1b[22m\r\n Is this a directory you created or one\x1b[1Cyou\r\n\x1b[38;2;1;2;3mtrust?\x1b[39m\r\n ❯ No, exit  Yes, add it";
        assert!(shows_trust_prompt(add_dir.as_bytes()));
        // Startordner
        assert!(shows_trust_prompt(b"\x1b]0;claude\x07 Do you trust the files in this folder?"));
        // Normaler Start ohne Rückfrage
        assert!(!shows_trust_prompt("\x1b[2J ▐▛███▜▌ Claude Code v2 \r\n ❯ Try \"create a util\"".as_bytes()));
    }

    #[test]
    fn zusatzordner_frage_selbst_beantworten() {
        // Aufzeichnung von Claude Code 2.1: erst gezeichnet, dann Auswahl auf „No“
        let frage = "\x1b[2G\x1b[38;2;255;193;7m\x1b[1mAdding\x1b[9Ga\x1b[11Gnew\x1b[15Gdirectory:\x1b[22m\r\r\n\x1b[4G\x1b[38;2;153;153;153mNo,\x1b[8Gstart\x1b[14Gwithout\x1b[22Git\x1b[39m\r\r\n\x1b[4G\x1b[38;2;153;153;153mYes,\x1b[9Gadd\x1b[13Git\x1b[39m\r\x1b[38;2;177;185;249m❯\x1b[4GNo, start without it\r\x1b[3C\x1b[1B\x1b[39mYes, add it";
        assert_eq!(add_dir_step(frage.as_bytes()), Some(AddDirStep::Down));
        // Nur die neu gezeichnete Auswahl „❯ No“ (ohne Überschrift): nichts tun
        assert_eq!(add_dir_step("\x1b[38;2;1;2;3m❯\x1b[4GNo, start without it\r\x1b[3C\x1b[1BYes, add it".as_bytes()), None);
        // Nach ↓ steht die Auswahl auf „Yes“: Enter
        assert_eq!(add_dir_step("\x1b[3A   No, start without it\r\x1b[1B ❯ Yes, add it".as_bytes()), Some(AddDirStep::Enter));
        // Eingabe kam zu früh an, Claude zeigt einen Hinweis: erneut ↓
        assert_eq!(add_dir_step("Esc to exit · To add it, press ↓ to Yes, then Enter\r\n ❯ No, start without it\r Yes, add it".as_bytes()), Some(AddDirStep::Down));
        // Vertrauensfrage des Startordners wird nicht beantwortet
        assert_eq!(add_dir_step(b"Do you trust the files in this folder? \xe2\x9d\xaf 1. Yes, proceed  2. No, exit"), None);
    }
}
