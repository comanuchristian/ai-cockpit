//! Piper-Stimmen fürs Vorlesen (offline, natürlicher als die Systemstimmen), nur macOS.
//!
//! Abgespielt wird mit `sherpa-onnx-offline-tts-play` aus sherpa-onnx (Apache-2.0, k2-fsa): spielt schon ab,
//! während es die nächsten Sätze erzeugt. Programm und Stimmen werden erst beim ersten Laden einer Stimme
//! heruntergeladen (nicht im App-Paket), mit fester Prüfsumme. Das offizielle Mac-Paket von Piper selbst ist defekt
//! (Intel-Programm, fehlende Bibliotheken); sherpa-onnx ab 2.0 kann ohne eigenes espeak keine Piper-Stimmen mehr
//! lesen – deshalb fest Version 1.13.8.
//!
//! Ablage: `<App-Daten>/piper/engine-<Version>/{bin,lib}` und `<App-Daten>/piper/voices/<id>/`.
//! Download über `voice::fetch` (ein Download zur Zeit, Abbrechen mit `voice_cancel_download`), Ereignis
//! `piper-download` ({ model: "engine" | Stimmen-Id, done, total }).

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;
use tauri::{AppHandle, Manager};

const ENGINE_VERSION: &str = "1.13.8";
const ENGINE_DIR: &str = "sherpa-onnx-v1.13.8-osx-universal2-shared";
const ENGINE_URL: &str =
    "https://github.com/k2-fsa/sherpa-onnx/releases/download/v1.13.8/sherpa-onnx-v1.13.8-osx-universal2-shared.tar.bz2";
const ENGINE_BYTES: u64 = 43_567_145;
const ENGINE_SHA256: &str = "2249f97f10df7d828af1b0d10e3d1eeaa2198b60b9a999a7ed853c150181ccfd";
/// Aus dem Paket behalten wir nur das Wiedergabeprogramm und ONNX Runtime (~63 MB statt 135 MB).
const ENGINE_KEEP: &[&str] = &["bin/sherpa-onnx-offline-tts-play", "lib/libonnxruntime.dylib"];

/// Eine Piper-Stimme (nur freie Lizenz CC0), Archiv aus den sherpa-onnx-Releases `tts-models`.
pub struct Voice {
    pub id: &'static str,
    label: &'static str,
    hint: &'static str,
    /// Archivname ohne `.tar.bz2` = Ordner darin; Modelldatei ist `<name ohne vits-piper->.onnx`
    archive: &'static str,
    bytes: u64,
    sha256: &'static str,
}

pub const VOICES: &[Voice] = &[
    Voice {
        id: "thorsten-high",
        label: "Thorsten (männlich, beste Qualität)",
        hint: "Am natürlichsten; ein Satz braucht gut 1 s Rechenzeit.",
        archive: "vits-piper-de_DE-thorsten-high",
        bytes: 115_591_546,
        sha256: "dd4ed1b0d42c30a1a4862fc2b243e8044d52b8889c9ff3d1e99e92028888bc4a",
    },
    Voice {
        id: "thorsten-medium",
        label: "Thorsten (männlich, schnell)",
        hint: "Fast so gut, antwortet ohne spürbare Wartezeit.",
        archive: "vits-piper-de_DE-thorsten-medium",
        bytes: 67_214_254,
        sha256: "50487d9c95fdf2191f31d2588569381063ba1591dcd4c7d4bdd30f12b2191714",
    },
    Voice {
        id: "ramona-low",
        label: "Ramona (weiblich)",
        hint: "Einfachere Qualität (es gibt keine bessere freie weibliche Piper-Stimme auf Deutsch).",
        archive: "vits-piper-de_DE-ramona-low",
        bytes: 67_084_795,
        sha256: "79f985c10f86c4d58205b519abc488aa65eb713d54665ff729880a02e2625a42",
    },
    Voice {
        id: "kerstin-low",
        label: "Kerstin (weiblich)",
        hint: "Einfachere Qualität, etwas andere Klangfarbe als Ramona.",
        archive: "vits-piper-de_DE-kerstin-low",
        bytes: 67_107_768,
        sha256: "4bfe121d5f690a3b87acecd7ae1e70b48f4589ce6ae9f45a1809e6eb19fad97b",
    },
];

/// Wert in den Einstellungen (`assistantVoice`): „piper:<id>“
pub const PREFIX: &str = "piper:";

fn voice(id: &str) -> Result<&'static Voice, String> {
    VOICES.iter().find(|v| v.id == id).ok_or_else(|| format!("Unbekannte Stimme „{id}“."))
}

fn base_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("piper"))
}

fn engine_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(base_dir(app)?.join(format!("engine-{ENGINE_VERSION}")))
}

