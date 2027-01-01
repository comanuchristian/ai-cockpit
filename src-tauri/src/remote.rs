//! Fernsteuerung vom Smartphone über einen Relay-Server, Ende-zu-Ende-verschlüsselt.
//!
//! Ablauf:
//! 1. Koppeln: Das Cockpit zeigt einen QR-Code mit Link zur Web-App auf dem Relay. Im Teil
//!    nach `#` (geht nie an den Server) stehen Postfach, öffentlicher Schlüssel des Cockpits
//!    und ein Einmal-Code. Das Handy erzeugt ein eigenes Schlüsselpaar und schickt den Code
//!    verschlüsselt zurück; erst dann nimmt das Cockpit Aufträge dieses Geräts an.
//! 2. Aufträge: Das Handy legt verschlüsselte Pakete im Postfach ab. Das Cockpit holt sie ab
//!    (Long-Polling per `curl`), entschlüsselt, prüft Absender/Alter/Wiederholung und führt aus.
//! 3. Status: Das Cockpit lädt je Gerät einen verschlüsselten Stand hoch (Projekte, Sitzungen,
//!    letzte Antwort von Claude, Aufgaben, Ergebnisse der Aufträge). Das Handy liest ihn.
//!
//! Krypto (Gegenstück `crypto.js der Web-App`): P-256-ECDH zwischen den festen Schlüsseln von
//! Gerät und Cockpit, je Paket HKDF-SHA256 mit Zufalls-Salt → AES-256-GCM. Der Server sieht nur
//! Chiffretext. Postfach = SHA-256(Zugangs-Token); nur wer das Token hat (das Cockpit), darf
//! lesen und löschen. Daten: `remote.json` im App-Datenordner.

use crate::sessions::{claude_transcript_path, PendingTool, Status};
use crate::AppState;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64U;
use base64::Engine;
use hkdf::Hkdf;
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

/// Wie lange ein Kopplungs-Code gilt (Sekunden).
const PAIR_TTL: u64 = 10 * 60;
/// Aufträge, die älter sind, werden verworfen (der Server löscht nach 7 Tagen).
const MAX_AGE: u64 = 7 * 24 * 3600;
/// Long-Polling: so lange hält der Server die Anfrage offen, wenn nichts da ist.
const WAIT_SECS: u64 = 25;
/// Längste Nachricht, die angenommen wird (Zeichen).
const MAX_TEXT: usize = 20_000;
/// AI-Cockpit Relay (Standard, wenn keine eigene Adresse eingetragen ist). Betrieb: comanu GmbH.
pub const DEFAULT_RELAY: &str = "https://relay.comanu.de";
/// Tarif beim Relay so oft neu abfragen (Sekunden).
const PLAN_EVERY: u64 = 10 * 60;
/// So lange gilt „Sitzung geöffnet“ ohne Erneuerung (Sekunden).
const VIEW_TTL: u64 = 6 * 60;
/// Höchstgröße des mitgeschickten Gesprächs (JSON, Byte) und des Stands samt Gespräch
/// (das Relay nimmt 1 MB, Verschlüsselung und Base64 machen ein Drittel mehr daraus).
const MAX_CHAT: usize = 150_000;
const MAX_STATUS: usize = 700_000;

pub(crate) fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub(crate) fn random(n: usize) -> Vec<u8> {
    let mut b = vec![0u8; n];
    OsRng.fill_bytes(&mut b);
    b
}

// ---------- Krypto ----------

pub(crate) const TO_MAC: &str = "to-mac";
pub(crate) const TO_PHONE: &str = "to-phone";

/// Verschlüsseltes Paket, so wie es auf dem Relay liegt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Envelope {
    pub v: u8,
    /// Geräte-Kennung (siehe `device_id`)
    pub dev: String,
    /// Öffentlicher Schlüssel des Geräts, nur beim Koppeln
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#pub: Option<String>,
    pub salt: String,
    pub iv: String,
    pub ct: String,
}

/// Geräte-Kennung: erste 16 Byte von SHA-256(öffentlicher Schlüssel), base64url.
pub(crate) fn device_id(pub_raw: &[u8]) -> String {
    B64U.encode(&Sha256::digest(pub_raw)[..16])
}

/// Postfach: SHA-256(Zugangs-Token), base64url.
pub(crate) fn mailbox_of(token: &str) -> String {
    B64U.encode(Sha256::digest(token.as_bytes()))
}

fn packet_cipher(secret: &SecretKey, peer_pub: &[u8], salt: &[u8], dir: &str) -> Result<Aes256Gcm, String> {
    let peer = PublicKey::from_sec1_bytes(peer_pub).map_err(|_| "Ungültiger Schlüssel")?;
    let shared = p256::ecdh::diffie_hellman(secret.to_nonzero_scalar(), peer.as_affine());
    let hk = Hkdf::<Sha256>::new(Some(salt), shared.raw_secret_bytes());
    let mut key = [0u8; 32];
    hk.expand(format!("ai-cockpit/v1/{dir}").as_bytes(), &mut key)
        .map_err(|_| "HKDF")?;
    Aes256Gcm::new_from_slice(&key).map_err(|_| "AES".into())
}

fn aad(mailbox: &str, dev: &str, dir: &str) -> Vec<u8> {
    format!("1|{mailbox}|{dev}|{dir}").into_bytes()
}

pub(crate) fn seal(
    secret: &SecretKey,
    peer_pub: &[u8],
    mailbox: &str,
    dev: &str,
    dir: &str,
    plain: &[u8],
) -> Result<Envelope, String> {
    let salt = random(16);
    let mut iv = [0u8; 12];
    OsRng.fill_bytes(&mut iv);
    let cipher = packet_cipher(secret, peer_pub, &salt, dir)?;
    let ct = cipher
        .encrypt(&Nonce::from(iv), Payload { msg: plain, aad: &aad(mailbox, dev, dir) })
        .map_err(|_| "Verschlüsseln fehlgeschlagen")?;
    Ok(Envelope {
        v: 1,
        dev: dev.into(),
        r#pub: None,
        salt: B64U.encode(salt),
        iv: B64U.encode(iv),
        ct: B64U.encode(ct),
    })
}

pub(crate) fn open(secret: &SecretKey, peer_pub: &[u8], mailbox: &str, dir: &str, env: &Envelope) -> Result<Vec<u8>, String> {
    if env.v != 1 {
        return Err("Unbekannte Version".into());
    }
    let d = |s: &str| B64U.decode(s).map_err(|_| "Ungültige Kodierung".to_string());
    let (salt, iv, ct) = (d(&env.salt)?, d(&env.iv)?, d(&env.ct)?);
    let iv: [u8; 12] = iv.try_into().map_err(|_| "Ungültiger IV")?;
    let cipher = packet_cipher(secret, peer_pub, &salt, dir)?;
    cipher
        .decrypt(&Nonce::from(iv), Payload { msg: &ct, aad: &aad(mailbox, &env.dev, dir) })
        .map_err(|_| "Entschlüsseln fehlgeschlagen (falscher Schlüssel oder veränderte Daten)".into())
}

// ---------- Gespeicherter Zustand ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    /// Öffentlicher Schlüssel (roh, base64url)
    pub pub_key: String,
    pub added_at: u64,
    #[serde(default)]
    pub last_seen: u64,
    /// Gerät hat Push-Mitteilungen eingeschaltet (Token liegt beim Relay)
    #[serde(default)]
    pub push: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Pairing {
    token: String,
    expires: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    #[serde(default)]
    enabled: bool,
    /// Privater Schlüssel des Cockpits (32 Byte, base64url)
    #[serde(default)]
    secret_key: String,
    /// Zugangs-Token fürs Postfach (nur das Cockpit kennt es)
    #[serde(default)]
    token: String,
    #[serde(default)]
    devices: Vec<Device>,
    #[serde(default)]
    pairing: Option<Pairing>,
    /// Schon ausgeführte Aufträge (Kennung, Zeit), gegen Wiederholung
    #[serde(default)]
    seen: Vec<(String, u64)>,
    /// Entfernte Geräte, deren Stand beim Relay noch gelöscht werden muss (z. B. weil offline)
    #[serde(default)]
    pending_removals: Vec<String>,
    /// Gekoppelte Geräte dürfen Erlaubnis-Abfragen beantworten (Standard: aus, dann nur am Rechner)
    #[serde(default)]
    allow_approve: bool,
}

/// Ergebnis eines Auftrags, geht im Status an das Gerät zurück.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct CmdResult {
    id: String,
    #[serde(skip)]
    dev: String,
    ok: bool,
    text: String,
    at: u64,
}

pub struct Remote {
    cfg: Config,
    /// Relay-Adresse: fest der AI-Cockpit Relay (comanu), nicht einstellbar.
    /// Nur Entwicklungsversionen dürfen per `AI_COCKPIT_RELAY` auf einen lokalen Relay umlenken.
    relay: String,
    path: PathBuf,
    last_contact: u64,
    last_error: Option<String>,
    results: VecDeque<CmdResult>,
    /// Zuletzt hochgeladener Stand je Gerät (Fingerabdruck, Zeit)
    uploaded: HashMap<String, (Vec<u8>, u64)>,
    /// Tarif beim Relay (None = noch nicht abgefragt oder Relay ohne Tarife) und Zeitpunkt der Abfrage
    plan: Option<Plan>,
    plan_at: u64,
    /// Sitzung, die ein Gerät gerade geöffnet hat (Gerät → Sitzung, gültig bis): Deren Gespräch kommt mit
    views: HashMap<String, (String, u64)>,
}

/// Antwort von `GET /api/plan/:box` (plans.mjs des Relays).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    #[serde(default)]
    plans: bool,
    #[serde(default)]
    pro: bool,
    /// Höchstzahl Geräte (None = unbegrenzt)
    #[serde(default)]
    devices: Option<usize>,
    #[serde(default)]
    push: bool,
    #[serde(default)]
    until: Option<String>,
    #[serde(default)]
    cancel_at: Option<String>,
    #[serde(default)]
    checkout: Option<String>,
    #[serde(default)]
    portal: bool,
}

pub struct RemoteState(pub Mutex<Remote>);

impl Remote {
    fn load(path: PathBuf) -> Remote {
        let mut cfg: Config = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if cfg.secret_key.is_empty() || secret_from(&cfg.secret_key).is_none() {
            cfg.secret_key = B64U.encode(SecretKey::random(&mut OsRng).to_bytes());
        }
        if cfg.token.is_empty() {
            cfg.token = B64U.encode(random(32));
        }
        let r = Remote {
            cfg,
            relay: relay_address(),
            path,
            last_contact: 0,
            last_error: None,
            results: VecDeque::new(),
            uploaded: HashMap::new(),
            plan: None,
            plan_at: 0,
            views: HashMap::new(),
        };
        let _ = r.save();
        r
    }

