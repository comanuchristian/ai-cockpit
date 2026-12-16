//! Cockpit-Browser: ein Browserfenster je Sitzung, z. B. für den Dev-Server einer Kanban-Aufgabe.
//!
//! - Jede Sitzung hat höchstens ein Fenster (Kennung `browser-<sitzung>`). Erneutes Öffnen holt es nach
//!   vorn und lädt die gewünschte Adresse.
//! - Eigenes Profil je Sitzung (Cookies, Local Storage, Cache, Anmeldungen): `profile_identifier`, abgeleitet
//!   aus der Sitzungs-Id. Bleibt über das Schließen des Fensters und Neustarts der App erhalten, damit man
//!   z. B. nicht bei jedem Öffnen neu angemeldet ist, und ist von anderen Sitzungen getrennt (zwei Aufgaben
//!   können sich mit verschiedenen Benutzern am selben Dev-Server anmelden). macOS ab 14 und Windows;
//!   ältere Systeme nutzen das gemeinsame Profil der App.
//! - Gelöscht wird das Profil mit der Aufgabe bzw. der Sitzung (`forget`), damit der Speicher nicht wächst.
//! - Das Fenster lädt fremde Seiten, hat deshalb **keine** Rechte auf die Befehle des Kerns
//!   (die Capability gilt nur für `main` und `session-*`).
//!
//! Der Fenstertitel nennt die Sitzung („Webshop Sitzung 1 · Seitentitel“), so sieht man in der Fensterliste,
//! welche Sitzung welche Seite zeigt. Die Oberfläche fragt die offenen Fenster per `session_browsers` ab.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

/// Ein offenes Browserfenster.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserInfo {
    pub session_id: String,
    /// Zuletzt geladene Adresse
    pub url: String,
    /// Titel der Seite (leer, solange keiner bekannt ist)
    pub page_title: String,
}

/// Offene Fenster, Schlüssel: Fensterkennung.
static OPEN: Mutex<Option<HashMap<String, BrowserInfo>>> = Mutex::new(None);

fn with_open<T>(f: impl FnOnce(&mut HashMap<String, BrowserInfo>) -> T) -> T {
    let mut g = OPEN.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(HashMap::new))
}

/// Fensterkennung aus der Sitzungs-Id (nur Buchstaben, Ziffern, `-`; Tauri erlaubt nicht jedes Zeichen).
fn label_for(session_id: &str) -> String {
    let clean: String = session_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
    format!("browser-{clean}")
}

/// Profil-Kennung (16 Byte) aus der Sitzungs-Id: immer gleich für dieselbe Sitzung.
fn profile_for(session_id: &str) -> [u8; 16] {
    let hash = Sha256::digest(format!("ai-cockpit-browser:{session_id}").as_bytes());
    let mut id = [0u8; 16];
    id.copy_from_slice(&hash[..16]);
    id
}

/// Nur Webadressen. `localhost:5173` wird zu `http://localhost:5173`.
fn parse_url(raw: &str) -> Result<tauri::Url, String> {
    let raw = raw.trim();
    let with_scheme = if raw.contains("://") { raw.to_string() } else { format!("http://{raw}") };
    let url = tauri::Url::parse(&with_scheme).map_err(|_| format!("Keine gültige Adresse: {raw}"))?;
    match url.scheme() {
        "http" | "https" => Ok(url),
        s => Err(format!("Nur http- und https-Adressen (nicht {s}:)")),
    }
}

/// Gleiches Schema, gleicher Rechner, gleicher Port?
fn same_origin(current: &str, wanted: &tauri::Url) -> bool {
    tauri::Url::parse(current).is_ok_and(|c| c.origin() == wanted.origin())
}

fn window_title(session_title: &str, page_title: &str) -> String {
    if page_title.trim().is_empty() {
        format!("{session_title} · Browser")
    } else {
        format!("{session_title} · {}", page_title.trim())
    }
}

