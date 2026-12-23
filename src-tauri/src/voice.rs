//! Spracheingabe: Mikrofon aufnehmen und offline mit Whisper (whisper.cpp) in Text umwandeln.
//!
//! - Aufnahme (`cpal`) in einem eigenen Thread vom Standard-Eingabegerät. Am Remotedesktop ist das das
//!   durchgereichte Mikrofon des eigenen Rechners. Mono, höchstens `MAX_SECS` Sekunden.
//! - Erkennung erst nach dem Stopp: Modell laden, erkennen, Modell wieder freigeben – der Speicher
//!   (je nach Modell 0,3–1 GB) ist nur während der Erkennung belegt.
//! - Modelle lädt die App bei Bedarf von Hugging Face (`ggerganov/whisper.cpp`) nach
//!   `<App-Daten>/whisper/`, geprüft per SHA-256.
//!
//! - Sprache oder Geräusch? Für den Gesprächsmodus des Assistenten läuft während der Aufnahme auf Wunsch das
//!   kleine Silero-Modell (VAD, ~0,9 MB, `ggml-org/whisper-vad`) über die letzte Sekunde (`voice_speech`).
//!
//! Gebaut wird das nur mit dem Cargo-Feature `voice` (whisper.cpp braucht cmake). Ohne meldet
//! `voice_state` `available: false`, und die Oberfläche blendet die Spracheingabe aus.

use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

/// Längste Aufnahme (danach endet sie von selbst): 5 Minuten ≈ 19 MB bei 16 kHz.
#[cfg_attr(not(feature = "voice"), allow(dead_code))]
const MAX_SECS: usize = 300;

/// Whisper-Modelle zur Auswahl: Kennung, Datei, Anzeige, Bytes, SHA-256.
struct Model {
    id: &'static str,
    file: &'static str,
    label: &'static str,
    hint: &'static str,
    bytes: u64,
    sha256: &'static str,
    /// Hugging-Face-Repository, aus dem die Datei kommt
    repo: &'static str,
}

const MODELS: &[Model] = &[
    Model {
        id: "base",
        file: "ggml-base.bin",
        label: "Klein (schnell)",
        hint: "Für langsame Rechner; macht bei Deutsch öfter Fehler.",
        bytes: 147_951_465,
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        repo: "ggerganov/whisper.cpp",
    },
    Model {
        id: "small",
        file: "ggml-small.bin",
        label: "Mittel (empfohlen)",
        hint: "Gute Erkennung bei kurzer Wartezeit.",
        bytes: 487_601_967,
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        repo: "ggerganov/whisper.cpp",
    },
    Model {
        id: "turbo",
        file: "ggml-large-v3-turbo-q5_0.bin",
        label: "Groß (beste Erkennung)",
        hint: "Am genauesten, braucht aber mehr Rechenzeit (schnelle Rechner).",
        bytes: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
        repo: "ggerganov/whisper.cpp",
    },
];

/// Silero-VAD (Sprache oder Geräusch?), lädt der Assistent bei Bedarf ohne Rückfrage (0,9 MB).
static VAD_MODEL: Model = Model {
    id: "vad",
    file: "ggml-silero-v5.1.2.bin",
    label: "Sprache erkennen (VAD)",
    hint: "Unterscheidet Sprache von Geräuschen.",
    bytes: 885_098,
    sha256: "29940d98d42b91fbd05ce489f3ecf7c72f0a42f027e4875919a28fb4c04ea2cf",
    repo: "ggml-org/whisper-vad",
};

fn model(id: &str) -> Result<&'static Model, String> {
    MODELS.iter().find(|m| m.id == id).ok_or_else(|| format!("Unbekanntes Sprachmodell „{id}“."))
}

fn models_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("whisper"))
}

fn model_path(app: &AppHandle, m: &Model) -> Result<PathBuf, String> {
    Ok(models_dir(app)?.join(m.file))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    id: &'static str,
    label: &'static str,
    hint: &'static str,
    /// Größe in MB (Anzeige)
    size_mb: u64,
    installed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceState {
    /// In diesen Build eingebaut (Feature `voice`)?
    available: bool,
    models: Vec<ModelInfo>,
    recording: bool,
}

#[tauri::command]
pub fn voice_state(app: AppHandle) -> VoiceState {
    VoiceState {
        available: cfg!(feature = "voice"),
        models: MODELS
            .iter()
            .map(|m| ModelInfo {
                id: m.id,
                label: m.label,
                hint: m.hint,
                size_mb: m.bytes / 1_000_000,
                installed: model_path(&app, m).map(|p| p.is_file()).unwrap_or(false),
            })
            .collect(),
        recording: imp::is_recording(),
    }
}

/// Modell löschen (Speicherplatz freigeben).
#[tauri::command]
pub fn voice_delete(app: AppHandle, model_id: String) -> Result<(), String> {
    let p = model_path(&app, model(&model_id)?)?;
    for f in [p.clone(), p.with_extension("part")] {
        if f.exists() {
            std::fs::remove_file(&f).map_err(|e| format!("Löschen fehlgeschlagen: {e}"))?;
        }
    }
    Ok(())
}

// ---------- Herunterladen ----------

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    model: String,
    done: u64,
    total: u64,
}