    fn save(&self) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(&self.cfg).map_err(|e| e.to_string())?;
        write_private(&tmp, json.as_bytes())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    fn secret(&self) -> SecretKey {
        secret_from(&self.cfg.secret_key).expect("Schlüssel beim Laden geprüft")
    }

    fn public_raw(&self) -> Vec<u8> {
        self.secret().public_key().to_encoded_point(false).as_bytes().to_vec()
    }

    fn mailbox(&self) -> String {
        mailbox_of(&self.cfg.token)
    }

    fn pairing_valid(&self) -> bool {
        self.cfg.pairing.as_ref().is_some_and(|p| p.expires > now())
    }

    /// Soll abgeholt werden? Eingeschaltet, Relay eingetragen und ein Gerät gekoppelt bzw. Kopplung offen.
    fn active(&self) -> bool {
        self.cfg.enabled && (!self.cfg.devices.is_empty() || self.pairing_valid())
    }

    /// Adresse des Relays (ohne Schrägstrich am Ende).
    fn base_url(&self) -> String {
        self.relay.clone()
    }

    /// Weitere Geräte erlaubt? (Grenze des Tarifs beim Relay)
    fn device_slots_left(&self) -> bool {
        match self.plan.as_ref().and_then(|p| p.devices) {
            Some(max) => self.cfg.devices.len() < max,
            None => true,
        }
    }

    fn pair_link(&self) -> Option<(String, u64)> {
        let p = self.cfg.pairing.as_ref().filter(|p| p.expires > now())?;
        let data = serde_json::json!({
            "m": self.mailbox(),
            "k": B64U.encode(self.public_raw()),
            "t": p.token,
            "n": computer_name(),
        });
        Some((format!("{}/pair#pair={}", self.base_url(), B64U.encode(data.to_string())), p.expires))
    }

    fn result(&mut self, id: &str, dev: &str, ok: bool, text: impl Into<String>) {
        self.results.push_back(CmdResult { id: id.into(), dev: dev.into(), ok, text: text.into(), at: now() });
        while self.results.len() > 30 {
            self.results.pop_front();
        }
    }
}

pub(crate) fn secret_from(b64: &str) -> Option<SecretKey> {
    SecretKey::from_slice(&B64U.decode(b64).ok()?).ok()
}

/// Datei nur für den eigenen Benutzer lesbar anlegen (enthält den privaten Schlüssel).
pub(crate) fn write_private(path: &PathBuf, data: &[u8]) -> Result<(), String> {
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path).map_err(|e| e.to_string())?;
    f.write_all(data).map_err(|e| e.to_string())
}

pub(crate) fn computer_name() -> String {
    if let Ok(n) = std::env::var("COMPUTERNAME") {
        return n;
    }
    #[cfg(target_os = "macos")]
    if let Ok(o) = Command::new("/usr/sbin/scutil").args(["--get", "ComputerName"]).output() {
        let n = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if !n.is_empty() {
            return n;
        }
    }
    "AI-Cockpit".into()
}

// ---------- Tauri-Befehle ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteInfo {
    enabled: bool,
    /// Relay (nur zur Anzeige, z. B. „relay.comanu.de“)
    relay: String,
    devices: Vec<Device>,
    last_contact: u64,
    last_error: Option<String>,
    /// Offene Kopplung: Link für das Handy, QR-Code als SVG, gültig bis
    pair_url: Option<String>,
    pair_svg: Option<String>,
    pair_expires: Option<u64>,
    plan: Option<Plan>,
    allow_approve: bool,
}

fn info(r: &Remote) -> RemoteInfo {
    let link = r.pair_link();
    RemoteInfo {
        enabled: r.cfg.enabled,
        relay: r.relay.trim_start_matches("https://").trim_start_matches("http://").to_string(),
        devices: r.cfg.devices.clone(),
        last_contact: r.last_contact,
        last_error: r.last_error.clone(),
        pair_svg: link.as_ref().and_then(|(url, _)| qr_svg(url)),
        pair_url: link.as_ref().map(|(url, _)| url.clone()),
        pair_expires: link.map(|(_, e)| e),
        plan: r.plan.clone(),
        allow_approve: r.cfg.allow_approve,
    }
}

fn qr_svg(text: &str) -> Option<String> {
    let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::L).ok()?;
    Some(
        code.render::<qrcode::render::svg::Color>()
            .min_dimensions(220, 220)
            .quiet_zone(true)
            .build(),
    )
}

/// Postfach dieses Rechners (`peers.rs`: nicht mit sich selbst koppeln).
pub(crate) fn own_mailbox(app: &AppHandle) -> String {
    app.state::<RemoteState>().0.lock().unwrap().mailbox()
}

fn changed(app: &AppHandle) {
    let _ = app.emit("remote-changed", ());
}

#[tauri::command]
pub fn remote_state(state: State<RemoteState>) -> RemoteInfo {
    info(&state.0.lock().unwrap())
}

/// Relay-Adresse: immer der AI-Cockpit Relay. Entwicklungsversionen (nicht die ausgelieferte App)
/// lassen sich zum Testen per Umgebungsvariable `AI_COCKPIT_RELAY` auf einen lokalen Relay umlenken.
pub(crate) fn relay_address() -> String {
    #[cfg(debug_assertions)]
    if let Ok(u) = std::env::var("AI_COCKPIT_RELAY") {
        let u = u.trim().trim_end_matches('/');
        if url_allowed(u) {
            return u.to_string();
        }
    }
    DEFAULT_RELAY.to_string()
}

/// Nur HTTPS; unverschlüsselt allein für Tests auf diesem Rechner (genau `localhost`/`127.0.0.1`,
/// nicht etwa `localhost.example.com`).
#[cfg_attr(not(debug_assertions), allow(dead_code))]
fn url_allowed(url: &str) -> bool {
    if url.starts_with("https://") {
        return true;
    }
    let Some(rest) = url.strip_prefix("http://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit_once(':').map(|(h, p)| if p.chars().all(|c| c.is_ascii_digit()) { h } else { host }).unwrap_or(host);
    host == "localhost" || host == "127.0.0.1"
}

/// Aufträge vom Smartphone annehmen: ein/aus.
#[tauri::command]
pub fn remote_configure(app: AppHandle, state: State<RemoteState>, enabled: bool) -> Result<RemoteInfo, String> {
    let mut r = state.0.lock().unwrap();
    r.cfg.enabled = enabled;
    r.save()?;
    let i = info(&r);
    drop(r);
    changed(&app);
    Ok(i)
}

/// Erlaubnis-Abfragen („Claude möchte: Befehl …“) von gekoppelten Geräten beantworten lassen: ein/aus.
#[tauri::command]
pub fn remote_allow_approve(app: AppHandle, state: State<RemoteState>, allow: bool) -> Result<RemoteInfo, String> {
    let mut r = state.0.lock().unwrap();
    r.cfg.allow_approve = allow;
    r.save()?;
    let i = info(&r);
    drop(r);
    changed(&app);
    Ok(i)
}

/// Neue Kopplung beginnen: Einmal-Code erzeugen, Link und QR-Code zurückgeben.
#[tauri::command]
pub fn remote_pair(app: AppHandle, state: State<RemoteState>) -> Result<RemoteInfo, String> {
    let mut r = state.0.lock().unwrap();
    if !r.device_slots_left() {
        return Err(format!(
            "In deinem Tarif sind höchstens {} Gerät(e) möglich. Entferne ein Gerät oder schalte Pro frei.",
            r.plan.as_ref().and_then(|p| p.devices).unwrap_or(0)
        ));
    }
    r.cfg.enabled = true;
    r.cfg.pairing = Some(Pairing { token: B64U.encode(random(16)), expires: now() + PAIR_TTL });
    r.save()?;
    let i = info(&r);
    drop(r);
    changed(&app);
    Ok(i)
}

#[tauri::command]
pub fn remote_cancel_pair(app: AppHandle, state: State<RemoteState>) -> Result<RemoteInfo, String> {
    let mut r = state.0.lock().unwrap();
    r.cfg.pairing = None;
    r.save()?;
    let i = info(&r);
    drop(r);
    changed(&app);
    Ok(i)
}

/// Gerät vergessen und das Löschen seines Stands beim Relay vormerken (`flush_removals`).
fn forget_device(r: &mut Remote, id: &str) -> Result<(), String> {
    r.cfg.devices.retain(|d| d.id != id);
    r.uploaded.remove(id);
    r.views.remove(id);
    if !r.cfg.pending_removals.iter().any(|x| x == id) {
        r.cfg.pending_removals.push(id.to_string());
    }
    r.save()
}

/// Gerät entfernen: Seine Aufträge werden ab sofort verworfen, sein Status nicht mehr hochgeladen.
#[tauri::command]
pub fn remote_remove_device(app: AppHandle, state: State<RemoteState>, id: String) -> Result<RemoteInfo, String> {
    let mut r = state.0.lock().unwrap();
    forget_device(&mut r, &id)?;
    let i = info(&r);
    drop(r);
    // Stand beim Relay löschen (gibt dort auch den Platz in der Gerätegrenze frei); offline später nachholen
    let a = app.clone();
    thread::spawn(move || flush_removals(&a));
    changed(&app);
    Ok(i)
}

// ---------- HTTP per curl (keine HTTP-Bibliothek nötig, wie usage.rs/update.rs) ----------

/// Anfrage an das Relay. Token über stdin (nicht in der Prozessliste), Rumpf über eine
/// Temp-Datei. Gibt (HTTP-Status, Antworttext) zurück.
pub(crate) fn http(base: &str, method: &str, path: &str, token: Option<&str>, body: Option<&[u8]>, timeout: u64) -> Result<(u16, String), String> {
    let mut cmd = Command::new("curl");
    // -g: keine Platzhalter in der Adresse; --max-filesize: ein fremdes Relay darf uns nicht mit Daten fluten
    cmd.args(["-sS", "-g", "--max-filesize", "16777216", "-m", &timeout.to_string(), "-X", method, "-H", "@-", "-w", "\n%{http_code}"]);
    let body_file = match body {
        Some(b) => {
            let p = std::env::temp_dir().join(format!("ai-cockpit-relay-{}.json", uuid::Uuid::new_v4()));
            write_private(&p, b)?;
            cmd.args(["-H", "Content-Type: application/json", "--data-binary"]);
            cmd.arg(format!("@{}", p.display()));
            Some(p)
        }
        None => None,
    };
    cmd.arg(format!("{base}{path}"));
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    crate::platform::no_console_window(&mut cmd);
    let result = (|| {
        let mut child = cmd.spawn().map_err(|e| format!("curl nicht startbar: {e}"))?;
        {
            let mut stdin = child.stdin.take().ok_or("curl: keine Eingabe")?;
            let header = match token {
                Some(t) => format!("Authorization: Bearer {t}\n"),
                None => "X-Client: ai-cockpit\n".into(),
            };
            stdin.write_all(header.as_bytes()).map_err(|e| e.to_string())?;
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() { "Relay nicht erreichbar".into() } else { format!("Relay nicht erreichbar: {err}") });
        }
        let (body, code) = text.rsplit_once('\n').unwrap_or(("", &text));
        Ok((code.trim().parse().unwrap_or(0), body.to_string()))
    })();
    if let Some(p) = body_file {
        let _ = fs::remove_file(p);
    }
    result
}

