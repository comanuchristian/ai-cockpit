//! projectfacts-Tickets als Vorlage für Kanban-Aufgaben.
//!
//! projectfacts ist ein Ticket-/Projektsystem (je Firma eine eigene Instanz, z. B.
//! `https://firma.projectfacts.de`). Die REST-API meldet man mit einem **Gerätezugang** an:
//! In projectfacts unter Gerätepasswörter angelegt, bestehend aus Benutzername (= Geräte-Id)
//! und Passwort, per HTTP Basic. Der Zugang gehört zu genau einem projectfacts-Benutzer.
//!
//! Ablauf:
//! 1. Einstellungen: Adresse, Gerätebenutzer, Gerätepasswort speichern. Dabei wird der Zugang
//!    geprüft (`GET /api/device/<benutzer>`) und der zugehörige Benutzer gemerkt.
//! 2. „Neue Aufgabe“ → Ticket wählen: nur Tickets, deren Verantwortlicher (`owner`) dieser
//!    Benutzer ist und die nicht geschlossen sind (Status mit Zuständigkeit ≠ `NONE`).
//! 3. Das gewählte Ticket füllt Titel und Beschreibung der Aufgabe (Nummer, Betreff, Kunde,
//!    Status, Anfragetext). Details gibt es nur für Tickets aus der eigenen Liste.
//!
//! Zugangsdaten liegen in `projectfacts.json` im App-Datenordner, nur für den eigenen Benutzer
//! lesbar (0600, wie `remote.json`). Das Passwort geht nie an die Oberfläche zurück und wird
//! curl über stdin übergeben (nicht in der Prozessliste sichtbar). HTTP per curl wie in
//! `usage.rs`/`remote.rs`, damit keine HTTP-Bibliothek nötig ist.

use crate::AppState;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::State;

/// Höchstens so viele Tickets in der Auswahl (neueste Änderung zuerst). Hält Abfragen und Speicher klein.
const MAX_TICKETS: usize = 60;
/// Liste kurz zwischenspeichern, damit Öffnen/Schließen der Auswahl die API nicht jedes Mal abfragt.
const LIST_CACHE_FOR: Duration = Duration::from_secs(60);
/// Ticketstatus ändern sich praktisch nie.
const STATES_CACHE_FOR: Duration = Duration::from_secs(3600);
/// Anfragetext in der Aufgabe begrenzen (Rest liest Claude bei Bedarf selbst nach).
const MAX_CONTENT_CHARS: usize = 4000;
/// Gleichzeitige Anfragen beim Laden der Ticketdetails.
const PARALLEL: usize = 8;

#[derive(Serialize, Deserialize, Default, Clone)]
#[serde(rename_all = "camelCase")]
struct Config {
    host: String,
    username: String,
    password: String,
    #[serde(default)]
    user_id: Option<u64>,
    #[serde(default)]
    user_name: Option<String>,
}

/// Was die Oberfläche sieht – ohne Passwort.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PfInfo {
    pub configured: bool,
    pub host: String,
    pub username: String,
    pub has_password: bool,
    /// Name des projectfacts-Benutzers, dem der Gerätezugang gehört
    pub user_name: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PfTicket {
    pub id: u64,
    /// z. B. „IN20-4845“ (ohne die eckigen Klammern, mit denen projectfacts sie speichert)
    pub number: String,
    pub subject: String,
    pub state: String,
    pub organization: Option<String>,
    pub project: Option<String>,
    /// Priorität (Zahl aus projectfacts, höher = wichtiger); bei vielen Tickets nicht gesetzt
    pub priority: Option<i64>,
    /// Fälligkeit (ISO 8601)
    pub due: Option<String>,
    /// Letzte Änderung (ISO 8601)
    pub changed: Option<String>,
    /// Ticketkanal, z. B. „Support“ oder „Projektarbeit“ (nicht im Ticket selbst; per Abfrage je Kanal ermittelt)
    pub channel: Option<String>,
    /// Modul = erste Kategorie des Tickets, z. B. „Rechnungen“ (Kategorien wie „WIN“ dahinter sind meist Plattformen)
    pub module: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PfTicketDetail {
    #[serde(flatten)]
    pub ticket: PfTicket,
    pub contact: Option<String>,
    /// Text der ersten Anfrage (aus HTML in Klartext umgewandelt, gekürzt)
    pub content: String,
}

/// Zuletzt geladene Liste: (Zeitpunkt, Benutzer, Suchtext, Tickets)
static LIST_CACHE: Mutex<Option<(Instant, u64, String, Vec<PfTicket>)>> = Mutex::new(None);
static STATES_CACHE: Mutex<Option<(Instant, String, Vec<u64>)>> = Mutex::new(None);
/// Ticketkanäle (Id, Name), ändern sich praktisch nie.
static CHANNELS_CACHE: Mutex<Option<(Instant, String, Vec<(u64, String)>)>> = Mutex::new(None);
/// Ids der zuletzt geladenen eigenen Tickets – nur für diese gibt es Details.
static MINE: Mutex<Option<HashSet<u64>>> = Mutex::new(None);

fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("projectfacts.json")
}

