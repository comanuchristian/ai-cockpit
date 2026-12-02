//! Nutzung des Claude-Abos: Wie viel Prozent der Nutzungsgrenzen (5-Stunden-Fenster,
//! Woche …) sind verbraucht? Dieselben Zahlen zeigt Claude Code mit `/usage`.
//!
//! Ablauf:
//! 1. Anmeldedaten von Claude Code lesen (macOS: Schlüsselbund, Eintrag
//!    „Claude Code-credentials“; sonst `~/.claude/.credentials.json`).
//! 2. Mit dem Zugangs-Token `GET https://api.anthropic.com/api/oauth/usage` abfragen
//!    (per `curl`, damit keine HTTP-Bibliothek nötig ist). Das Token geht über stdin
//!    an curl, nicht über die Befehlszeile (sonst wäre es in der Prozessliste sichtbar).
//! 3. Antwort in eine Liste von Grenzen mit Prozent und Zurücksetz-Zeitpunkt umwandeln.
//!
//! Das Cockpit erneuert abgelaufene Tokens bewusst **nicht** selbst: Das Erneuern
//! tauscht das Refresh-Token aus und könnte Claude Code abmelden. Claude Code erneuert
//! das Token, sobald eine Sitzung läuft; bis dahin meldet die Abfrage „abgelaufen“.
//!
//! Ergebnisse werden 60 s zwischengespeichert, damit mehrere Fenster den Dienst nicht
//! mehrfach abfragen.

use serde::Serialize;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const CACHE_FOR: Duration = Duration::from_secs(60);

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    /// Schlüssel aus der Antwort, z. B. `five_hour`
    pub key: String,
    /// Deutsche Bezeichnung für die Oberfläche
    pub label: String,
    /// Verbraucht in Prozent (0–100, kann bei Überschreitung darüber liegen)
    pub percent: f64,
    /// Zeitpunkt, zu dem die Grenze zurückgesetzt wird (ISO 8601), falls bekannt
    pub resets_at: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct UsageReport {
    /// Abo laut Anmeldedaten, z. B. „max“ oder „pro“
    pub plan: Option<String>,
    pub windows: Vec<UsageWindow>,
    /// Abrufzeitpunkt, Unix-Sekunden
    pub fetched_at: u64,
}

static CACHE: Mutex<Option<(Instant, Result<UsageReport, String>)>> = Mutex::new(None);

/// Tauri-Befehl: aktuelle Nutzung. `force` umgeht den Zwischenspeicher (Klick auf „Aktualisieren“).
#[tauri::command]
pub async fn subscription_usage(force: bool) -> Result<UsageReport, String> {
    if !force {
        if let Some((at, res)) = CACHE.lock().unwrap().as_ref() {
            if at.elapsed() < CACHE_FOR {
                return res.clone();
            }
        }
    }
    let res = tauri::async_runtime::spawn_blocking(fetch)
        .await
        .map_err(|e| e.to_string())?;
    *CACHE.lock().unwrap() = Some((Instant::now(), res.clone()));
    res
}

struct Credentials {
    token: String,
    plan: Option<String>,
    expires_at_ms: Option<u64>,
}

fn fetch() -> Result<UsageReport, String> {
    let creds = read_credentials()?;
    let now_ms = now_secs() * 1000;
    if creds.expires_at_ms.is_some_and(|e| e < now_ms) {
        return Err("Anmeldung abgelaufen. Sie wird erneuert, sobald eine Claude-Sitzung läuft.".into());
    }
    let (status, body) = http_get(&creds.token)?;
    match status {
        200 => {}
        401 | 403 => {
            return Err("Anmeldung abgelaufen oder ungültig. Eine Claude-Sitzung starten oder in Claude Code `/login` ausführen.".into());
        }
        429 => return Err("Zu viele Abfragen, später erneut versuchen.".into()),
        s => return Err(format!("Nutzung nicht abrufbar (HTTP {s}).")),
    }
    let json: serde_json::Value =
        serde_json::from_str(&body).map_err(|_| "Unerwartete Antwort vom Nutzungsdienst.".to_string())?;
    Ok(UsageReport {
        plan: creds.plan,
        windows: parse_windows(&json),
        fetched_at: now_secs(),
    })
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Liest die Anmeldedaten von Claude Code (nur das Abo-Login, nicht API-Schlüssel).
fn read_credentials() -> Result<Credentials, String> {
    let mut raw: Option<String> = None;
    if cfg!(target_os = "macos") {
        let mut cmd = Command::new("/usr/bin/security");
        cmd.args(["find-generic-password", "-s", "Claude Code-credentials", "-w"]);
        if let Ok(out) = cmd.output() {
            if out.status.success() {
                raw = Some(String::from_utf8_lossy(&out.stdout).trim().to_string());
            }
        }
    }
    if raw.is_none() {
        let dir = std::env::var("CLAUDE_CONFIG_DIR")
            .ok()
            .filter(|d| !d.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| crate::platform::home_dir().map(|h| std::path::Path::new(&h).join(".claude")));
        if let Some(dir) = dir {
            raw = std::fs::read_to_string(dir.join(".credentials.json")).ok();
        }
    }
    let raw = raw.ok_or_else(|| {
        "Keine Claude-Anmeldung gefunden. Claude Code einmal starten und mit dem Abo anmelden (`/login`).".to_string()
    })?;
    parse_credentials(&raw)
}

fn parse_credentials(raw: &str) -> Result<Credentials, String> {
    let json: serde_json::Value =
        serde_json::from_str(raw).map_err(|_| "Anmeldedaten von Claude Code nicht lesbar.".to_string())?;
    let oauth = &json["claudeAiOauth"];
    let token = oauth["accessToken"]
        .as_str()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| "Claude Code ist nicht mit einem Abo angemeldet (nur API-Schlüssel?).".to_string())?;
    Ok(Credentials {
        token: token.to_string(),
        plan: oauth["subscriptionType"].as_str().map(str::to_string),
        expires_at_ms: oauth["expiresAt"].as_u64(),
    })
}