// ---------- Aufträge ----------

/// Ein Auftrag vom Handy (Inhalt des entschlüsselten Pakets).
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", rename_all_fields = "camelCase")]
enum Order {
    /// Kopplung mit Einmal-Code aus dem QR-Code
    Pair { token: String, #[serde(default)] name: String },
    /// Neue Kanban-Aufgabe, optional gleich starten
    Task {
        project_id: String,
        title: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        start: bool,
    },
    /// Neue Claude-Sitzung im Projekt mit erster Nachricht
    Session { project_id: String, text: String },
    /// Nachricht an eine laufende Sitzung
    Send { session_id: String, text: String },
    /// Nur Status anfordern (sorgt für einen frischen Upload)
    Ping {},
    /// Sitzung archivieren (beendet den Prozess, Gespräch bleibt im Archiv des Cockpits)
    Archive { session_id: String },
    /// Kanban-Aufgabe als erledigt markieren
    #[serde(rename = "taskDone")]
    TaskDone { task_id: String },
    /// Rückfrage (AskUserQuestion) beantworten: je Frage die gewählten Optionen (0-basiert).
    /// `questions` = Fragetexte, wie das Handy sie sah – passen sie nicht mehr, wird nichts getippt.
    Answer { session_id: String, questions: Vec<String>, answers: Vec<Vec<usize>> },
    /// Diese Sitzung ist auf dem Gerät geöffnet (None = keine mehr): Gespräch im Stand mitschicken
    View {
        #[serde(default)]
        session_id: Option<String>,
    },
    /// Erlaubnis-Abfrage beantworten. `tool` = Abfrage, wie das Gerät sie sah – passt sie nicht mehr, passiert nichts.
    Approve { session_id: String, tool: PendingTool, allow: bool },
    /// Claude anhalten (Esc), nur solange die Sitzung arbeitet
    Stop { session_id: String },
    /// Gerät meldet sich selbst ab
    Unpair {},
    /// Push-Mitteilungen ein- (Token) oder ausschalten (leeres Token)
    Push {
        platform: String,
        #[serde(default)]
        token: String,
        #[serde(default)]
        sandbox: bool,
    },
}

#[derive(Debug, Deserialize)]
struct Message {
    id: String,
    ts: u64,
    #[serde(flatten)]
    cmd: Order,
}

#[derive(Deserialize)]
struct InboxItem {
    id: String,
    env: Envelope,
}

/// Paket prüfen und entschlüsseln. Gibt Gerät und Auftrag zurück; koppelt neue Geräte.
fn accept(r: &mut Remote, env: &Envelope) -> Result<(String, Message), String> {
    let mailbox = r.mailbox();
    let known = r.cfg.devices.iter().find(|d| d.id == env.dev).cloned();
    let peer_pub = match (&known, &env.r#pub) {
        (Some(d), _) => B64U.decode(&d.pub_key).map_err(|_| "Gerät: ungültiger Schlüssel")?,
        (None, Some(p)) if r.pairing_valid() => {
            let raw = B64U.decode(p).map_err(|_| "ungültiger Schlüssel")?;
            if device_id(&raw) != env.dev {
                return Err("Geräte-Kennung passt nicht zum Schlüssel".into());
            }
            raw
        }
        _ => return Err("Paket von unbekanntem Gerät verworfen".into()),
    };
    let plain = open(&r.secret(), &peer_pub, &mailbox, TO_MAC, env)?;
    let msg: Message = serde_json::from_slice(&plain).map_err(|e| format!("Unbekannter Auftrag: {e}"))?;
    let t = now();
    if msg.ts.saturating_add(MAX_AGE) < t || msg.ts > t + 600 {
        return Err("Auftrag zu alt oder Uhrzeit falsch".into());
    }
    if r.cfg.seen.iter().any(|(id, _)| *id == msg.id) {
        return Err("Auftrag schon ausgeführt".into());
    }
    match (&known, &msg.cmd) {
        (Some(_), _) => {}
        (None, Order::Pair { token, name }) => {
            let ok = r.cfg.pairing.as_ref().is_some_and(|p| p.token == *token && p.expires > t);
            if !ok {
                return Err("Kopplungs-Code ungültig oder abgelaufen".into());
            }
            if !r.device_slots_left() {
                return Err("Gerätegrenze des Tarifs erreicht".into());
            }
            let name: String = name.trim().chars().take(60).collect();
            r.cfg.devices.push(Device {
                id: env.dev.clone(),
                name: if name.is_empty() { "Smartphone".into() } else { name },
                pub_key: env.r#pub.clone().unwrap_or_default(),
                added_at: t,
                last_seen: t,
                push: false,
            });
            r.cfg.pairing = None;
            // Dasselbe Gerät war vorher entfernt worden: seinen neuen Stand nicht wieder löschen
            r.cfg.pending_removals.retain(|x| *x != env.dev);
        }
        (None, _) => return Err("Gerät nicht gekoppelt".into()),
    }
    // Erst nach erfolgreicher Prüfung merken, sonst verbrauchten abgelehnte Pakete die Kennung
    r.cfg.seen.retain(|(_, at)| *at + MAX_AGE + 86400 > t);
    r.cfg.seen.push((msg.id.clone(), t));
    if let Some(d) = r.cfg.devices.iter_mut().find(|d| d.id == env.dev) {
        d.last_seen = t;
    }
    r.save()?;
    Ok((env.dev.clone(), msg))
}

fn notify(app: &AppHandle, title: &str, body: &str) {
    let _ = app.notification().builder().title(title).body(body).show();
}

pub(crate) fn short(s: &str, n: usize) -> String {
    let mut t: String = s.chars().take(n).collect();
    if s.chars().count() > n {
        t.push('…');
    }
    t
}

/// Auftrag ausführen. Gibt den Text für die Rückmeldung zurück.
fn execute(app: &AppHandle, dev: &str, dev_name: &str, cmd: Order) -> Result<String, String> {
    match cmd {
        Order::Ping {} => Ok("Verbindung steht".into()),
        Order::Push { platform, token, sandbox } => register_push(app, dev, &platform, &token, sandbox),
        Order::Pair { .. } => {
            notify(app, "Gerät gekoppelt", &format!("„{dev_name}“ kann jetzt Aufträge schicken."));
            Ok(format!("Gekoppelt mit {}", computer_name()))
        }
        Order::Task { project_id, title, description, start } => {
            perform(app, Action::Task { project_id, title, description, start }, true)
        }
        Order::Session { project_id, text } => perform(app, Action::Session { project_id, text }, true),
        Order::Archive { session_id } => perform(app, Action::Archive { session_id }, true),
        Order::TaskDone { task_id } => perform(app, Action::TaskDone { task_id }, true),
        Order::Answer { session_id, questions, answers } => {
            perform(app, Action::Answer { session_id, questions, answers }, true)
        }
        Order::Send { session_id, text } => perform(app, Action::Send { session_id, text }, true),
        Order::View { session_id } => {
            let remote = app.state::<RemoteState>();
            let mut r = remote.0.lock().unwrap();
            match session_id {
                Some(id) => r.views.insert(dev.into(), (id, now() + VIEW_TTL)),
                None => r.views.remove(dev),
            };
            Ok(String::new())
        }
        Order::Approve { session_id, tool, allow } => {
            if !app.state::<RemoteState>().0.lock().unwrap().cfg.allow_approve {
                return Err("Erlaubnis-Abfragen sind dort nicht aus der Ferne freigegeben.".into());
            }
            approve_tool(&app.state::<AppState>().sessions, &session_id, &tool, allow)
        }
        Order::Stop { session_id } => {
            let state = app.state::<AppState>();
            let (info, _) = state.sessions.meta(&session_id).ok_or("Sitzung nicht gefunden (beendet?)")?;
            if info.agent != "claude" || info.status != Status::Working {
                return Err("Claude arbeitet dort gerade nicht.".into());
            }
            state.sessions.write(&session_id, "\x1b")?;
            Ok(format!("„{}“ angehalten", short(&info.title, 60)))
        }
        Order::Unpair {} => {
            forget_device(&mut app.state::<RemoteState>().0.lock().unwrap(), dev)?;
            // War es das letzte Gerät, ruht die Schleife, die das sonst erledigt
            let a = app.clone();
            thread::spawn(move || flush_removals(&a));
            notify(app, "Gerät abgemeldet", &format!("„{dev_name}“ ist nicht mehr gekoppelt."));
            Ok(String::new())
        }
    }
}

/// Aktion im Cockpit, gemeinsam für Handy-Aufträge und den Sprachassistenten (`assistant.rs`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    /// Neue Kanban-Aufgabe, optional gleich starten
    Task { project_id: String, title: String, description: String, start: bool },
    /// Neue Claude-Sitzung im Projekt mit erster Nachricht
    Session { project_id: String, text: String },
    /// Nachricht an eine laufende Claude-Sitzung (geht raus, sobald Claude wartet)
    Send { session_id: String, text: String },
    /// Rückfrage beantworten: je Frage die Optionen (0-basiert); `questions` = Fragetexte zum Abgleich
    Answer { session_id: String, questions: Vec<String>, answers: Vec<Vec<usize>> },
    /// Sitzung archivieren
    Archive { session_id: String },
    /// Kanban-Aufgabe als erledigt markieren
    TaskDone { task_id: String },
    /// Noch nicht gestartete Aufgabe löschen (nur Sprachassistent, kein Handy-Auftrag)
    TaskDelete { task_id: String },
}

