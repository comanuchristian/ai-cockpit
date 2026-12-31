//! Claude-Aufruf des Sprachassistenten, auf kurze Wartezeit getrimmt.
//!
//! - **Vorgewärmt:** Der Start von `claude` kostet rund eine Sekunde. Deshalb startet der Prozess schon, sobald
//!   jemand den Assistenten ruft, zu sprechen oder zu tippen beginnt (`warm_up`), und wartet auf die Frage
//!   (`--input-format stream-json`). Das verbraucht noch nichts vom Abo.
//! - **Ohne Ballast:** `CLAUDE_CODE_SAFE_MODE` lässt CLAUDE.md, Hooks, Plugins, Skills und MCP-Server des Nutzers weg
//!   (Anmeldung bleibt). Der Assistent braucht nichts davon, es machte jede Antwort mehrere Sekunden langsamer.
//!
//! Speicher: höchstens ein wartender Prozess (~150 MB), nach `WARM_FOR` ohne Frage beendet. Jeder beantwortet genau
//! eine Frage. Endet die App, endet mit der Standardeingabe auch er.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

const WARM_FOR: Duration = Duration::from_secs(120);
const SYSTEM: &str = "Du bist der Sprachassistent der App AI-Cockpit. Halte dich genau an die Vorgaben in der Nachricht.";

struct Process {
    id: u64,
    model: String,
    child: Child,
    stdin: ChildStdin,
    /// Ergebniszeile (`type: result`); Kanal zu = Prozess hat vorher aufgehört
    result: mpsc::Receiver<serde_json::Value>,
    /// Anfang der Fehlerausgabe
    stderr: Arc<Mutex<String>>,
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

static WARM: Mutex<Option<Process>> = Mutex::new(None);

fn start(model: &str) -> Result<Process, String> {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let mut cmd = crate::archive::claude_command();
    cmd.args(["-p", "--model", model, "--tools", "", "--no-session-persistence", "--strict-mcp-config"])
        .args(["--system-prompt", SYSTEM])
        .args(["--input-format", "stream-json", "--output-format", "stream-json", "--verbose"])
        .env("CLAUDE_CODE_SAFE_MODE", "1")
        .current_dir(crate::platform::home_dir().unwrap_or_else(|| "/".into()))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("claude nicht startbar: {e}"))?;
    let stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut err = child.stderr.take().unwrap();
    let (tx, result) = mpsc::channel();
    std::thread::spawn(move || {
        // Andere Zeilen (Zwischenstände, Ausgabe der Login-Shell) überlesen
        for line in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
            if let Some(v) = result_line(&line) {
                let _ = tx.send(v);
            }
        }
    });
    let stderr = Arc::new(Mutex::new(String::new()));
    let e = stderr.clone();
    std::thread::spawn(move || {
        let mut head = vec![];
        let _ = err.by_ref().take(2000).read_to_end(&mut head);
        *e.lock().unwrap() = String::from_utf8_lossy(&head).trim().to_string();
        let _ = std::io::copy(&mut err, &mut std::io::sink()); // weiter leeren, sonst bliebe claude stehen
    });
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    Ok(Process { id, model: model.into(), child, stdin, result, stderr })
}

fn result_line(line: &[u8]) -> Option<serde_json::Value> {
    serde_json::from_slice::<serde_json::Value>(line).ok().filter(|v| v["type"] == "result")
}

/// Prozess für die nächste Frage bereitstellen, falls noch keiner wartet. Kehrt sofort zurück.
pub fn warm_up(model: &str) {
    let mut slot = WARM.lock().unwrap();
    if slot.as_mut().is_some_and(|p| p.model == model && matches!(p.child.try_wait(), Ok(None))) {
        return;
    }
    *slot = None;
    match start(model) {
        Ok(p) => {
            let id = p.id;
            *slot = Some(p);
            std::thread::spawn(move || {
                std::thread::sleep(WARM_FOR);
                WARM.lock().unwrap().take_if(|p| p.id == id);
            });
        }
        Err(e) => eprintln!("Assistent: {e}"),
    }
}