/// Tastenkürzel, die WKWebView ohne Menü nicht kennt: ⌘R neu laden, ⌘[ / ⌘] zurück/vor (Strg unter Windows).
/// Läuft in der geladenen Seite, hat aber keinen Zugriff auf den Kern.
const SHORTCUTS: &str = r#"
(() => {
  if (window.__aiCockpitShortcuts) return;
  window.__aiCockpitShortcuts = true;
  window.addEventListener("keydown", (e) => {
    if (!(e.metaKey || e.ctrlKey) || e.altKey) return;
    if (e.key === "r" || e.key === "R") { e.preventDefault(); location.reload(); }
    else if (e.key === "[") { e.preventDefault(); history.back(); }
    else if (e.key === "]") { e.preventDefault(); history.forward(); }
  }, true);
  // Kleine Navigationsleiste unten links (Zurück, Vor, Neu laden, Adresse kopieren). Im Shadow-DOM, damit die
  // Seite sie nicht umgestaltet; nur im obersten Rahmen; ✕ blendet sie bis zum nächsten Laden aus.
  if (window.top !== window) return;
  const add = () => {
    if (!document.body || document.getElementById("__ai_cockpit_nav")) return;
    const host = document.createElement("div");
    host.id = "__ai_cockpit_nav";
    host.style.cssText = "position:fixed;left:8px;bottom:8px;z-index:2147483647;";
    const root = host.attachShadow({ mode: "closed" });
    root.innerHTML = `<style>
      .bar{display:flex;gap:2px;align-items:center;font:12px -apple-system,system-ui,sans-serif;background:rgba(30,30,30,.82);
        color:#fff;border-radius:8px;padding:3px;opacity:.35;transition:opacity .15s;box-shadow:0 2px 8px rgba(0,0,0,.25)}
      .bar:hover{opacity:1}
      button{all:unset;cursor:pointer;padding:2px 7px;border-radius:5px;line-height:18px}
      button:hover{background:rgba(255,255,255,.18)}
      .url{max-width:280px;overflow:hidden;text-overflow:ellipsis;white-space:nowrap;padding:0 6px;color:#ddd}
    </style><div class="bar">
      <button data-a="back" title="Zurück (⌘[)">◀</button><button data-a="fwd" title="Vor (⌘])">▶</button>
      <button data-a="reload" title="Neu laden (⌘R)">⟳</button>
      <button class="url" data-a="copy" title="Adresse kopieren"></button>
      <button data-a="hide" title="Ausblenden">✕</button></div>`;
    const url = root.querySelector(".url");
    const show = () => { url.textContent = location.host + location.pathname + location.search; };
    show();
    ["popstate", "hashchange"].forEach((e) => window.addEventListener(e, show));
    for (const k of ["pushState", "replaceState"]) {
      const orig = history[k];
      history[k] = function (...a) { const r = orig.apply(this, a); show(); return r; };
    }
    root.addEventListener("click", (e) => {
      const a = e.target.closest && e.target.closest("[data-a]");
      if (!a) return;
      const act = a.getAttribute("data-a");
      if (act === "back") history.back();
      else if (act === "fwd") history.forward();
      else if (act === "reload") location.reload();
      else if (act === "hide") host.remove();
      else if (act === "copy" && navigator.clipboard) {
        navigator.clipboard.writeText(location.href).then(() => {
          url.textContent = "Adresse kopiert";
          setTimeout(show, 900);
        });
      }
    });
    document.body.appendChild(host);
  };
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", add);
  else add();
})();
"#;

