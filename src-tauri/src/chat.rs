//! Chatfenster: eine Claude-Sitzung als Gespräch statt als Terminal.
//!
//! Die Sitzung läuft unverändert im PTY weiter (Hooks, Rückfragen, Fortsetzen, Handy). Das Chatfenster
//! **liest** Claudes Gesprächsdatei (`~/.claude/projects/<ordner>/<gesprächs-id>.jsonl`) und zeigt daraus
//! Nachrichten, Antworten und Arbeitsschritte. Geschrieben wird wie von Hand: Text als „Einfügen“ ins
//! Terminal, danach Enter (`Sessions::submit_text`). So bleibt alles mit dem Terminal deckungsgleich, und
//! man kann jederzeit umschalten.
//!
//! Speicher: Gesprächsdateien werden schnell mehrere MB groß. Gelesen wird beim ersten Mal nur das Ende
//! (`FIRST_READ`), danach nur, was dazukommt. Je Sitzung bleiben höchstens `MAX_ITEMS` Einträge mit je
//! höchstens `MAX_TEXT` Zeichen im Speicher; Einträge beendeter Sitzungen werden verworfen.

use crate::sessions::{claude_transcript_path, tool_detail, Status};
use crate::AppState;
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::State;

/// Höchstens so viele Einträge je Sitzung.
const MAX_ITEMS: usize = 300;
/// Höchstens so viele Zeichen je Eintrag (der Rest steht im Terminal).
const MAX_TEXT: usize = 12_000;
/// Beim ersten Lesen nur das Ende der Datei.
const FIRST_READ: u64 = 3 * 1024 * 1024;
/// Wächst die Datei auf einmal um mehr als das, wird neu ab dem Ende gelesen.
const MAX_STEP: u64 = 16 * 1024 * 1024;
/// Längere Zeilen (z. B. eingebettete Bilder) werden übersprungen.
const MAX_LINE: usize = 24 * 1024 * 1024;
/// Höchstens so viele Zeichen je Seite einer Änderung (Diff).
const MAX_DIFF: usize = 6_000;
/// Höchstlänge einer Nachricht aus dem Chatfenster.
const MAX_SEND: usize = 100_000;

/// Ein Eintrag im Chatfenster.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ChatItem {
    /// Nachricht von dir
    User { text: String },
    /// Antworttext von Claude (Markdown)
    Assistant { text: String },
    /// Arbeitsschritt (Werkzeug), z. B. `Bash` mit Befehl; bei Edit/Write die Änderung
    Tool {
        name: String,
        detail: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        diff: Option<Diff>,
    },
    /// Denkschritte von Claude (nur, wenn Claude Code den Text mitschreibt)
    Thinking { text: String },
    /// Plan zur Freigabe (Planmodus)
    Plan { text: String },
    /// Befehl wie `/model opus` oder Hinweis wie „Gespräch zusammengefasst“
    Command { text: String },
}

/// Änderung einer Datei (Edit, MultiEdit, Write): alter und neuer Text, je gekürzt.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Diff {
    pub file: String,
    pub old: String,
    pub new: String,
    /// Neue Datei (Write)
    pub created: bool,
    /// Ein Teil wurde abgeschnitten
    pub truncated: bool,
}

fn clip(s: &str) -> (String, bool) {
    if s.chars().count() > MAX_DIFF {
        (s.chars().take(MAX_DIFF).collect(), true)
    } else {
        (s.to_string(), false)
    }
}