/// Aktion ausführen (blockierend: nicht auf dem Haupt-Thread aufrufen). `from_phone`: Mitteilung am
/// Rechner, dass der Auftrag vom Smartphone kam. Gibt die Rückmeldung als Text zurück.
pub(crate) fn perform(app: &AppHandle, action: Action, from_phone: bool) -> Result<String, String> {
    let state = app.state::<AppState>();
    match action {
        Action::Task { project_id, title, description, start } => {
            check_len(&title)?;
            check_len(&description)?;
            if state.store.lock().unwrap().project(&project_id).is_none() {
                return Err("Projekt nicht gefunden".into());
            }
            let t = crate::tasks::create_blocking(app, project_id, title, description)?;
            if from_phone {
                notify(app, "Aufgabe per Fernsteuerung", &short(&t.title, 120));
            }
            if start {
                crate::tasks::start_blocking(app, &t.id)?;
                let _ = app.emit("sessions-changed", ());
                Ok(format!("Aufgabe „{}“ angelegt und gestartet", short(&t.title, 60)))
            } else {
                Ok(format!("Aufgabe „{}“ angelegt", short(&t.title, 60)))
            }
        }
        Action::Session { project_id, text } => {
            check_len(&text)?;
            if text.trim().is_empty() {
                return Err("Bitte eine Nachricht eingeben.".into());
            }
            let name = state.store.lock().unwrap().project(&project_id).map(|p| p.name.clone()).ok_or("Projekt nicht gefunden")?;
            let count = state.sessions.list().iter().filter(|s| s.project_id == project_id).count() + 1;
            let info = crate::start_project_session(
                app.clone(),
                &state,
                project_id,
                "claude".into(),
                format!("{name} Sitzung {count}"),
                Some(text.trim().to_string()),
                (None, None),
                120,
                36,
            )?;
            let _ = app.emit("sessions-changed", ());
            if from_phone {
                notify(app, "Sitzung per Fernsteuerung", &format!("{} gestartet", info.title));
            }
            Ok(format!("{} gestartet", info.title))
        }
        Action::Archive { session_id } => {
            let (info, _) = state.sessions.meta(&session_id).ok_or("Sitzung nicht gefunden (schon beendet?)")?;
            crate::reminders::archive_session(app.clone(), app.state::<AppState>(), session_id, Default::default())?;
            let _ = app.emit("sessions-changed", ());
            Ok(format!("„{}“ archiviert", short(&info.title, 60)))
        }
        Action::TaskDone { task_id } => {
            let t = crate::tasks::set_state_blocking(app, &task_id, crate::tasks::TaskState::Done)?;
            Ok(format!("Aufgabe „{}“ erledigt", short(&t.title, 60)))
        }
        Action::TaskDelete { task_id } => {
            let t = crate::tasks::delete_unstarted_blocking(app, &task_id)?;
            Ok(format!("Aufgabe „{}“ gelöscht", short(&t.title, 60)))
        }
        Action::Answer { session_id, questions, answers } => answer_question(&state.sessions, session_id, questions, answers),
        Action::Send { session_id, text } => {
            check_len(&text)?;
            let text = text.trim().to_string();
            if text.is_empty() {
                return Err("Bitte eine Nachricht eingeben.".into());
            }
            let (info, _) = state.sessions.meta(&session_id).ok_or("Sitzung nicht gefunden (beendet?)")?;
            match info.status {
                Status::Exited => return Err("Die Sitzung ist beendet.".into()),
                Status::NeedsInput => {
                    return Err("Die Sitzung wartet auf eine Rückfrage. Bitte am Rechner beantworten.".into())
                }
                _ => {}
            }
            if info.agent != "claude" {
                return Err("Nachrichten gehen nur an Claude-Sitzungen.".into());
            }
            let sessions = state.sessions.clone();
            let title = info.title.clone();
            thread::spawn(move || send_when_ready(&sessions, &session_id, &text));
            Ok(if info.status == Status::Waiting {
                format!("An „{title}“ geschickt")
            } else {
                format!("„{title}“ arbeitet noch – Nachricht geht raus, sobald Claude fertig ist")
            })
        }
    }
}

/// Entfernte Geräte beim Relay löschen; was nicht klappt, bleibt für den nächsten Versuch stehen.
fn flush_removals(app: &AppHandle) {
    let remote = app.state::<RemoteState>();
    let (ids, base, token, mailbox) = {
        let r = remote.0.lock().unwrap();
        if r.cfg.pending_removals.is_empty() {
            return;
        }
        (r.cfg.pending_removals.clone(), r.base_url(), r.cfg.token.clone(), r.mailbox())
    };
    for id in ids {
        if let Ok((200..=299 | 404, _)) = http(&base, "DELETE", &format!("/api/status/{mailbox}/{id}"), Some(&token), None, 15) {
            let mut r = remote.0.lock().unwrap();
            r.cfg.pending_removals.retain(|x| *x != id);
            let _ = r.save();
        }
    }
}

/// Push-Token eines Geräts beim Relay hinterlegen (oder entfernen, wenn `token` leer ist).
fn register_push(app: &AppHandle, dev: &str, platform: &str, token: &str, sandbox: bool) -> Result<String, String> {
    if platform != "ios" && platform != "android" {
        return Err("Unbekannte Plattform".into());
    }
    let remote = app.state::<RemoteState>();
    let (base, rtoken, mailbox, allowed) = {
        let r = remote.0.lock().unwrap();
        (r.base_url(), r.cfg.token.clone(), r.mailbox(), r.plan.as_ref().map_or(true, |p| p.push))
    };
    let path = format!("/api/push/{mailbox}/{dev}");
    let on = !token.is_empty();
    let (code, body) = if on {
        let reg = serde_json::json!({ "platform": platform, "token": token, "sandbox": sandbox });
        http(&base, "PUT", &path, Some(&rtoken), Some(reg.to_string().as_bytes()), 15)?
    } else {
        http(&base, "DELETE", &path, Some(&rtoken), None, 15)?
    };
    if !(200..300).contains(&code) {
        return Err(format!("Relay: HTTP {code} {}", short(body.trim(), 120)));
    }
    let mut r = remote.0.lock().unwrap();
    if let Some(d) = r.cfg.devices.iter_mut().find(|d| d.id == dev) {
        d.push = on;
    }
    r.save()?;
    Ok(match (on, allowed) {
        (false, _) => "Mitteilungen ausgeschaltet".into(),
        (true, true) => "Mitteilungen eingeschaltet".into(),
        (true, false) => "Mitteilungen eingerichtet, beim Relay aber nicht freigeschaltet".into(),
    })
}

/// Verschlüsselte Mitteilung an alle Geräte mit Push schicken (`mobile/PROTOKOLL.md`).
/// Gibt `false` zurück, wenn das Relay bremst (429) – dann eine Weile nichts schicken.
fn send_push(app: &AppHandle, kind: &str, title: &str, body: &str, session_id: &str) -> bool {
    let remote = app.state::<RemoteState>();
    let (devices, secret, mailbox, token, base) = {
        let r = remote.0.lock().unwrap();
        if !r.active() || r.plan.as_ref().is_some_and(|p| !p.push) {
            return true;
        }
        let devs: Vec<Device> = r.cfg.devices.iter().filter(|d| d.push).cloned().collect();
        (devs, r.secret(), r.mailbox(), r.cfg.token.clone(), r.base_url())
    };
    let payload = serde_json::json!({
        "kind": kind, "title": short(title, 80), "body": short(body, 160), "sessionId": session_id, "ts": now(),
    });
    for d in devices {
        let Ok(peer) = B64U.decode(&d.pub_key) else { continue };
        let Ok(env) = seal(&secret, &peer, &mailbox, &d.id, TO_PHONE, payload.to_string().as_bytes()) else { continue };
        let req = serde_json::json!({ "env": env }).to_string();
        match http(&base, "POST", &format!("/api/push/{mailbox}/{}", d.id), Some(&token), Some(req.as_bytes()), 20) {
            Ok((402, _)) => {
                // Nicht im Tarif: bis zur nächsten Tarif-Abfrage nicht weiter versuchen
                if let Some(p) = remote.0.lock().unwrap().plan.as_mut() {
                    p.push = false;
                }
                return true;
            }
            Ok((429, _)) => return false,
            Ok((404 | 410, _)) => {
                // Gerät hat kein gültiges Token mehr (App gelöscht o. Ä.)
                let mut r = remote.0.lock().unwrap();
                if let Some(x) = r.cfg.devices.iter_mut().find(|x| x.id == d.id) {
                    x.push = false;
                }
                let _ = r.save();
            }
            Ok((code, body)) if !(200..300).contains(&code) => eprintln!("Push: HTTP {code} {}", short(body.trim(), 120)),
            Err(e) => eprintln!("Push: {e}"),
            _ => {}
        }
    }
    true
}

/// Eine fällige Mitteilung (wird im eigenen Thread verschickt, damit das Hochladen des Stands nicht wartet).
struct PushEvent {
    kind: &'static str,
    title: String,
    body: String,
    session_id: String,
}

/// Statuswechsel der Sitzungen beobachten und als Mitteilung melden:
/// Rückfrage (→ needs_input) und fertig (arbeitet → wartet).
struct PushWatch {
    last: HashMap<String, Status>,
    started: bool,
    /// Zuletzt gemeldet je Sitzung (gegen Flut, z. B. viele Berechtigungsfragen hintereinander)
    sent: HashMap<String, u64>,
    tx: std::sync::mpsc::Sender<PushEvent>,
}

/// Höchstens eine Mitteilung je Sitzung in dieser Zeit (Sekunden).
const PUSH_GAP: u64 = 60;

impl PushWatch {
    /// Fernsteuerung aus: alles vergessen, sonst gäbe es nach dem Einschalten falsche „fertig“-Meldungen.
    fn reset(&mut self) {
        self.last.clear();
        self.started = false;
    }

    fn tick(&mut self, app: &AppHandle) {
        let state = app.state::<AppState>();
        let sessions = state.sessions.list();
        let nodes = state.store.lock().unwrap().nodes.clone();
        let mut events = vec![];
        for s in &sessions {
            let prev = self.last.get(&s.id).copied();
            if self.started && s.agent == "claude" && !s.temporary {
                if s.status == Status::NeedsInput && prev != Some(Status::NeedsInput) {
                    events.push(("needs_input", s, "Claude hat eine Rückfrage"));
                } else if s.status == Status::Waiting && prev == Some(Status::Working) {
                    events.push(("done", s, "Claude ist fertig"));
                }
            }
        }
        let t = now();
        for (kind, s, what) in events {
            if self.sent.get(&s.id).is_some_and(|at| at + PUSH_GAP > t) {
                continue;
            }
            self.sent.insert(s.id.clone(), t);
            let _ = self.tx.send(PushEvent {
                kind,
                title: project_path(&nodes, &s.project_id),
                body: format!("{}: {what}", s.title),
                session_id: s.id.clone(),
            });
        }
        self.sent.retain(|_, at| *at + PUSH_GAP > t);
        self.last = sessions.iter().map(|s| (s.id.clone(), s.status)).collect();
        self.started = true;
    }
}

