mod archive;
mod assistant;
mod assistant_claude;
mod assistant_settings;
mod chat;
mod cleanup;
mod editor;
mod skills;
mod voice;
mod browser;
mod drives;
mod indicators;
mod logo;
mod paste;
mod peers;
mod piper;
mod processes;
mod projectfacts;
pub mod platform;
mod reminders;
mod remote;
mod sessions;
mod source_hash;
mod store;
mod tasks;
mod update;
mod usage;
mod whatsnew;
mod workflow;

use sessions::{hook_settings_json, SessionInfo, Sessions, StartOptions};
use std::path::PathBuf;
use std::sync::Mutex;
use store::{Node, Store};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

pub(crate) struct AppState {
    store: Mutex<Store>,
    pub(crate) sessions: Sessions,
    /// Archivierte Sitzungen mit Wiedervorlage (archive.json)
    archive: Mutex<archive::Archive>,
    /// Kanban-Aufgaben aller Projekte (tasks.json)
    tasks: Mutex<tasks::TaskStore>,
    /// Einstellungen der Oberfläche (Farbschema, Hell/Dunkel). Der Aufbau gehört
    /// der Oberfläche, der Kern speichert nur und verteilt Änderungen.
    settings: Mutex<serde_json::Value>,
    data_dir: PathBuf,
}