/// Änderung aus den Eingaben von Edit/MultiEdit/Write.
fn diff_of(name: &str, input: &serde_json::Value) -> Option<Diff> {
    let file = input["file_path"].as_str()?.to_string();
    let (old, new, created) = match name {
        "Edit" => (input["old_string"].as_str()?.to_string(), input["new_string"].as_str()?.to_string(), false),
        "MultiEdit" => {
            let edits = input["edits"].as_array()?;
            let pick = |k: &str| {
                edits.iter().filter_map(|e| e[k].as_str()).collect::<Vec<_>>().join("\n…\n")
            };
            (pick("old_string"), pick("new_string"), false)
        }
        "Write" => (String::new(), input["content"].as_str()?.to_string(), true),
        _ => return None,
    };
    let (old, t1) = clip(&old);
    let (new, t2) = clip(&new);
    Some(Diff { file, old, new, created, truncated: t1 || t2 })
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ChatView {
    /// Stand (Dateigröße); unverändert = nichts Neues
    pub rev: u64,
    pub items: Vec<ChatItem>,
    /// Zuletzt benutztes Modell laut Gespräch, z. B. „claude-opus-5-5“
    pub model: Option<String>,
    /// Aktueller Modus laut Gespräch, z. B. „plan“
    pub mode: Option<String>,
    /// Ältere Einträge sind nicht geladen (nur im Terminal)
    pub truncated: bool,
}

#[derive(Default)]
struct Parsed {
    items: Vec<ChatItem>,
    model: Option<String>,
    mode: Option<String>,
}

struct Cache {
    path: PathBuf,
    pos: u64,
    partial: Vec<u8>,
    /// Zeile zu lang: bis zum nächsten Zeilenende überspringen
    skipping: bool,
    items: VecDeque<ChatItem>,
    model: Option<String>,
    mode: Option<String>,
    truncated: bool,
}

impl Cache {
    fn new(path: PathBuf, len: u64) -> Cache {
        let pos = len.saturating_sub(FIRST_READ);
        Cache {
            path,
            pos,
            partial: Vec::new(),
            // Mitten in der Datei begonnen: die angeschnittene erste Zeile verwerfen
            skipping: pos > 0,
            items: VecDeque::new(),
            model: None,
            mode: None,
            truncated: pos > 0,
        }
    }

    /// Neue Bytes verarbeiten (vollständige Zeilen; der Rest wartet auf den nächsten Aufruf).
    fn feed(&mut self, bytes: &[u8]) {
        let mut rest = bytes;
        while let Some(nl) = rest.iter().position(|&b| b == b'\n') {
            let (line, tail) = rest.split_at(nl);
            rest = &tail[1..];
            if self.skipping {
                self.skipping = false;
                self.partial.clear();
                continue;
            }
            self.partial.extend_from_slice(line);
            let full = std::mem::take(&mut self.partial);
            self.line(&full);
        }
        if !self.skipping {
            self.partial.extend_from_slice(rest);
            if self.partial.len() > MAX_LINE {
                self.partial = Vec::new();
                self.skipping = true;
            }
        }
    }

    fn line(&mut self, raw: &[u8]) {
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(raw) else { return };
        let p = parse_line(&v);
        if p.model.is_some() {
            self.model = p.model;
        }
        if p.mode.is_some() {
            self.mode = p.mode;
        }
        for it in p.items {
            self.items.push_back(it);
            if self.items.len() > MAX_ITEMS {
                self.items.pop_front();
                self.truncated = true;
            }
        }
    }
}

static CACHE: Mutex<Option<HashMap<String, Cache>>> = Mutex::new(None);

fn cut(s: &str) -> String {
    let s = s.trim();
    if s.chars().count() > MAX_TEXT {
        format!("{}\n\n… (gekürzt, vollständig im Terminal)", s.chars().take(MAX_TEXT).collect::<String>())
    } else {
        s.to_string()
    }
}

/// Inhalt eines Tags wie `<command-name>/model</command-name>`.
fn tag<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let a = s.find(&open)? + open.len();
    let b = s[a..].find(&close)? + a;
    Some(s[a..b].trim())
}

/// Text, den du selbst geschrieben hast, oder ein Befehl. Interne Einschübe (Erinnerungen, Meldungen
/// von Hintergrundaufgaben …) beginnen mit `<` und werden nicht gezeigt.
fn user_text(text: &str) -> Option<ChatItem> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    if let Some(cmd) = tag(t, "command-name") {
        let args = tag(t, "command-args").unwrap_or("");
        let c = if args.is_empty() { cmd.to_string() } else { format!("{cmd} {args}") };
        return Some(ChatItem::Command { text: cut(&c) });
    }
    if let Some(out) = tag(t, "local-command-stdout") {
        return (!out.is_empty()).then(|| ChatItem::Command { text: cut(out) });
    }
    if t.starts_with('<') {
        return None;
    }
    Some(ChatItem::User { text: cut(t) })
}

