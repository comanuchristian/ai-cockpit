//! Bilder aus der Zwischenablage einfügen (⌘V / Strg+V im Terminal).
//!
//! Ein Terminal kann nur Text empfangen. Die Oberfläche schickt das Bild deshalb hierher,
//! der Kern legt es als Datei in einem Temp-Ordner ab und gibt den Pfad zurück. Der Pfad
//! wird dann ins Terminal eingefügt; Claude Code erkennt eingefügte Bildpfade und hängt
//! das Bild an („[Image #1]“), wie beim Hineinziehen einer Datei.
//!
//! Damit der Ordner nicht wächst, werden bei jedem Einfügen Bilder gelöscht, die älter als
//! ein Tag sind.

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

/// Legt das Bild in `dir` ab und gibt den Pfad zurück.
fn save_image(dir: &Path, data_b64: &str, mime: &str) -> Result<PathBuf, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| format!("Bild nicht lesbar: {e}"))?;
    if bytes.is_empty() {
        return Err("Die Zwischenablage enthält kein Bild.".into());
    }
    if bytes.len() > MAX_BYTES {
        return Err("Das Bild ist zu groß (mehr als 30 MB).".into());
    }
    fs::create_dir_all(dir).map_err(|e| format!("Temp-Ordner nicht anlegbar: {e}"))?;
    cleanup(dir, KEEP);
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
}