/// Tarif beim Relay abfragen (höchstens alle `PLAN_EVERY` Sekunden, `force` sofort).
fn refresh_plan(app: &AppHandle, force: bool) {
    let remote = app.state::<RemoteState>();
    let (base, token, mailbox) = {
        let r = remote.0.lock().unwrap();
        if !force && r.plan_at + PLAN_EVERY > now() {
            return;
        }
        (r.base_url(), r.cfg.token.clone(), r.mailbox())
    };
    let plan = match http(&base, "GET", &format!("/api/plan/{mailbox}"), Some(&token), None, 15) {
        Ok((200, body)) => serde_json::from_str::<Plan>(&body).ok(),
        // Relay ohne Tarife (ältere Version): alles erlaubt
        Ok((404, _)) => None,
        _ => {
            // Relay gestört: in einer Minute erneut, nicht bei jedem Durchlauf
            let mut r = remote.0.lock().unwrap();
            r.plan_at = now().saturating_sub(PLAN_EVERY) + 60;
            return;
        }
    };
    let mut r = remote.0.lock().unwrap();
    let differs = format!("{:?}", r.plan) != format!("{plan:?}");
    r.plan = plan;
    r.plan_at = now();
    drop(r);
    if differs {
        changed(app);
    }
}

// Netzwerk-Befehle async, damit ein langsames Relay die Oberfläche nicht einfriert
#[tauri::command]
pub async fn remote_refresh_plan(app: AppHandle) -> Result<RemoteInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        refresh_plan(&app, true);
        info(&app.state::<RemoteState>().0.lock().unwrap())
    })
    .await
    .map_err(|e| e.to_string())
}

/// Link ins Kundenportal (Abo kündigen, Zahlungsart, Rechnungen).
#[tauri::command]
pub async fn remote_portal_url(app: AppHandle) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || portal_url(&app)).await.map_err(|e| e.to_string())?
}

fn portal_url(app: &AppHandle) -> Result<String, String> {
    let (base, token, mailbox) = {
        let r = app.state::<RemoteState>();
        let r = r.0.lock().unwrap();
        (r.base_url(), r.cfg.token.clone(), r.mailbox())
    };
    let (code, body) = http(&base, "GET", &format!("/api/plan/{mailbox}/portal"), Some(&token), None, 20)?;
    if code != 200 {
        return Err(format!("Abo-Verwaltung nicht erreichbar (HTTP {code})"));
    }
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    let url = v["url"].as_str().ok_or("Keine Adresse erhalten")?;
    if !url.starts_with("https://") {
        return Err("Ungültige Adresse".into());
    }
    Ok(url.to_string())
}

pub(crate) fn check_len(s: &str) -> Result<(), String> {
    if s.chars().count() > MAX_TEXT {
        Err("Text zu lang".into())
    } else {
        Ok(())
    }
}

/// Steuerzeichen entfernen: Vom Handy kommt nur Text. Escape-Folgen könnten sonst z. B. den
/// Erlaubnis-Modus von Claude umschalten (Umschalt+Tab), abbrechen (Strg+C) oder das „Einfügen“ beenden.
pub(crate) fn clean_text(text: &str) -> String {
    text.replace("\r\n", "\n")
        .chars()
        .filter(|&c| c == '\n' || c == '\t' || !(c.is_control() || ('\u{80}'..='\u{9f}').contains(&c)))
        .collect()
}

/// Text in die Sitzung schreiben, sobald Claude auf eine Eingabe wartet (höchstens 30 min).
/// Mehrzeiliges als „Einfügen“ (Bracketed Paste), damit Zeilenumbrüche nicht vorzeitig abschicken.
/// Tastenfolge für eine Antwort auf AskUserQuestion (geprüft mit Claude Code 2.1.347):
/// je Frage die Ziffer der Option (Einfachauswahl springt damit weiter), bei Mehrfachauswahl Ziffern zum
/// Umschalten und → zur nächsten Frage; am Ende Enter auf „Submit answers“ – außer bei genau einer
/// Frage mit Einfachauswahl, die schon mit der Ziffer abgeschickt ist.
fn answer_keys(
    current: &[crate::sessions::Question],
    seen: &[String],
    answers: &[Vec<usize>],
) -> Result<Vec<&'static str>, String> {
    const DIGITS: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
    if current.iter().map(|q| q.question.trim()).ne(seen.iter().map(|q| q.trim())) {
        return Err("Die Rückfrage hat sich geändert – bitte neu ansehen.".into());
    }
    if answers.len() != current.len() {
        return Err("Bitte jede Frage beantworten.".into());
    }
    let mut keys = vec![];
    for (q, a) in current.iter().zip(answers) {
        if a.is_empty() || a.iter().any(|&i| i >= q.options.len() || i >= DIGITS.len()) {
            return Err(format!("Ungültige Auswahl bei „{}“", short(&q.question, 60)));
        }
        if q.multi_select {
            let mut a = a.clone();
            a.sort_unstable();
            a.dedup();
            keys.extend(a.iter().map(|&i| DIGITS[i]));
            keys.push("\x1b[C");
        } else {
            if a.len() != 1 {
                return Err(format!("Bei „{}“ geht nur eine Antwort", short(&q.question, 60)));
            }
            keys.push(DIGITS[a[0]]);
        }
    }
    if current.len() > 1 || current[0].multi_select {
        keys.push("\r");
    }
    Ok(keys)
}

/// Rückfrage (AskUserQuestion) beantworten: Handy und Chatfenster. `questions` = die Fragetexte, die der
/// Antwortende gesehen hat (Schutz gegen eine inzwischen andere Frage), `answers` = gewählte Optionen je Frage.
pub(crate) fn answer_question(
    sessions: &crate::sessions::Sessions,
    session_id: String,
    questions: Vec<String>,
    answers: Vec<Vec<usize>>,
) -> Result<String, String> {
    let (info, _) = sessions.meta(&session_id).ok_or("Sitzung nicht gefunden (beendet?)")?;
    if info.status != Status::NeedsInput || info.questions.is_empty() {
        return Err("Die Rückfrage ist schon beantwortet.".into());
    }
    let keys = answer_keys(&info.questions, &questions, &answers)?;
    // Dieselbe Rückfrage nur einmal beantworten (doppelt gesendet, zwei Geräte): sonst landen die
    // Tasten der zweiten Antwort in der nächsten Frage oder im Eingabefeld.
    {
        static ANSWERED: Mutex<Vec<(String, Vec<String>, u64)>> = Mutex::new(Vec::new());
        let mut done = ANSWERED.lock().unwrap_or_else(|e| e.into_inner());
        let t = now();
        done.retain(|(_, _, at)| *at + 600 > t);
        if done.iter().any(|(id, q, _)| *id == session_id && *q == questions) {
            return Err("Diese Rückfrage wurde schon beantwortet.".into());
        }
        done.push((session_id.clone(), questions.clone(), t));
    }
    let sessions = sessions.clone();
    let title = info.title.clone();
    thread::spawn(move || {
        // Einzeln mit Pause tippen, sonst verschluckt Claude Code Tasten beim Umschalten der Fragen
        for k in keys {
            if sessions.meta(&session_id).map(|(i, _)| i.status) != Some(Status::NeedsInput) {
                return;
            }
            let _ = sessions.write(&session_id, k);
            thread::sleep(Duration::from_millis(400));
        }
    });
    Ok(format!("Antwort an „{title}“ geschickt"))
}

/// Passt die Abfrage noch zu der, die das Gerät gesehen hat?
fn same_request(status: Status, asking: bool, pending: Option<&PendingTool>, tool: &PendingTool) -> bool {
    status == Status::NeedsInput && !asking && pending == Some(tool)
}

/// Erlaubnis-Abfrage beantworten wie im Chatfenster: Enter = erste Möglichkeit („Ja“), Esc = ablehnen.
fn approve_tool(
    sessions: &crate::sessions::Sessions,
    session_id: &str,
    tool: &PendingTool,
    allow: bool,
) -> Result<String, String> {
    let (info, _) = sessions.meta(session_id).ok_or("Sitzung nicht gefunden (beendet?)")?;
    if !same_request(info.status, !info.questions.is_empty(), info.pending_tool.as_ref(), tool) {
        return Err("Die Abfrage ist schon beantwortet oder hat sich geändert.".into());
    }
    // Der Status wechselt erst, wenn das Werkzeug fertig ist: eine zweite Antwort auf dieselbe Abfrage
    // (doppelt geklickt, zwei Geräte) träfe sonst schon das laufende Werkzeug.
    {
        static LAST: Mutex<Vec<(String, PendingTool, u64)>> = Mutex::new(Vec::new());
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        let t = now();
        last.retain(|(_, _, at)| *at + 10 > t);
        if last.iter().any(|(id, x, _)| id == session_id && x == tool) {
            return Err("Diese Abfrage wurde gerade schon beantwortet.".into());
        }
        last.push((session_id.to_string(), tool.clone(), t));
    }
    sessions.write(session_id, if allow { "\r" } else { "\x1b" })?;
    Ok(format!("{}: {}", if allow { "Erlaubt" } else { "Abgelehnt" }, short(&tool.name, 60)))
}

fn send_when_ready(sessions: &crate::sessions::Sessions, id: &str, text: &str) {
    for _ in 0..3600 {
        match sessions.meta(id).map(|(i, _)| i.status) {
            Some(Status::Waiting) => break,
            Some(Status::Exited) | Some(Status::NeedsInput) | None => return,
            _ => thread::sleep(Duration::from_millis(500)),
        }
    }
    if sessions.meta(id).map(|(i, _)| i.status) != Some(Status::Waiting) {
        return;
    }
    let _ = sessions.submit_text(id, text);
}

fn handle(app: &AppHandle, env: &Envelope) {
    let remote = app.state::<RemoteState>();
    let accepted = accept(&mut remote.0.lock().unwrap(), env);
    match accepted {
        Ok((dev, msg)) => {
            let name = {
                let r = remote.0.lock().unwrap();
                r.cfg.devices.iter().find(|d| d.id == dev).map(|d| d.name.clone()).unwrap_or_default()
            };
            // „Geöffnet“ kommt alle paar Minuten: kein Ergebnis melden, sonst verdrängt es die echten
            let quiet = matches!(msg.cmd, Order::View { .. } | Order::Unpair {});
            let res = execute(app, &dev, &name, msg.cmd);
            let mut r = remote.0.lock().unwrap();
            match res {
                _ if quiet => {}
                Ok(t) => r.result(&msg.id, &dev, true, t),
                Err(e) => r.result(&msg.id, &dev, false, e),
            }
            // Gleich einen frischen Stand hochladen
            r.uploaded.remove(&dev);
            drop(r);
            changed(app);
        }
        Err(e) => eprintln!("Relay: {e}"),
    }
}