/// Läuft gerade ein Download? (Prozess, um ihn abbrechen zu können)
static DOWNLOAD: std::sync::Mutex<Option<std::process::Child>> = std::sync::Mutex::new(None);

/// Lädt ein Modell (curl, setzt abgebrochene Downloads fort), meldet den Fortschritt per Ereignis
/// `voice-download` und prüft die Prüfsumme, bevor die Datei ihren endgültigen Namen bekommt.
#[tauri::command]
pub async fn voice_download(app: AppHandle, model_id: String) -> Result<(), String> {
    let m = model(&model_id)?;
    let dest = model_path(&app, m)?;
    if dest.is_file() {
        return Ok(());
    }
    tauri::async_runtime::spawn_blocking(move || download(&app, m, &dest))
        .await
        .map_err(|e| e.to_string())?
}

fn download(app: &AppHandle, m: &'static Model, dest: &std::path::Path) -> Result<(), String> {
    let url = format!("https://huggingface.co/{}/resolve/main/{}", m.repo, m.file);
    fetch(app, "voice-download", m.id, &url, m.bytes, m.sha256, dest)
        .map_err(|e| if e == CORRUPT { "Das geladene Sprachmodell ist beschädigt. Bitte noch einmal versuchen.".into() } else { e })
}

/// Fehlertext von `fetch` bei falscher Prüfsumme
pub(crate) const CORRUPT: &str = "Die geladene Datei ist beschädigt. Bitte noch einmal versuchen.";

/// Lädt `url` nach `dest` (curl, setzt abgebrochene Downloads fort), meldet den Fortschritt per Ereignis
/// `event` ({ model: id, done, total }) und prüft die Prüfsumme, bevor die Datei ihren endgültigen Namen bekommt.
/// Immer nur ein Download zur Zeit (auch für die Piper-Stimmen, `piper.rs`); abbrechen mit `voice_cancel_download`.
pub(crate) fn fetch(
    app: &AppHandle,
    event: &str,
    id: &str,
    url: &str,
    bytes: u64,
    sha256: &str,
    dest: &std::path::Path,
) -> Result<(), String> {
    use std::process::{Command, Stdio};
    use tauri::Emitter;
    std::fs::create_dir_all(dest.parent().unwrap()).map_err(|e| e.to_string())?;
    let part = dest.with_extension("part");
    {
        let mut slot = DOWNLOAD.lock().unwrap();
        if slot.is_some() {
            return Err("Es wird schon etwas geladen (Sprachmodell oder Stimme).".into());
        }
        let mut cmd = Command::new("curl");
        cmd.args(["-sS", "-L", "--fail", "-C", "-", "--retry", "3", "-o"])
            .arg(&part)
            .arg(url)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        crate::platform::no_console_window(&mut cmd);
        *slot = Some(cmd.spawn().map_err(|e| format!("curl nicht startbar: {e}"))?);
    }
    // Fortschritt aus der Dateigröße, bis curl fertig ist
    let status = loop {
        let size = std::fs::metadata(&part).map(|x| x.len()).unwrap_or(0);
        let _ = app.emit(event, Progress { model: id.into(), done: size, total: bytes });
        let mut slot = DOWNLOAD.lock().unwrap();
        let Some(child) = slot.as_mut() else {
            return Err("Abgebrochen.".into());
        };
        match child.try_wait() {
            Ok(Some(st)) => {
                let child = slot.take().unwrap();
                let err = child
                    .stderr
                    .map(|mut e| {
                        let mut s = String::new();
                        let _ = std::io::Read::read_to_string(&mut e, &mut s);
                        s
                    })
                    .unwrap_or_default();
                break if st.success() { Ok(()) } else { Err(err.trim().to_string()) };
            }
            Ok(None) => {}
            Err(e) => {
                slot.take();
                break Err(e.to_string());
            }
        }
        drop(slot);
        std::thread::sleep(std::time::Duration::from_millis(400));
    };
    if let Err(e) = status {
        return Err(if e.is_empty() { "Download fehlgeschlagen (offline?).".into() } else { format!("Download fehlgeschlagen: {e}") });
    }
    let _ = app.emit(event, Progress { model: id.into(), done: bytes, total: bytes });
    if sha256_file(&part)? != sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(CORRUPT.into());
    }
    std::fs::rename(&part, dest).map_err(|e| e.to_string())
}

