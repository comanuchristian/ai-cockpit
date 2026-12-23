//! Tauri-Befehle fürs Archiv und der Hintergrund-Wächter für Wiedervorlagen
//! und Prüfaufträge (Logik in archive.rs).

use crate::archive::{ask_claude, check_prompt, extract_json, ArchiveEntry, ArchivePlan, SUGGEST_PROMPT};
use crate::sessions::{claude_transcript_exists, hook_settings_json, SessionInfo, StartOptions};
use crate::AppState;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn changed(app: &AppHandle) {
    let _ = app.emit("archive-changed", ());
    crate::indicators::refresh(app);
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

fn folders_of(state: &AppState, project_id: &str) -> Option<Vec<String>> {
    state.store.lock().unwrap().project(project_id).map(|p| p.folders.clone())
}

#[tauri::command]
pub fn list_archive(state: State<AppState>) -> Vec<ArchiveEntry> {
    state.archive.lock().unwrap().entries.clone()
}

/// Beendet die Sitzung und legt sie mit Notiz/Wiedervorlage/Prüfauftrag ins Archiv.
#[tauri::command]
pub fn archive_session(app: AppHandle, state: State<AppState>, id: String, plan: ArchivePlan) -> Result<(), String> {
    let (info, claude_id) = state.sessions.meta(&id).ok_or("Sitzung nicht gefunden")?;
    let mut entry = ArchiveEntry {
        id: id.clone(),
        project_id: info.project_id,
        title: info.title,
        agent: info.agent,
        // Nur ein gespeichertes Gespräch lässt sich später fortsetzen.
        claude_id: claude_id.filter(|c| claude_transcript_exists(c)),
        folders: state.sessions.folders(&id).unwrap_or_default(),
        started_at: info.started_at,
        archived_at: now(),
        note: String::new(),
        remind_at: None,
        check_prompt: None,
        check_every_hours: 24,
        last_check_at: None,
        last_check_result: None,
        due: false,
        due_reason: None,
        checking: false,
    };
    entry.apply(plan);
    {
        let mut a = state.archive.lock().unwrap();
        a.entries.retain(|e| e.id != id);
        a.entries.push(entry);
        a.save()?;
    }
    state.sessions.close(&app, &id)?;
    changed(&app);
    Ok(())
}

/// Notiz, Termin oder Prüfauftrag eines archivierten Eintrags ändern.
#[tauri::command]
pub fn update_archive(app: AppHandle, state: State<AppState>, id: String, plan: ArchivePlan) -> Result<(), String> {
    {
        let mut a = state.archive.lock().unwrap();
        let e = a.get_mut(&id).ok_or("Eintrag nicht gefunden")?;
        e.apply(plan);
        // Neuer Termin in der Zukunft: Meldung zurücksetzen
        if e.remind_at.is_some_and(|r| r > now()) {
            e.due = false;
            e.due_reason = None;
        }
        a.save()?;
    }
    changed(&app);
    Ok(())
}

/// Meldung zur Kenntnis genommen; optional neuer Termin („später nochmal“).
#[tauri::command]
pub fn dismiss_archive(app: AppHandle, state: State<AppState>, id: String, remind_at: Option<u64>) -> Result<(), String> {
    {
        let mut a = state.archive.lock().unwrap();
        let e = a.get_mut(&id).ok_or("Eintrag nicht gefunden")?;
        e.due = false;
        e.due_reason = None;
        e.remind_at = remind_at;
        // Prüfung zählt ab jetzt neu
        e.last_check_at = Some(now());
        a.save()?;
    }
    changed(&app);
    Ok(())
}

#[tauri::command]
pub fn delete_archive(app: AppHandle, state: State<AppState>, id: String) -> Result<(), String> {
    {
        let mut a = state.archive.lock().unwrap();
        a.entries.retain(|e| e.id != id);
        a.save()?;
    }
    changed(&app);
    Ok(())
}

/// Holt eine Sitzung aus dem Archiv zurück: Claude setzt das Gespräch fort.
#[tauri::command]
pub fn restore_archive(app: AppHandle, state: State<AppState>, id: String) -> Result<SessionInfo, String> {
    let entry = state
        .archive
        .lock()
        .unwrap()
        .entries
        .iter()
        .find(|e| e.id == id)
        .cloned()
        .ok_or("Eintrag nicht gefunden")?;
    let project_folders = folders_of(&state, &entry.project_id).ok_or("Das Projekt gibt es nicht mehr.")?;
    let folders = if entry.folders.is_empty() { project_folders } else { entry.folders.clone() };
    let folders = crate::drives::usable_folders(&folders)?;
    let settings_file = state.data_dir.join("claude-hooks.json");
    std::fs::create_dir_all(&state.data_dir).map_err(|e| e.to_string())?;
    std::fs::write(&settings_file, hook_settings_json()).map_err(|e| e.to_string())?;
    let info = state.sessions.start(
        app.clone(),
        StartOptions {
            id: Some(entry.id.clone()),
            started_at: Some(entry.started_at),
            last_activity: None,
            snoozed_until: 0,
            pinned: false,
            claude_id: entry.claude_id.clone(),
            project_id: entry.project_id.clone(),
            title: entry.title.clone(),
            agent: entry.agent.clone(),
            folders,
            initial_prompt: None,
            temporary: false,
            model: None,
            mode: None,
            cols: 120,
            rows: 36,
            events_dir: state.data_dir.join("events"),
            settings_file,
        },
    )?;
    {
        let mut a = state.archive.lock().unwrap();
        a.entries.retain(|e| e.id != id);
        a.save()?;
    }
    changed(&app);
    Ok(info)
}

/// Stufe 3: Claude schlägt Notiz, Termin und Prüffrage vor (auf einer Kopie des Gesprächs).
#[tauri::command]
pub async fn suggest_archive(app: AppHandle, id: String) -> Result<serde_json::Value, String> {
    let state = app.state::<AppState>();
    let (_, claude_id) = state.sessions.meta(&id).ok_or("Sitzung nicht gefunden")?;
    let claude_id = claude_id
        .filter(|c| claude_transcript_exists(c))
        .ok_or("Für diese Sitzung gibt es noch kein Claude-Gespräch.")?;
    let folders = state.sessions.folders(&id).unwrap_or_default();
    let text = tauri::async_runtime::spawn_blocking(move || {
        ask_claude(&folders, &claude_id, SUGGEST_PROMPT, Duration::from_secs(180))
    })
    .await
    .map_err(|e| e.to_string())??;
    extract_json(&text).ok_or_else(|| format!("Kein Vorschlag erkennbar: {text}"))
}

/// Prüfauftrag sofort ausführen (im Hintergrund).
#[tauri::command]
pub fn check_archive_now(app: AppHandle, id: String) {
    thread::spawn(move || run_check(&app, &id));
}

/// Stufe 2: Prüfauftrag ausführen. Meldet sich nur, wenn Claude „neu: true“ antwortet.
fn run_check(app: &AppHandle, id: &str) {
    let state = app.state::<AppState>();
    let job = {
        let mut a = state.archive.lock().unwrap();
        let Some(e) = a.get_mut(id) else { return };
        if e.checking {
            return;
        }
        let (Some(cid), Some(q)) = (e.claude_id.clone(), e.check_prompt.clone()) else { return };
        // Laufwerk getrennt: still überspringen, der Wächter versucht es in einer Minute wieder.
        let folders = if e.folders.is_empty() { folders_of(&state, &e.project_id).unwrap_or_default() } else { e.folders.clone() };
        if !crate::drives::workdir_online(&folders) {
            return;
        }
        e.checking = true;
        (cid, q, e.project_id.clone(), e.title.clone(), e.folders.clone())
    };
    changed(app);
    let (cid, question, project_id, title, own_folders) = job;
    let folders = if own_folders.is_empty() { folders_of(&state, &project_id).unwrap_or_default() } else { own_folders };
    let res = ask_claude(&folders, &cid, &check_prompt(&question), Duration::from_secs(600));

    let mut news = None;
    {
        let mut a = state.archive.lock().unwrap();
        let Some(e) = a.get_mut(id) else { return };
        e.checking = false;
        e.last_check_at = Some(now());
        match res {
            Ok(text) => {
                let v = extract_json(&text);
                let summary = v
                    .as_ref()
                    .and_then(|v| v.get("zusammenfassung"))
                    .and_then(|s| s.as_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| text.chars().take(300).collect());
                let is_new = v.as_ref().and_then(|v| v.get("neu")).and_then(|b| b.as_bool()) == Some(true);
                if is_new {
                    e.due = true;
                    e.due_reason = Some(format!("Neuigkeiten: {summary}"));
                    news = Some(summary.clone());
                }
                e.last_check_result = Some(summary);
            }
            Err(err) => e.last_check_result = Some(format!("Prüfung fehlgeschlagen: {err}")),
        }
        let _ = a.save();
    }
    if let Some(summary) = news {
        notify(app, &format!("Es gibt Neues: {title}"), &summary);
    }
    changed(app);
}

/// Läuft dauerhaft: Wiedervorlagen fällig setzen und anstehende Prüfungen nacheinander ausführen.
pub fn start_watcher(app: AppHandle) {
    thread::spawn(move || {
        // Erst die App in Ruhe starten lassen
        thread::sleep(Duration::from_secs(20));
        loop {
            let state = app.state::<AppState>();
            let t = now();
            let (newly_due, to_check) = {
                let mut a = state.archive.lock().unwrap();
                let due = a.mark_due_reminders(t);
                if !due.is_empty() {
                    let _ = a.save();
                }
                let checks: Vec<String> = a.entries.iter().filter(|e| e.check_due(t)).map(|e| e.id.clone()).collect();
                (due, checks)
            };
            for e in &newly_due {
                let body = if e.note.is_empty() { "Wiedervorlage fällig".to_string() } else { e.note.clone() };
                notify(&app, &format!("Wiedervorlage: {}", e.title), &body);
            }
            if !newly_due.is_empty() {
                changed(&app);
            }
            for id in to_check {
                run_check(&app, &id);
            }
            thread::sleep(Duration::from_secs(60));
        }
    });
}