// ---------- Status fürs Handy ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusProject {
    id: String,
    path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusSession {
    id: String,
    project_id: String,
    title: String,
    agent: String,
    status: Status,
    last_activity: u64,
    questions: Vec<crate::sessions::Question>,
    /// Werkzeug, für das Claude gerade eine Erlaubnis braucht
    #[serde(skip_serializing_if = "Option::is_none")]
    pending_tool: Option<PendingTool>,
    /// Letzte Antwort von Claude (gekürzt)
    reply: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct StatusTask {
    id: String,
    project_id: String,
    title: String,
    state: crate::tasks::TaskState,
    session_id: Option<String>,
    merged: bool,
    /// Im Kanban archiviert (erledigt und weggeräumt) – die Apps blenden sie aus
    archived: bool,
}

fn project_path(nodes: &[crate::store::Node], id: &str) -> String {
    let mut parts = vec![];
    let mut cur = nodes.iter().find(|n| n.id == id);
    while let Some(n) = cur {
        parts.push(n.name.clone());
        cur = n.parent_id.as_deref().and_then(|p| nodes.iter().find(|x| x.id == p));
        if parts.len() > 20 {
            break;
        }
    }
    parts.reverse();
    parts.join(" / ")
}

/// Zwischenspeicher für `last_reply`: Gesprächs-ID → (Pfad, Dateigröße, Antwort).
/// Der Status wird alle paar Sekunden gebaut; gelesen wird nur, wenn die Datei gewachsen ist.
static REPLIES: Mutex<Option<HashMap<String, (PathBuf, u64, Option<String>)>>> = Mutex::new(None);

/// Letzte Textantwort von Claude aus der Verlaufsdatei (nur das Ende der Datei wird gelesen).
pub(crate) fn last_reply(claude_id: &str) -> Option<String> {
    let cached = REPLIES.lock().unwrap().as_ref().and_then(|m| m.get(claude_id).cloned());
    let path = match &cached {
        Some((p, _, _)) if p.is_file() => p.clone(),
        _ => claude_transcript_path(claude_id)?,
    };
    let len = fs::metadata(&path).ok()?.len();
    if let Some((_, l, reply)) = &cached {
        if *l == len {
            return reply.clone();
        }
    }
    let reply = read_last_reply(&path, len);
    REPLIES
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(claude_id.to_string(), (path, len, reply.clone()));
    reply
}

fn read_last_reply(path: &PathBuf, len: u64) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    let start = len.saturating_sub(512 * 1024);
    f.seek(SeekFrom::Start(start)).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    let text = String::from_utf8_lossy(&buf);
    for line in text.lines().rev() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        if v["type"] != "assistant" {
            continue;
        }
        let parts: Vec<&str> = v["message"]["content"]
            .as_array()
            .map(|a| a.iter().filter(|c| c["type"] == "text").filter_map(|c| c["text"].as_str()).collect())
            .unwrap_or_default();
        let joined = parts.join("\n").trim().to_string();
        if !joined.is_empty() {
            let n = joined.chars().count();
            // Ende behalten: Dort steht meist das Ergebnis bzw. die Frage
            return Some(if n > 4000 { format!("…{}", joined.chars().skip(n - 4000).collect::<String>()) } else { joined });
        }
    }
    None
}

/// Stand aller Projekte, Sitzungen (mit letzter Antwort) und Aufgaben; auch Lagebild des Sprachassistenten.
pub(crate) fn snapshot(app: &AppHandle) -> serde_json::Value {
    let state = app.state::<AppState>();
    let nodes = state.store.lock().unwrap().nodes.clone();
    let mut projects: Vec<StatusProject> = nodes
        .iter()
        .filter(|n| n.kind == crate::store::NodeKind::Project)
        .map(|n| StatusProject { id: n.id.clone(), path: project_path(&nodes, &n.id) })
        .collect();
    projects.sort_by_key(|p| p.path.to_lowercase());
    let sessions: Vec<StatusSession> = state
        .sessions
        .list()
        .into_iter()
        .map(|s| {
            let claude_id = state.sessions.meta(&s.id).and_then(|(_, c)| c);
            StatusSession {
                reply: if s.agent == "claude" { claude_id.as_deref().and_then(last_reply) } else { None },
                id: s.id,
                project_id: s.project_id,
                title: s.title,
                agent: s.agent,
                status: s.status,
                last_activity: s.last_activity,
                pending_tool: if s.status == Status::NeedsInput && s.questions.is_empty() { s.pending_tool } else { None },
                questions: s.questions,
            }
        })
        .collect();
    let tasks: Vec<StatusTask> = state
        .tasks
        .lock()
        .unwrap()
        .tasks
        .iter()
        .rev()
        // Archivierte Aufgaben nicht (im Cockpit standardmäßig ausgeblendet)
        .filter(|t| !t.archived)
        // Offene Aufgaben immer, erledigte nur die letzten 30 (der Stand darf beim Relay höchstens 1 MB groß sein)
        .filter({
            let mut done = 0;
            move |t| t.state != crate::tasks::TaskState::Done || { done += 1; done <= 30 }
        })
        .map(|t| StatusTask {
            id: t.id.clone(),
            project_id: t.project_id.clone(),
            title: short(&t.title, 200),
            state: t.state,
            session_id: t.session_id.clone(),
            merged: t.merged,
            archived: t.archived,
        })
        .collect();
    let tasks: Vec<StatusTask> = tasks.into_iter().rev().collect(); // wieder in der ursprünglichen Reihenfolge
    serde_json::json!({ "projects": projects, "sessions": sessions, "tasks": tasks })
}

/// Stand für jedes Gerät hochladen, wenn er sich geändert hat (spätestens jede Minute).
/// Gibt `false` zurück, wenn das Relay nicht erreichbar war.
fn upload_status(app: &AppHandle) -> bool {
    let remote = app.state::<RemoteState>();
    let (active, devices, push_allowed) = {
        let r = remote.0.lock().unwrap();
        (r.active(), r.cfg.devices.clone(), r.plan.as_ref().map_or(true, |p| p.push))
    };
    if !active || devices.is_empty() {
        return true;
    }
    let mut ok = true;
    let base_snapshot = snapshot(app);
    let name = computer_name();
    for d in devices {
        let (secret, mailbox, token, base, results, last, view, approve) = {
            let r = remote.0.lock().unwrap();
            let results: Vec<CmdResult> = r.results.iter().filter(|x| x.dev == d.id).cloned().collect();
            (r.secret(), r.mailbox(), r.cfg.token.clone(), r.base_url(), results, r.uploaded.get(&d.id).cloned(),
                r.views.get(&d.id).filter(|(_, until)| *until > now()).map(|(s, _)| s.clone()), r.cfg.allow_approve)
        };
        let mut body = base_snapshot.clone();
        body["results"] = serde_json::to_value(&results).unwrap_or_default();
        body["computer"] = name.clone().into();
        body["push"] = serde_json::json!({ "enabled": d.push, "allowed": push_allowed });
        body["canApprove"] = approve.into();
        if let Some(chat) = view.and_then(|s| crate::chat::recent(&app.state::<AppState>(), &s, MAX_CHAT)) {
            if body.to_string().len() + chat.to_string().len() <= MAX_STATUS {
                body["chat"] = chat;
            }
        }
        let fingerprint = Sha256::digest(body.to_string().as_bytes()).to_vec();
        let t = now();
        if let Some((fp, at)) = &last {
            if *fp == fingerprint && at + 60 > t {
                continue;
            }
        }
        body["ts"] = t.into();
        let Ok(peer) = B64U.decode(&d.pub_key) else { continue };
        let Ok(env) = seal(&secret, &peer, &mailbox, &d.id, TO_PHONE, body.to_string().as_bytes()) else { continue };
        let json = serde_json::to_vec(&env).unwrap_or_default();
        match http(&base, "PUT", &format!("/api/status/{mailbox}/{}", d.id), Some(&token), Some(&json), 20) {
            Ok((200..=299, _)) => {
                remote.0.lock().unwrap().uploaded.insert(d.id.clone(), (fingerprint, t));
            }
            Ok((402, _)) => {
                // Mehr Geräte als im Tarif: nicht als Verbindungsfehler behandeln, erst in einer Minute wieder
                remote.0.lock().unwrap().uploaded.insert(d.id.clone(), (fingerprint.clone(), t));
                set_error(app, Some(format!("„{}“ ist über der Gerätegrenze deines Tarifs.", d.name)));
            }
            Ok((code, body)) => {
                ok = false;
                set_error(app, Some(format!("Status-Upload: HTTP {code} {}", short(body.trim(), 120))))
            }
            Err(e) => {
                ok = false;
                set_error(app, Some(e))
            }
        }
    }
    ok
}

fn set_error(app: &AppHandle, err: Option<String>) {
    let remote = app.state::<RemoteState>();
    let mut r = remote.0.lock().unwrap();
    let was = r.last_error.clone();
    if err.is_none() {
        r.last_contact = now();
    }
    r.last_error = err;
    let differs = was != r.last_error;
    drop(r);
    if differs {
        changed(app);
    }
}

/// Postfach abholen (Long-Polling), Aufträge ausführen und löschen.
/// Höchstens so viele Aufträge je Abholung bearbeiten.
const MAX_ITEMS: usize = 50;

