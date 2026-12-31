//! Archiv mit Wiedervorlage.
//!
//! Eine archivierte Sitzung ist beendet (belegt keinen Speicher), ihr Claude-Gespräch
//! bleibt aber erhalten und wird beim Fortsetzen mit `claude --resume` weitergeführt.
//! Melden kann sie sich auf zwei Wegen:
//! 1. Wiedervorlage-Datum erreicht
//! 2. Prüfauftrag: Das Cockpit fragt regelmäßig im Hintergrund eine Kopie des
//!    Gesprächs (`--fork-session --no-session-persistence`), ob es Neues gibt.
//! Zusätzlich kann Claude beim Archivieren Notiz, Termin und Prüffrage vorschlagen.

use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub agent: String,
    #[serde(default)]
    pub claude_id: Option<String>,
    /// Eigene Ordner der Sitzung (z. B. Worktree); leer = die des Projekts
    #[serde(default)]
    pub folders: Vec<String>,
    pub started_at: u64,
    pub archived_at: u64,
    /// Woran man steht, z. B. „wartet auf Freigabe vom Kunden“
    #[serde(default)]
    pub note: String,
    /// Wiedervorlage (Unix-Sekunden); None = ohne Termin
    #[serde(default)]
    pub remind_at: Option<u64>,
    /// Prüffrage für die regelmäßige Hintergrundprüfung; None = keine
    #[serde(default)]
    pub check_prompt: Option<String>,
    #[serde(default = "default_interval")]
    pub check_every_hours: u64,
    #[serde(default)]
    pub last_check_at: Option<u64>,
    #[serde(default)]
    pub last_check_result: Option<String>,
    /// Hat sich gemeldet und wartet darauf, dass du es dir ansiehst
    #[serde(default)]
    pub due: bool,
    #[serde(default)]
    pub due_reason: Option<String>,
    /// Prüfung läuft gerade (nur zur Laufzeit)
    #[serde(default, skip_deserializing)]
    pub checking: bool,
}

fn default_interval() -> u64 {
    24
}

/// Was der Nutzer beim Archivieren oder Bearbeiten festlegt.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivePlan {
    pub note: String,
    pub remind_at: Option<u64>,
    pub check_prompt: Option<String>,
    pub check_every_hours: Option<u64>,
}

impl ArchiveEntry {
    pub fn apply(&mut self, plan: ArchivePlan) {
        self.note = plan.note.trim().to_string();
        self.remind_at = plan.remind_at;
        self.check_prompt = plan.check_prompt.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        self.check_every_hours = plan.check_every_hours.unwrap_or(24).clamp(1, 24 * 30);
    }

    /// Steht eine Hintergrundprüfung an?
    pub fn check_due(&self, t: u64) -> bool {
        !self.due
            && !self.checking
            && self.claude_id.is_some()
            && self.check_prompt.is_some()
            && self
                .last_check_at
                .unwrap_or(self.archived_at)
                .saturating_add(self.check_every_hours * 3600)
                <= t
    }
}

#[derive(Default)]
pub struct Archive {
    pub entries: Vec<ArchiveEntry>,
    path: PathBuf,
}

impl Archive {
    pub fn load(path: PathBuf) -> Archive {
        let entries = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        Archive { entries, path }
    }

    /// Atomar speichern (temporäre Datei, dann umbenennen).
    pub fn save(&self) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(&self.entries).map_err(|e| e.to_string())?;
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut ArchiveEntry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    /// Setzt fällige Wiedervorlagen auf „meldet sich“. Gibt die neu fälligen zurück.
    pub fn mark_due_reminders(&mut self, t: u64) -> Vec<ArchiveEntry> {
        let mut out = vec![];
        for e in &mut self.entries {
            if !e.due && e.remind_at.is_some_and(|r| r <= t) {
                e.due = true;
                e.due_reason = Some("Wiedervorlage".into());
                out.push(e.clone());
            }
        }
        out
    }
}

// ---------- Claude im Hintergrund fragen ----------

/// Startet `claude -p` auf einer Kopie des Gesprächs und gibt den Antworttext zurück.
/// Läuft über die Login-Shell, damit `claude` wie im Terminal gefunden wird (Windows: direkt).
/// Schreibende Werkzeuge sind gesperrt; es wird nichts gespeichert.
pub fn ask_claude(folders: &[String], claude_id: &str, prompt: &str, timeout: Duration) -> Result<String, String> {
    let cwd = folders
        .first()
        .cloned()
        .or_else(crate::platform::home_dir)
        .unwrap_or_else(|| "/".into());
    let mut args: Vec<String> = ["--resume", claude_id, "--fork-session", "--no-session-persistence"]
        .into_iter()
        .chain(["--output-format", "json", "--disallowedTools", "Edit", "Write", "NotebookEdit"])
        .map(String::from)
        .collect();
    for extra in folders.iter().skip(1) {
        args.push("--add-dir".into());
        args.push(extra.clone());
    }
    run_claude(&cwd, &args, prompt, timeout)
}