/// Laufenden Download abbrechen (die Teildatei bleibt und wird beim nächsten Mal fortgesetzt).
#[tauri::command]
pub fn voice_cancel_download() {
    if let Some(mut c) = DOWNLOAD.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
}

fn sha256_file(p: &std::path::Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    use std::io::Read;
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

// ---------- Aufnahme und Erkennung ----------

/// Aufnahme starten (Standard-Mikrofon).
#[tauri::command]
pub fn voice_start() -> Result<(), String> {
    imp::start()
}

/// Lautstärke der letzten Millisekunden (0…1) für die Pegelanzeige.
#[tauri::command]
pub fn voice_level() -> f32 {
    imp::level()
}

/// VAD-Modell bereitstellen (lädt es beim ersten Mal). `false`: nicht eingebaut oder nicht ladbar –
/// dann entscheidet die Oberfläche weiter nach der Lautstärke.
#[tauri::command]
pub async fn voice_vad(app: AppHandle) -> bool {
    if !cfg!(feature = "voice") {
        return false;
    }
    let Ok(dest) = model_path(&app, &VAD_MODEL) else { return false };
    if dest.is_file() {
        return true;
    }
    tauri::async_runtime::spawn_blocking(move || download(&app, &VAD_MODEL, &dest).is_ok()).await.unwrap_or(false)
}

/// Während einer Aufnahme: Wird gerade (in der letzten knappen halben Sekunde) gesprochen?
/// `None`: keine Aufnahme, kein VAD-Modell oder Fehler – dann gilt die Lautstärke.
#[tauri::command]
pub async fn voice_speech(app: AppHandle) -> Option<bool> {
    let path = model_path(&app, &VAD_MODEL).ok().filter(|p| p.is_file())?;
    tauri::async_runtime::spawn_blocking(move || imp::speech(&path)).await.ok().flatten()
}

/// Pfade für den Hintergrund-Zuhörer des Assistenten (Stufe 4): VAD- und Whisper-Modell müssen da sein.
pub fn listener_models(app: &AppHandle, model_id: &str) -> Result<(PathBuf, PathBuf), String> {
    let vad = model_path(app, &VAD_MODEL)?;
    let whisper = model_path(app, model(model_id)?)?;
    if !whisper.is_file() {
        return Err("Das Sprachmodell fehlt – bitte einmal die Spracheingabe benutzen oder es in den Einstellungen laden.".into());
    }
    if !vad.is_file() {
        return Err("Das Erkennungsmodell (VAD) fehlt.".into());
    }
    Ok((vad, whisper))
}

/// Hintergrund-Zuhörer starten: nimmt dauerhaft auf, schneidet per VAD Sprachstücke aus (≤ 15 s) und gibt
/// deren Text an `on_text`. Pausiert, solange `paused()` wahr ist (eigene Aufnahme, Vorlesen).
pub fn listener_start(
    vad: PathBuf,
    whisper: PathBuf,
    language: &str,
    paused: fn() -> bool,
    on_text: Box<dyn Fn(String) + Send>,
) -> Result<(), String> {
    imp::listener_start(vad, whisper, clean_language(language), paused, on_text)
}

pub fn listener_stop() {
    imp::listener_stop()
}

pub fn listener_running() -> bool {
    imp::listener_running()
}

/// Läuft gerade eine Aufnahme (Spracheingabe/Assistent)?
pub fn recording() -> bool {
    imp::is_recording()
}

/// Aufnahme verwerfen.
#[tauri::command]
pub fn voice_cancel() {
    let _ = imp::stop();
}

/// Aufnahme beenden und erkennen. `language`: „de“, „en“ … oder „auto“.
#[tauri::command]
pub async fn voice_stop(app: AppHandle, model_id: String, language: String) -> Result<String, String> {
    let m = model(&model_id)?;
    let path = model_path(&app, m)?;
    let (samples, rate) = imp::stop()?;
    if !path.is_file() {
        return Err("Das Sprachmodell fehlt – bitte in den Einstellungen herunterladen.".into());
    }
    let lang = clean_language(&language);
    tauri::async_runtime::spawn_blocking(move || {
        let audio = resample(&samples, rate, 16_000);
        drop(samples);
        imp::transcribe(&path, audio, lang)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Nur bekannte Sprachkürzel weitergeben (sonst automatisch erkennen).
fn clean_language(l: &str) -> &'static str {
    match l {
        "de" => "de",
        "en" => "en",
        "fr" => "fr",
        "es" => "es",
        "it" => "it",
        "nl" => "nl",
        "pl" => "pl",
        _ => "auto",
    }
}

/// Lineare Umrechnung der Abtastrate (z. B. 48 kHz → 16 kHz); für Sprache ausreichend.
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || input.is_empty() || from == 0 {
        return input.to_vec();
    }
    let ratio = from as f64 / to as f64;
    let n = ((input.len() as f64) / ratio).floor() as usize;
    (0..n)
        .map(|i| {
            let pos = i as f64 * ratio;
            let j = pos as usize;
            let frac = (pos - j as f64) as f32;
            let a = input[j];
            let b = *input.get(j + 1).unwrap_or(&a);
            a + (b - a) * frac
        })
        .collect()
}

/// Typische Whisper-„Halluzinationen“ bei Stille oder Rauschen (Untertitel-Abspann aus den Trainingsdaten).
#[cfg_attr(not(feature = "voice"), allow(dead_code))]
fn is_hallucination(s: &str) -> bool {
    let l = s.to_lowercase();
    ["untertitel", "vielen dank fürs zuschauen", "subtitles by", "thanks for watching", "amara.org"]
        .iter()
        .any(|p| l.contains(p))
}

#[cfg(feature = "voice")]
mod imp {
    use super::MAX_SECS;
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{FromSample, Sample, SampleFormat, SizedSample};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::Duration;

    struct Recording {
        stop: Arc<AtomicBool>,
        handle: std::thread::JoinHandle<Result<(Vec<f32>, u32), String>>,
    }

    static REC: Mutex<Option<Recording>> = Mutex::new(None);
    static LEVEL: AtomicU32 = AtomicU32::new(0);
    /// Laufende Aufnahme für den VAD: Puffer und Abtastrate
    static LIVE: Mutex<Option<(Arc<Mutex<Vec<f32>>>, u32)>> = Mutex::new(None);
    /// Geladenes VAD-Modell, nur während einer Aufnahme (wird mit `stop` freigegeben)
    static VAD: Mutex<Option<whisper_rs::WhisperVadContext>> = Mutex::new(None);
    /// Nur eine Erkennung zur Zeit (jede belegt das ganze Modell im Speicher).
    static BUSY: Mutex<()> = Mutex::new(());

    pub fn is_recording() -> bool {
        REC.lock().unwrap().is_some()
    }

    pub fn level() -> f32 {
        f32::from_bits(LEVEL.load(Ordering::Relaxed))
    }

    pub fn start() -> Result<(), String> {
        let mut slot = REC.lock().unwrap();
        if slot.is_some() {
            return Ok(());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let s = stop.clone();
        let handle = std::thread::Builder::new()
            .name("spracheingabe".into())
            .spawn(move || record(s, tx))
            .map_err(|e| e.to_string())?;
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => {
                *slot = Some(Recording { stop, handle });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                stop.store(true, Ordering::Relaxed);
                Err("Das Mikrofon reagiert nicht.".into())
            }
        }
    }

    pub fn stop() -> Result<(Vec<f32>, u32), String> {
        *LIVE.lock().unwrap() = None;
        *VAD.lock().unwrap() = None;
        let rec = REC.lock().unwrap().take().ok_or("Es läuft keine Aufnahme.")?;
        rec.stop.store(true, Ordering::Relaxed);
        rec.handle.join().map_err(|_| "Aufnahme abgestürzt.".to_string())?
    }

    fn record(stop: Arc<AtomicBool>, ready: mpsc::Sender<Result<(), String>>) -> Result<(Vec<f32>, u32), String> {
        let fail = |e: String| {
            let _ = ready.send(Err(e.clone()));
            Err(e)
        };
        let host = cpal::default_host();
        let Some(device) = host.default_input_device() else {
            return fail(
                "Kein Mikrofon gefunden. Am Remotedesktop: in der Verbindung die Audioaufnahme vom eigenen Rechner \
                 erlauben."
                    .into(),
            );
        };
        let config = match device.default_input_config() {
            Ok(c) => c,
            Err(e) => return fail(format!("Mikrofon nicht nutzbar: {e}")),
        };
        let channels = (config.channels() as usize).max(1);
        let rate = config.sample_rate();
        let max = rate as usize * MAX_SECS;
        let buf = Arc::new(Mutex::new(Vec::<f32>::with_capacity(rate as usize * 20)));
        let format = config.sample_format();
        let cfg: cpal::StreamConfig = config.into();
        let stream = match format {
            SampleFormat::F32 => build::<f32>(&device, cfg, channels, buf.clone(), max),
            SampleFormat::I16 => build::<i16>(&device, cfg, channels, buf.clone(), max),
            SampleFormat::U16 => build::<u16>(&device, cfg, channels, buf.clone(), max),
            SampleFormat::I32 => build::<i32>(&device, cfg, channels, buf.clone(), max),
            SampleFormat::I8 => build::<i8>(&device, cfg, channels, buf.clone(), max),
            SampleFormat::U8 => build::<u8>(&device, cfg, channels, buf.clone(), max),
            f => Err(format!("Nicht unterstütztes Tonformat des Mikrofons ({f}).")),
        };
        let stream = match stream {
            Ok(s) => s,
            Err(e) => return fail(e),
        };
        if let Err(e) = stream.play() {
            return fail(format!("Aufnahme nicht startbar: {e}"));
        }
        *LIVE.lock().unwrap() = Some((buf.clone(), rate));
        let _ = ready.send(Ok(()));
        while !stop.load(Ordering::Relaxed) && buf.lock().unwrap().len() < max {
            std::thread::sleep(Duration::from_millis(40));
        }
        drop(stream);
        *LIVE.lock().unwrap() = None;
        LEVEL.store(0, Ordering::Relaxed);
        let samples = std::mem::take(&mut *buf.lock().unwrap());
        Ok((samples, rate))
    }

    fn build<T>(
        device: &cpal::Device,
        cfg: cpal::StreamConfig,
        channels: usize,
        buf: Arc<Mutex<Vec<f32>>>,
        max: usize,
    ) -> Result<cpal::Stream, String>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        device
            .build_input_stream(
                cfg,
                move |data: &[T], _: &cpal::InputCallbackInfo| {
                    let mut b = buf.lock().unwrap();
                    let (mut sum, mut n) = (0f32, 0usize);
                    for frame in data.chunks(channels) {
                        let v = frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / frame.len() as f32;
                        sum += v * v;
                        n += 1;
                        if b.len() < max {
                            b.push(v);
                        }
                    }
                    if n > 0 {
                        LEVEL.store((sum / n as f32).sqrt().to_bits(), Ordering::Relaxed);
                    }
                },
                |e| eprintln!("Spracheingabe: {e}"),
                None,
            )
            .map_err(|e| format!("Mikrofon nicht nutzbar: {e}"))
    }

    // ---------- Hintergrund-Zuhörer (Rufname, Stufe 4) ----------

    struct Listener {
        stop: Arc<AtomicBool>,
        handle: std::thread::JoinHandle<()>,
    }
    static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

    /// Längstes Sprachstück und Vorlauf vor dem Sprachbeginn
    const SEG_MAX_S: usize = 15;
    const PREROLL_MS: usize = 500;
    /// Sprachstück endet nach so viel Stille
    const SEG_END_MS: u128 = 800;

    pub fn listener_running() -> bool {
        LISTENER.lock().unwrap().is_some()
    }

    pub fn listener_stop() {
        let l = LISTENER.lock().unwrap().take();
        if let Some(l) = l {
            l.stop.store(true, Ordering::Relaxed);
            let _ = l.handle.join();
        }
    }

    pub fn listener_start(
        vad: std::path::PathBuf,
        whisper: std::path::PathBuf,
        lang: &'static str,
        paused: fn() -> bool,
        on_text: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String> {
        let mut slot = LISTENER.lock().unwrap();
        if slot.is_some() {
            return Ok(());
        }
        let ctx = vad_context(&vad)?; // Fehler gleich melden
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let s = stop.clone();
        let handle = std::thread::Builder::new()
            .name("rufname".into())
            .spawn(move || listen(s, tx, ctx, whisper, lang, paused, on_text))
            .map_err(|e| e.to_string())?;
        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok(())) => {
                *slot = Some(Listener { stop, handle });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                stop.store(true, Ordering::Relaxed);
                Err("Das Mikrofon reagiert nicht.".into())
            }
        }
    }

    fn listen(
        stop: Arc<AtomicBool>,
        ready: mpsc::Sender<Result<(), String>>,
        mut ctx: whisper_rs::WhisperVadContext,
        whisper: std::path::PathBuf,
        lang: &'static str,
        paused: fn() -> bool,
        on_text: Box<dyn Fn(String) + Send>,
    ) {
        let host = cpal::default_host();
        let Some(device) = host.default_input_device() else {
            let _ = ready.send(Err("Kein Mikrofon gefunden.".into()));
            return;
        };
        let config = match device.default_input_config() {
            Ok(c) => c,
            Err(e) => {
                let _ = ready.send(Err(format!("Mikrofon nicht nutzbar: {e}")));
                return;
            }
        };
        let channels = (config.channels() as usize).max(1);
        let rate = config.sample_rate();
        // Eingang des Mikrofons; der Thread holt ihn alle 100 ms ab (gedeckelt auf SEG_MAX_S)
        let max_in = rate as usize * SEG_MAX_S;
        let input = Arc::new(Mutex::new(Vec::<f32>::with_capacity(rate as usize)));
        let format = config.sample_format();
        let cfg: cpal::StreamConfig = config.into();
        let stream = match format {
            SampleFormat::F32 => build_quiet::<f32>(&device, cfg, channels, input.clone(), max_in),
            SampleFormat::I16 => build_quiet::<i16>(&device, cfg, channels, input.clone(), max_in),
            SampleFormat::U16 => build_quiet::<u16>(&device, cfg, channels, input.clone(), max_in),
            SampleFormat::I32 => build_quiet::<i32>(&device, cfg, channels, input.clone(), max_in),
            f => Err(format!("Nicht unterstütztes Tonformat des Mikrofons ({f}).")),
        };
        let stream = match stream.and_then(|s| s.play().map(|_| s).map_err(|e| e.to_string())) {
            Ok(s) => s,
            Err(e) => {
                let _ = ready.send(Err(e));
                return;
            }
        };
        let _ = ready.send(Ok(()));
        let mut seg = Segmenter::default();
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(100));
            let chunk = std::mem::take(&mut *input.lock().unwrap());
            if paused() {
                // Eigene Aufnahme oder Vorlesen: nichts sammeln (sonst hört er sich selbst)
                seg = Segmenter::default();
                continue;
            }
            if let Some(piece) = seg.push(&super::resample(&chunk, rate, 16_000), &mut ctx) {
                if let Ok(text) = transcribe(&whisper, piece, lang) {
                    let text = text.trim().to_string();
                    if !text.is_empty() && !stop.load(Ordering::Relaxed) {
                        on_text(text);
                    }
                }
                input.lock().unwrap().clear(); // während der Erkennung Aufgelaufenes nicht nachträglich auswerten
            }
        }
        drop(stream);
    }

    /// Schneidet aus fortlaufendem 16-kHz-Ton Sprachstücke aus: Beginn, sobald der VAD Sprache meldet (mit
    /// `PREROLL_MS` Vorlauf), Ende nach `SEG_END_MS` ohne Sprache oder bei `SEG_MAX_S`. Die Zeit zählt in
    /// Tonproben, nicht nach der Uhr – so verhält es sich beim Test mit einer Datei wie mit dem Mikrofon.
    #[derive(Default)]
    pub struct Segmenter {
        audio: Vec<f32>,
        in_speech: bool,
        /// Tonproben seit der letzten Sprache
        quiet: usize,
    }

    impl Segmenter {
        pub fn push(&mut self, chunk16k: &[f32], ctx: &mut whisper_rs::WhisperVadContext) -> Option<Vec<f32>> {
            self.audio.extend_from_slice(chunk16k);
            let window = &self.audio[self.audio.len().saturating_sub(16_000)..];
            if window.len() < 4_000 {
                return None;
            }
            if speech_in(ctx, window).unwrap_or(false) {
                self.in_speech = true;
                self.quiet = 0;
            } else {
                self.quiet += chunk16k.len();
            }
            let full = self.audio.len() >= 16_000 * SEG_MAX_S;
            if self.in_speech && (full || self.quiet as u128 * 1000 / 16_000 > SEG_END_MS) {
                self.in_speech = false;
                self.quiet = 0;
                return Some(std::mem::take(&mut self.audio));
            }
            if !self.in_speech {
                // Nur den Vorlauf behalten
                let keep = 16 * PREROLL_MS;
                if self.audio.len() > keep {
                    self.audio.drain(..self.audio.len() - keep);
                }
            }
            None
        }
    }

    /// Wie `build`, aber ohne Pegelanzeige (die gehört der sichtbaren Aufnahme).
    fn build_quiet<T>(
        device: &cpal::Device,
        cfg: cpal::StreamConfig,
        channels: usize,
        buf: Arc<Mutex<Vec<f32>>>,
        max: usize,
    ) -> Result<cpal::Stream, String>
    where
        T: SizedSample,
        f32: FromSample<T>,
    {
        device
            .build_input_stream(
                cfg,
                move |data: &[T], _: &cpal::InputCallbackInfo| {
                    let mut b = buf.lock().unwrap();
                    for frame in data.chunks(channels) {
                        if b.len() < max {
                            b.push(frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / frame.len() as f32);
                        }
                    }
                },
                |e| eprintln!("Rufname: {e}"),
                None,
            )
            .map_err(|e| format!("Mikrofon nicht nutzbar: {e}"))
    }

    /// Sprache in der letzten Sekunde der laufenden Aufnahme? (VAD über die letzten ~0,4 s)
    pub fn speech(model: &std::path::Path) -> Option<bool> {
        let (buf, rate) = LIVE.lock().unwrap().clone()?;
        let tail: Vec<f32> = {
            let b = buf.lock().unwrap();
            b[b.len().saturating_sub(rate as usize)..].to_vec()
        };
        if tail.len() < rate as usize / 4 {
            return Some(false);
        }
        let audio = super::resample(&tail, rate, 16_000);
        let mut slot = VAD.lock().unwrap();
        if slot.is_none() {
            *slot = Some(vad_context(model).ok()?);
        }
        speech_in(slot.as_mut()?, &audio).ok()
    }

    pub fn vad_context(model: &std::path::Path) -> Result<whisper_rs::WhisperVadContext, String> {
        whisper_rs::install_logging_hooks();
        let mut p = whisper_rs::WhisperVadContextParams::new();
        p.set_n_threads(1);
        p.set_use_gpu(false);
        // Windows: Pfade mit Umlauten scheitern in whisper.cpp → None, dann gilt die Lautstärke
        whisper_rs::WhisperVadContext::new(model.to_str().ok_or("Ungültiger Pfad")?, p).map_err(|e| e.to_string())
    }

    /// 16-kHz-Ton: Wahrscheinlichkeit je 32 ms; Sprache, wenn eine der letzten 12 (≈ 0,4 s) über 0,5 liegt.
    pub fn speech_in(ctx: &mut whisper_rs::WhisperVadContext, audio16k: &[f32]) -> Result<bool, String> {
        ctx.detect_speech(audio16k).map_err(|e| e.to_string())?;
        let p = ctx.probabilities();
        Ok(p[p.len().saturating_sub(12)..].iter().any(|&x| x > 0.5))
    }

    pub fn transcribe(path: &std::path::Path, mut audio: Vec<f32>, lang: &'static str) -> Result<String, String> {
        use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
        let peak = audio.iter().fold(0f32, |m, v| m.max(v.abs()));
        if peak == 0.0 {
            return Err(if cfg!(target_os = "macos") {
                "Kein Ton vom Mikrofon. Darf AI-Cockpit das Mikrofon nutzen? (Systemeinstellungen → Datenschutz & \
                 Sicherheit → Mikrofon)"
                    .into()
            } else {
                "Kein Ton vom Mikrofon. Ist es stummgeschaltet oder (am Remotedesktop) nicht durchgereicht?".into()
            });
        }
        let rms = (audio.iter().map(|v| v * v).sum::<f32>() / audio.len().max(1) as f32).sqrt();
        if rms < 0.002 {
            return Ok(String::new()); // nur Stille
        }
        // Whisper braucht mindestens eine Sekunde
        if audio.len() < 17_600 {
            audio.resize(17_600, 0.0);
        }
        let _busy = BUSY.lock().unwrap();
        whisper_rs::install_logging_hooks();
        let path_s = path.to_str().ok_or("Ungültiger Pfad zum Sprachmodell.")?;
        // Windows: whisper.cpp öffnet Pfade in der ANSI-Codepage – mit Umlauten im Benutzernamen scheitert das.
        // Dann das Modell selbst lesen (kurzzeitig doppelter Speicher, nur für das Laden).
        let ctx = if cfg!(windows) && !path_s.is_ascii() {
            let bytes = std::fs::read(path).map_err(|e| format!("Sprachmodell nicht lesbar: {e}"))?;
            WhisperContext::new_from_buffer_with_params(&bytes, WhisperContextParameters::default())
        } else {
            WhisperContext::new_with_params(path_s, WhisperContextParameters::default())
        }
        .map_err(|e| format!("Sprachmodell nicht ladbar: {e}"))?;
        let mut state = ctx.create_state().map_err(|e| e.to_string())?;
        let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
        p.set_n_threads(threads as i32);
        p.set_language(Some(lang));
        p.set_print_special(false);
        p.set_print_progress(false);
        p.set_print_realtime(false);
        p.set_print_timestamps(false);
        p.set_no_context(true);
        p.set_suppress_nst(true);
        if lang == "de" {
            // Vorbild für Zeichensetzung und Fachbegriffe
            p.set_initial_prompt("Hallo Claude, bitte prüfe den Code, schreib einen Test und mach danach einen Commit.");
        }
        state.full(p, &audio).map_err(|e| format!("Erkennung fehlgeschlagen: {e}"))?;
        let mut out = String::new();
        for seg in state.as_iter() {
            if seg.no_speech_probability() > 0.6 {
                continue;
            }
            let t = seg.to_str_lossy().map_err(|e| e.to_string())?;
            let t = t.trim();
            if t.is_empty() || super::is_hallucination(t) {
                continue;
            }
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(t);
        }
        Ok(out)
    }
}