/// GET per curl. Gibt (HTTP-Status, Antworttext) zurück.
fn http_get(token: &str) -> Result<(u16, String), String> {
    use std::io::Write;
    // Bei Windows liegt curl.exe seit Windows 10 (1803) im System.
    let mut cmd = Command::new("curl");
    cmd.args(["-sS", "-m", "15", "-H", "@-", "-w", "\n%{http_code}", USAGE_URL])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::platform::no_console_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("curl nicht startbar: {e}"))?;
    {
        let mut stdin = child.stdin.take().ok_or("curl: keine Eingabe")?;
        let headers = format!(
            "Authorization: Bearer {token}\nanthropic-beta: oauth-2025-04-20\nAccept: application/json\nUser-Agent: ai-cockpit\n"
        );
        stdin.write_all(headers.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("Keine Verbindung zum Nutzungsdienst (offline?).".into());
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", text.as_str()));
    let status = code.trim().parse().unwrap_or(0);
    Ok((status, body.to_string()))
}

/// Bekannte Grenzen in Anzeige-Reihenfolge. Unbekannte (neue) Grenzen erscheinen danach
/// mit ihrem Schlüssel als Name, damit nichts verloren geht, wenn Anthropic etwas ergänzt.
const KNOWN: &[(&str, &str)] = &[
    ("five_hour", "5-Stunden-Fenster"),
    ("seven_day", "Woche, alle Modelle"),
    ("seven_day_opus", "Woche, Opus"),
    ("seven_day_sonnet", "Woche, Sonnet"),
    ("seven_day_oauth_apps", "Woche, verbundene Apps"),
    ("extra_usage", "Zusatznutzung (Monat)"),
];

/// Jedes Objekt auf oberster Ebene mit einer Zahl `utilization` ist eine Grenze.
/// `null` heißt: gilt für dieses Abo nicht. Zusatznutzung nur, wenn eingeschaltet.
fn parse_windows(json: &serde_json::Value) -> Vec<UsageWindow> {
    let Some(obj) = json.as_object() else { return vec![] };
    let mut out: Vec<(usize, UsageWindow)> = vec![];
    for (key, val) in obj {
        let Some(percent) = val.get("utilization").and_then(|u| u.as_f64()) else { continue };
        if val.get("is_enabled").and_then(|e| e.as_bool()) == Some(false) {
            continue;
        }
        let pos = KNOWN.iter().position(|(k, _)| k == key);
        let label = pos.map(|i| KNOWN[i].1.to_string()).unwrap_or_else(|| key.replace('_', " "));
        out.push((
            pos.unwrap_or(KNOWN.len()),
            UsageWindow {
                key: key.clone(),
                label,
                percent,
                resets_at: val.get("resets_at").and_then(|r| r.as_str()).map(str::to_string),
            },
        ));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.key.cmp(&b.1.key)));
    out.into_iter().map(|(_, w)| w).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grenzen_aus_antwort() {
        let json: serde_json::Value = serde_json::from_str(
            r#"{
              "seven_day": {"utilization": 41.0, "resets_at": "2026-12-06T08:00:00+00:00"},
              "five_hour": {"utilization": 23.5, "resets_at": "2026-12-02T15:00:00+00:00"},
              "seven_day_opus": null,
              "seven_day_sonnet": {"utilization": 3, "resets_at": null},
              "extra_usage": {"is_enabled": false, "utilization": null},
              "neue_grenze": {"utilization": 7}
            }"#,
        )
        .unwrap();
        let w = parse_windows(&json);
        let keys: Vec<&str> = w.iter().map(|w| w.key.as_str()).collect();
        assert_eq!(keys, ["five_hour", "seven_day", "seven_day_sonnet", "neue_grenze"]);
        assert_eq!(w[0].percent, 23.5);
        assert_eq!(w[0].label, "5-Stunden-Fenster");
        assert_eq!(w[2].resets_at, None);
        assert_eq!(w[3].label, "neue grenze");
    }

    #[test]
    fn anmeldedaten_lesen() {
        let c = parse_credentials(
            r#"{"claudeAiOauth":{"accessToken":"abc","refreshToken":"x","expiresAt":1767225600000,"subscriptionType":"max"}}"#,
        )
        .unwrap();
        assert_eq!(c.token, "abc");
        assert_eq!(c.plan.as_deref(), Some("max"));
        assert_eq!(c.expires_at_ms, Some(1767225600000));
        assert!(parse_credentials(r#"{"primaryApiKey":"x"}"#).is_err());
    }
}
