//! Spracheingabe: Mikrofon aufnehmen und offline mit Whisper (whisper.cpp) in Text umwandeln.
//!
//! - Aufnahme (`cpal`) in einem eigenen Thread vom Standard-Eingabegerät. Am Remotedesktop ist das das
//!   durchgereichte Mikrofon des eigenen Rechners. Mono, höchstens `MAX_SECS` Sekunden.
//! - Erkennung erst nach dem Stopp. Das Modell lädt schon während der Aufnahme (`preload`), damit danach keine
//!   Wartezeit entsteht, und wird gleich nach der Erkennung bzw. beim Verwerfen freigegeben – der Speicher
//!   (je nach Modell 0,3–1 GB) ist nur währenddessen belegt.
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

/// Fenster, das die laufende Aufnahme gestartet hat
static OWNER: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

/// Aufnahme starten (Standard-Mikrofon). `model_id`: Modell, mit dem danach erkannt wird – lädt schon jetzt.
#[tauri::command]
pub fn voice_start(window: tauri::Window, model_id: Option<String>) -> Result<(), String> {
    imp::start()?;
    *OWNER.lock().unwrap() = window.label().to_string();
    let path = model_id.and_then(|id| model_path(window.app_handle(), model(&id).ok()?).ok());
    if let Some(path) = path.filter(|p| p.is_file()) {
        std::thread::spawn(move || imp::preload(&path));
    }
    Ok(())
}

/// Fenster geschlossen (auch über den Knopf in der Titelleiste, dann räumt die Seite nicht mehr selbst auf):
/// seine Aufnahme verwerfen. Sonst bliebe das Mikrofon an und der Rufname-Zuhörer dauerhaft pausiert.
pub fn window_closed(label: &str) {
    if *OWNER.lock().unwrap() == label && imp::is_recording() {
        std::thread::spawn(discard);
    }
}