fn poll_once(app: &AppHandle) -> Result<(), String> {
    let (base, token, mailbox) = {
        let r = app.state::<RemoteState>();
        let r = r.0.lock().unwrap();
        (r.base_url(), r.cfg.token.clone(), r.mailbox())
    };
    let (code, body) = http(&base, "GET", &format!("/api/inbox/{mailbox}?wait={WAIT_SECS}"), Some(&token), None, WAIT_SECS + 15)?;
    if code != 200 {
        return Err(format!("Relay antwortet mit HTTP {code}: {}", short(body.trim(), 120)));
    }
    let items: Vec<InboxItem> = serde_json::from_str(&body).map_err(|e| format!("Relay: unerwartete Antwort ({e})"))?;
    set_error(app, None);
    for item in items.into_iter().take(MAX_ITEMS) {
        handle(app, &item.env);
        let _ = http(&base, "DELETE", &format!("/api/inbox/{mailbox}/{}", item.id), Some(&token), None, 15);
    }
    Ok(())
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    app.manage(RemoteState(Mutex::new(Remote::load(data_dir.join("remote.json")))));

    let a = app.clone();
    thread::spawn(move || loop {
        let active = a.state::<RemoteState>().0.lock().unwrap().active();
        if !active {
            thread::sleep(Duration::from_secs(3));
            continue;
        }
        let started = std::time::Instant::now();
        if let Err(e) = poll_once(&a) {
            set_error(&a, Some(e));
            thread::sleep(Duration::from_secs(20));
        } else if started.elapsed() < Duration::from_secs(2) {
            // Antwortet das Relay sofort (z. B. fehlerhaft), nicht im Kreis fragen
            thread::sleep(Duration::from_secs(2));
        }
    });

    let a = app.clone();
    let (tx, rx) = std::sync::mpsc::channel::<PushEvent>();
    let p = app.clone();
    thread::spawn(move || {
        let mut pause_until = 0;
        for e in rx {
            if now() < pause_until {
                continue; // Relay bremst: verwerfen statt stauen
            }
            if !send_push(&p, e.kind, &e.title, &e.body, &e.session_id) {
                pause_until = now() + 10 * 60;
            }
        }
    });
    thread::spawn(move || {
        let mut watch = PushWatch { last: HashMap::new(), started: false, sent: HashMap::new(), tx };
        loop {
            thread::sleep(Duration::from_secs(4));
            if a.state::<RemoteState>().0.lock().unwrap().active() {
                refresh_plan(&a, false);
                watch.tick(&a);
                flush_removals(&a);
            } else {
                watch.reset();
            }
            if !upload_status(&a) {
                thread::sleep(Duration::from_secs(20));
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_relay_und_tarif() {
        let (mut r, ..) = remote_mit_kopplung();
        assert_eq!(relay_address(), DEFAULT_RELAY);
        r.relay = "https://eigenes.example".into();
        assert_eq!(r.base_url(), "https://eigenes.example");
        // Kopplungs-Link unter /pair (Universal/App Links der Handy-Apps)
        r.cfg.pairing = Some(Pairing { token: "x".into(), expires: now() + 60 });
        assert!(r.pair_link().unwrap().0.starts_with("https://eigenes.example/pair#pair="));
        // Tarif mit Gerätegrenze
        assert!(r.device_slots_left());
        r.plan = serde_json::from_str(r#"{"plans":true,"pro":false,"devices":1,"push":false,"checkout":null}"#).ok();
        assert!(r.device_slots_left(), "noch kein Gerät");
        r.cfg.devices.push(Device { id: "d".into(), name: "x".into(), pub_key: String::new(), added_at: 0, last_seen: 0, push: false });
        assert!(!r.device_slots_left(), "ein Gerät ist schon gekoppelt");
        r.plan = serde_json::from_str(r#"{"plans":false,"pro":true,"devices":null,"push":true}"#).ok();
        assert!(r.device_slots_left());
        // Push-Auftrag
        let m: Message = serde_json::from_str(r#"{"id":"p","ts":1,"type":"push","platform":"ios","token":"ab12","sandbox":true}"#).unwrap();
        assert!(matches!(m.cmd, Order::Push { ref platform, sandbox: true, .. } if platform == "ios"));
    }

    #[test]
    fn eingaben_pruefen() {
        assert_eq!(clean_text("a\x1b[201~b\x1b[Z\x03\u{9b}c\r\nd\te"), "a[201~b[Zc\nd\te");
        assert!(url_allowed("https://relay.example.com"));
        assert!(url_allowed("http://localhost:8787"));
        assert!(url_allowed("http://127.0.0.1"));
        assert!(!url_allowed("http://localhost.example.com"));
        assert!(!url_allowed("http://127.0.0.1.example.com:80"));
        assert!(!url_allowed("ftp://relay"));
    }

    #[test]
    fn hin_und_zurueck() {
        let mac = SecretKey::random(&mut OsRng);
        let phone = SecretKey::random(&mut OsRng);
        let mac_pub = mac.public_key().to_encoded_point(false).as_bytes().to_vec();
        let phone_pub = phone.public_key().to_encoded_point(false).as_bytes().to_vec();
        let dev = device_id(&phone_pub);
        let env = seal(&phone, &mac_pub, "box", &dev, TO_MAC, b"{\"x\":1}").unwrap();
        assert_eq!(open(&mac, &phone_pub, "box", TO_MAC, &env).unwrap(), b"{\"x\":1}");
        // Falsche Richtung, falsches Postfach oder fremder Schlüssel scheitern
        assert!(open(&mac, &phone_pub, "box", TO_PHONE, &env).is_err());
        assert!(open(&mac, &phone_pub, "andere", TO_MAC, &env).is_err());
        let fremd = SecretKey::random(&mut OsRng);
        assert!(open(&fremd, &phone_pub, "box", TO_MAC, &env).is_err());
        // Veränderter Chiffretext scheitert
        let mut kaputt = env.clone();
        let mut ct = B64U.decode(&kaputt.ct).unwrap();
        ct[0] ^= 1;
        kaputt.ct = B64U.encode(ct);
        assert!(open(&mac, &phone_pub, "box", TO_MAC, &kaputt).is_err());
    }

    fn remote_mit_kopplung() -> (Remote, SecretKey, Vec<u8>, String) {
        let dir = std::env::temp_dir().join(format!("aic-remote-{}", uuid::Uuid::new_v4()));
        let mut r = Remote::load(dir.join("remote.json"));
        r.cfg.enabled = true;
        r.relay = "https://relay.example".into();
        r.cfg.pairing = Some(Pairing { token: "code".into(), expires: now() + 60 });
        let phone = SecretKey::random(&mut OsRng);
        let phone_pub = phone.public_key().to_encoded_point(false).as_bytes().to_vec();
        let dev = device_id(&phone_pub);
        (r, phone, phone_pub, dev)
    }

    fn paket(r: &Remote, phone: &SecretKey, phone_pub: &[u8], dev: &str, msg: serde_json::Value, mit_pub: bool) -> Envelope {
        let mut env = seal(phone, &r.public_raw(), &r.mailbox(), dev, TO_MAC, msg.to_string().as_bytes()).unwrap();
        if mit_pub {
            env.r#pub = Some(B64U.encode(phone_pub));
        }
        env
    }

    #[test]
    fn koppeln_und_auftraege_pruefen() {
        let (mut r, phone, phone_pub, dev) = remote_mit_kopplung();
        // Ohne Kopplung: Aufträge werden verworfen
        let t = now();
        let auftrag = serde_json::json!({"id":"a1","ts":t,"type":"ping"});
        assert!({ let p = paket(&r, &phone, &phone_pub, &dev, auftrag.clone(), true); accept(&mut r, &p) }.is_err());
        // Falscher Code
        let falsch = serde_json::json!({"id":"p0","ts":t,"type":"pair","token":"nein","name":"Handy"});
        assert!({ let p = paket(&r, &phone, &phone_pub, &dev, falsch, true); accept(&mut r, &p) }.is_err());
        assert!(r.cfg.devices.is_empty());
        // Richtiger Code koppelt und verbraucht ihn
        let pair = serde_json::json!({"id":"p1","ts":t,"type":"pair","token":"code","name":"Handy"});
        let (d, _) = { let p = paket(&r, &phone, &phone_pub, &dev, pair, true); accept(&mut r, &p) }.unwrap();
        assert_eq!(d, dev);
        assert_eq!(r.cfg.devices.len(), 1);
        assert!(r.cfg.pairing.is_none());
        // Jetzt gehen Aufträge (ohne mitgeschickten Schlüssel)
        let (_, m) = { let p = paket(&r, &phone, &phone_pub, &dev, auftrag.clone(), false); accept(&mut r, &p) }.unwrap();
        assert!(matches!(m.cmd, Order::Ping {}));
        // Wiederholung desselben Auftrags wird abgelehnt
        assert!({ let p = paket(&r, &phone, &phone_pub, &dev, auftrag, false); accept(&mut r, &p) }.is_err());
        // Zu alt
        let alt = serde_json::json!({"id":"a2","ts":t - MAX_AGE - 10,"type":"ping"});
        assert!({ let p = paket(&r, &phone, &phone_pub, &dev, alt, false); accept(&mut r, &p) }.is_err());
        // Zweites Gerät ohne offene Kopplung: abgelehnt
        let (_, p2, p2_pub, dev2) = remote_mit_kopplung();
        let pair2 = serde_json::json!({"id":"p2","ts":t,"type":"pair","token":"code","name":"X"});
        assert!({ let p = paket(&r, &p2, &p2_pub, &dev2, pair2, true); accept(&mut r, &p) }.is_err());
        let _ = fs::remove_dir_all(r.path.parent().unwrap());
    }

    /// Gegen einen laufenden Relay-Server (`Relay aus dem privaten Repo`):
    /// `AIC_RELAY=http://127.0.0.1:8787 cargo test relay_ende_zu_ende -- --ignored`
    #[test]
    #[ignore]
    fn relay_ende_zu_ende() {
        let base = std::env::var("AIC_RELAY").unwrap_or("http://127.0.0.1:8787".into());
        let (mut r, phone, phone_pub, dev) = remote_mit_kopplung();
        r.relay = base.clone();
        let (mailbox, token) = (r.mailbox(), r.cfg.token.clone());
        // Unbekanntes Postfach nimmt nichts an; das Cockpit legt es mit dem ersten Abholen an
        let (code, _) = http(&base, "POST", &format!("/api/inbox/{mailbox}"), None, Some(b"{}"), 10).unwrap();
        assert!(code == 404 || code == 400, "{code}");
        let (code, _) = http(&base, "GET", &format!("/api/inbox/{mailbox}"), Some(&token), None, 10).unwrap();
        assert_eq!(code, 200);
        // Handy legt die Kopplung ab (ohne Token)
        let pair = serde_json::json!({"id":"e1","ts":now(),"type":"pair","token":"code","name":"Testhandy"});
        let env = paket(&r, &phone, &phone_pub, &dev, pair, true);
        let (code, _) = http(&base, "POST", &format!("/api/inbox/{mailbox}"), None, Some(&serde_json::to_vec(&env).unwrap()), 10).unwrap();
        assert_eq!(code, 201);
        // Ohne Token darf niemand lesen
        let (code, _) = http(&base, "GET", &format!("/api/inbox/{mailbox}"), None, None, 10).unwrap();
        assert_eq!(code, 401);
        // Cockpit holt ab, prüft und löscht
        let (code, body) = http(&base, "GET", &format!("/api/inbox/{mailbox}?wait=2"), Some(&token), None, 10).unwrap();
        assert_eq!(code, 200);
        let items: Vec<InboxItem> = serde_json::from_str(&body).unwrap();
        assert_eq!(items.len(), 1);
        let (d, m) = accept(&mut r, &items[0].env).unwrap();
        assert_eq!(d, dev);
        assert!(matches!(m.cmd, Order::Pair { .. }));
        let (code, _) = http(&base, "DELETE", &format!("/api/inbox/{mailbox}/{}", items[0].id), Some(&token), None, 10).unwrap();
        assert_eq!(code, 204);
        // Long-Polling ohne Inhalt endet nach der Wartezeit mit leerer Liste
        let (_, body) = http(&base, "GET", &format!("/api/inbox/{mailbox}?wait=1"), Some(&token), None, 10).unwrap();
        assert_eq!(body.trim(), "[]");
        // Status hochladen, das Handy liest und entschlüsselt ihn
        let st = seal(&r.secret(), &phone_pub, &mailbox, &dev, TO_PHONE, br#"{"ok":true}"#).unwrap();
        let (code, _) = http(&base, "PUT", &format!("/api/status/{mailbox}/{dev}"), Some(&token), Some(&serde_json::to_vec(&st).unwrap()), 10).unwrap();
        assert_eq!(code, 204);
        let (code, body) = http(&base, "GET", &format!("/api/status/{mailbox}/{dev}"), None, None, 10).unwrap();
        assert_eq!(code, 200);
        let got: Envelope = serde_json::from_str(&body).unwrap();
        assert_eq!(open(&phone, &r.public_raw(), &mailbox, TO_PHONE, &got).unwrap(), br#"{"ok":true}"#);
        // Fremdes Token darf keinen Status schreiben
        let (code, _) = http(&base, "PUT", &format!("/api/status/{mailbox}/{dev}"), Some("falsches-token-aaaaaaaaaaaa"), Some(b"{}"), 10).unwrap();
        assert_eq!(code, 401);
        let _ = fs::remove_dir_all(r.path.parent().unwrap());
    }

    #[test]
    fn auftraege_lesen() {
        let m: Message = serde_json::from_str(
            r#"{"id":"x","ts":1,"type":"task","projectId":"p","title":"T","description":"D","start":true}"#,
        )
        .unwrap();
        assert!(matches!(m.cmd, Order::Task { start: true, .. }));
        let m: Message = serde_json::from_str(r#"{"id":"x","ts":1,"type":"send","sessionId":"s","text":"Hallo"}"#).unwrap();
        assert!(matches!(m.cmd, Order::Send { .. }));
    }

    /// Ein Paket, das die Web-App (WebCrypto, `crypto.js der Web-App`) erzeugt hat, lässt sich hier öffnen.
    /// Werte erzeugt mit `node crypto-compat.mjs --fixture (Relay-Repo)`.
    #[test]
    fn kompatibel_mit_webcrypto() {
        let mac = secret_from(FIXTURE_MAC_SECRET).unwrap();
        let phone_pub = B64U.decode(FIXTURE_PHONE_PUB).unwrap();
        let env: Envelope = serde_json::from_str(FIXTURE_ENVELOPE).unwrap();
        assert_eq!(env.dev, device_id(&phone_pub));
        let plain = open(&mac, &phone_pub, FIXTURE_MAILBOX, TO_MAC, &env).unwrap();
        assert_eq!(String::from_utf8(plain).unwrap(), r#"{"hallo":"Welt äöü"}"#);
        assert_eq!(mailbox_of("token"), FIXTURE_MAILBOX_OF_TOKEN);
    }

    const FIXTURE_MAC_SECRET: &str = "-wQ9J2hj1Xd4njcJJN8PKa4p9JErHjl8_nuHxxd7kDQ";
    const FIXTURE_PHONE_PUB: &str = "BP_K4I6Q3CXbHtiWzA4uFAdB8PGWysKlWrDhNvB821sBWGKIoMItrh_GcpPRnTOK1tZ0SmRBDDLs5Mfc1rF9bZs";
    const FIXTURE_MAILBOX: &str = "PEaenWxYddN6Q_NT1PiOYfz4EsZu7jRXRlpAsNpBU-A";
    const FIXTURE_ENVELOPE: &str = r#"{"v":1,"dev":"hgma_Z-mzY_icCUo9Gop7w","salt":"r--oFVSXsWVqB9KSbaqfzQ","iv":"UwZ9d28A36qikqMC","ct":"OkxooLkxgfR85wDqaSlprM8K3GB-XlR7metmwqjkmZdPoP3pu3IT"}"#;
    const FIXTURE_MAILBOX_OF_TOKEN: &str = "PEaenWxYddN6Q_NT1PiOYfz4EsZu7jRXRlpAsNpBU-A";

    #[test]
    fn neue_auftraege_lesen() {
        let m: Message = serde_json::from_str(r#"{"id":"a","ts":1,"type":"archive","sessionId":"s1"}"#).unwrap();
        assert!(matches!(m.cmd, Order::Archive { ref session_id } if session_id == "s1"));
        let m: Message = serde_json::from_str(r#"{"id":"b","ts":1,"type":"taskDone","taskId":"t1"}"#).unwrap();
        assert!(matches!(m.cmd, Order::TaskDone { ref task_id } if task_id == "t1"));
        let m: Message = serde_json::from_str(
            r#"{"id":"c","ts":1,"type":"answer","sessionId":"s","questions":["Farbe?"],"answers":[[1]]}"#,
        )
        .unwrap();
        assert!(matches!(m.cmd, Order::Answer { ref answers, .. } if answers == &vec![vec![1]]));
    }

    /// Ganze Kette mit `peers.rs`: Link → koppeln → Auftrag → Stand zurück.
    #[test]
    fn anderer_rechner_koppelt_und_steuert() {
        let (mut r, ..) = remote_mit_kopplung();
        let peer = crate::peers::test_peer(&r.pair_link().unwrap().0, &r.relay).unwrap();
        let env = |body: Vec<u8>| serde_json::from_slice::<Envelope>(&body).unwrap();
        let t = now();
        let pair = env(peer.seal(&serde_json::json!({"id":"1","ts":t,"type":"pair","token":"code","name":"Büro"}), true).unwrap());
        let (dev, _) = accept(&mut r, &pair).unwrap();
        assert_eq!(r.cfg.devices[0].name, "Büro");
        let send = env(peer.seal(&serde_json::json!({"id":"2","ts":t,"type":"send","sessionId":"s","text":"Hallo"}), false).unwrap());
        assert!(matches!(accept(&mut r, &send).unwrap().1.cmd, Order::Send { ref text, .. } if text == "Hallo"));
        let key = B64U.decode(&r.cfg.devices[0].pub_key).unwrap();
        let st = seal(&r.secret(), &key, &r.mailbox(), &dev, TO_PHONE, br#"{"ts":7}"#).unwrap();
        assert_eq!(peer.read_status(&serde_json::to_string(&st).unwrap()).unwrap()["ts"], 7);
        // Entfernt: Aufträge werden verworfen
        forget_device(&mut r, &dev).unwrap();
        let again = env(peer.seal(&serde_json::json!({"id":"3","ts":t,"type":"ping"}), false).unwrap());
        assert!(accept(&mut r, &again).is_err());
        let _ = fs::remove_dir_all(r.path.parent().unwrap());
    }

    #[test]
    fn auftraege_von_anderem_rechner() {
        let lies = |s: &str| serde_json::from_str::<Message>(s).unwrap().cmd;
        assert!(matches!(lies(r#"{"id":"a","ts":1,"type":"view","sessionId":"s1"}"#), Order::View { session_id: Some(_) }));
        assert!(matches!(lies(r#"{"id":"a","ts":1,"type":"view","sessionId":null}"#), Order::View { session_id: None }));
        assert!(matches!(lies(r#"{"id":"a","ts":1,"type":"stop","sessionId":"s1"}"#), Order::Stop { .. }));
        assert!(matches!(lies(r#"{"id":"a","ts":1,"type":"unpair"}"#), Order::Unpair {}));
        let m = lies(r#"{"id":"a","ts":1,"type":"approve","sessionId":"s","tool":{"name":"Bash","detail":"ls"},"allow":true}"#);
        assert!(matches!(m, Order::Approve { ref tool, allow: true, .. } if tool.detail == "ls"));
    }

    #[test]
    fn erlaubnis_nur_fuer_dieselbe_abfrage() {
        let ls = PendingTool { name: "Bash".into(), detail: "ls".into() };
        let rm = PendingTool { name: "Bash".into(), detail: "rm x".into() };
        assert!(same_request(Status::NeedsInput, false, Some(&ls), &ls));
        // Anderer Befehl, schon beantwortet, Auswahlfrage oder gar keine Abfrage (z. B. Vertrauensfrage): nichts tippen
        assert!(!same_request(Status::NeedsInput, false, Some(&rm), &ls));
        assert!(!same_request(Status::Working, false, Some(&ls), &ls));
        assert!(!same_request(Status::NeedsInput, true, Some(&ls), &ls));
        assert!(!same_request(Status::NeedsInput, false, None, &ls));
    }

    #[test]
    fn geraet_vergessen() {
        let (mut r, ..) = remote_mit_kopplung();
        assert!(!r.cfg.allow_approve, "Erlaubnis aus der Ferne ist ab Werk aus");
        r.cfg.devices.push(Device { id: "d".into(), name: "x".into(), pub_key: String::new(), added_at: 0, last_seen: 0, push: false });
        r.views.insert("d".into(), ("s".into(), 1));
        forget_device(&mut r, "d").unwrap();
        forget_device(&mut r, "d").unwrap();
        assert!(r.cfg.devices.is_empty() && r.views.is_empty());
        assert_eq!(r.cfg.pending_removals, vec!["d".to_string()]);
        let _ = fs::remove_dir_all(r.path.parent().unwrap());
    }

    fn frage(q: &str, multi: bool, n: usize) -> crate::sessions::Question {
        serde_json::from_value(serde_json::json!({
            "question": q, "header": "", "multiSelect": multi,
            "options": (0..n).map(|i| serde_json::json!({"label": format!("O{i}"), "description": ""})).collect::<Vec<_>>()
        }))
        .unwrap()
    }

    #[test]
    fn antwort_tastenfolge() {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        // Eine Frage, Einfachauswahl: Ziffer schickt sofort ab
        let one = vec![frage("Farbe?", false, 3)];
        assert_eq!(answer_keys(&one, &s(&["Farbe?"]), &[vec![1]]).unwrap(), vec!["2"]);
        // Eine Frage, Mehrfachauswahl: Ziffern, →, Enter
        let multi = vec![frage("Extras?", true, 3)];
        assert_eq!(answer_keys(&multi, &s(&["Extras?"]), &[vec![2, 0, 2]]).unwrap(), vec!["1", "3", "\x1b[C", "\r"]);
        // Zwei Fragen: Ziffer (springt weiter), Ziffern + →, Enter auf „Submit answers“
        let two = vec![frage("Farbe?", false, 3), frage("Extras?", true, 3)];
        assert_eq!(
            answer_keys(&two, &s(&["Farbe?", "Extras?"]), &[vec![1], vec![0, 2]]).unwrap(),
            vec!["2", "1", "3", "\x1b[C", "\r"]
        );
        // Geänderte Frage, fehlende/ungültige Auswahl: nichts tippen
        assert!(answer_keys(&one, &s(&["Andere?"]), &[vec![0]]).is_err());
        assert!(answer_keys(&one, &s(&["Farbe?"]), &[vec![3]]).is_err());
        assert!(answer_keys(&one, &s(&["Farbe?"]), &[vec![0, 1]]).is_err());
        assert!(answer_keys(&one, &s(&["Farbe?"]), &[vec![]]).is_err());
        assert!(answer_keys(&two, &s(&["Farbe?", "Extras?"]), &[vec![0]]).is_err());
    }
}