/// Wartenden Prozess beenden (Fenster geschlossen).
pub fn cool_down() {
    WARM.lock().unwrap().take();
}

/// Frage stellen und auf den Antworttext warten.
pub fn ask(model: &str, prompt: &str, timeout: Duration) -> Result<String, String> {
    let warm = WARM.lock().unwrap().take().filter(|p| p.model == model);
    if let Some(p) = warm {
        match answer(p, prompt, timeout) {
            // Der wartende Prozess war schon tot oder hat die Frage nicht angenommen: einmal frisch versuchen
            Err(Failure::Gone(e)) => eprintln!("Assistent: vorgewärmter Prozess fiel aus ({e})"),
            r => return r.map_err(Failure::text),
        }
    }
    answer(start(model)?, prompt, timeout).map_err(Failure::text)
}

enum Failure {
    /// Prozess endete ohne Ergebnis
    Gone(String),
    /// Fehler von Claude (z. B. nicht angemeldet) oder Zeitüberschreitung
    Failed(String),
}

impl Failure {
    fn text(self) -> String {
        match self {
            Failure::Gone(e) => format!("Keine Antwort von claude. {e}").trim().to_string(),
            Failure::Failed(e) => e,
        }
    }
}

fn answer(mut p: Process, prompt: &str, timeout: Duration) -> Result<String, Failure> {
    let begin = Instant::now();
    let msg = serde_json::json!({"type": "user", "message": {"role": "user", "content": prompt}});
    let sent = writeln!(p.stdin, "{msg}").and_then(|_| p.stdin.flush());
    let result = match sent {
        Ok(()) => p.result.recv_timeout(timeout),
        Err(_) => Err(mpsc::RecvTimeoutError::Disconnected),
    };
    match result {
        Ok(v) => {
            if cfg!(debug_assertions) {
                eprintln!("Assistent: Antwort von Claude nach {:.1} s", begin.elapsed().as_secs_f32());
            }
            let text = v["result"].as_str().unwrap_or("").to_string();
            match v["is_error"].as_bool() {
                Some(true) => Err(Failure::Failed(if text.is_empty() { "Fehler bei claude".into() } else { text })),
                _ => Ok(text),
            }
        }
        Err(mpsc::RecvTimeoutError::Timeout) => Err(Failure::Failed("Zeitüberschreitung".into())),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            std::thread::sleep(Duration::from_millis(50)); // Fehlerausgabe noch ankommen lassen
            let e = p.stderr.lock().unwrap().clone();
            Err(Failure::Gone(e))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ergebniszeile() {
        assert!(result_line(b"Willkommen in der Shell").is_none());
        assert!(result_line(br#"{"type":"assistant","message":{}}"#).is_none());
        assert_eq!(result_line(br#"{"type":"result","result":"ok"}"#).unwrap()["result"], "ok");
    }

    /// Echt (braucht Anmeldung): kalt und vorgewärmt, `cargo test warm_echt -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn warm_echt() {
        let ask = |what: &str| {
            let t = Instant::now();
            let r = ask("haiku", "Antworte nur mit dem Wort Hallo.", Duration::from_secs(60)).unwrap();
            println!("{what}: {r} ({:.1} s)", t.elapsed().as_secs_f32());
            assert!(r.contains("Hallo"));
        };
        ask("kalt");
        warm_up("haiku");
        std::thread::sleep(Duration::from_secs(3));
        ask("vorgewärmt");
        assert!(WARM.lock().unwrap().is_none(), "jeder Prozess beantwortet nur eine Frage");
        // Wartender Prozess fällt aus: Die Frage wird trotzdem beantwortet
        warm_up("haiku");
        let _ = WARM.lock().unwrap().as_mut().unwrap().child.kill();
        ask("nach Ausfall");
        warm_up("haiku");
        cool_down();
        assert!(WARM.lock().unwrap().is_none());
    }
}