impl AppState {
    fn store_path(&self) -> PathBuf {
        self.data_dir.join("projects.json")
    }
    fn settings_path(&self) -> PathBuf {
        self.data_dir.join("settings.json")
    }
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> serde_json::Value {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(app: AppHandle, settings: serde_json::Value) -> Result<(), String> {
    update_settings(&app, |s| *s = settings)
}

/// Ändert die Einstellungen, speichert sie atomar und meldet sie allen Fenstern.
pub(crate) fn update_settings(app: &AppHandle, change: impl FnOnce(&mut serde_json::Value)) -> Result<(), String> {
    let state = app.state::<AppState>();
    let settings = {
        // Bis zum Ende gesperrt, damit sich Oberfläche und Sprachassistent nicht gegenseitig überschreiben
        let mut current = state.settings.lock().unwrap();
        let mut next = current.clone();
        change(&mut next);
        let path = state.settings_path();
        std::fs::create_dir_all(&state.data_dir).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(&next).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
        *current = next.clone();
        next
    };
    assistant::apply_settings(app, &settings);
    app.emit("settings-changed", settings).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_nodes(state: State<AppState>) -> Vec<Node> {
    state.store.lock().unwrap().nodes.clone()
}

#[tauri::command]
fn save_nodes(app: AppHandle, state: State<AppState>, nodes: Vec<Node>) -> Result<(), String> {
    {
        let mut store = state.store.lock().unwrap();
        store.nodes = nodes;
        store.save(&state.store_path())?;
    }
    // Verknüpfte Ordner können sich geändert haben (extern ja/nein)
    let _ = app.emit("drives-changed", ());
    Ok(())
}

/// Projektlogo als Data-URL (None = keins gefunden, Oberfläche zeigt ein Monogramm).
/// Async, damit das Durchsuchen der Ordner nicht den Haupt-Thread blockiert.
#[tauri::command]
async fn project_logo(folders: Vec<String>, custom: Option<String>) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || logo::project_logo(&folders, custom.as_deref()))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
fn list_sessions(state: State<AppState>) -> Vec<SessionInfo> {
    state.sessions.list()
}

#[tauri::command]
fn start_session(
    app: AppHandle,
    state: State<AppState>,
    project_id: String,
    agent: String,
    title: String,
    cols: u16,
    rows: u16,
    model: Option<String>,
    mode: Option<String>,
) -> Result<SessionInfo, String> {
    start_project_session(app, &state, project_id, agent, title, None, (model, mode), cols, rows)
}

/// Neue Sitzung im Projekt starten, optional mit erster Nachricht an Claude
/// (Button „Sitzung starten“ und Aufträge vom Smartphone).
#[allow(clippy::too_many_arguments)]
pub(crate) fn start_project_session(
    app: AppHandle,
    state: &AppState,
    project_id: String,
    agent: String,
    title: String,
    initial_prompt: Option<String>,
    (model, mode): (Option<String>, Option<String>),
    cols: u16,
    rows: u16,
) -> Result<SessionInfo, String> {
    let folders = state
        .store
        .lock()
        .unwrap()
        .project(&project_id)
        .ok_or("Projekt nicht gefunden")?
        .folders
        .clone();
    let folders = drives::usable_folders(&folders)?;
    let settings_file = state.data_dir.join("claude-hooks.json");
    std::fs::create_dir_all(&state.data_dir).map_err(|e| e.to_string())?;
    std::fs::write(&settings_file, hook_settings_json()).map_err(|e| e.to_string())?;
    state.sessions.start(
        app,
        StartOptions {
            id: None,
            started_at: None,
            last_activity: None,
            snoozed_until: 0,
            pinned: false,
            claude_id: None,
            project_id,
            title,
            agent,
            folders,
            initial_prompt,
            temporary: false,
            model,
            mode,
            cols,
            rows,
            events_dir: state.data_dir.join("events"),
            settings_file,
        },
    )
}

/// Temporäres Terminal öffnen: eine Shell im Ordner der gerade angezeigten Sitzung
/// (z. B. im Worktree einer Aufgabe), sonst im Arbeitsverzeichnis des Projekts,
/// ohne beides im Benutzerordner.
#[tauri::command]
fn start_temp_terminal(
    app: AppHandle,
    state: State<AppState>,
    project_id: Option<String>,
    session_id: Option<String>,
    cols: u16,
    rows: u16,
) -> Result<SessionInfo, String> {
    let from_session = session_id
        .as_deref()
        .and_then(|id| state.sessions.folders(id))
        .filter(|f| !f.is_empty());
    let folders = from_session.unwrap_or_else(|| {
        project_id
            .as_deref()
            .and_then(|p| state.store.lock().unwrap().project(p).map(|n| n.folders.clone()))
            .unwrap_or_default()
    });
    let folders = drives::usable_folders(&folders)?;
    state.sessions.start(
        app,
        StartOptions {
            id: None,
            started_at: None,
            last_activity: None,
            snoozed_until: 0,
            pinned: false,
            claude_id: None,
            project_id: project_id.unwrap_or_default(),
            title: "Terminal (temporär)".into(),
            agent: "shell".into(),
            folders,
            initial_prompt: None,
            temporary: true,
            model: None,
            mode: None,
            cols,
            rows,
            events_dir: state.data_dir.join("events"),
            settings_file: state.data_dir.join("claude-hooks.json"),
        },
    )
}

/// Temporäres Terminal als normale Sitzung behalten.
#[tauri::command]
fn keep_session(app: AppHandle, state: State<AppState>, id: String, title: String) -> Result<SessionInfo, String> {
    state.sessions.keep(&app, &id, title)
}

/// Sitzung umbenennen; ein offenes eigenes Fenster bekommt den neuen Titel mit.
#[tauri::command]
fn rename_session(app: AppHandle, state: State<AppState>, id: String, title: String) -> Result<SessionInfo, String> {
    let info = state.sessions.rename(&app, &id, &title)?;
    if let Some(w) = id.get(..8).and_then(|p| app.get_webview_window(&format!("session-{p}"))) {
        let _ = w.set_title(&info.title);
    }
    Ok(info)
}

/// Sitzung anheften bzw. lösen.
#[tauri::command]
fn set_session_pinned(app: AppHandle, state: State<AppState>, id: String, pinned: bool) -> Result<(), String> {
    state.sessions.set_pinned(&app, &id, pinned)
}

#[tauri::command]
fn write_session(state: State<AppState>, id: String, data: String) -> Result<(), String> {
    state.sessions.write(&id, &data)
}

#[tauri::command]
fn resize_session(state: State<AppState>, id: String, cols: u16, rows: u16) -> Result<(), String> {
    state.sessions.resize(&id, cols, rows)
}

#[tauri::command]
fn session_buffer(state: State<AppState>, id: String) -> Result<String, String> {
    state.sessions.buffer(&id)
}

/// Vorschlag „archivieren?“ für eine Sitzung zurückstellen.
#[tauri::command]
fn snooze_session(app: AppHandle, state: State<AppState>, id: String, until: u64) {
    state.sessions.snooze(&app, &id, until);
}

/// Im Hintergrund: Unter Windows kann das Schließen der Pseudo-Konsole (ConPTY) dauern; auf dem
/// Haupt-Thread fror dabei das Fenster ein (z. B. „Sitzung schließen“ im Kanban).
#[tauri::command]
async fn close_session(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().sessions.close(&app, &id))
        .await
        .map_err(|e| format!("Interner Fehler: {e}"))?
}

/// Öffnet eine Sitzung in einem eigenen Fenster (z. B. für einen zweiten Monitor).
#[tauri::command]
fn open_session_window(app: AppHandle, id: String, title: String) -> Result<(), String> {
    let label = format!("session-{}", &id[..8]);
    if let Some(w) = app.get_webview_window(&label) {
        return w.set_focus().map_err(|e| e.to_string());
    }
    WebviewWindowBuilder::new(&app, label, WebviewUrl::App(format!("index.html?session={id}").into()))
        .title(title)
        .inner_size(900.0, 600.0)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Setzt Sitzungen fort, die auf ein getrenntes Laufwerk gewartet haben (Aufruf aus drives.rs).
pub(crate) fn resume_parked_sessions(app: &AppHandle) {
    let parked = app.state::<AppState>().sessions.take_parked();
    if !parked.is_empty() {
        resume_saved_sessions(app, parked);
        let _ = app.emit("sessions-changed", ());
    }
}

/// Setzt die beim letzten Beenden offenen Sitzungen fort: Claude mit
/// `--resume`, Terminals als neue Shell im selben Ordner. Liegt der Ordner auf einem
/// getrennten Laufwerk, wartet die Sitzung, bis es wieder verbunden ist.
fn resume_saved_sessions(app: &AppHandle, saved: Vec<sessions::SavedSession>) {
    let state = app.state::<AppState>();
    let settings_file = state.data_dir.join("claude-hooks.json");
    let _ = std::fs::create_dir_all(&state.data_dir);
    let _ = std::fs::write(&settings_file, hook_settings_json());
    for s in saved {
        // Projekt inzwischen gelöscht: nicht wieder starten.
        let Some(project_folders) = state.store.lock().unwrap().project(&s.project_id).map(|p| p.folders.clone())
        else {
            continue;
        };
        // Aufgaben aus dem Kanban-Board laufen in ihrem eigenen Worktree weiter.
        let folders = if s.folders.is_empty() { project_folders } else { s.folders.clone() };
        let Ok(folders) = drives::usable_folders(&folders) else {
            state.sessions.park(s);
            continue;
        };
        let res = state.sessions.start(
            app.clone(),
            StartOptions {
                id: Some(s.id),
                started_at: Some(s.started_at),
                last_activity: Some(s.last_activity),
                snoozed_until: s.snoozed_until,
                pinned: s.pinned,
                claude_id: s.claude_id,
                project_id: s.project_id,
                title: s.title,
                agent: s.agent,
                folders,
                initial_prompt: None,
                temporary: false,
                model: s.model,
                mode: s.mode,
                cols: 120,
                rows: 36,
                events_dir: state.data_dir.join("events"),
                settings_file: settings_file.clone(),
            },
        );
        if let Err(e) = res {
            eprintln!("Sitzung konnte nicht fortgesetzt werden: {e}");
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(assistant::shortcut_plugin())
        .on_window_event(|window, event| {
            // macOS: Nach dem Wechsel ins Vollbild (oder zurück) ist die Web-Ansicht nicht mehr „First Responder“
            // des Fensters. WebKit hält die Seite dann für inaktiv: keine Schreibmarke im Eingabefeld, keine
            // Hover-Effekte. Bei Fokus und Größenänderung die Web-Ansicht wieder zum Empfänger machen.
            #[cfg(target_os = "macos")]
            if matches!(event, tauri::WindowEvent::Focused(true) | tauri::WindowEvent::Resized(_)) {
                if let Some(w) = window.app_handle().get_webview_window(window.label()) {
                    let webview: &tauri::Webview = w.as_ref();
                    let _ = webview.set_focus();
                }
            }
            if matches!(event, tauri::WindowEvent::Destroyed) {
                voice::window_closed(window.label());
                assistant::window_closed(window.label());
            }
        })
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let store = Store::load(&data_dir.join("projects.json"));
            let sessions = Sessions::new(data_dir.join("sessions.json"));
            let saved = sessions.load_saved();
            let settings = std::fs::read_to_string(data_dir.join("settings.json"))
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or(serde_json::Value::Null);
            assistant::apply_settings(app.handle(), &settings);
            app.manage(AppState {
                store: Mutex::new(store),
                sessions,
                settings: Mutex::new(settings),
                archive: Mutex::new(archive::Archive::load(data_dir.join("archive.json"))),
                tasks: Mutex::new(tasks::TaskStore::load(data_dir.join("tasks.json"))),
                data_dir,
            });
            indicators::setup(app.handle())?;
            resume_saved_sessions(app.handle(), saved);
            reminders::start_watcher(app.handle().clone());
            remote::setup(app.handle())?;
            peers::setup(app.handle())?;
            drives::start_watcher(app.handle().clone());
            cleanup::start_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_nodes,
            drives::drive_status,
            cleanup::cleanup_scan,
            cleanup::cleanup_delete,
            cleanup::cleanup_last,
            save_nodes,
            project_logo,
            list_sessions,
            start_session,
            chat::session_chat,
            chat::chat_send,
            chat::chat_answer,
            editor::session_files,
            editor::files_exist,
            editor::open_in_editor,
            skills::session_skills,
            skills::project_skills,
            voice::voice_state,
            voice::voice_download,
            voice::voice_cancel_download,
            voice::voice_delete,
            voice::voice_start,
            voice::voice_level,
            voice::voice_stop,
            voice::voice_cancel,
            voice::voice_vad,
            voice::voice_speech,
            assistant::open_assistant,
            assistant::assistant_ask,
            assistant::assistant_warm,
            assistant::assistant_reset,
            assistant::assistant_confirm,
            assistant::assistant_dismiss,
            assistant::assistant_wake,
            assistant::assistant_wake_state,
            assistant::assistant_take_heard,
            assistant::assistant_speak,
            assistant::assistant_announce,
            assistant::assistant_mute,
            assistant::assistant_speaking,
            assistant::assistant_stop_speaking,
            assistant::assistant_voices,
            assistant::open_voice_settings,
            piper::piper_state,
            piper::piper_download,
            piper::piper_delete,
            start_temp_terminal,
            keep_session,
            rename_session,
            set_session_pinned,
            write_session,
            paste::save_pasted_image,
            paste::save_task_image,
            paste::task_image_data,
            resize_session,
            session_buffer,
            close_session,
            open_session_window,
            get_settings,
            save_settings,
            snooze_session,
            reminders::list_archive,
            reminders::archive_session,
            reminders::update_archive,
            reminders::dismiss_archive,
            reminders::delete_archive,
            reminders::restore_archive,
            reminders::suggest_archive,
            reminders::check_archive_now,
            tasks::list_tasks,
            tasks::create_task,
            tasks::update_task,
            tasks::set_task_state,
            tasks::set_tasks_archived,
            tasks::set_task_pinned,
            tasks::start_task,
            workflow::check_workflow,
            tasks::delete_task,
            update::check_update,
            update::start_update,
            update::install_update,
            usage::subscription_usage,
            processes::session_processes,
            processes::stop_session_process,
            browser::open_session_browser,
            browser::session_browsers,
            browser::forget_session_browser,
            remote::remote_state,
            remote::remote_configure,
            remote::remote_allow_approve,
            peers::peer_list,
            peers::peer_add,
            peers::peer_remove,
            peers::peer_watch,
            peers::peer_send,
            remote::remote_pair,
            remote::remote_cancel_pair,
            remote::remote_remove_device,
            remote::remote_refresh_plan,
            remote::remote_portal_url,
            projectfacts::pf_state,
            projectfacts::pf_configure,
            projectfacts::pf_forget,
            projectfacts::pf_my_tickets,
            projectfacts::pf_ticket,
            whatsnew::whats_new,
            whatsnew::whats_new_seen
        ])
        .build(tauri::generate_context!())
        .expect("Fehler beim Starten von AI-Cockpit")
        .run(|app, event| {
            if let tauri::RunEvent::Exit = event {
                app.state::<AppState>().sessions.kill_all();
                voice::shutdown();
            }
        });
}