/// Beim Beenden der App: Zuhörer anhalten und das gehaltene Modell freigeben.
pub fn shutdown() {
    imp::shutdown()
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
/// Fehlt das gewählte Whisper-Modell, gilt ein anderes schon geladenes.
pub fn listener_models(app: &AppHandle, model_id: &str) -> Result<(PathBuf, PathBuf), String> {
    let vad = model_path(app, &VAD_MODEL)?;
    let whisper = model(model_id)
        .into_iter()
        .chain(MODELS)
        .filter_map(|m| model_path(app, m).ok())
        .find(|p| p.is_file())
        .ok_or("Das Sprachmodell fehlt – bitte einmal die Spracheingabe benutzen oder es in den Einstellungen laden.")?;
    if !vad.is_file() {
        return Err("Das Erkennungsmodell (VAD) fehlt.".into());
    }
    Ok((vad, whisper))
}

/// Was der Hintergrund-Zuhörer braucht und wem er Bescheid gibt.
#[cfg_attr(not(feature = "voice"), allow(dead_code))]
pub struct ListenerConfig {
    pub vad: PathBuf,
    pub whisper: PathBuf,
    pub language: String,
    /// Vorbild für die Erkennung (enthält den Rufname und die Namen der Projekte, damit Whisper sie richtig
    /// schreibt); je Sprachstück neu gefragt
    pub prompt: Box<dyn Fn() -> String + Send>,
    /// Eigene Aufnahme oder Vorlesen: nichts sammeln
    pub paused: fn() -> bool,
    /// Erkannter Text eines Sprachstücks (leer: nichts verstanden); `true`: es wird gerade weitergesprochen
    pub on_text: Box<dyn Fn(String, bool) + Send>,
    /// Zwischenprobe: Text des Satzanfangs, während noch gesprochen wird. `true` = Rufname gehört, keine weitere
    /// Probe in diesem Stück. Danach folgt immer `on_text` mit dem ganzen Stück (außer es wird pausiert).
    pub on_peek: Box<dyn Fn(String) -> bool + Send>,
    /// Zustand des Mikrofons geändert: `None` = hört, sonst der Grund, warum nicht
    pub on_state: Box<dyn Fn(Option<String>) + Send>,
}

/// Hintergrund-Zuhörer starten: nimmt dauerhaft auf, schneidet per VAD Sprachstücke aus (≤ 15 s) und gibt
/// deren Text weiter. Fällt das Mikrofon aus oder wechselt es, verbindet er sich von selbst neu.
pub fn listener_start(config: ListenerConfig) -> Result<(), String> {
    imp::listener_start(config)
}

pub fn listener_stop() {
    imp::listener_stop()
}

pub fn listener_running() -> bool {
    imp::listener_running()
}

/// Hat der Zuhörer in den letzten `within` Sprache gehört (jemand redet gerade)?
pub fn heard_speech(within: std::time::Duration) -> bool {
    imp::heard_speech(within)
}

/// Läuft gerade eine Aufnahme (Spracheingabe/Assistent)?
pub fn recording() -> bool {
    imp::is_recording()
}

/// Aufnahme verwerfen.
#[tauri::command]
pub fn voice_cancel() {
    let _ = imp::stop();
    std::thread::spawn(imp::release); // wartet ggf., bis das Modell fertig geladen ist
}

fn discard() {
    let _ = imp::stop();
    imp::release();
}

/// Aufnahme beenden und erkennen. `language`: „de“, „en“ … oder „auto“.
#[tauri::command]
pub async fn voice_stop(app: AppHandle, model_id: String, language: String) -> Result<String, String> {
    let m = model(&model_id)?;
    let path = model_path(&app, m)?;
    let stopped = imp::stop();
    if stopped.is_err() || !path.is_file() {
        std::thread::spawn(imp::release);
    }
    let (samples, rate) = stopped?;
    if !path.is_file() {
        return Err("Das Sprachmodell fehlt – bitte in den Einstellungen herunterladen.".into());
    }
    let lang = clean_language(&language);
    // Vorbild für Zeichensetzung, Fachbegriffe und Namen
    let names = crate::assistant::vocabulary(&app);
    let prompt = match lang {
        "de" => format!("{names} Hallo Claude, bitte prüfe den Code, schreib einen Test und mach danach einen Commit."),
        _ => names,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let audio = resample(&samples, rate, 16_000);
        drop(samples);
        let text = imp::transcribe(&path, audio, lang, Some(&prompt));
        imp::release(); // auch wenn nichts zu erkennen war
        text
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

/// Umrechnung der Abtastrate (z. B. 48 kHz → 16 kHz) am Stück, siehe `Resampler`.
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    let mut r = Resampler::new(from, to);
    let mut out = r.push(input);
    out.extend(r.finish());
    out
}

/// Umrechnung der Abtastrate mit Tiefpass (gefenstertes Sinc). Ohne Filter klappen Töne über der halben Zielrate
/// (s, sch, f, Rauschen) als Störgeräusch in die Sprache zurück, und Whisper versteht schlechter.
/// Fortlaufend: Häppchen ergeben dasselbe wie der ganze Ton am Stück.
struct Resampler {
    /// Eingangsproben je Ausgangsprobe; 1.0 = nichts zu tun
    step: f64,
    /// Halbe Filterlänge in Eingangsproben
    half: f64,
    /// Rechte Hälfte des Filters, `KERNEL_RES` Stützstellen je Eingangsprobe
    kernel: Vec<f32>,
    buf: Vec<f32>,
    /// Lage der nächsten Ausgangsprobe in `buf`
    pos: f64,
}
const KERNEL_RES: f64 = 64.0;

impl Resampler {
    fn new(from: u32, to: u32) -> Self {
        let step = if from == 0 || to == 0 { 1.0 } else { from as f64 / to as f64 };
        let cutoff = 0.94 / step.max(1.0); // Anteil der halben Eingangsrate
        let half = 16.0 * step.max(1.0);
        let kernel = (0..=(half * KERNEL_RES) as usize)
            .map(|i| {
                let x = i as f64 / KERNEL_RES;
                let a = std::f64::consts::PI * x * cutoff;
                let sinc = if a == 0.0 { 1.0 } else { a.sin() / a };
                (sinc * (0.5 + 0.5 * (std::f64::consts::PI * x / half).cos())) as f32
            })
            .collect();
        Self { step, half, kernel, buf: vec![], pos: 0.0 }
    }

    fn push(&mut self, input: &[f32]) -> Vec<f32> {
        if self.step == 1.0 {
            return input.to_vec();
        }
        self.buf.extend_from_slice(input);
        self.run(self.buf.len() as f64 - self.half)
    }

    /// Rest ausgeben, für den keine weiteren Proben mehr kommen.
    fn finish(&mut self) -> Vec<f32> {
        let end = self.buf.len() as f64;
        self.run(end)
    }

    fn run(&mut self, end: f64) -> Vec<f32> {
        let mut out = Vec::with_capacity(((end - self.pos).max(0.0) / self.step) as usize + 1);
        while self.pos < end {
            let first = (self.pos - self.half).ceil().max(0.0) as usize;
            let last = ((self.pos + self.half) as usize).min(self.buf.len() - 1);
            let (mut sum, mut weight) = (0f32, 0f32);
            for (i, v) in self.buf[first..=last].iter().enumerate() {
                let d = ((first + i) as f64 - self.pos).abs();
                let k = self.kernel.get((d * KERNEL_RES + 0.5) as usize).copied().unwrap_or(0.0);
                sum += v * k;
                weight += k;
            }
            out.push(if weight.abs() > 1e-6 { sum / weight } else { 0.0 });
            self.pos += self.step;
        }
        // Verbrauchte Proben weg, damit der Puffer nicht wächst
        let done = ((self.pos - self.half).floor().max(0.0) as usize).min(self.buf.len());
        self.buf.drain(..done);
        self.pos -= done as f64;
        out
    }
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
    use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
    use std::collections::VecDeque;
    use std::sync::{mpsc, Arc, Condvar, Mutex};
    use std::time::{Duration, Instant};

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
    /// Geladenes Whisper-Modell. Die Sperre sorgt zugleich dafür, dass nur eine Erkennung zur Zeit läuft und nie
    /// zwei Modelle im Speicher liegen. Gehalten wird es nur, solange `KEEP_MODEL` gilt (Rufname-Zuhörer).
    static MODEL: Mutex<Option<(std::path::PathBuf, whisper_rs::WhisperContext)>> = Mutex::new(None);
    static KEEP_MODEL: AtomicBool = AtomicBool::new(false);
    /// App wird beendet: kein Modell mehr laden
    static EXITING: AtomicBool = AtomicBool::new(false);

    /// Läuft eine Aufnahme? (Eine an `MAX_SECS` von selbst beendete zählt nicht mehr.)
    pub fn is_recording() -> bool {
        REC.lock().unwrap().as_ref().is_some_and(|r| !r.handle.is_finished())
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
        if !stop.load(Ordering::Relaxed) {
            // Von selbst zu Ende (`MAX_SECS`), vielleicht ist niemand mehr da: vorab geladenes Modell nicht behalten
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(5));
                release();
            });
        }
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
    /// Zuletzt Sprache gehört (Ansagen warten so lange)
    static LAST_SPEECH: Mutex<Option<Instant>> = Mutex::new(None);

    pub fn heard_speech(within: Duration) -> bool {
        LAST_SPEECH.lock().unwrap().is_some_and(|t| t.elapsed() < within)
    }

    /// Längstes Sprachstück und Vorlauf vor dem Sprachbeginn
    const SEG_MAX_S: usize = 15;
    const PREROLL_MS: usize = 800;
    /// Sprachstück endet nach so viel Stille (kürzer schneidet Sätze an Denkpausen ab; der Rest hätte dann keinen
    /// Rufname und ginge verloren). Gezählt ab dem Nachlauf des VAD (~0,4 s), wirklich still ist es also ~1,3 s.
    const SEG_END_MS: usize = 900;
    /// Nach so viel Stille den Satz schon einmal erkennen, während noch gewartet wird, ob er weitergeht. Meist geht er
    /// nicht weiter, dann ist der Text am Ende des Stücks schon da.
    const EARLY_MS: usize = 200;
    /// Höchstens so oft je Stück (Rechenlast bei vielen Pausen)
    const EARLY_MAX: usize = 4;
    /// Zwischenproben so lange nach Sprachbeginn: Fällt der Rufname, sieht man das schon beim Sprechen. Nur drei je
    /// Stück, weil jede so viel rechnet wie eine ganze Erkennung.
    const PEEK_MS: [usize; 3] = [900, 1800, 3000];
    /// Dauerte die letzte Erkennung länger (Intel-Mac, Windows), gibt es keine Proben: Sie hielten die Antwort auf.
    const PEEK_MAX_COST: Duration = Duration::from_millis(1500);
    /// Höchstens so viele Sprachstücke warten auf die Erkennung (das älteste fällt weg)
    const MAX_QUEUE: usize = 2;
    /// So lange nach dem letzten Sprachstück bleibt das Whisper-Modell geladen
    const KEEP_MODEL_S: u64 = 60;
    /// Mikrofon: Prüfabstand, längste Zeit ganz ohne Daten, Hinweis bzw. Neuaufbau bei reiner Stille (nur Nullen)
    const MIC_CHECK: Duration = Duration::from_secs(3);
    const MIC_DEAD: Duration = Duration::from_secs(5);
    const MIC_MUTE_HINT: Duration = Duration::from_secs(10);
    const MIC_MUTE_REOPEN: Duration = Duration::from_secs(60);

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

    #[cfg(test)]
    pub fn keep_model() {
        KEEP_MODEL.store(true, Ordering::Relaxed);
    }

    /// Öffnet das Mikrofon, bis zwei Prüfungen vorbei sind: (Tonproben, muss neu geöffnet werden?)
    #[cfg(test)]
    pub fn mic_check() -> (usize, bool) {
        let mut m = open_mic().unwrap();
        std::thread::sleep(Duration::from_secs(4));
        let n = m.input.lock().unwrap().len();
        m.last_data = Instant::now();
        (n, m.stale())
    }

    /// Test ohne Mikrofon: Stücke kommen, während noch erkannt wird; liefert Text und „es geht weiter“.
    #[cfg(test)]
    pub fn recognize_all(whisper: &std::path::Path, pieces: Vec<Vec<f32>>, prompt: &str) -> Vec<(String, bool)> {
        let (q, n) = (Queue::default(), pieces.len());
        let out = Mutex::new(vec![]);
        std::thread::scope(|s| {
            s.spawn(|| {
                recognize(&q, whisper, "de", &|| prompt.to_string(), &|_| false, &|t, more| {
                    let mut o = out.lock().unwrap();
                    o.push((t, more));
                    if o.len() == n {
                        q.update(|s| s.stop = true);
                    }
                })
            });
            for p in pieces {
                q.update(|s| s.pieces.push_back((p, None)));
                std::thread::sleep(Duration::from_millis(200));
            }
        });
        out.into_inner().unwrap()
    }

    /// Test ohne Mikrofon: erst Vorab-Erkennung, dann das fertige Stück; liefert den Text und die Wartezeit ab dem
    /// fertigen Stück. `same`: danach kam nur Stille (Vorab-Text gilt).
    #[cfg(test)]
    pub fn recognize_early(whisper: &std::path::Path, piece: Vec<f32>, same: bool) -> (String, Duration) {
        let q = Queue::default();
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        std::thread::scope(|s| {
            s.spawn(|| {
                let done = |t, _| tx.lock().unwrap().send(t).unwrap();
                recognize(&q, whisper, "de", &String::new, &|_| false, &done)
            });
            q.update(|s| s.early = Some((piece.clone(), 7)));
            std::thread::sleep(Duration::from_secs(5));
            let begin = Instant::now();
            q.update(|s| s.pieces.push_back((piece, same.then_some(7))));
            let text = rx.recv_timeout(Duration::from_secs(20));
            q.update(|s| s.stop = true);
            (text.unwrap(), begin.elapsed())
        })
    }

    /// Ohne `join`: Der Zuhörer meldet seinen Zustand an die Menüleiste und braucht dafür den Haupt-Thread, der
    /// hier gerade wartet.
    pub fn shutdown() {
        EXITING.store(true, Ordering::Relaxed);
        if let Some(l) = LISTENER.lock().unwrap().as_ref() {
            l.stop.store(true, Ordering::Relaxed);
        }
        for _ in 0..30 {
            if let Ok(mut m) = MODEL.try_lock() {
                *m = None;
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn listener_start(config: super::ListenerConfig) -> Result<(), String> {
        let mut slot = LISTENER.lock().unwrap();
        if slot.is_some() {
            return Ok(());
        }
        let ctx = vad_context(&config.vad)?; // Fehler gleich melden
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let handle = std::thread::Builder::new()
            .name("rufname".into())
            .spawn(move || listen(s, ctx, config))
            .map_err(|e| e.to_string())?;
        *slot = Some(Listener { stop, handle });
        Ok(())
    }

    /// Offenes Mikrofon des Zuhörers
    struct Mic {
        _stream: cpal::Stream,
        input: Arc<Mutex<Vec<f32>>>,
        rate: u32,
        /// Vom System gemeldet: Gerät weg oder Stream ungültig
        lost: Arc<AtomicBool>,
        id: Option<cpal::DeviceId>,
        /// Zuletzt überhaupt Daten bzw. zuletzt echten Ton (nicht nur Nullen) bekommen
        last_data: Instant,
        last_sound: Instant,
        had_sound: bool,
    }

    fn open_mic() -> Result<Mic, String> {
        let device = cpal::default_host().default_input_device().ok_or("Kein Mikrofon gefunden.")?;
        let config = device.default_input_config().map_err(|e| format!("Mikrofon nicht nutzbar: {e}"))?;
        let channels = (config.channels() as usize).max(1);
        let rate = config.sample_rate();
        // Eingang des Mikrofons; der Thread holt ihn alle 100 ms ab (gedeckelt auf SEG_MAX_S)
        let max_in = rate as usize * SEG_MAX_S;
        let input = Arc::new(Mutex::new(Vec::<f32>::with_capacity(rate as usize)));
        let lost = Arc::new(AtomicBool::new(false));
        let format = config.sample_format();
        let cfg: cpal::StreamConfig = config.into();
        let (i, l) = (input.clone(), lost.clone());
        let stream = match format {
            SampleFormat::F32 => build_quiet::<f32>(&device, cfg, channels, i, max_in, l),
            SampleFormat::I16 => build_quiet::<i16>(&device, cfg, channels, i, max_in, l),
            SampleFormat::U16 => build_quiet::<u16>(&device, cfg, channels, i, max_in, l),
            SampleFormat::I32 => build_quiet::<i32>(&device, cfg, channels, i, max_in, l),
            f => Err(format!("Nicht unterstütztes Tonformat des Mikrofons ({f}).")),
        }?;
        stream.play().map_err(|e| format!("Mikrofon nicht nutzbar: {e}"))?;
        let now = Instant::now();
        Ok(Mic { _stream: stream, input, rate, lost, id: device.id().ok(), last_data: now, last_sound: now, had_sound: false })
    }

    impl Mic {
        /// Muss neu geöffnet werden: weg, liefert nichts mehr (z. B. nach dem Ruhezustand), lange nur Nullen
        /// (z. B. Deckel zu) oder im System ist inzwischen ein anderes Mikrofon eingestellt.
        fn stale(&self) -> bool {
            self.lost.load(Ordering::Relaxed)
                || self.last_data.elapsed() > MIC_DEAD
                || self.last_sound.elapsed() > MIC_MUTE_REOPEN
                || cpal::default_host()
                    .default_input_device()
                    .and_then(|d| d.id().ok())
                    .is_some_and(|now| self.id.as_ref().is_some_and(|id| *id != now))
        }
    }

    /// Sprachstücke auf dem Weg vom Zuhörer zur Erkennung. Eigener Thread, damit während der Erkennung weiter
    /// zugehört wird.
    #[derive(Default)]
    struct Queue {
        state: Mutex<QueueState>,
        ready: Condvar,
        /// Es wird gerade gesprochen (Sprachstück noch offen)
        talking: AtomicBool,
        /// Im offenen Sprachstück fiel der Rufname schon: keine weiteren Zwischenproben
        called: AtomicBool,
    }
    #[derive(Default)]
    struct QueueState {
        /// Fertige Stücke, mit der Kennung ihrer Vorab-Erkennung (falls danach nichts mehr gesagt wurde)
        pieces: VecDeque<(Vec<f32>, Option<u64>)>,
        /// Vorab-Erkennung in der Sprechpause (nur die neueste)
        early: Option<(Vec<f32>, u64)>,
        /// Zwischenprobe des offenen Stücks (nur die neueste); ganze Stücke gehen vor
        peek: Option<Vec<f32>>,
        /// Sprache hat begonnen: Modell schon laden, während noch gesprochen wird
        warm: bool,
        stop: bool,
    }

    impl Queue {
        fn update(&self, f: impl FnOnce(&mut QueueState)) {
            f(&mut self.state.lock().unwrap());
            self.ready.notify_one();
        }
    }

    fn recognize(
        q: &Queue,
        whisper: &std::path::Path,
        lang: &'static str,
        prompt: &dyn Fn() -> String,
        on_peek: &dyn Fn(String) -> bool,
        on_text: &dyn Fn(String, bool),
    ) {
        // Bis zur ersten Messung: Nur Apple Silicon (GPU) gilt als schnell genug für Zwischenproben
        let mut fast = cfg!(all(target_os = "macos", target_arch = "aarch64"));
        // Letzte Vorab-Erkennung: Kennung und Text
        let mut known: Option<(u64, String)> = None;
        loop {
            let (stop, piece, early, peek) = {
                let idle = |s: &mut QueueState| {
                    !s.stop && !s.warm && s.pieces.is_empty() && s.early.is_none() && s.peek.is_none()
                };
                let (mut s, timeout) =
                    q.ready.wait_timeout_while(q.state.lock().unwrap(), Duration::from_secs(KEEP_MODEL_S), idle).unwrap();
                if timeout.timed_out() {
                    drop(s);
                    *MODEL.lock().unwrap() = None; // länger still: Speicher freigeben
                    continue;
                }
                s.warm = false;
                let piece = s.pieces.pop_front();
                let early = if piece.is_none() { s.early.take() } else { None };
                let peek = if piece.is_none() && early.is_none() { s.peek.take() } else { None };
                (s.stop, piece, early, peek)
            };
            if stop {
                return;
            }
            let is_peek = piece.is_none();
            let early_id = early.as_ref().map(|(_, id)| *id);
            let piece_id = piece.as_ref().and_then(|(_, id)| *id);
            let Some(mut audio) = piece.or(early.map(|(a, _)| (a, None))).map(|(a, _)| a).or(peek) else {
                let _ = with_model(whisper, |_| Ok(()));
                continue;
            };
            let called = q.called.load(Ordering::Relaxed);
            if is_peek && (!fast || (called && early_id.is_none())) {
                continue;
            }
            let text = match known.take().filter(|(id, _)| piece_id == Some(*id)) {
                Some((_, text)) => text, // in der Sprechpause schon erkannt, danach kam nur Stille
                None => {
                    boost(&mut audio);
                    let begin = Instant::now();
                    let text = transcribe(whisper, audio, lang, Some(&prompt())).unwrap_or_else(|e| {
                        eprintln!("Rufname: {e}");
                        String::new()
                    });
                    fast = begin.elapsed() < PEEK_MAX_COST;
                    text
                }
            };
            if is_peek {
                known = early_id.map(|id| (id, text.clone()));
                if !called && !q.state.lock().unwrap().stop && on_peek(text.trim().to_string()) {
                    q.called.store(true, Ordering::Relaxed);
                }
                continue;
            }
            let s = q.state.lock().unwrap();
            let (stop, more) = (s.stop, !s.pieces.is_empty() || q.talking.load(Ordering::Relaxed));
            drop(s);
            if !stop {
                on_text(text.trim().to_string(), more);
            }
        }
    }

    /// Leise Rufe (weit weg vom Mikrofon) auf übliche Lautstärke anheben; dass gesprochen wird, hat der VAD
    /// schon entschieden.
    pub fn boost(audio: &mut [f32]) {
        let peak = audio.iter().fold(0f32, |m, v| m.max(v.abs()));
        if peak > 0.0 && peak < 0.5 {
            let gain = (0.5 / peak).min(60.0);
            audio.iter_mut().for_each(|v| *v *= gain);
        }
    }

    fn listen(stop: Arc<AtomicBool>, mut ctx: whisper_rs::WhisperVadContext, config: super::ListenerConfig) {
        let super::ListenerConfig { whisper, language, prompt, paused, on_text, on_peek, on_state, .. } = config;
        let lang = super::clean_language(&language);
        KEEP_MODEL.store(true, Ordering::Relaxed);
        let queue = Arc::new(Queue::default());
        let q = queue.clone();
        let worker = std::thread::spawn(move || recognize(&q, &whisper, lang, &prompt, &on_peek, &on_text));

        // Zustand nur bei Änderung melden
        let mut reported: Option<Option<String>> = None;
        let mut report = |state: Option<String>| {
            if reported.as_ref() != Some(&state) {
                on_state(state.clone());
                reported = Some(state);
            }
        };
        let mut mic: Option<Mic> = None;
        let mut next_check = Instant::now();
        let mut seg = Segmenter::default();
        let mut to16k = super::Resampler::new(16_000, 16_000);
        while !stop.load(Ordering::Relaxed) {
            if Instant::now() >= next_check {
                next_check = Instant::now() + MIC_CHECK;
                if mic.as_ref().is_none_or(Mic::stale) {
                    drop(mic.take()); // erst schließen, dann neu öffnen
                    seg = Segmenter::default();
                    queue.talking.store(false, Ordering::Relaxed);
                    match open_mic() {
                        Ok(m) => {
                            to16k = super::Resampler::new(m.rate, 16_000);
                            mic = Some(m);
                        }
                        Err(e) => report(Some(e)),
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(100));
            let Some(m) = mic.as_mut() else { continue };
            let chunk = std::mem::take(&mut *m.input.lock().unwrap());
            if !chunk.is_empty() {
                m.last_data = Instant::now();
                if chunk.iter().any(|v| *v != 0.0) {
                    m.last_sound = m.last_data;
                    m.had_sound = true;
                    report(None);
                }
            }
            if !m.had_sound && m.last_sound.elapsed() > MIC_MUTE_HINT {
                report(Some("Kein Ton vom Mikrofon – stummgeschaltet, oder AI-Cockpit darf es nicht nutzen?".into()));
            }
            if paused() {
                // Eigene Aufnahme oder Vorlesen: nichts sammeln (sonst hört er sich selbst)
                seg = Segmenter::default();
                queue.talking.store(false, Ordering::Relaxed);
                let mut s = queue.state.lock().unwrap();
                (s.peek, s.early) = (None, None);
                continue;
            }
            let was = seg.in_speech;
            let piece = seg.push(&to16k.push(&chunk), &mut ctx);
            queue.talking.store(seg.in_speech, Ordering::Relaxed);
            if seg.in_speech {
                *LAST_SPEECH.lock().unwrap() = Some(Instant::now());
            }
            if seg.in_speech && !was {
                queue.called.store(false, Ordering::Relaxed);
                queue.update(|s| s.warm = true);
            }
            if let Some(peek) = seg.peek() {
                queue.update(|s| s.peek = Some(peek));
            }
            if let Some(early) = seg.early() {
                queue.update(|s| {
                    s.early = Some(early);
                    s.peek = None; // die Vorab-Erkennung enthält mehr
                });
            }
            if let Some(piece) = piece {
                let id = seg.early_id;
                queue.update(|s| {
                    if s.pieces.len() >= MAX_QUEUE {
                        s.pieces.pop_front();
                    }
                    s.pieces.push_back((piece, id));
                    (s.peek, s.early) = (None, None); // das ganze Stück ist da
                });
            }
        }
        drop(mic);
        queue.update(|s| s.stop = true);
        let _ = worker.join();
        KEEP_MODEL.store(false, Ordering::Relaxed);
        *MODEL.lock().unwrap() = None;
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
        /// Länge von `audio` bei Sprachbeginn und Zahl der Zwischenproben seitdem
        start: usize,
        peeks: usize,
        /// Vorab-Erkennung der laufenden Sprechpause; `None`, sobald weitergesprochen wird. Gilt nach dem Ende des
        /// Stücks noch für dieses.
        early_id: Option<u64>,
        earlies: usize,
    }

    impl Segmenter {
        pub fn push(&mut self, chunk16k: &[f32], ctx: &mut whisper_rs::WhisperVadContext) -> Option<Vec<f32>> {
            self.audio.extend_from_slice(chunk16k);
            let window = &self.audio[self.audio.len().saturating_sub(16_000)..];
            if window.len() < 4_000 {
                return None;
            }
            if speech_in(ctx, window).unwrap_or(false) {
                if !self.in_speech {
                    (self.start, self.peeks, self.earlies) = (self.audio.len(), 0, 0);
                }
                self.in_speech = true;
                self.resume();
            } else {
                self.quiet += chunk16k.len();
            }
            let full = self.audio.len() >= 16_000 * SEG_MAX_S;
            if self.in_speech && (full || self.quiet > 16 * SEG_END_MS) {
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

        /// Ist eine Zwischenprobe fällig (`PEEK_MS` nach Sprachbeginn)? Dann das bisher Gesprochene.
        pub fn peek(&mut self) -> Option<Vec<f32>> {
            let due = *PEEK_MS.get(self.peeks)?;
            // In der Sprechpause läuft schon die Vorab-Erkennung; eine Probe danach entwertete deren Text
            if !self.in_speech || self.early_id.is_some() || self.audio.len() < self.start + 16 * due {
                return None;
            }
            self.peeks += 1;
            Some(self.audio.clone())
        }

        /// Beginnt gerade eine Sprechpause (`EARLY_MS`)? Dann das bisher Gesprochene mit einer Kennung, einmal je Pause.
        pub fn early(&mut self) -> Option<(Vec<f32>, u64)> {
            static NEXT: AtomicU64 = AtomicU64::new(1);
            if !self.in_speech || self.quiet < 16 * EARLY_MS || self.early_id.is_some() || self.earlies >= EARLY_MAX {
                return None;
            }
            self.earlies += 1;
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            self.early_id = Some(id);
            Some((self.audio.clone(), id))
        }

        /// Es wird (wieder) gesprochen
        pub fn resume(&mut self) {
            self.early_id = None;
            self.quiet = 0;
        }

        #[cfg(test)]
        pub fn pause(&mut self, samples: usize) {
            self.quiet = samples;
        }

        /// Kennung der Vorab-Erkennung, die für das eben beendete Stück gilt
        #[cfg(test)]
        pub fn early_id(&self) -> Option<u64> {
            self.early_id
        }

        /// Test: offenes Sprachstück mit so vielen Tonproben seit Sprachbeginn
        #[cfg(test)]
        pub fn speaking(samples: usize) -> Self {
            Segmenter { audio: vec![0.0; samples], in_speech: true, ..Default::default() }
        }
    }

    /// Wie `build`, aber ohne Pegelanzeige (die gehört der sichtbaren Aufnahme).
    fn build_quiet<T>(
        device: &cpal::Device,
        cfg: cpal::StreamConfig,
        channels: usize,
        buf: Arc<Mutex<Vec<f32>>>,
        max: usize,
        lost: Arc<AtomicBool>,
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
                move |e| {
                    // Kurze Aussetzer (Xrun u. Ä.) sind harmlos, diese beiden beenden den Stream
                    if matches!(e.kind(), cpal::ErrorKind::DeviceNotAvailable | cpal::ErrorKind::StreamInvalidated) {
                        lost.store(true, Ordering::Relaxed);
                    }
                    eprintln!("Rufname: {e}");
                },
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

    /// Mit dem geladenen Modell arbeiten (lädt es bei Bedarf); danach wieder freigeben, außer der Zuhörer hält es.
    fn with_model<T>(
        path: &std::path::Path,
        f: impl FnOnce(&whisper_rs::WhisperContext) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut slot = MODEL.lock().unwrap();
        if EXITING.load(Ordering::Relaxed) {
            return Err("App wird beendet.".into());
        }
        if slot.as_ref().is_none_or(|(p, _)| p != path) {
            *slot = None; // erst freigeben, dann laden: nie zwei Modelle im Speicher
            *slot = Some((path.to_path_buf(), load_model(path)?));
        }
        let out = f(&slot.as_ref().unwrap().1);
        if !KEEP_MODEL.load(Ordering::Relaxed) || EXITING.load(Ordering::Relaxed) {
            *slot = None;
        }
        out
    }

    /// Modell schon während der Aufnahme laden. Endete sie inzwischen, gleich wieder freigeben.
    pub fn preload(path: &std::path::Path) {
        let mut slot = MODEL.lock().unwrap();
        if !is_recording() || EXITING.load(Ordering::Relaxed) || slot.as_ref().is_some_and(|(p, _)| p == path) {
            return;
        }
        *slot = None; // nie zwei Modelle im Speicher
        match load_model(path) {
            Ok(ctx) => *slot = Some((path.to_path_buf(), ctx)),
            Err(e) => eprintln!("Spracheingabe: {e}"), // meldet die Erkennung danach selbst
        }
    }

    /// Modell freigeben, außer der Zuhörer hält es oder eine neue Aufnahme braucht es gleich.
    pub fn release() {
        let mut slot = MODEL.lock().unwrap();
        if !KEEP_MODEL.load(Ordering::Relaxed) && !is_recording() {
            *slot = None;
        }
    }

    fn load_model(path: &std::path::Path) -> Result<whisper_rs::WhisperContext, String> {
        use whisper_rs::{WhisperContext, WhisperContextParameters};
        whisper_rs::install_logging_hooks();
        let path_s = path.to_str().ok_or("Ungültiger Pfad zum Sprachmodell.")?;
        // Windows: whisper.cpp öffnet Pfade in der ANSI-Codepage – mit Umlauten im Benutzernamen scheitert das.
        // Dann das Modell selbst lesen (kurzzeitig doppelter Speicher, nur für das Laden).
        if cfg!(windows) && !path_s.is_ascii() {
            let bytes = std::fs::read(path).map_err(|e| format!("Sprachmodell nicht lesbar: {e}"))?;
            WhisperContext::new_from_buffer_with_params(&bytes, WhisperContextParameters::default())
        } else {
            WhisperContext::new_with_params(path_s, WhisperContextParameters::default())
        }
        .map_err(|e| format!("Sprachmodell nicht ladbar: {e}"))
    }

    /// `prompt`: Vorbild (Schreibweise von Namen und Fachbegriffen, Zeichensetzung).
    pub fn transcribe(
        path: &std::path::Path,
        mut audio: Vec<f32>,
        lang: &'static str,
        prompt: Option<&str>,
    ) -> Result<String, String> {
        use whisper_rs::{FullParams, SamplingStrategy};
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
        // Lauteste halbe Sekunde, nicht der Durchschnitt: Leise Sprache mit Pausen soll nicht als Stille gelten
        let rms = audio
            .chunks(8_000)
            .map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt())
            .fold(0f32, f32::max);
        if rms < 0.0015 {
            return Ok(String::new()); // nur Stille
        }
        // Whisper braucht mindestens eine Sekunde
        if audio.len() < 17_600 {
            audio.resize(17_600, 0.0);
        }
        with_model(path, |ctx| {
            let mut state = ctx.create_state().map_err(|e| e.to_string())?;
            let mut p = FullParams::new(SamplingStrategy::BeamSearch { beam_size: 5, patience: -1.0 });
            let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
            p.set_n_threads(threads as i32);
            p.set_language(Some(lang));
            p.set_print_special(false);
            p.set_print_progress(false);
            p.set_print_realtime(false);
            p.set_print_timestamps(false);
            p.set_no_context(true);
            p.set_suppress_nst(true);
            if let Some(prompt) = prompt.filter(|p| !p.trim().is_empty()) {
                p.set_initial_prompt(&prompt.trim().replace('\0', ""));
                // Kein verkürztes Rechenfenster (`audio_ctx`): schneller, aber Whisper wiederholt dann Sätze.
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
        })
    }
}

/// Ohne Feature `voice`: dieselben Funktionen, die nur melden, dass die Spracheingabe fehlt.
#[cfg(not(feature = "voice"))]
mod imp {
    const MISSING: &str = "Die Spracheingabe ist in diese Version nicht eingebaut (beim Bauen fehlte cmake).";
    pub fn speech(_: &std::path::Path) -> Option<bool> {
        None
    }
    pub fn listener_start(_: super::ListenerConfig) -> Result<(), String> {
        Err(MISSING.into())
    }
    pub fn shutdown() {}
    pub fn preload(_: &std::path::Path) {}
    pub fn release() {}
    pub fn heard_speech(_: std::time::Duration) -> bool {
        false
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
    pub fn transcribe(_: &std::path::Path, _: Vec<f32>, _: &'static str, _: Option<&str>) -> Result<String, String> {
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
        let text = imp::transcribe(std::path::Path::new(&model), audio, "de", None).unwrap();
        println!("{:.1}s: {text}", t0.elapsed().as_secs_f32());
        assert!(text.to_lowercase().contains("login"), "{text}");
    }

    /// Fortlaufend = am Stück; Töne über 8 kHz verschwinden, statt als Störton zurückzuklappen.
    #[test]
    fn umrechnen_mit_filter() {
        let tone = |hz: f32, n: usize| -> Vec<f32> {
            (0..n).map(|i| (i as f32 * hz * std::f32::consts::TAU / 48_000.0).sin()).collect()
        };
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        assert!((rms(&resample(&tone(1_000.0, 48_000), 48_000, 16_000)) - 0.707).abs() < 0.01);
        assert!(rms(&resample(&tone(11_000.0, 48_000), 48_000, 16_000)[100..15_900]) < 0.005);
        for rate in [48_000, 44_100, 24_000, 8_000] {
            let x = tone(440.0, 20_000);
            let whole = resample(&x, rate, 16_000);
            let mut r = Resampler::new(rate, 16_000);
            let mut parts: Vec<f32> = x.chunks(777).flat_map(|c| r.push(c)).collect();
            assert!(r.buf.len() < 1_000);
            parts.extend(r.finish());
            assert_eq!(whole.len(), parts.len());
            assert!(whole.iter().zip(&parts).all(|(a, b)| (a - b).abs() < 1e-3), "{rate}");
        }
        assert!(resample(&[], 48_000, 16_000).is_empty());
    }

    /// Güte messen (Wortfehler, erkannter Rufname): `X_DIR` mit 48-kHz-Dateien `e_<Zeile>_….wav`, `X_TEXTS` mit dem
    /// Gesagten je Zeile, `X_PROMPT` = Vorbild; Modelle wie bei `rufname_echt`.
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn guete_echt() {
        let e = |k: &str| std::env::var(k).ok();
        let mut ctx = imp::vad_context(std::path::Path::new(&e("AIC_VAD_MODEL").unwrap())).unwrap();
        let whisper = e("AIC_WHISPER_MODEL").unwrap();
        let prompt = e("X_PROMPT").unwrap_or_else(|| crate::assistant::wake_prompt("Cockpit", "de"));
        let texts: Vec<String> = std::fs::read_to_string(e("X_TEXTS").unwrap()).unwrap().lines().map(String::from).collect();
        let norm = |t: &str| -> Vec<String> { t.to_lowercase().replace('-', "").split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(String::from).collect() };
        imp::keep_model();
        let (mut err, mut all, mut secs, mut n, mut hits) = (0, 0, 0f32, 0, 0);
        let mut files: Vec<_> = std::fs::read_dir(e("X_DIR").unwrap()).unwrap().map(|f| f.unwrap().path()).collect();
        files.sort();
        for f in files {
            let name = f.file_stem().unwrap().to_string_lossy().to_string();
            let want = norm(&texts[name.split('_').nth(1).unwrap().parse::<usize>().unwrap() - 1]);
            let raw = read_wav(f.to_str().unwrap());
            let (mut seg, mut got) = (imp::Segmenter::default(), String::new());
            let mut rs = Resampler::new(48_000, 16_000);
            for c in raw.chunks(4800) {
                let c16: Vec<f32> = rs.push(c);
                let Some(mut piece) = seg.push(&c16, &mut ctx) else { continue };
                imp::boost(&mut piece);
                let t = std::time::Instant::now();
                got += &(imp::transcribe(std::path::Path::new(&whisper), piece, "de", Some(&prompt)).unwrap() + " ");
                secs += t.elapsed().as_secs_f32();
                n += 1;
            }
            let hit = crate::assistant::wake_match(&got, "Cockpit").is_some();
            hits += usize::from(hit);
            let g = norm(&got);
            let mut prev: Vec<usize> = (0..=g.len()).collect();
            for (i, a) in want.iter().enumerate() {
                let mut cur = vec![i + 1];
                for (j, b) in g.iter().enumerate() {
                    cur.push((prev[j] + usize::from(a != b)).min(prev[j + 1] + 1).min(cur[j] + 1));
                }
                prev = cur;
            }
            err += prev[g.len()];
            all += want.len();
            if prev[g.len()] > 0 { println!("{name} [{}]: {got}", prev[g.len()]); }
        }
        println!("SUMME {err}/{all} Wortfehler, Name {hits}, {:.2} s je Stück ({n})", secs / n as f32);
        imp::shutdown();
    }

    #[cfg(feature = "voice")]
    fn read_wav(file: &str) -> Vec<f32> {
        let wav = std::fs::read(file).unwrap();
        let pos = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
        let mut audio: Vec<f32> = wav[pos..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
        audio.extend(vec![0.0; 32_000]); // Stille am Ende
        audio
    }

    /// Echter Rufname-Ablauf ohne Mikrofon: Dateien in 100-ms-Häppchen durch Segmenter → Whisper → `wake_match`.
    /// `AIC_VAD_MODEL=… AIC_WHISPER_MODEL=… AIC_WAV=<16 kHz mono PCM16, mehrere mit Komma> cargo test --features
    /// voice rufname_echt -- --ignored --nocapture` – gibt je Stück Dauer, Text und Treffer aus.
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn rufname_echt() {
        let mut ctx = imp::vad_context(std::path::Path::new(&std::env::var("AIC_VAD_MODEL").unwrap())).unwrap();
        let whisper = std::env::var("AIC_WHISPER_MODEL").unwrap();
        let prompt = crate::assistant::wake_prompt("Cockpit", "de");
        imp::keep_model();
        for file in std::env::var("AIC_WAV").unwrap().split(',') {
            println!("{file}");
            let mut seg = imp::Segmenter::default();
            for (i, chunk) in read_wav(file).chunks(1600).enumerate() {
                let piece = seg.push(chunk, &mut ctx);
                if let Some(mut peek) = seg.peek() {
                    imp::boost(&mut peek);
                    let t = std::time::Instant::now();
                    let text = imp::transcribe(std::path::Path::new(&whisper), peek, "de", Some(&prompt)).unwrap();
                    let hit = crate::assistant::is_call(&text, "Cockpit", "de");
                    println!("PROBE bei {:.1} s ({:.1} s): {text} → {hit}", i as f32 / 10.0, t.elapsed().as_secs_f32());
                }
                if let Some((mut early, id)) = seg.early() {
                    imp::boost(&mut early);
                    let t = std::time::Instant::now();
                    let text = imp::transcribe(std::path::Path::new(&whisper), early, "de", Some(&prompt)).unwrap();
                    println!("VORAB {id} bei {:.1} s ({:.1} s): {text}", i as f32 / 10.0, t.elapsed().as_secs_f32());
                }
                let Some(mut piece) = piece else { continue };
                print!("bei {:.1} s (gilt Vorab {:?}): ", i as f32 / 10.0, seg.early_id());
                let secs = piece.len() as f32 / 16_000.0;
                imp::boost(&mut piece);
                let t = std::time::Instant::now();
                let text = imp::transcribe(std::path::Path::new(&whisper), piece, "de", Some(&prompt)).unwrap();
                let hit = crate::assistant::wake_match(&text, "Cockpit");
                println!("STÜCK {secs:.1} s ({:.1} s): {text} → {hit:?}", t.elapsed().as_secs_f32());
            }
        }
        imp::shutdown();
    }

    /// Höchstens drei Zwischenproben je Sprachstück (Rechenlast), keine ohne Sprache.
    #[cfg(feature = "voice")]
    #[test]
    fn zwischenproben() {
        assert!(imp::Segmenter::default().peek().is_none());
        assert!(imp::Segmenter::speaking(16 * 800).peek().is_none());
        let mut seg = imp::Segmenter::speaking(16 * 1000);
        assert_eq!(seg.peek().unwrap().len(), 16 * 1000);
        assert!(seg.peek().is_none(), "die zweite ist noch nicht fällig");
        let mut long = imp::Segmenter::speaking(16 * 14_000);
        assert_eq!(std::iter::from_fn(|| long.peek()).count(), 3);
    }

    /// Vorab-Erkennung: einmal je Sprechpause, ungültig, sobald weitergesprochen wird, und nicht endlos oft.
    #[cfg(feature = "voice")]
    #[test]
    fn vorab_in_der_sprechpause() {
        assert!(imp::Segmenter::default().early().is_none());
        let mut seg = imp::Segmenter::speaking(16_000);
        assert!(seg.early().is_none(), "es wird noch gesprochen");
        let mut ids = vec![];
        for _ in 0..10 {
            seg.pause(16 * 250);
            if let Some((audio, id)) = seg.early() {
                assert_eq!(audio.len(), 16_000);
                assert_eq!(seg.early_id(), Some(id));
                ids.push(id);
            }
            assert!(seg.early().is_none(), "nur einmal je Pause");
            assert!(seg.early_id().is_none() || seg.peek().is_none(), "keine Probe nach der Vorab-Erkennung");
            seg.resume();
            assert!(seg.early_id().is_none(), "es ging weiter: Vorab-Text gilt nicht mehr");
        }
        assert_eq!(ids.len(), 4);
        ids.dedup();
        assert_eq!(ids.len(), 4);
    }

    /// Echtes Mikrofon des Zuhörers: liefert Daten und gilt nicht als veraltet (nichts wird erkannt oder gespeichert).
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn mikrofon_echt() {
        let (samples, stale) = imp::mic_check();
        println!("{samples} Tonproben, veraltet: {stale}");
        assert!(samples > 16_000 && !stale);
    }

    /// Während der Erkennung Gesprochenes geht nicht verloren: `AIC_WAV=<erste>,<zweite Datei>` (Modell wie oben).
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn warteschlange_echt() {
        let whisper = std::env::var("AIC_WHISPER_MODEL").unwrap();
        let pieces: Vec<_> = std::env::var("AIC_WAV").unwrap().split(',').map(read_wav).collect();
        let n = pieces.len();
        let out = imp::recognize_all(std::path::Path::new(&whisper), pieces, &crate::assistant::wake_prompt("Cockpit", "de"));
        println!("{out:?}");
        assert_eq!(out.len(), n);
        assert!(out[0].1, "„es geht weiter“ fehlt");
        assert!(!out[n - 1].1);
        imp::shutdown();
    }

    /// Vorab-Text wird übernommen statt neu gerechnet, aber nur, wenn danach nichts mehr gesagt wurde (nur Mac mit
    /// Apple-Chip). `AIC_WHISPER_MODEL`, `AIC_WAV=<eine Datei>`.
    #[cfg(feature = "voice")]
    #[test]
    #[ignore]
    fn vorab_echt() {
        let whisper = std::env::var("AIC_WHISPER_MODEL").unwrap();
        let audio = read_wav(std::env::var("AIC_WAV").unwrap().split(',').next().unwrap());
        imp::keep_model();
        let run = |same| imp::recognize_early(std::path::Path::new(&whisper), audio.clone(), same);
        let ((early, t1), (full, t2)) = (run(true), run(false));
        println!("übernommen: {early} ({t1:?}) · neu: {full} ({t2:?})");
        assert_eq!(early, full);
        assert!(t1.as_millis() < 50 && t2 > t1);
        imp::shutdown();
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