/// Ohne Feature `voice`: dieselben Funktionen, die nur melden, dass die Spracheingabe fehlt.
#[cfg(not(feature = "voice"))]
mod imp {
    const MISSING: &str = "Die Spracheingabe ist in diese Version nicht eingebaut (beim Bauen fehlte cmake).";
    pub fn speech(_: &std::path::Path) -> Option<bool> {
        None
    }
    pub fn listener_start(
        _: std::path::PathBuf,
        _: std::path::PathBuf,
        _: &'static str,
        _: fn() -> bool,
        _: Box<dyn Fn(String) + Send>,
    ) -> Result<(), String> {
        Err(MISSING.into())
    }
    pub fn listener_stop() {}
    pub fn listener_running() -> bool {
        false
    }
    pub fn is_recording() -> bool {
        false
    }
    pub fn level() -> f32 {
        0.0
    }
    pub fn start() -> Result<(), String> {
        Err(MISSING.into())
    }
    pub fn stop() -> Result<(Vec<f32>, u32), String> {
        Err(MISSING.into())
    }
    pub fn transcribe(_: &std::path::Path, _: Vec<f32>, _: &'static str) -> Result<String, String> {
        Err(MISSING.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn umrechnen_und_pruefen() {
        let x: Vec<f32> = (0..48_000).map(|i| i as f32 / 48_000.0).collect();
        let y = resample(&x, 48_000, 16_000);
        assert_eq!(y.len(), 16_000);
        assert!((y[8_000] - 0.5).abs() < 1e-3);
        assert_eq!(resample(&x, 16_000, 16_000).len(), 48_000);
        assert_eq!(clean_language("de"), "de");
        assert_eq!(clean_language("de; rm"), "auto");
        assert!(is_hallucination("Untertitel im Auftrag des ZDF, 2021"));
        assert!(!is_hallucination("Bitte prüfe den Login."));
        assert!(model("small").is_ok() && model("../x").is_err());
    }

    /// Echte Erkennung: `AIC_WHISPER_MODEL=<ggml-….bin> AIC_WAV=<16 kHz mono PCM16> cargo test --features voice
    /// whisper_echt -- --ignored --nocapture`
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn whisper_echt() {
        let model = std::env::var("AIC_WHISPER_MODEL").unwrap();
        let wav = std::fs::read(std::env::var("AIC_WAV").unwrap()).unwrap();
        // „data“-Block der WAV-Datei suchen
        let pos = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let audio: Vec<f32> = wav[pos..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        let t0 = std::time::Instant::now();
        let text = imp::transcribe(std::path::Path::new(&model), audio, "de").unwrap();
        println!("{:.1}s: {text}", t0.elapsed().as_secs_f32());
        assert!(text.to_lowercase().contains("login"), "{text}");
    }

    /// Echter Rufname-Ablauf ohne Mikrofon: Datei in 100-ms-Häppchen durch Segmenter → Whisper → `on_text`.
    /// `AIC_VAD_MODEL=… AIC_WHISPER_MODEL=… AIC_WAV=<16 kHz mono PCM16> cargo test --features voice
    /// rufname_echt -- --ignored --nocapture` – gibt die erkannten Stücke aus.
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn rufname_echt() {
        let mut ctx = imp::vad_context(std::path::Path::new(&std::env::var("AIC_VAD_MODEL").unwrap())).unwrap();
        let whisper = std::env::var("AIC_WHISPER_MODEL").unwrap();
        let wav = std::fs::read(std::env::var("AIC_WAV").unwrap()).unwrap();
        let pos = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let mut audio: Vec<f32> = wav[pos..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        audio.extend(vec![0.0; 32_000]); // Stille am Ende
        let mut seg = imp::Segmenter::default();
        for chunk in audio.chunks(1600) {
            if let Some(piece) = seg.push(chunk, &mut ctx) {
                let secs = piece.len() as f32 / 16_000.0;
                let text = imp::transcribe(std::path::Path::new(&whisper), piece, "de").unwrap();
                println!("STÜCK {secs:.1} s: {text}");
            }
        }
    }

    /// Echter VAD: `AIC_VAD_MODEL=<ggml-silero-….bin> AIC_WAV=<16 kHz mono PCM16, gesprochen> cargo test --features
    /// voice vad_echt -- --ignored --nocapture` – Sprache ja; Stille, Rauschen und Klicken (wie Tippen) nein.
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn vad_echt() {
        let mut ctx = imp::vad_context(std::path::Path::new(&std::env::var("AIC_VAD_MODEL").unwrap())).unwrap();
        let wav = std::fs::read(std::env::var("AIC_WAV").unwrap()).unwrap();
        let pos = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let speech: Vec<f32> = wav[pos..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        // Eine Sekunde aus der Mitte des Satzes
        let mid = speech.len() / 2;
        assert!(imp::speech_in(&mut ctx, &speech[mid - 8000..mid + 8000]).unwrap(), "Sprache nicht erkannt");
        assert!(!imp::speech_in(&mut ctx, &vec![0.0; 16_000]).unwrap(), "Stille als Sprache");
        // Rauschen (einfacher Zufallsgenerator) und Klicken alle 120 ms
        let mut x: u32 = 12345;
        let noise: Vec<f32> = (0..16_000)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((x >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.2
            })
            .collect();
        assert!(!imp::speech_in(&mut ctx, &noise).unwrap(), "Rauschen als Sprache");
        let clicks: Vec<f32> = (0..16_000).map(|i| if i % 1920 < 40 { 0.6 * if i % 2 == 0 { 1.0 } else { -1.0 } } else { 0.0 }).collect();
        assert!(!imp::speech_in(&mut ctx, &clicks).unwrap(), "Klicken als Sprache");
    }
}