fn voice_dir(app: &AppHandle, v: &Voice) -> Result<PathBuf, String> {
    Ok(base_dir(app)?.join("voices").join(v.id))
}

fn model_file(v: &Voice) -> String {
    format!("{}.onnx", v.archive.trim_start_matches("vits-piper-"))
}

fn engine_installed(app: &AppHandle) -> bool {
    engine_dir(app).map(|d| ENGINE_KEEP.iter().all(|f| d.join(f).is_file())).unwrap_or(false)
}

fn voice_installed(app: &AppHandle, v: &Voice) -> bool {
    voice_dir(app, v)
        .map(|d| d.join(model_file(v)).is_file() && d.join("tokens.txt").is_file() && d.join("espeak-ng-data").is_dir())
        .unwrap_or(false)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceInfo {
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    size_mb: u64,
    installed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PiperState {
    /// Nur unter macOS
    available: bool,
    /// Programm schon geladen? (sonst kommen beim ersten Laden ~44 MB dazu)
    engine_installed: bool,
    engine_mb: u64,
    voices: Vec<VoiceInfo>,
}

#[tauri::command]
pub fn piper_state(app: AppHandle) -> PiperState {
    PiperState {
        available: cfg!(target_os = "macos"),
        engine_installed: engine_installed(&app),
        engine_mb: ENGINE_BYTES / 1_000_000,
        voices: VOICES
            .iter()
            .map(|v| VoiceInfo {
                id: v.id,
                label: v.label,
                hint: v.hint,
                size_mb: v.bytes / 1_000_000,
                installed: voice_installed(&app, v),
            })
            .collect(),
    }
}

/// Spielbereite Stimmen (Kennung, Name) für den Sprachassistenten
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn installed(app: &AppHandle) -> Vec<(&'static str, &'static str)> {
    if !engine_installed(app) {
        return vec![];
    }
    VOICES.iter().filter(|v| voice_installed(app, v)).map(|v| (v.id, v.label)).collect()
}

/// Lädt die Stimme (und beim ersten Mal das Programm) herunter und packt sie aus.
#[tauri::command]
pub async fn piper_download(app: AppHandle, voice_id: String) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("Piper-Stimmen gibt es bisher nur unter macOS.".into());
    }
    let v = voice(&voice_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        if !engine_installed(&app) {
            install(&app, "engine", ENGINE_URL, ENGINE_BYTES, ENGINE_SHA256, ENGINE_DIR, &engine_dir(&app)?, Some(ENGINE_KEEP))?;
        }
        if !voice_installed(&app, v) {
            let url = format!("https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/{}.tar.bz2", v.archive);
            install(&app, v.id, &url, v.bytes, v.sha256, v.archive, &voice_dir(&app, v)?, None)?;
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Stimme löschen; ist danach keine mehr da, auch das Programm.
#[tauri::command]
pub fn piper_delete(app: AppHandle, voice_id: String) -> Result<(), String> {
    let v = voice(&voice_id)?;
    remove_dir(&voice_dir(&app, v)?)?;
    if !VOICES.iter().any(|v| voice_installed(&app, v)) {
        remove_dir(&base_dir(&app)?)?;
    }
    Ok(())
}

fn remove_dir(d: &Path) -> Result<(), String> {
    if d.exists() {
        std::fs::remove_dir_all(d).map_err(|e| format!("Löschen fehlgeschlagen: {e}"))?;
    }
    Ok(())
}

/// Archiv laden (Prüfsumme), in einen Zwischenordner auspacken, Ordner `inner` (ggf. nur `keep`) nach `dest`.
#[allow(clippy::too_many_arguments)]
fn install(
    app: &AppHandle,
    id: &str,
    url: &str,
    bytes: u64,
    sha256: &str,
    inner: &str,
    dest: &Path,
    keep: Option<&[&str]>,
) -> Result<(), String> {
    let base = base_dir(app)?;
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let archive = base.join(format!("{id}.tar.bz2"));
    crate::voice::fetch(app, "piper-download", id, url, bytes, sha256, &archive)?;
    let res = unpack(&archive, &base.join(format!("{id}.unpack")), inner, dest, keep);
    let _ = std::fs::remove_file(&archive);
    res
}

/// Archiv in `tmp` auspacken und Ordner `inner` (ggf. nur die Dateien `keep`) nach `dest` legen; `tmp` wird entfernt.
fn unpack(archive: &Path, tmp: &Path, inner: &str, dest: &Path, keep: Option<&[&str]>) -> Result<(), String> {
    remove_dir(tmp)?;
    std::fs::create_dir_all(tmp).map_err(|e| e.to_string())?;
    let res = (|| {
        let out = Command::new("/usr/bin/tar")
            .arg("-xjf")
            .arg(archive)
            .arg("-C")
            .arg(tmp)
            .output()
            .map_err(|e| format!("Auspacken nicht möglich: {e}"))?;
        if !out.status.success() {
            return Err(format!("Auspacken fehlgeschlagen: {}", String::from_utf8_lossy(&out.stderr).trim()));
        }
        let src = tmp.join(inner);
        remove_dir(dest)?;
        std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
        match keep {
            None => std::fs::rename(&src, dest).map_err(|e| e.to_string())?,
            Some(files) => {
                let staged = tmp.join("keep");
                for f in files {
                    let to = staged.join(f);
                    std::fs::create_dir_all(to.parent().unwrap()).map_err(|e| e.to_string())?;
                    std::fs::rename(src.join(f), &to).map_err(|e| format!("{f} fehlt im Paket: {e}"))?;
                }
                std::fs::rename(&staged, dest).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(tmp);
    res
}

/// Aufruf zum Vorlesen mit einer geladenen Piper-Stimme; `None`, wenn Stimme oder Programm fehlen
/// (dann liest `assistant_speak` mit der Systemstimme). Der Text kommt als Argument, nicht über stdin.
pub fn speak_command(app: &AppHandle, voice_id: &str, text: &str) -> Option<Command> {
    let v = voice(voice_id).ok()?;
    if !engine_installed(app) || !voice_installed(app, v) {
        return None;
    }
    Some(play_command(&engine_dir(app).ok()?, &voice_dir(app, v).ok()?, v, text))
}

fn play_command(engine: &Path, d: &Path, v: &Voice, text: &str) -> Command {
    let wav = std::env::temp_dir().join("ai-cockpit-vorlesen.wav");
    let mut cmd = Command::new(engine.join("bin/sherpa-onnx-offline-tts-play"));
    cmd.arg(format!("--vits-model={}", d.join(model_file(v)).display()))
        .arg(format!("--vits-tokens={}", d.join("tokens.txt").display()))
        .arg(format!("--vits-data-dir={}", d.join("espeak-ng-data").display()))
        .arg("--num-threads=2")
        .arg(format!("--output-filename={}", wav.display()))
        .arg(argument_text(text));
    cmd
}

/// Text darf nicht mit „-“ beginnen, sonst hielte das Programm ihn für eine Option.
fn argument_text(text: &str) -> String {
    text.trim_start_matches(|c: char| c == '-' || c.is_whitespace()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn piper_katalog() {
        for v in VOICES {
            assert_eq!(v.sha256.len(), 64);
            assert!(model_file(v).starts_with("de_DE-") && model_file(v).ends_with(".onnx"));
        }
        assert_eq!(model_file(&VOICES[0]), "de_DE-thorsten-high.onnx");
        assert!(voice("gibt-es-nicht").is_err());
        assert_eq!(argument_text("--help mich"), "help mich");
        assert_eq!(argument_text(" - Punkt eins"), "Punkt eins");
        assert_eq!(argument_text("Alles gut - wirklich"), "Alles gut - wirklich");
    }

    /// Echt: Archive auspacken und vorlesen (spielt Ton ab). Archive vorher laden, z. B. nach /tmp/piper-test:
    /// `PIPER_TEST=/tmp/piper-test cargo test piper_echt -- --ignored --nocapture`
    /// (dort `engine.tar.bz2` = Programm, `thorsten-medium.tar.bz2` = Stimme)
    #[test]
    #[ignore]
    #[cfg(target_os = "macos")]
    fn piper_echt() {
        let dir = PathBuf::from(std::env::var("PIPER_TEST").expect("PIPER_TEST setzen"));
        let v = voice("thorsten-medium").unwrap();
        let (engine, vdir) = (dir.join("out/engine"), dir.join("out/voice"));
        unpack(&dir.join("engine.tar.bz2"), &dir.join("tmp"), ENGINE_DIR, &engine, Some(ENGINE_KEEP)).unwrap();
        unpack(&dir.join("thorsten-medium.tar.bz2"), &dir.join("tmp"), v.archive, &vdir, None).unwrap();
        assert!(!dir.join("tmp").exists());
        assert!(vdir.join(model_file(v)).is_file() && vdir.join("espeak-ng-data").is_dir());
        let t = std::time::Instant::now();
        let st = play_command(&engine, &vdir, v, "-- Im Webshop wartet eine Rückfrage. Drei Sitzungen arbeiten noch.")
            .stdout(std::process::Stdio::null())
            .status()
            .unwrap();
        println!("vorgelesen in {:.1} s", t.elapsed().as_secs_f32());
        assert!(st.success());
    }
}