/// Eine Zeile der Gesprächsdatei auswerten.
fn parse_line(v: &serde_json::Value) -> Parsed {
    let mut p = Parsed::default();
    let typ = v["type"].as_str().unwrap_or("");
    if typ == "permission-mode" {
        p.mode = v["permissionMode"].as_str().map(str::to_string);
        return p;
    }
    // Unteragenten (Sidechain) gehören nicht ins Gespräch
    if v["isSidechain"].as_bool() == Some(true) {
        return p;
    }
    match typ {
        "user" => {
            if v["isMeta"].as_bool() == Some(true) {
                return p;
            }
            if v["isCompactSummary"].as_bool() == Some(true) {
                p.items.push(ChatItem::Command { text: "Gespräch zusammengefasst (/compact)".into() });
                return p;
            }
            let content = &v["message"]["content"];
            if let Some(s) = content.as_str() {
                p.items.extend(user_text(s));
            } else if let Some(parts) = content.as_array() {
                let texts: Vec<&str> =
                    parts.iter().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect();
                let images = parts.iter().filter(|c| c["type"] == "image").count();
                let mut text = texts.join("\n");
                if images > 0 && !text.trim_start().starts_with('<') {
                    text = format!("{text}\n[{images} Bild{}]", if images > 1 { "er" } else { "" });
                }
                p.items.extend(user_text(&text));
            }
        }
        "assistant" => {
            let msg = &v["message"];
            if let Some(m) = msg["model"].as_str().filter(|m| !m.starts_with('<')) {
                p.model = Some(m.to_string());
            }
            for c in msg["content"].as_array().into_iter().flatten() {
                match c["type"].as_str() {
                    Some("text") => {
                        let t = c["text"].as_str().unwrap_or("").trim();
                        if !t.is_empty() {
                            p.items.push(ChatItem::Assistant { text: cut(t) });
                        }
                    }
                    Some("thinking") => {
                        let t = c["thinking"].as_str().unwrap_or("").trim();
                        if !t.is_empty() {
                            p.items.push(ChatItem::Thinking { text: cut(t) });
                        }
                    }
                    Some("tool_use") => {
                        let name = c["name"].as_str().unwrap_or("").to_string();
                        let input = &c["input"];
                        if name == "ExitPlanMode" {
                            p.items.push(ChatItem::Plan { text: cut(input["plan"].as_str().unwrap_or("")) });
                        } else if name == "AskUserQuestion" {
                            let qs: Vec<&str> = input["questions"]
                                .as_array()
                                .into_iter()
                                .flatten()
                                .filter_map(|q| q["question"].as_str())
                                .collect();
                            p.items.push(ChatItem::Tool { name: "Rückfrage".into(), detail: cut(&qs.join(" · ")), diff: None });
                        } else {
                            p.items.push(ChatItem::Tool { detail: tool_detail(input), diff: diff_of(&name, input), name });
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    p
}

/// Liest Neues aus der Gesprächsdatei. None = seit `rev` unverändert.
fn read(session_id: &str, path: PathBuf, rev: Option<u64>) -> Result<Option<ChatView>, String> {
    let len = fs::metadata(&path).map_err(|e| e.to_string())?.len();
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    let map = guard.get_or_insert_with(HashMap::new);
    let fresh = match map.get(session_id) {
        Some(c) => c.path != path || len < c.pos || len - c.pos > MAX_STEP,
        None => true,
    };
    if fresh {
        map.insert(session_id.to_string(), Cache::new(path.clone(), len));
    }
    let c = map.get_mut(session_id).expect("eben eingefügt");
    if !fresh && rev == Some(len) && c.pos == len {
        return Ok(None);
    }
    if c.pos < len {
        let mut f = fs::File::open(&path).map_err(|e| e.to_string())?;
        f.seek(SeekFrom::Start(c.pos)).map_err(|e| e.to_string())?;
        let mut buf = Vec::with_capacity((len - c.pos) as usize);
        f.take(len - c.pos).read_to_end(&mut buf).map_err(|e| e.to_string())?;
        c.pos += buf.len() as u64;
        c.feed(&buf);
    }
    Ok(Some(ChatView {
        rev: c.pos,
        items: c.items.iter().cloned().collect(),
        model: c.model.clone(),
        mode: c.mode.clone(),
        truncated: c.truncated,
    }))
}

/// Zwischenspeicher beendeter oder geschlossener Sitzungen verwerfen.
fn prune(alive: &HashSet<String>) {
    if let Some(m) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        m.retain(|k, _| alive.contains(k));
    }
}

/// Gespräch einer Sitzung fürs Chatfenster. `rev`: zuletzt bekannter Stand (dann ggf. None = nichts Neues).
#[tauri::command]
pub async fn session_chat(state: State<'_, AppState>, id: String, rev: Option<u64>) -> Result<Option<ChatView>, String> {
    let alive: HashSet<String> = state.sessions.list().into_iter().map(|s| s.id).collect();
    prune(&alive);
    let (info, cid) = state.sessions.meta(&id).ok_or("Sitzung nicht gefunden")?;
    if info.agent != "claude" {
        return Err("Nur Claude-Sitzungen haben ein Chatfenster.".into());
    }
    // Vor der ersten Nachricht legt Claude die Datei noch nicht an
    let Some(path) = cid.as_deref().and_then(claude_transcript_path) else {
        return Ok(Some(ChatView { rev: 0, items: vec![], model: None, mode: None, truncated: false }));
    };
    tauri::async_runtime::spawn_blocking(move || read(&id, path, rev)).await.map_err(|e| e.to_string())?
}

/// Ende des Gesprächs für ein gekoppeltes Gerät (`remote.rs`), höchstens `max_bytes` JSON. None = kein Gespräch.
pub(crate) fn recent(state: &AppState, id: &str, max_bytes: usize) -> Option<serde_json::Value> {
    prune(&state.sessions.list().into_iter().map(|s| s.id).collect());
    let (info, cid) = state.sessions.meta(id)?;
    if info.agent != "claude" {
        return None;
    }
    let view = read(id, claude_transcript_path(cid.as_deref()?)?, None).ok()??;
    let (items, cut) = last_items(&view.items, max_bytes);
    Some(serde_json::json!({ "sessionId": id, "items": items, "truncated": view.truncated || cut }))
}

/// Die neuesten Einträge, die zusammen in `max_bytes` passen; `true` = ältere fehlen.
fn last_items(items: &[ChatItem], max_bytes: usize) -> (Vec<serde_json::Value>, bool) {
    let mut out = VecDeque::new();
    let mut size = 0;
    for it in items.iter().rev() {
        let v = serde_json::to_value(it).unwrap_or_default();
        size += v.to_string().len() + 1;
        if size > max_bytes {
            return (out.into(), true);
        }
        out.push_front(v);
    }
    (out.into(), false)
}

/// Nachricht aus dem Chatfenster an Claude schicken.
#[tauri::command]
pub fn chat_send(state: State<'_, AppState>, id: String, text: String) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("Bitte eine Nachricht eingeben.".into());
    }
    if text.chars().count() > MAX_SEND {
        return Err("Die Nachricht ist zu lang.".into());
    }
    let (info, _) = state.sessions.meta(&id).ok_or("Sitzung nicht gefunden")?;
    if info.agent != "claude" {
        return Err("Nachrichten gehen nur an Claude-Sitzungen.".into());
    }
    match info.status {
        Status::Exited => return Err("Die Sitzung ist beendet.".into()),
        // Sonst landet der Text in der offenen Abfrage (z. B. als Antwort auf eine Erlaubnis)
        Status::NeedsInput => return Err("Claude wartet auf eine Antwort – bitte zuerst die Rückfrage beantworten.".into()),
        // Während Claude arbeitet, stellt Claude Code die Nachricht in die Warteschlange
        _ => {}
    }
    let sessions = state.sessions.clone();
    std::thread::spawn(move || {
        if let Err(e) = sessions.submit_text(&id, &text) {
            eprintln!("Chat: Nachricht nicht gesendet: {e}");
        }
    });
    Ok(())
}

/// Rückfrage (AskUserQuestion) im Chatfenster beantworten, wie vom Handy.
#[tauri::command]
pub fn chat_answer(
    state: State<'_, AppState>,
    id: String,
    questions: Vec<String>,
    answers: Vec<Vec<usize>>,
) -> Result<String, String> {
    crate::remote::answer_question(&state.sessions, id, questions, answers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(lines: &[&str]) -> (Vec<ChatItem>, Option<String>, Option<String>) {
        let mut c = Cache::new(PathBuf::from("x"), 0);
        let mut all = lines.join("\n");
        all.push('\n');
        // In zwei Stücken füttern: Zeilen dürfen über Lesegrenzen gehen
        let (a, b) = all.as_bytes().split_at(all.len() / 2);
        c.feed(a);
        c.feed(b);
        (c.items.into_iter().collect(), c.model, c.mode)
    }

    #[test]
    fn ende_des_gespraechs_passt_in_die_grenze() {
        let items: Vec<ChatItem> = (0..10).map(|i| ChatItem::User { text: format!("Nachricht {i}") }).collect();
        let (all, cut) = last_items(&items, 10_000);
        assert!(all.len() == 10 && !cut);
        let (few, cut) = last_items(&items, 120);
        assert!(cut && !few.is_empty() && few.len() < 10);
        assert_eq!(few.last().unwrap()["text"], "Nachricht 9");
        assert!(serde_json::Value::from(few).to_string().len() <= 121);
    }

    #[test]
    fn gespraech_lesen() {
        let (it, model, mode) = items(&[
            r#"{"type":"permission-mode","permissionMode":"plan"}"#,
            r#"{"type":"user","message":{"role":"user","content":"Bitte prüfen"}}"#,
            r#"{"type":"user","isMeta":true,"message":{"role":"user","content":"intern"}}"#,
            r#"{"type":"user","message":{"role":"user","content":"<system-reminder>x</system-reminder>"}}"#,
            r#"{"type":"assistant","message":{"model":"claude-opus-5-5","content":[{"type":"thinking","thinking":"Erst lesen."},{"type":"thinking","thinking":"","signature":"x"}]}}"#,
            r#"{"type":"assistant","message":{"model":"claude-opus-5-5","content":[{"type":"text","text":"Mache ich."}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"npm  test\n--watch=false"}}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Edit","input":{"file_path":"/p/a.ts","old_string":"x = 1","new_string":"x = 2"}}]}}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"ok"}]}}"#,
            r#"{"type":"assistant","isSidechain":true,"message":{"content":[{"type":"text","text":"Unteragent"}]}}"#,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","name":"ExitPlanMode","input":{"plan":"1. A\n2. B"}}]}}"#,
            r#"{"type":"user","message":{"role":"user","content":"<command-name>/model</command-name>\n<command-message>model</command-message>\n<command-args>sonnet</command-args>"}}"#,
            r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"Mit Bild"},{"type":"image","source":{}}]}}"#,
            r#"kaputt"#,
        ]);
        assert_eq!(model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(mode.as_deref(), Some("plan"));
        assert_eq!(
            it,
            vec![
                ChatItem::User { text: "Bitte prüfen".into() },
                ChatItem::Thinking { text: "Erst lesen.".into() },
                ChatItem::Assistant { text: "Mache ich.".into() },
                ChatItem::Tool { name: "Bash".into(), detail: "npm test --watch=false".into(), diff: None },
                ChatItem::Tool {
                    name: "Edit".into(),
                    detail: "/p/a.ts".into(),
                    diff: Some(Diff {
                        file: "/p/a.ts".into(),
                        old: "x = 1".into(),
                        new: "x = 2".into(),
                        created: false,
                        truncated: false
                    })
                },
                ChatItem::Plan { text: "1. A\n2. B".into() },
                ChatItem::Command { text: "/model sonnet".into() },
                ChatItem::User { text: "Mit Bild\n[1 Bild]".into() },
            ]
        );
    }

    #[test]
    fn begrenzt_und_ueberspringt_angeschnittene_zeile() {
        let mut c = Cache::new(PathBuf::from("x"), FIRST_READ + 10);
        assert!(c.truncated && c.skipping);
        c.feed(b"ser\",\"content\":\"halbe Zeile\"}}\n");
        assert!(c.items.is_empty());
        for i in 0..MAX_ITEMS + 5 {
            c.feed(format!("{{\"type\":\"user\",\"message\":{{\"content\":\"n{i}\"}}}}\n").as_bytes());
        }
        assert_eq!(c.items.len(), MAX_ITEMS);
        assert_eq!(c.items.front(), Some(&ChatItem::User { text: "n5".into() }));
    }

    #[test]
    fn lange_texte_gekuerzt() {
        let long = "a".repeat(MAX_TEXT + 50);
        assert!(cut(&long).chars().count() < MAX_TEXT + 60);
        assert!(cut(&long).ends_with("(gekürzt, vollständig im Terminal)"));
    }

    /// Gegen echte Gesprächsdateien dieses Rechners: `cargo test chat_echt -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn chat_echt() {
        let home = std::env::var("HOME").unwrap();
        let dir = PathBuf::from(home).join(".claude/projects");
        let mut n = 0;
        for d in fs::read_dir(dir).unwrap().flatten() {
            for f in fs::read_dir(d.path()).into_iter().flatten().flatten() {
                if f.path().extension().is_some_and(|e| e == "jsonl") && n < 40 {
                    n += 1;
                    let v = read(&format!("t{n}"), f.path(), None).unwrap().unwrap();
                    let users = v.items.iter().filter(|i| matches!(i, ChatItem::User { .. })).count();
                    println!("{} Einträge, {users} von dir, Modell {:?}, Modus {:?}", v.items.len(), v.model, v.mode);
                }
            }
        }
    }
}