/// Startet `claude -p <args> -- <prompt>` im Ordner `cwd` und gibt den Antworttext zurück
/// (`args` muss `--output-format json` enthalten).
fn run_claude(cwd: &str, args: &[String], prompt: &str, timeout: Duration) -> Result<String, String> {
    let mut cmd = claude_command();
    cmd.arg("-p").args(args);
    // Ende der Optionen, danach kommt nur noch die Frage
    cmd.arg("--").arg(prompt);
    cmd.current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("claude nicht startbar: {e}"))?;

    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out_t = thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let err_t = thread::spawn(move || {
        let mut s = String::new();
        let _ = stderr.read_to_string(&mut s);
        s
    });

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Zeitüberschreitung".into());
            }
            Ok(None) => thread::sleep(Duration::from_millis(500)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let out = out_t.join().unwrap_or_default();
    let err = err_t.join().unwrap_or_default();

    // Die letzte JSON-Zeile ist das Ergebnis (davor kann Ausgabe der Shell stehen).
    let result = out
        .lines()
        .rev()
        .find_map(|l| serde_json::from_str::<serde_json::Value>(l.trim()).ok())
        .ok_or_else(|| format!("Keine Antwort von claude. {}", err.trim()))?;
    let text = result.get("result").and_then(|r| r.as_str()).unwrap_or("").to_string();
    if result.get("is_error").and_then(|x| x.as_bool()).unwrap_or(false) {
        return Err(if text.is_empty() { "Fehler bei claude".into() } else { text });
    }
    Ok(text)
}

/// `claude` ohne Argumente, bereinigte Umgebung (auch für den Sprachassistenten, `assistant_claude.rs`).
pub fn claude_command() -> Command {
    #[cfg(not(windows))]
    let mut cmd = {
        let mut c = Command::new(crate::platform::login_shell());
        c.args(["-l", "-c", r#"exec claude "$@""#, "claude"]);
        c
    };
    #[cfg(windows)]
    let mut cmd = {
        let (program, pre) = crate::platform::claude_launch();
        let mut c = Command::new(program);
        c.args(pre);
        c
    };
    crate::platform::no_console_window(&mut cmd);
    for k in crate::sessions::inherited_claude_vars() {
        cmd.env_remove(k);
    }
    cmd.env_remove("AI_COCKPIT_EVENTS");
    cmd
}

/// Holt das letzte {...}-Objekt aus einem Antworttext.
pub fn extract_json(text: &str) -> Option<serde_json::Value> {
    let end = text.rfind('}')?;
    let mut start = text[..end].rfind('{')?;
    loop {
        if let Ok(v) = serde_json::from_str(&text[start..=end]) {
            return Some(v);
        }
        start = text[..start].rfind('{')?;
    }
}

pub fn check_prompt(question: &str) -> String {
    format!(
        "AUTOMATISCHE WIEDERVORLAGE-PRÜFUNG (kein Mensch liest mit).\n\
         Diese Sitzung ist archiviert. Prüfe Folgendes: {question}\n\n\
         Regeln: Nur nachsehen, nichts ändern, nichts senden, nichts anlegen. \
         Antworte am Ende mit genau einer Zeile JSON:\n\
         {{\"neu\": true oder false, \"zusammenfassung\": \"ein Satz, was es Neues gibt bzw. warum nicht\"}}"
    )
}

pub const SUGGEST_PROMPT: &str = "Diese Sitzung soll jetzt archiviert werden und sich später selbst wieder melden. \
Schlage dafür vor:\n\
- notiz: ein Satz, woran wir stehen und worauf wir warten\n\
- tage: nach wie vielen Tagen eine Wiedervorlage sinnvoll ist (Zahl), oder null ohne Termin\n\
- pruefung: eine konkrete Frage, mit der man regelmäßig prüfen kann, ob es weitergehen kann \
(z. B. ob eine bestimmte Mail eingegangen ist, sich eine Datei geändert hat), oder null, \
wenn sich das nicht automatisch prüfen lässt\n\
Ändere nichts. Antworte nur mit einer Zeile JSON: \
{\"notiz\": \"...\", \"tage\": 5, \"pruefung\": \"...\"}";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_aus_text() {
        let v = extract_json("Ich habe nachgesehen.\n{\"neu\": true, \"zusammenfassung\": \"Mail {x} da\"}").unwrap();
        assert_eq!(v["neu"], true);
        assert!(extract_json("nichts").is_none());
    }

    #[test]
    fn faelligkeit() {
        let mut a = Archive::default();
        a.entries.push(ArchiveEntry {
            id: "1".into(),
            project_id: "p".into(),
            title: "t".into(),
            agent: "claude".into(),
            claude_id: Some("c".into()),
            folders: vec![],
            started_at: 0,
            archived_at: 100,
            note: String::new(),
            remind_at: Some(200),
            check_prompt: Some("Mail da?".into()),
            check_every_hours: 1,
            last_check_at: None,
            last_check_result: None,
            due: false,
            due_reason: None,
            checking: false,
        });
        assert!(a.mark_due_reminders(150).is_empty());
        assert!(a.entries[0].check_due(100 + 3600));
        assert!(!a.entries[0].check_due(100 + 3599));
        assert_eq!(a.mark_due_reminders(200).len(), 1);
        assert!(a.entries[0].due);
        assert!(!a.entries[0].check_due(100 + 3600), "gemeldete nicht weiter prüfen");
    }
}