/// Öffnet das Browserfenster einer Sitzung (oder holt es nach vorn) und lädt `url`.
#[tauri::command]
pub async fn open_session_browser(app: AppHandle, session_id: String, session_title: String, url: String) -> Result<(), String> {
    if session_id.trim().is_empty() {
        return Err("Keine Sitzung angegeben".into());
    }
    let url = parse_url(&url)?;
    let label = label_for(&session_id);
    if let Some(w) = app.get_webview_window(&label) {
        // Gleicher Server wie schon offen: nur nach vorn holen, die aktuelle Seite bleibt (z. B. ein Formular).
        let current = with_open(|m| m.get(&label).map(|b| b.url.clone()));
        if !current.is_some_and(|c| same_origin(&c, &url)) {
            w.navigate(url).map_err(|e| e.to_string())?;
        }
        let _ = w.unminimize();
        return w.set_focus().map_err(|e| e.to_string());
    }

    let title_for_events = session_title.clone();
    let label_for_title = label.clone();
    let label_for_load = label.clone();
    let app_for_title = app.clone();
    let app_for_load = app.clone();

    #[allow(unused_mut)]
    let mut builder = WebviewWindowBuilder::new(&app, &label, WebviewUrl::External(url.clone()))
        .title(window_title(&session_title, ""))
        .inner_size(1200.0, 800.0)
        .min_inner_size(400.0, 300.0)
        .initialization_script(SHORTCUTS)
        .on_document_title_changed(move |window, page_title| {
            let _ = window.set_title(&window_title(&title_for_events, &page_title));
            with_open(|m| {
                if let Some(b) = m.get_mut(&label_for_title) {
                    b.page_title = page_title;
                }
            });
            let _ = app_for_title.emit("browsers-changed", ());
        })
        .on_page_load(move |_window, payload| {
            if let tauri::webview::PageLoadEvent::Finished = payload.event() {
                let url = payload.url().to_string();
                with_open(|m| {
                    if let Some(b) = m.get_mut(&label_for_load) {
                        b.url = url;
                    }
                });
                let _ = app_for_load.emit("browsers-changed", ());
            }
        });
    #[cfg(any(target_os = "macos", windows))]
    {
        builder = builder.profile_identifier(profile_for(&session_id));
    }

    // Fenster erst eintragen, dann bauen: Seitenereignisse können schon während `build` kommen.
    with_open(|m| {
        m.insert(label.clone(), BrowserInfo { session_id: session_id.clone(), url: url.to_string(), page_title: String::new() })
    });
    let window = match builder.build() {
        Ok(w) => w,
        Err(e) => {
            with_open(|m| m.remove(&label));
            return Err(e.to_string());
        }
    };
    let app_for_close = app.clone();
    window.on_window_event(move |event| {
        if let tauri::WindowEvent::Destroyed = event {
            with_open(|m| m.remove(&label));
            let _ = app_for_close.emit("browsers-changed", ());
        }
    });
    let _ = app.emit("browsers-changed", ());
    Ok(())
}

/// Offene Browserfenster je Sitzung.
#[tauri::command]
pub fn session_browsers() -> HashMap<String, BrowserInfo> {
    with_open(|m| m.values().map(|b| (b.session_id.clone(), b.clone())).collect())
}

/// Schließt das Fenster einer Sitzung und löscht ihr Profil (Cookies, Cache …). Für gelöschte Aufgaben
/// und entfernte Sitzungen; ein nie geöffnetes Profil zu löschen schadet nicht.
pub fn forget(app: &AppHandle, session_id: &str) {
    if let Some(w) = app.get_webview_window(&label_for(session_id)) {
        let _ = w.destroy();
    }
    #[cfg(any(target_os = "macos", windows))]
    {
        let app = app.clone();
        let id = profile_for(session_id);
        tauri::async_runtime::spawn(async move {
            // Kurz warten, bis das Fenster wirklich weg ist: ein benutztes Profil lässt sich nicht löschen.
            tokio_sleep(std::time::Duration::from_millis(500)).await;
            let known = app.fetch_profile_identifiers().await.unwrap_or_default();
            if known.contains(&id) {
                let _ = app.remove_profile(id).await;
            }
        });
    }
}

#[cfg(any(target_os = "macos", windows))]
async fn tokio_sleep(d: std::time::Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// Für die Oberfläche: Browser einer Sitzung schließen und ihr Profil löschen.
#[tauri::command]
pub fn forget_session_browser(app: AppHandle, session_id: String) {
    forget(&app, &session_id);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adressen() {
        assert_eq!(parse_url("localhost:5173").unwrap().as_str(), "http://localhost:5173/");
        assert_eq!(parse_url(" https://example.org/a ").unwrap().as_str(), "https://example.org/a");
        assert!(parse_url("file:///etc/passwd").is_err());
        assert!(parse_url("javascript:alert(1)").is_err());
    }

    #[test]
    fn kennung_und_profil_je_sitzung() {
        assert_eq!(label_for("1b2c-3d/../x"), "browser-1b2c-3dx");
        assert_eq!(profile_for("a"), profile_for("a"));
        assert_ne!(profile_for("a"), profile_for("b"));
        assert!(!label_for("abc").starts_with("session-"), "keine Rechte der Sitzungsfenster");
    }

    #[test]
    fn gleicher_server() {
        let u = parse_url("localhost:5173").unwrap();
        assert!(same_origin("http://localhost:5173/admin?x=1", &u));
        assert!(!same_origin("http://localhost:3000/", &u));
        assert!(!same_origin("kaputt", &u));
    }

    #[test]
    fn titel() {
        assert_eq!(window_title("Webshop Sitzung 1", ""), "Webshop Sitzung 1 · Browser");
        assert_eq!(window_title("Webshop Sitzung 1", " Startseite "), "Webshop Sitzung 1 · Startseite");
    }
}