fn load(data_dir: &Path) -> Option<Config> {
    let raw = std::fs::read_to_string(config_path(data_dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

fn info(c: Option<&Config>) -> PfInfo {
    match c {
        Some(c) => PfInfo {
            configured: !c.host.is_empty() && !c.username.is_empty() && !c.password.is_empty() && c.user_id.is_some(),
            host: c.host.clone(),
            username: c.username.clone(),
            has_password: !c.password.is_empty(),
            user_name: c.user_name.clone(),
        },
        None => PfInfo { configured: false, host: String::new(), username: String::new(), has_password: false, user_name: None },
    }
}

fn clear_caches() {
    *LIST_CACHE.lock().unwrap() = None;
    *STATES_CACHE.lock().unwrap() = None;
    *CHANNELS_CACHE.lock().unwrap() = None;
    *MINE.lock().unwrap() = None;
}

/// Adresse vereinheitlichen: `firma.projectfacts.de/api/` → `https://firma.projectfacts.de`.
fn normalize_host(raw: &str) -> Result<String, String> {
    let mut h = raw.trim().trim_end_matches('/').to_string();
    if h.is_empty() {
        return Err("Bitte die Adresse der projectfacts-Instanz angeben.".into());
    }
    if !h.contains("://") {
        h = format!("https://{h}");
    }
    if !h.starts_with("https://") {
        return Err("Die Adresse muss mit https:// beginnen (das Passwort darf nicht unverschlüsselt übertragen werden).".into());
    }
    if let Some(s) = h.strip_suffix("/api") {
        h = s.to_string();
    }
    // Nur Rechnername (+ Port/Pfad), keine Leerzeichen oder Steuerzeichen in der Adresse
    if h.len() <= "https://".len() || h.chars().any(|c| c.is_whitespace() || c.is_control() || c == '@') {
        return Err("Ungültige Adresse.".into());
    }
    Ok(h)
}

// ---------- Tauri-Befehle ----------

#[tauri::command]
pub fn pf_state(state: State<'_, AppState>) -> PfInfo {
    info(load(&state.data_dir).as_ref())
}

/// Zugang speichern. Leeres Passwort = bisheriges behalten. Prüft den Zugang vor dem Speichern.
#[tauri::command]
pub async fn pf_configure(
    state: State<'_, AppState>,
    host: String,
    username: String,
    password: String,
) -> Result<PfInfo, String> {
    let data_dir = state.data_dir.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let host = normalize_host(&host)?;
        let username = username.trim().to_string();
        if username.is_empty() {
            return Err("Bitte den Gerätebenutzer angeben.".into());
        }
        let password = if password.is_empty() {
            // Gespeichertes Passwort nur für dieselbe Adresse und denselben Benutzer weiterverwenden –
            // sonst ginge es an eine andere (evtl. vertippte) Adresse.
            load(&data_dir)
                .filter(|c| c.host == host && c.username == username && !c.password.is_empty())
                .map(|c| c.password)
                .ok_or("Bitte das Gerätepasswort angeben.")?
        } else {
            password
        };
        let mut c = Config { host, username, password, user_id: None, user_name: None };
        let (id, name) = whoami(&c)?;
        c.user_id = Some(id);
        c.user_name = Some(name);
        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        let json = serde_json::to_vec_pretty(&c).map_err(|e| e.to_string())?;
        crate::remote::write_private(&config_path(&data_dir), &json)?;
        clear_caches();
        Ok(info(Some(&c)))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn pf_forget(state: State<'_, AppState>) -> Result<PfInfo, String> {
    let p = config_path(&state.data_dir);
    if p.exists() {
        std::fs::remove_file(&p).map_err(|e| e.to_string())?;
    }
    clear_caches();
    Ok(info(None))
}

/// Eigene offene Tickets, zuletzt geänderte zuerst. `query` sucht serverseitig in Nummer und Betreff,
/// damit auch ältere Tickets jenseits der ersten `MAX_TICKETS` auffindbar sind.
#[tauri::command]
pub async fn pf_my_tickets(state: State<'_, AppState>, force: bool, query: String) -> Result<Vec<PfTicket>, String> {
    let query = query.trim().chars().take(100).collect::<String>();
    let c = load(&state.data_dir).ok_or("projectfacts ist nicht eingerichtet (Einstellungen → projectfacts).")?;
    let user = c.user_id.ok_or("projectfacts-Zugang erneut speichern (Benutzer unbekannt).")?;
    if !force {
        if let Some((at, u, q, list)) = LIST_CACHE.lock().unwrap().as_ref() {
            if *u == user && *q == query && at.elapsed() < LIST_CACHE_FOR {
                return Ok(list.clone());
            }
        }
    }
    let q = query.clone();
    let list = tauri::async_runtime::spawn_blocking(move || my_tickets(&c, user, &q))
        .await
        .map_err(|e| e.to_string())??;
    {
        let mut mine = MINE.lock().unwrap();
        let m = mine.get_or_insert_with(HashSet::new);
        // Begrenzen (Speicher); danach zählt nur die aktuelle Liste
        if m.len() > 5000 {
            m.clear();
        }
        m.extend(list.iter().map(|t| t.id));
    }
    *LIST_CACHE.lock().unwrap() = Some((Instant::now(), user, query, list.clone()));
    Ok(list)
}

/// Details eines eigenen Tickets (für Titel und Beschreibung der Aufgabe).
#[tauri::command]
pub async fn pf_ticket(state: State<'_, AppState>, id: u64) -> Result<PfTicketDetail, String> {
    let c = load(&state.data_dir).ok_or("projectfacts ist nicht eingerichtet.")?;
    // Nur Tickets aus der eigenen Liste – fremde Tickets gibt das Cockpit nicht heraus.
    if !MINE.lock().unwrap().as_ref().is_some_and(|m| m.contains(&id)) {
        return Err("Dieses Ticket gehört nicht zu deinen offenen Tickets.".into());
    }
    tauri::async_runtime::spawn_blocking(move || ticket_detail(&c, id))
        .await
        .map_err(|e| e.to_string())?
}

// ---------- Abfragen ----------

/// Benutzer des Gerätezugangs: (Id, Name).
fn whoami(c: &Config) -> Result<(u64, String), String> {
    let dev = get(c, &format!("/api/device/{}", enc(&c.username)))?;
    let user = &dev["user"];
    let id = user["value"].as_u64().ok_or(
        "Zugang angenommen, aber kein Benutzer gefunden. Ist der Gerätebenutzer die Kennung aus projectfacts (Gerätepasswörter)?",
    )?;
    let name = user["caption"].as_str().unwrap_or("").to_string();
    Ok((id, name))
}

/// Ids der Status, in denen ein Ticket noch offen ist (Zuständigkeit intern oder extern, nicht „niemand“).
fn open_states(c: &Config) -> Result<Vec<u64>, String> {
    if let Some((at, host, ids)) = STATES_CACHE.lock().unwrap().as_ref() {
        if *host == c.host && at.elapsed() < STATES_CACHE_FOR {
            return Ok(ids.clone());
        }
    }
    let all = ids_of(&get(c, "/api/ticketstate;limit=100")?);
    let details = parallel(&all, |id| get(c, &format!("/api/ticketstate/{id}")));
    let mut open = vec![];
    for (id, d) in all.iter().zip(details) {
        let d = d?;
        if d["responsibility"]["value"].as_str() != Some("NONE") {
            open.push(*id);
        }
    }
    *STATES_CACHE.lock().unwrap() = Some((Instant::now(), c.host.clone(), open.clone()));
    Ok(open)
}

fn my_tickets(c: &Config, user: u64, query: &str) -> Result<Vec<PfTicket>, String> {
    let states = open_states(c)?;
    // `search*=` = „enthält“ (Nummer, Betreff …), siehe OpenAPI-Beschreibung von projectfacts
    let search = if query.is_empty() { String::new() } else { format!("&search*={}", enc(query)) };
    // Je offenem Status die zuletzt geänderten eigenen Tickets (die API filtert nur nach einem Status)
    let lists = parallel(&states, |s| {
        get(c, &format!("/api/ticket;limit={MAX_TICKETS};sort=!changedate?owner={user}&state={s}{search}"))
    });
    let mut found: Vec<(String, u64)> = vec![];
    for l in lists {
        if let Some(items) = l?["items"].as_array() {
            for it in items {
                if let Some(id) = it["value"].as_u64() {
                    found.push((it["lastModifiedDate"].as_str().unwrap_or("").to_string(), id));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.dedup_by_key(|f| f.1);
    found.truncate(MAX_TICKETS);
    let ids: Vec<u64> = found.into_iter().map(|f| f.1).collect();
    let details = parallel(&ids, |id| get(c, &format!("/api/ticket/{id}")));
    let mut out = vec![];
    for (id, d) in ids.iter().zip(details) {
        // Einzelne nicht lesbare Tickets überspringen statt die ganze Liste scheitern zu lassen
        if let Ok(d) = d {
            out.push(ticket_of(*id, &d));
        }
    }
    // Kanal: steht nicht im Ticket, die Liste lässt sich aber danach filtern. Fehler hier sind nicht schlimm
    // (dann eben ohne Kanal).
    let wanted: HashSet<u64> = out.iter().map(|t| t.id).collect();
    if let Ok(chan) = channels_of(c, user, &wanted) {
        for t in &mut out {
            t.channel = chan.get(&t.id).cloned();
        }
    }
    Ok(out)
}

/// Alle Ticketkanäle (Id, Name), zwischengespeichert.
fn channels(c: &Config) -> Result<Vec<(u64, String)>, String> {
    if let Some((at, host, list)) = CHANNELS_CACHE.lock().unwrap().as_ref() {
        if *host == c.host && at.elapsed() < STATES_CACHE_FOR {
            return Ok(list.clone());
        }
    }
    let v = get(c, "/api/ticketchannel;limit=100")?;
    let list: Vec<(u64, String)> = v["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| Some((i["value"].as_u64()?, i["caption"].as_str()?.trim().to_string())))
        .filter(|(_, n)| !n.is_empty())
        .collect();
    *CHANNELS_CACHE.lock().unwrap() = Some((Instant::now(), c.host.clone(), list.clone()));
    Ok(list)
}

/// Kanal je Ticket: je Kanal die zuletzt geänderten eigenen Tickets abfragen (nur Ids) und zuordnen.
fn channels_of(c: &Config, user: u64, wanted: &HashSet<u64>) -> Result<HashMap<u64, String>, String> {
    let chans = channels(c)?;
    let lists = parallel(&chans, |(id, _)| get(c, &format!("/api/ticket;limit=500;sort=!changedate?owner={user}&channel={id}")));
    let mut out = HashMap::new();
    for ((_, name), l) in chans.iter().zip(lists) {
        let Ok(l) = l else { continue };
        for id in ids_of(&l) {
            if wanted.contains(&id) {
                out.entry(id).or_insert_with(|| name.clone());
            }
        }
    }
    Ok(out)
}

fn ticket_detail(c: &Config, id: u64) -> Result<PfTicketDetail, String> {
    let t = get(c, &format!("/api/ticket/{id}"))?;
    let mut content = String::new();
    if let Some(first) = t["firstProcess"]["value"].as_u64() {
        if let Ok(p) = get(c, &format!("/api/ticketprocess/{first}")) {
            let raw = p["content"].as_str().or(p["preview"].as_str()).unwrap_or("");
            content = html_to_text(raw);
        }
    }
    if content.is_empty() {
        content = html_to_text(t["description"].as_str().unwrap_or(""));
    }
    Ok(PfTicketDetail {
        ticket: ticket_of(id, &t),
        contact: caption(&t["contact"]),
        content: truncate(&content, MAX_CONTENT_CHARS),
    })
}

fn ticket_of(id: u64, t: &Value) -> PfTicket {
    PfTicket {
        id,
        number: t["ticketNumber"].as_str().unwrap_or("").trim_matches(|c| c == '[' || c == ']').to_string(),
        subject: t["subject"].as_str().unwrap_or("").trim().to_string(),
        state: caption(&t["state"]).unwrap_or_default(),
        organization: caption(&t["organization"]),
        project: caption(&t["project"]),
        priority: t["priority"].as_i64(),
        due: t["dueDate"].as_str().map(str::to_string),
        changed: t["changedate"].as_str().map(str::to_string),
        channel: None,
        module: module_of(t["categories"].as_str().unwrap_or("")),
    }
}

/// Erste Kategorie als Modul („Rechnungen,WIN,WEB“ → „Rechnungen“).
fn module_of(categories: &str) -> Option<String> {
    categories.split(',').map(str::trim).find(|s| !s.is_empty()).map(str::to_string)
}

fn caption(v: &Value) -> Option<String> {
    v["caption"].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
}

fn ids_of(list: &Value) -> Vec<u64> {
    list["items"].as_array().map(|a| a.iter().filter_map(|i| i["value"].as_u64()).collect()).unwrap_or_default()
}

/// Führt `f` für alle Einträge aus, höchstens `PARALLEL` gleichzeitig; Ergebnis in Eingabe-Reihenfolge.
fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = Vec::with_capacity(items.len());
    for chunk in items.chunks(PARALLEL) {
        std::thread::scope(|s| {
            let handles: Vec<_> = chunk.iter().map(|i| s.spawn(|| f(i))).collect();
            for h in handles {
                out.push(h.join().expect("projectfacts-Abfrage abgestürzt"));
            }
        });
    }
    out
}

// ---------- HTTP ----------

/// GET mit HTTP Basic. Zugangsdaten über stdin an curl. Fehler als verständliche Meldung.
fn get(c: &Config, path: &str) -> Result<Value, String> {
    let url = format!("{}{}", c.host, path);
    let mut cmd = Command::new("curl");
    // -g: eckige Klammern/Ausrufezeichen in der Adresse nicht als Platzhalter deuten;
    // --max-filesize: Antworten begrenzen (Speicher)
    cmd.args(["-sS", "-g", "--max-filesize", "8388608", "-m", "20", "-H", "@-", "-w", "\n%{http_code}"])
        .arg(&url)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::platform::no_console_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| format!("curl nicht startbar: {e}"))?;
    {
        let mut stdin = child.stdin.take().ok_or("curl: keine Eingabe")?;
        let auth = base64::engine::general_purpose::STANDARD.encode(format!("{}:{}", c.username, c.password));
        let headers = format!("Authorization: Basic {auth}\nAccept: application/json\nUser-Agent: ai-cockpit\n");
        stdin.write_all(headers.as_bytes()).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("projectfacts nicht erreichbar ({}).", host_only(&c.host)));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let (body, code) = text.rsplit_once('\n').unwrap_or(("", &text));
    match code.trim().parse::<u16>().unwrap_or(0) {
        200..=299 => serde_json::from_str(body).map_err(|_| "Unerwartete Antwort von projectfacts.".to_string()),
        401 => Err("Gerätebenutzer oder Gerätepasswort falsch.".into()),
        403 => Err("Keine Berechtigung für diese Abfrage in projectfacts.".into()),
        404 => Err("Nicht gefunden – Adresse oder Gerätebenutzer prüfen.".into()),
        code => Err(format!("projectfacts antwortet mit HTTP {code}.")),
    }
}

fn host_only(h: &str) -> &str {
    h.trim_start_matches("https://")
}

/// Prozent-Kodierung für einen Pfadbestandteil.
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut t: String = s.chars().take(max).collect();
    t.push_str(" …");
    t
}

/// Einfache Umwandlung des Ticket-HTML in Text: Zeilenumbrüche erhalten, Tags entfernen,
/// gängige Entities auflösen, mehrfache Leerzeilen zusammenfassen.
fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let Some(j) = rest[i..].find('>') else {
            rest = "";
            break;
        };
        let tag = rest[i + 1..i + j].trim_start_matches('/').to_ascii_lowercase();
        let name: String = tag.chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
        if matches!(name.as_str(), "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4") {
            out.push('\n');
        }
        rest = &rest[i + j + 1..];
    }
    out.push_str(rest);
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&auml;", "ä")
        .replace("&ouml;", "ö")
        .replace("&uuml;", "ü")
        .replace("&Auml;", "Ä")
        .replace("&Ouml;", "Ö")
        .replace("&Uuml;", "Ü")
        .replace("&szlig;", "ß")
        .replace("&amp;", "&");
    let mut lines: Vec<&str> = vec![];
    for l in out.lines().map(str::trim_end) {
        if l.trim().is_empty() && lines.last().is_none_or(|p| p.trim().is_empty()) {
            continue;
        }
        lines.push(l);
    }
    lines.join("\n").trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_wird_vereinheitlicht() {
        assert_eq!(normalize_host("firma.projectfacts.de/api/").unwrap(), "https://firma.projectfacts.de");
        assert_eq!(normalize_host(" https://x.example.org/ ").unwrap(), "https://x.example.org");
        assert!(normalize_host("http://x.example.org").is_err());
        assert!(normalize_host("").is_err());
        assert!(normalize_host("https://user@x.org").is_err());
    }

    #[test]
    fn html_wird_text() {
        let t = html_to_text("Hallo,<br><br><br>seit dem Update &amp; so.<br>Gruß<p>Ende</p>");
        assert_eq!(t, "Hallo,\n\nseit dem Update & so.\nGruß\nEnde");
        assert_eq!(html_to_text("ohne <b>Tags"), "ohne Tags");
    }

    #[test]
    fn ticket_aus_json() {
        let v: Value = serde_json::json!({
            "ticketNumber": "[IN20-4845]", "subject": " Betreff ",
            "state": {"caption": "In Arbeit"}, "organization": {"caption": "Kunde A"},
            "changedate": "2026-12-01T10:00:00.000+00:00", "priority": 8, "dueDate": null,
            "project": {"caption": "Webshop"}, "categories": "Rechnungen,WIN,WEB"
        });
        let t = ticket_of(7, &v);
        assert_eq!(t.number, "IN20-4845");
        assert_eq!(t.subject, "Betreff");
        assert_eq!(t.state, "In Arbeit");
        assert_eq!(t.organization.as_deref(), Some("Kunde A"));
        assert_eq!(t.project.as_deref(), Some("Webshop"));
        assert_eq!(t.priority, Some(8));
        assert_eq!(t.due, None);
        assert_eq!(t.module.as_deref(), Some("Rechnungen"));
        assert_eq!(ticket_of(8, &serde_json::json!({})).priority, None);
        assert_eq!(ticket_of(8, &serde_json::json!({})).module, None);
        assert_eq!(module_of(" , Fehlzeiten"), Some("Fehlzeiten".into()));
    }

    /// Echte Abfrage, nur von Hand: `PF_HOST=… PF_USER=… PF_PASSWORD=… cargo test pf_echt -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn pf_echt() {
        let var = |k: &str| std::env::var(k).expect(k);
        let mut c = Config { host: normalize_host(&var("PF_HOST")).unwrap(), username: var("PF_USER"), password: var("PF_PASSWORD"), ..Default::default() };
        let (id, name) = whoami(&c).unwrap();
        c.user_id = Some(id);
        println!("Benutzer: {name} ({id})");
        let list = my_tickets(&c, id, "").unwrap();
        println!("Suche „a“: {}", my_tickets(&c, id, "a").unwrap().len());
        println!("{} offene Tickets", list.len());
        for t in list.iter().take(5) {
            println!("  {} · {} · Kanal {:?} · Modul {:?}", t.number, t.state, t.channel, t.module);
        }
        if let Some(t) = list.first() {
            let d = ticket_detail(&c, t.id).unwrap();
            println!("Anfrage ({} Zeichen): {}", d.content.chars().count(), d.content.chars().take(120).collect::<String>());
        }
    }

    #[test]
    fn kuerzen_und_kodieren() {
        assert_eq!(truncate("abcdef", 3), "abc …");
        assert_eq!(truncate("abc", 3), "abc");
        assert_eq!(enc("12 3/ä"), "12%203%2F%C3%A4");
    }
}
