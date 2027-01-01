//! Status außerhalb des Fensters, damit man ihn auch in anderen Apps sieht:
//! - Menüleiste: Zähler (? Rückfragen, ⏰ Wiedervorlagen, ⟳ arbeiten, ✓ fertig) und ein Menü mit allen Sitzungen
//! - Windows: Symbol im Infobereich der Taskleiste (Text geht dort nicht, Zähler im Tooltip)
//! - Dock: Zahl der offenen Rückfragen plus fälligen Wiedervorlagen am App-Symbol

use crate::sessions::{SessionInfo, Status};
use crate::AppState;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager};

const TRAY_ID: &str = "status";

/// Zuletzt angezeigter Stand. Hooks feuern sehr oft (jedes Werkzeug);
/// neu gezeichnet wird nur, wenn sich etwas Sichtbares geändert hat.
static LAST: Mutex<String> = Mutex::new(String::new());

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::with_id(TRAY_ID)
        .title("◆")
        .tooltip("AI-Cockpit")
        .on_menu_event(|app, e| on_menu(app, e.id().as_ref()));
    // Ohne Symbol erscheint auf Windows/Linux nichts im Infobereich (Text zeigt nur macOS).
    if !cfg!(target_os = "macos") {
        if let Some(icon) = app.default_window_icon() {
            tray = tray.icon(icon.clone());
        }
    }
    tray.build(app)?;
    refresh(app);
    Ok(())
}

fn icon(s: Status) -> &'static str {
    match s {
        Status::NeedsInput => "🟠",
        Status::Working => "🔵",
        Status::Waiting => "🟢",
        Status::Starting => "⚪",
        Status::Exited => "⚫",
    }
}

fn label(s: Status) -> &'static str {
    match s {
        Status::NeedsInput => "Rückfrage",
        Status::Working => "arbeitet",
        Status::Waiting => "fertig, wartet auf dich",
        Status::Starting => "startet",
        Status::Exited => "beendet",
    }
}

fn rank(s: Status) -> u8 {
    match s {
        Status::NeedsInput => 0,
        Status::Waiting => 1,
        Status::Working => 2,
        Status::Starting => 3,
        Status::Exited => 4,
    }
}

/// Menüleiste und Dock auf den aktuellen Stand bringen.
/// Sprachassistent lauscht auf seinen Rufname (🎙 in der Menüleiste)
static LISTENING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_listening(app: &AppHandle, on: bool) {
    LISTENING.store(on, std::sync::atomic::Ordering::Relaxed);
    refresh(app);
}

pub fn refresh(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else { return };
    let mut list: Vec<SessionInfo> = state
        .sessions
        .list()
        .into_iter()
        .filter(|s| s.status != Status::Exited)
        .collect();
    list.sort_by_key(|s| (rank(s.status), s.started_at));
    // Archivierte Sitzungen, die sich gemeldet haben: (id, Titel)
    let due: Vec<(String, String)> = state
        .archive
        .lock()
        .unwrap()
        .entries
        .iter()
        .filter(|e| e.due)
        .map(|e| (e.id.clone(), e.title.clone()))
        .collect();

    let sig = list
        .iter()
        .map(|s| format!("{}:{:?}:{}", s.id, s.status, s.title))
        .chain(due.iter().map(|(id, t)| format!("due:{id}:{t}")))
        .chain(std::iter::once(format!("mic:{}", LISTENING.load(std::sync::atomic::Ordering::Relaxed))))
        .collect::<Vec<_>>()
        .join("|");
    {
        let mut last = LAST.lock().unwrap();
        if *last == sig && !sig.is_empty() {
            return;
        }
        *last = sig;
    }

    let count = |st: Status| list.iter().filter(|s| s.status == st).count();
    let (questions, working, done) = (count(Status::NeedsInput), count(Status::Working), count(Status::Waiting));
    let mut title = String::from("◆");
    if LISTENING.load(std::sync::atomic::Ordering::Relaxed) {
        title += " 🎙";
    }
    if questions > 0 {
        title += &format!(" ?{questions}");
    }
    if !due.is_empty() {
        title += &format!(" ⏰{}", due.len());
    }
    if working > 0 {
        title += &format!(" ⟳{working}");
    }
    if done > 0 {
        title += &format!(" ✓{done}");
    }

    let app2 = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = app2.tray_by_id(TRAY_ID) {
            let _ = tray.set_title(Some(&title));
            if !cfg!(target_os = "macos") {
                let _ = tray.set_tooltip(Some(&format!("AI-Cockpit {}", title.trim_start_matches('◆').trim())));
            }
            if let Ok(menu) = build_menu(&app2, &list, &due) {
                let _ = tray.set_menu(Some(menu));
            }
        }
        if let Some(w) = app2.get_webview_window("main") {
            let n = questions + due.len();
            let _ = w.set_badge_count((n > 0).then_some(n as i64));
        }
    });
}

fn build_menu(app: &AppHandle, list: &[SessionInfo], due: &[(String, String)]) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    for (id, t) in due {
        let text = format!("⏰ {t} – meldet sich");
        menu.append(&MenuItem::with_id(app, format!("archive:{id}"), text, true, None::<&str>)?)?;
    }
    if list.is_empty() {
        menu.append(&MenuItem::with_id(app, "none", "Keine laufenden Sitzungen", false, None::<&str>)?)?;
    }
    for s in list {
        let text = format!("{} {} – {}", icon(s.status), s.title, label(s.status));
        menu.append(&MenuItem::with_id(app, format!("session:{}", s.id), text, true, None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "open", "AI-Cockpit öffnen", true, None::<&str>)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "AI-Cockpit beenden", true, None::<&str>)?)?;
    Ok(menu)
}

/// Hauptfenster nach vorn holen; `false`, wenn es keins gibt.
fn show_main(app: &AppHandle) -> bool {
    let Some(w) = app.get_webview_window("main") else { return false };
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
    true
}

/// Hauptfenster nach vorn holen und dort die Sitzung zeigen (Sprachassistent). Gibt ihren Titel zurück.
pub fn focus_session(app: &AppHandle, id: &str) -> Result<String, String> {
    let (info, _) = app.state::<crate::AppState>().sessions.meta(id).ok_or("Sitzung nicht gefunden (schon geschlossen?)")?;
    if !show_main(app) {
        return Err("Das Hauptfenster ist nicht offen".into());
    }
    app.emit_to("main", "focus-session", id.to_string()).map_err(|e| e.to_string())?;
    Ok(info.title)
}

fn on_menu(app: &AppHandle, id: &str) {
    if id == "quit" {
        app.exit(0);
        return;
    }
    show_main(app);
    if let Some(sid) = id.strip_prefix("session:") {
        let _ = app.emit_to("main", "focus-session", sid.to_string());
    }
    if id.starts_with("archive:") {
        let _ = app.emit_to("main", "show-overview", ());
    }
}
