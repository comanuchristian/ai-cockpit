//! Bilder aus der Zwischenablage einfügen (⌘V / Strg+V im Terminal).
//!
//! Ein Terminal kann nur Text empfangen. Die Oberfläche schickt das Bild deshalb hierher,
//! der Kern legt es als Datei in einem Temp-Ordner ab und gibt den Pfad zurück. Der Pfad
//! wird dann ins Terminal eingefügt; Claude Code erkennt eingefügte Bildpfade und hängt
//! das Bild an („[Image #1]“), wie beim Hineinziehen einer Datei.
//!
//! Damit der Ordner nicht wächst, werden bei jedem Einfügen Bilder gelöscht, die älter als
//! ein Tag sind.
//!
//! Bilder in Kanban-Aufgaben (⌘V in der Beschreibung) müssen dagegen bis zum Start der Aufgabe
//! halten, oft Tage. Sie liegen deshalb im Datenordner der App unter `task-images/` und stehen
//! als `[Bild: <pfad>]` in der Beschreibung. Gelöscht werden sie, wenn keine Aufgabe sie mehr
//! erwähnt (`cleanup_task_images`, aufgerufen von `tasks.rs`).

use base64::Engine;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Größere Bilder lehnen wir ab (Claude nimmt ohnehin nur wenige MB an).
const MAX_BYTES: usize = 30 * 1024 * 1024;
/// So lange bleiben abgelegte Bilder liegen.
const KEEP: Duration = Duration::from_secs(24 * 60 * 60);

fn paste_dir() -> PathBuf {
    std::env::temp_dir().join("ai-cockpit-bilder")
}

/// Dateiendung zum MIME-Typ der Zwischenablage (unbekannt → png).
fn extension(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/tiff" => "tiff",
        "image/bmp" => "bmp",
        _ => "png",
    }
}

/// Löscht abgelegte Bilder, die älter als `keep` sind.
fn cleanup(dir: &Path, keep: Duration) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| now.duration_since(t).unwrap_or_default() > keep)
            .unwrap_or(false);
        if old {
            let _ = fs::remove_file(e.path());
        }
    }
}

/// Legt das Bild in `dir` ab (räumt vorher Bilder älter als ein Tag weg) und gibt den Pfad zurück.
fn save_image(dir: &Path, data_b64: &str, mime: &str) -> Result<PathBuf, String> {
    let _ = fs::create_dir_all(dir);
    cleanup(dir, KEEP);
    save_bytes(dir, data_b64, mime)
}

/// Legt das Bild in `dir` ab und gibt den Pfad zurück (ohne Aufräumen).
fn save_bytes(dir: &Path, data_b64: &str, mime: &str) -> Result<PathBuf, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    if bytes.is_empty() {
        return Err("Die Zwischenablage enthält kein Bild.".into());
    }
    if bytes.len() > MAX_BYTES {
        return Err("Das Bild ist zu groß (mehr als 30 MB).".into());
    }
    fs::create_dir_all(dir).map_err(|e| format!("Bilderordner nicht anlegbar: {e}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    // Zähler dazu, damit zwei Bilder in derselben Millisekunde sich nicht überschreiben.
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    let path = dir.join(format!("bild-{stamp}-{n}.{}", extension(mime)));
    fs::write(&path, &bytes).map_err(|e| format!("Bild nicht speicherbar: {e}"))?;
    Ok(path)
}

/// Text, der fürs Bild ins Terminal eingefügt wird: der Pfad, bei Leerzeichen in Anführungszeichen.
fn paste_text(path: &Path) -> String {
    let p = path.to_string_lossy();
    if p.contains(' ') {
        format!("\"{p}\"")
    } else {
        p.into_owned()
    }
}

/// Bild aus der Zwischenablage ablegen; Rückgabe ist der einzufügende Text (Pfad).
#[tauri::command]
pub fn save_pasted_image(data: String, mime: String) -> Result<String, String> {
    let path = save_image(&paste_dir(), &data, &mime)?;
    Ok(paste_text(&path))
}

// ---------- Bilder in Kanban-Aufgaben ----------

/// Ordner der Aufgabenbilder im Datenordner der App.
pub fn task_image_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("task-images")
}

/// Markierung eines Bildes in der Aufgabenbeschreibung: `[Bild: <pfad>]`.
/// Eckige Klammern statt Anführungszeichen, weil der Pfad Leerzeichen enthält („Application Support“).
const TOKEN_START: &str = "[Bild: ";

/// Alle Bildpfade (`[Bild: …]`) in einem Text.
pub fn image_paths(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(i) = rest.find(TOKEN_START) {
        rest = &rest[i + TOKEN_START.len()..];
        match rest.find(']') {
            Some(j) => {
                let p = rest[..j].trim();
                if !p.is_empty() && !p.contains('\n') {
                    out.push(p.to_string());
                }
                rest = &rest[j + 1..];
            }
            None => break,
        }
    }
    out
}

/// Liegt `path` im Bilderordner (und nicht per `..` außerhalb)? Nur solche Dateien
/// werden angezeigt oder gelöscht.
fn in_dir(dir: &Path, path: &Path) -> bool {
    match (dir.canonicalize(), path.canonicalize()) {
        (Ok(d), Ok(p)) => p.starts_with(&d) && p != d,
        _ => false,
    }
}

/// Löscht Aufgabenbilder, die in keinem der Texte mehr vorkommen. Frisch eingefügte Bilder
/// (jünger als `grace`) bleiben, weil die Aufgabe beim Einfügen oft noch nicht gespeichert ist.
pub fn cleanup_task_images<'a>(dir: &Path, texts: impl Iterator<Item = &'a str>, grace: Duration) {
    let used: std::collections::HashSet<PathBuf> = texts
        .flat_map(image_paths)
        .filter_map(|p| Path::new(&p).canonicalize().ok())
        .collect();
    let Ok(entries) = fs::read_dir(dir) else { return };
    let now = SystemTime::now();
    for e in entries.flatten() {
        let path = e.path();
        let Ok(canon) = path.canonicalize() else { continue };
        if used.contains(&canon) {
            continue;
        }
        let young = e
            .metadata()
            .and_then(|m| m.modified())
            .map(|t| now.duration_since(t).unwrap_or_default() < grace)
            .unwrap_or(true);
        if !young {
            let _ = fs::remove_file(path);
        }
    }
}

/// Bild für eine Kanban-Aufgabe ablegen; Rückgabe ist der Pfad (ohne Anführungszeichen).
#[tauri::command]
pub fn save_task_image(state: tauri::State<crate::AppState>, data: String, mime: String) -> Result<String, String> {
    let dir = task_image_dir(&state.data_dir);
    let bytes_ok = save_bytes(&dir, &data, &mime)?;
    Ok(bytes_ok.to_string_lossy().into_owned())
}

/// Aufgabenbild als Data-URL für die Vorschau. Nur Dateien aus dem Bilderordner.
#[tauri::command]
pub fn task_image_data(state: tauri::State<crate::AppState>, path: String) -> Result<String, String> {
    let dir = task_image_dir(&state.data_dir);
    let p = Path::new(&path);
    if !in_dir(&dir, p) {
        return Err("Bild nicht gefunden.".into());
    }
    let bytes = fs::read(p).map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    let mime = match p.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "tiff" => "image/tiff",
        "bmp" => "image/bmp",
        _ => "image/png",
    };
    Ok(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speichert_bild_mit_passender_endung() {
        let dir = std::env::temp_dir().join(format!("aic-paste-test-{}", std::process::id()));
        let b64 = base64::engine::general_purpose::STANDARD.encode([0x89, b'P', b'N', b'G']);
        let p = save_image(&dir, &b64, "image/jpeg").unwrap();
        assert_eq!(p.extension().unwrap(), "jpg");
        assert_eq!(fs::read(&p).unwrap(), vec![0x89, b'P', b'N', b'G']);
        // Nichts ist älter als ein Tag → bleibt liegen; mit Frist 0 wird aufgeräumt.
        cleanup(&dir, KEEP);
        assert!(p.exists());
        std::thread::sleep(Duration::from_millis(10));
        cleanup(&dir, Duration::ZERO);
        assert!(!p.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lehnt_leere_daten_ab() {
        let dir = std::env::temp_dir().join("aic-paste-test-leer");
        assert!(save_image(&dir, "", "image/png").is_err());
    }

    #[test]
    fn pfad_mit_leerzeichen_in_anfuehrungszeichen() {
        assert_eq!(paste_text(Path::new("/tmp/a b.png")), "\"/tmp/a b.png\"");
        assert_eq!(paste_text(Path::new("/tmp/ab.png")), "/tmp/ab.png");
    }

    #[test]
    fn bildpfade_aus_beschreibung() {
        let t = "Fehler hier:\n[Bild: /a b/bild-1.png]\nund [Bild: /x/2.jpg] [Bild: ] [Bild: offen";
        assert_eq!(image_paths(t), vec!["/a b/bild-1.png", "/x/2.jpg"]);
    }

    #[test]
    fn raeumt_nur_unbenutzte_aufgabenbilder_weg() {
        let dir = std::env::temp_dir().join(format!("aic-taskimg-test-{}", std::process::id()));
        let b64 = base64::engine::general_purpose::STANDARD.encode([1, 2, 3]);
        let a = save_bytes(&dir, &b64, "image/png").unwrap();
        let b = save_bytes(&dir, &b64, "image/png").unwrap();
        let text = format!("[Bild: {}]", a.display());
        // Schonfrist: nichts wird gelöscht
        cleanup_task_images(&dir, [text.as_str()].into_iter(), KEEP);
        assert!(a.exists() && b.exists());
        cleanup_task_images(&dir, [text.as_str()].into_iter(), Duration::ZERO);
        assert!(a.exists());
        assert!(!b.exists());
        assert!(in_dir(&dir, &a));
        assert!(!in_dir(&dir, &dir.join("..").join("x")));
        let _ = fs::remove_dir_all(&dir);
    }
}
