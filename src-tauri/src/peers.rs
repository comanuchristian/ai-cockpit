//! Andere Rechner steuern: Dieses Cockpit meldet sich bei einem anderen Cockpit als Gerät an, genau wie ein
//! Smartphone (Gegenstück zu `remote.rs`, Schnittstelle `mobile/PROTOKOLL.md`).
//!
//! Ablauf:
//! 1. Koppeln: Das andere Cockpit erzeugt einen Link mit Postfach, Schlüssel und Einmal-Code. Hier eingefügt,
//!    schickt dieses Cockpit den Code verschlüsselt zurück und gilt dort als gekoppeltes Gerät.
//! 2. Stand: Der verschlüsselte Stand des anderen Rechners (Projekte, Sitzungen, Aufgaben, Gespräch der
//!    geöffneten Sitzung) wird regelmäßig beim Relay abgefragt und hier entschlüsselt.
//! 3. Aufträge (Nachricht, Rückfrage beantworten, neue Sitzung …) gehen verschlüsselt ins Postfach des
//!    anderen Rechners. Was erlaubt ist, entscheidet allein der andere Rechner.
//!
//! Je Rechner ein eigenes Schlüsselpaar. Daten: `peers.json` im App-Datenordner (0600). Der Stand liegt nur im
//! Speicher, je Rechner höchstens der letzte.

use crate::remote::{
    computer_name, device_id, http, now, open, relay_address, seal, secret_from, short, write_private,
    Envelope, TO_MAC, TO_PHONE,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64U;
use base64::Engine;
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey, SecretKey};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};

/// Höchstens so viele andere Rechner.
const MAX_PEERS: usize = 10;
/// Abfrage, solange der Rechner hier angezeigt wird bzw. im Hintergrund (Sekunden).
const POLL_VIEW: u64 = 4;
const POLL_IDLE: u64 = 15;
/// Nach dem Koppeln so lange auf den ersten Stand warten (der Code gilt 10 min).
const CONFIRM_TTL: u64 = 12 * 60;
/// Größere Antworten des Relays verwerfen (der Stand ist höchstens 1 MB groß).
const MAX_BODY: usize = 2 * 1024 * 1024;
/// Größter Auftrag als Umschlag (Grenze des Relays: 64 KB).
const MAX_ORDER: usize = 64_000;
/// Aufträge, die die Oberfläche schicken darf (`pair`/`unpair` nur der Kern).
const ORDERS: [&str; 10] =
    ["task", "session", "send", "archive", "taskDone", "answer", "approve", "stop", "view", "ping"];

/// Gekoppelter anderer Rechner (gespeichert).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Peer {
    /// Postfach des anderen Cockpits
    id: String,
    name: String,
    /// Öffentlicher Schlüssel des anderen Cockpits (roh, base64url)
    mac_key: String,
    /// Eigener privater Schlüssel für diesen Rechner
    secret_key: String,
    added_at: u64,
    /// Der andere Rechner hat die Kopplung bestätigt (erster Stand gelesen)
    #[serde(default)]
    confirmed: bool,
}

impl Peer {
    fn secret(&self) -> Result<SecretKey, String> {
        secret_from(&self.secret_key).ok_or_else(|| "Eigener Schlüssel ist beschädigt".to_string())
    }

    fn public_raw(&self) -> Result<Vec<u8>, String> {
        Ok(self.secret()?.public_key().to_encoded_point(false).as_bytes().to_vec())
    }

    fn mac_raw(&self) -> Result<Vec<u8>, String> {
        B64U.decode(&self.mac_key).map_err(|_| "Ungültiger Schlüssel".to_string())
    }

    /// Auftrag verschlüsseln; `with_pub` nur beim Koppeln.
    pub(crate) fn seal(&self, msg: &serde_json::Value, with_pub: bool) -> Result<Vec<u8>, String> {
        let public = self.public_raw()?;
        let text = msg.to_string();
        let mut env = seal(&self.secret()?, &self.mac_raw()?, &self.id, &device_id(&public), TO_MAC, text.as_bytes())?;
        if with_pub {
            env.r#pub = Some(B64U.encode(&public));
        }
        let body = serde_json::to_vec(&env).map_err(|e| e.to_string())?;
        if body.len() > MAX_ORDER {
            return Err("Der Text ist zu lang.".into());
        }
        Ok(body)
    }

    /// Stand des anderen Rechners entschlüsseln.
    pub(crate) fn read_status(&self, body: &str) -> Result<serde_json::Value, String> {
        if body.len() > MAX_BODY {
            return Err("Der Stand des anderen Rechners ist zu groß.".into());
        }
        let env: Envelope = serde_json::from_str(body).map_err(|_| "Relay: unerwartete Antwort")?;
        if env.dev != device_id(&self.public_raw()?) {
            return Err("Der Stand gehört zu einem anderen Gerät.".into());
        }
        let plain = open(&self.secret()?, &self.mac_raw()?, &self.id, TO_PHONE, &env)?;
        let v: serde_json::Value = serde_json::from_slice(&plain).map_err(|e| e.to_string())?;
        if !v.is_object() {
            return Err("Unerwarteter Stand".into());
        }
        Ok(v)
    }
}

/// Laufzeit-Zustand je Rechner (nicht gespeichert).
#[derive(Default)]
struct Live {
    status: Option<serde_json::Value>,
    error: Option<String>,
    next_poll: u64,
    busy: bool,
}

#[derive(Default)]
struct Peers {
    list: Vec<Peer>,
    live: HashMap<String, Live>,
    /// Rechner, der gerade angezeigt wird (häufiger abfragen)
    watched: Option<String>,
    path: PathBuf,
}

pub struct PeersState(Mutex<Peers>);

impl Peers {
    fn load(path: PathBuf) -> Peers {
        let list = fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Peers { list, path, ..Default::default() }
    }

    fn save(&self) -> Result<(), String> {
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(&self.list).map_err(|e| e.to_string())?;
        write_private(&tmp, json.as_bytes())?;
        fs::rename(&tmp, &self.path).map_err(|e| e.to_string())
    }

    fn get(&self, id: &str) -> Result<Peer, String> {
        self.list.iter().find(|p| p.id == id).cloned().ok_or_else(|| "Rechner nicht gekoppelt".into())
    }

    /// Ergebnis einer Abfrage übernehmen. Gibt `true` zurück, wenn sich etwas geändert hat.
    fn apply(&mut self, asked: &Peer, res: Result<Option<serde_json::Value>, String>) -> bool {
        // Inzwischen entfernt oder neu gekoppelt: alte Antwort verwerfen
        let Some(peer) = self.list.iter_mut().find(|p| p.id == asked.id && p.secret_key == asked.secret_key) else {
            return false;
        };
        let live = self.live.entry(asked.id.clone()).or_default();
        let before = (live.error.clone(), live.status.as_ref().map(ts_of));
        let mut save = false;
        match res {
            Ok(Some(v)) => {
                live.error = None;
                // Einen älteren Stand (vom Relay erneut ausgeliefert) nicht über einen neueren legen
                if live.status.as_ref().map_or(true, |old| ts_of(old) <= ts_of(&v)) {
                    if let Some(n) = v["computer"].as_str().map(str::trim).filter(|n| !n.is_empty() && *n != peer.name) {
                        peer.name = short(n, 60);
                        save = true;
                    }
                    live.status = Some(v);
                }
                if !peer.confirmed {
                    peer.confirmed = true;
                    save = true;
                }
            }
            Ok(None) if !peer.confirmed => {
                live.error = (peer.added_at + CONFIRM_TTL < now())
                    .then(|| "Nicht bestätigt – der Link war wohl abgelaufen. Bitte neu koppeln.".to_string());
            }
            Ok(None) => {
                live.status = None;
                live.error = Some("Nicht mehr gekoppelt. Bitte am anderen Rechner prüfen und neu koppeln.".into());
            }
            Err(e) => live.error = Some(e),
        }
        let changed = before != (live.error.clone(), live.status.as_ref().map(ts_of)) || save;
        if save {
            if let Err(e) = self.save() {
                eprintln!("Andere Rechner: nicht gespeichert: {e}");
            }
        }
        changed
    }
}

fn ts_of(v: &serde_json::Value) -> u64 {
    v["ts"].as_u64().unwrap_or(0)
}

/// Inhalt des Kopplungs-Links (`remote.rs`, `pair_link`).
#[derive(Debug, Deserialize)]
struct PairData {
    m: String,
    k: String,
    t: String,
    #[serde(default)]
    n: String,
}

/// Kopplungs-Link prüfen. Nur Links des eigenen Relays: Ein fremder Link soll dieses Cockpit nicht
/// dazu bringen, sich bei einem beliebigen Server zu melden.
fn parse_link(link: &str, relay: &str) -> Result<PairData, String> {
    const BAD: &str = "Das ist kein Kopplungs-Link. Bitte den ganzen Link vom anderen Rechner einfügen.";
    let (base, data) = link.trim().split_once("#pair=").ok_or(BAD)?;
    let base = base.trim_end_matches('/');
    if base.strip_suffix("/pair").unwrap_or(base) != relay {
        return Err("Der Link gehört zu einem anderen Relay-Server.".into());
    }
    let raw = B64U.decode(data.trim()).map_err(|_| BAD)?;
    let d: PairData = serde_json::from_slice(&raw).map_err(|_| BAD)?;
    // Das Postfach wird Teil der Adresse: nur genau die erwartete Form zulassen
    let mailbox_ok = B64U.decode(&d.m).is_ok_and(|b| b.len() == 32);
    let key_ok = B64U.decode(&d.k).is_ok_and(|b| b.len() == 65 && PublicKey::from_sec1_bytes(&b).is_ok());
    if !mailbox_ok || !key_ok || d.t.is_empty() {
        return Err(BAD.into());
    }
    Ok(d)
}

fn order(mut msg: serde_json::Value) -> (String, serde_json::Value) {
    let id = uuid::Uuid::new_v4().to_string();
    msg["id"] = id.clone().into();
    msg["ts"] = now().into();
    (id, msg)
}

fn post(peer: &Peer, msg: &serde_json::Value, with_pub: bool) -> Result<(), String> {
    let body = peer.seal(msg, with_pub)?;
    match http(&relay_address(), "POST", &format!("/api/inbox/{}", peer.id), None, Some(&body), 15)? {
        (200..=299, _) => Ok(()),
        (404, _) => Err("Der andere Rechner nimmt gerade nichts an. Läuft dort AI-Cockpit mit eingeschalteter Fernsteuerung?".into()),
        (429, _) => Err("Zu viele Aufträge auf einmal. Bitte kurz warten.".into()),
        (code, text) => Err(format!("Relay: HTTP {code} {}", short(text.trim(), 120))),
    }
}

/// Ein Stand vom Relay; None = (noch) keiner da.
fn fetch(peer: &Peer) -> Result<Option<serde_json::Value>, String> {
    let dev = device_id(&peer.public_raw()?);
    match http(&relay_address(), "GET", &format!("/api/status/{}/{dev}", peer.id), None, None, 15)? {
        (200, body) => peer.read_status(&body).map(Some),
        (404, _) => Ok(None),
        (code, text) => Err(format!("Relay: HTTP {code} {}", short(text.trim(), 120))),
    }
}

// ---------- Tauri-Befehle ----------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PeerInfo {
    id: String,
    name: String,
    added_at: u64,
    confirmed: bool,
    error: Option<String>,
    /// Stand des anderen Rechners (Aufbau: `mobile/PROTOKOLL.md`), None = noch keiner
    status: Option<serde_json::Value>,
}

fn infos(p: &Peers) -> Vec<PeerInfo> {
    p.list
        .iter()
        .map(|x| {
            let live = p.live.get(&x.id);
            PeerInfo {
                id: x.id.clone(),
                name: x.name.clone(),
                added_at: x.added_at,
                confirmed: x.confirmed,
                error: live.and_then(|l| l.error.clone()),
                status: live.and_then(|l| l.status.clone()),
            }
        })
        .collect()
}

fn changed(app: &AppHandle) {
    let _ = app.emit("peers-changed", ());
}

#[tauri::command]
pub fn peer_list(state: State<PeersState>) -> Vec<PeerInfo> {
    infos(&state.0.lock().unwrap())
}

/// Anderen Rechner mit dem Link von dort koppeln.
#[tauri::command]
pub async fn peer_add(app: AppHandle, link: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || add(&app, &link)).await.map_err(|e| e.to_string())?
}

fn add(app: &AppHandle, link: &str) -> Result<(), String> {
    let d = parse_link(link, &relay_address())?;
    if d.m == crate::remote::own_mailbox(app) {
        return Err("Das ist der Link dieses Rechners. Bitte den Link am anderen Rechner erzeugen.".into());
    }
    let state = app.state::<PeersState>();
    let old = {
        let p = state.0.lock().unwrap();
        let old = p.list.iter().find(|x| x.id == d.m).cloned();
        if old.is_none() && p.list.len() >= MAX_PEERS {
            return Err(format!("Mehr als {MAX_PEERS} andere Rechner gehen nicht."));
        }
        old
    };
    let name = d.n.trim();
    let peer = Peer {
        id: d.m,
        name: if name.is_empty() { "Anderer Rechner".into() } else { short(name, 60) },
        mac_key: d.k,
        // Schon bekannt: Schlüssel behalten, damit dort kein zweites Gerät entsteht
        secret_key: old.map_or_else(|| B64U.encode(SecretKey::random(&mut OsRng).to_bytes()), |o| o.secret_key),
        added_at: now(),
        confirmed: false,
    };
    let (_, msg) = order(serde_json::json!({ "type": "pair", "token": d.t, "name": computer_name() }));
    post(&peer, &msg, true)?;
    let mut p = state.0.lock().unwrap();
    p.live.remove(&peer.id);
    match p.list.iter_mut().find(|x| x.id == peer.id) {
        Some(x) => *x = peer,
        None => p.list.push(peer),
    }
    p.save()?;
    drop(p);
    changed(app);
    Ok(())
}

/// Anderen Rechner hier entfernen und dort abmelden (soweit erreichbar).
#[tauri::command]
pub fn peer_remove(app: AppHandle, state: State<PeersState>, id: String) -> Result<(), String> {
    let mut p = state.0.lock().unwrap();
    let peer = p.get(&id)?;
    p.list.retain(|x| x.id != id);
    p.live.remove(&id);
    p.save()?;
    drop(p);
    thread::spawn(move || {
        let (_, msg) = order(serde_json::json!({ "type": "unpair" }));
        if let Err(e) = post(&peer, &msg, false) {
            eprintln!("Anderer Rechner: Abmelden nicht zugestellt: {e}");
        }
    });
    changed(&app);
    Ok(())
}

/// Dieser Rechner wird gerade angezeigt (None = keiner): häufiger abfragen.
#[tauri::command]
pub fn peer_watch(state: State<PeersState>, id: Option<String>) {
    let mut p = state.0.lock().unwrap();
    if let Some(l) = id.as_ref().and_then(|i| p.live.get_mut(i)) {
        l.next_poll = 0;
    }
    p.watched = id;
}

/// Auftrag an den anderen Rechner schicken. Gibt die Kennung zurück; das Ergebnis steht später in
/// `status.results`.
#[tauri::command]
pub async fn peer_send(app: AppHandle, id: String, order: serde_json::Value) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || send(&app, &id, order)).await.map_err(|e| e.to_string())?
}

fn send(app: &AppHandle, id: &str, msg: serde_json::Value) -> Result<String, String> {
    if !msg["type"].as_str().is_some_and(|t| ORDERS.contains(&t)) {
        return Err("Unbekannter Auftrag".into());
    }
    let peer = app.state::<PeersState>().0.lock().unwrap().get(id)?;
    let (order_id, msg) = order(msg);
    post(&peer, &msg, false)?;
    Ok(order_id)
}

pub fn setup(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    app.manage(PeersState(Mutex::new(Peers::load(data_dir.join("peers.json")))));
    let app = app.clone();
    thread::spawn(move || loop {
        thread::sleep(Duration::from_secs(1));
        for peer in due(&mut app.state::<PeersState>().0.lock().unwrap(), now()) {
            // Je Rechner ein eigener Thread, damit ein hängender Abruf die anderen nicht aufhält
            let app = app.clone();
            thread::spawn(move || {
                let res = fetch(&peer);
                let state = app.state::<PeersState>();
                let mut p = state.0.lock().unwrap();
                let differs = p.apply(&peer, res);
                if let Some(l) = p.live.get_mut(&peer.id) {
                    l.busy = false;
                }
                drop(p);
                if differs {
                    changed(&app);
                }
            });
        }
    });
    Ok(())
}

/// Rechner, deren Abfrage fällig ist (und nicht schon läuft); plant die nächste gleich ein.
fn due(p: &mut Peers, t: u64) -> Vec<Peer> {
    let mut out = vec![];
    for peer in &p.list {
        // Gerade gekoppelt: wie bei geöffneter Ansicht, damit die Bestätigung schnell erscheint
        let fresh = !peer.confirmed && peer.added_at + CONFIRM_TTL > t;
        let every = if fresh || p.watched.as_ref() == Some(&peer.id) { POLL_VIEW } else { POLL_IDLE };
        let live = p.live.entry(peer.id.clone()).or_default();
        if live.busy || live.next_poll > t {
            continue;
        }
        live.busy = true;
        live.next_poll = t + every;
        out.push(peer.clone());
    }
    out
}

/// Rechner aus einem Link, für den Test der ganzen Kette in `remote.rs`.
#[cfg(test)]
pub(crate) fn test_peer(link: &str, relay: &str) -> Result<Peer, String> {
    let d = parse_link(link, relay)?;
    let secret_key = B64U.encode(SecretKey::random(&mut OsRng).to_bytes());
    Ok(Peer { id: d.m, name: d.n, mac_key: d.k, secret_key, added_at: now(), confirmed: false })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::remote::mailbox_of;

    const RELAY: &str = "https://relay.example";

    fn mac() -> (SecretKey, String) {
        let s = SecretKey::random(&mut OsRng);
        let k = B64U.encode(s.public_key().to_encoded_point(false).as_bytes());
        (s, k)
    }

    fn link(base: &str, m: &str, k: &str) -> String {
        let d = serde_json::json!({ "m": m, "k": k, "t": "code", "n": "Laptop" });
        format!("{base}#pair={}", B64U.encode(d.to_string()))
    }

    fn peer(k: &str) -> Peer {
        Peer {
            id: mailbox_of("token"),
            name: "Laptop".into(),
            mac_key: k.into(),
            secret_key: B64U.encode(SecretKey::random(&mut OsRng).to_bytes()),
            added_at: now(),
            confirmed: false,
        }
    }

    fn peers(list: Vec<Peer>) -> Peers {
        let dir = std::env::temp_dir().join(format!("aic-peers-{}", uuid::Uuid::new_v4()));
        Peers { list, path: dir.join("peers.json"), ..Default::default() }
    }

    #[test]
    fn link_pruefen() {
        let (_, k) = mac();
        let m = mailbox_of("token");
        let d = parse_link(&format!("  {}\n", link(&format!("{RELAY}/pair"), &m, &k)), RELAY).unwrap();
        assert_eq!((d.m.as_str(), d.t.as_str(), d.n.as_str()), (m.as_str(), "code", "Laptop"));
        assert!(parse_link(&link(&format!("{RELAY}/"), &m, &k), RELAY).is_ok());
        // Fremder Server, kaputte Angaben, Pfad-Tricks im Postfach
        assert!(parse_link(&link("https://relay.example.com/pair", &m, &k), RELAY).is_err());
        assert!(parse_link("https://relay.example/pair", RELAY).is_err());
        assert!(parse_link(&link(&format!("{RELAY}/pair"), "../../x", &k), RELAY).is_err());
        assert!(parse_link(&link(&format!("{RELAY}/pair"), &m, "AAAA"), RELAY).is_err());
    }

    #[test]
    fn auftrag_und_stand_verschluesselt() {
        let (secret, k) = mac();
        let p = peer(&k);
        let public = p.public_raw().unwrap();
        let (id, msg) = order(serde_json::json!({ "type": "ping" }));
        let env: Envelope = serde_json::from_slice(&p.seal(&msg, true).unwrap()).unwrap();
        assert_eq!(env.r#pub.as_deref(), Some(B64U.encode(&public).as_str()));
        let got: serde_json::Value = serde_json::from_slice(&open(&secret, &public, &p.id, TO_MAC, &env).unwrap()).unwrap();
        assert_eq!(got["id"], id.as_str());
        // Zu großer Auftrag
        assert!(p.seal(&serde_json::json!({ "text": "x".repeat(MAX_ORDER) }), false).is_err());

        let st = seal(&secret, &public, &p.id, &device_id(&public), TO_PHONE, br#"{"ts":5}"#).unwrap();
        assert_eq!(p.read_status(&serde_json::to_string(&st).unwrap()).unwrap()["ts"], 5);
        // Stand eines anderen Geräts
        let fremd = peer(&k);
        assert!(fremd.read_status(&serde_json::to_string(&st).unwrap()).is_err());
    }

    #[test]
    fn stand_uebernehmen() {
        let (_, k) = mac();
        let x = peer(&k);
        let mut p = peers(vec![x.clone()]);
        let st = |ts: u64| Ok(Some(serde_json::json!({ "ts": ts, "computer": "Büro-Mac" })));
        // Noch nicht bestätigt: kein Fehler, solange der Code gilt
        assert!(!p.apply(&x, Ok(None)));
        assert!(p.apply(&x, st(10)));
        assert!(p.list[0].confirmed);
        assert_eq!(p.list[0].name, "Büro-Mac");
        // Unverändert bzw. veraltet: nichts zu melden
        assert!(!p.apply(&x, st(10)));
        assert!(!p.apply(&x, st(9)));
        assert_eq!(ts_of(p.live[&x.id].status.as_ref().unwrap()), 10);
        // Netz weg: letzter Stand bleibt sichtbar; am anderen Rechner entfernt: Stand weg
        assert!(p.apply(&x, Err("offline".into())));
        assert!(p.live[&x.id].status.is_some());
        assert!(p.apply(&x, Ok(None)));
        assert!(p.live[&x.id].status.is_none() && p.live[&x.id].error.is_some());
        // Inzwischen neu gekoppelt (anderer Schlüssel): alte Antwort zählt nicht
        assert!(!p.apply(&peer(&k), st(99)));
        // Gespeichert und wieder geladen
        assert_eq!(Peers::load(p.path.clone()).list[0].name, "Büro-Mac");
        let _ = fs::remove_dir_all(p.path.parent().unwrap());
    }

    #[test]
    fn abfrage_takt() {
        let (_, k) = mac();
        let mut x = peer(&k);
        x.confirmed = true;
        let id = x.id.clone();
        let mut p = peers(vec![x]);
        assert_eq!(due(&mut p, 100).len(), 1);
        assert!(due(&mut p, 1000).is_empty(), "läuft noch");
        p.live.get_mut(&id).unwrap().busy = false;
        assert!(due(&mut p, 100 + POLL_VIEW).is_empty(), "im Hintergrund seltener");
        assert_eq!(due(&mut p, 100 + POLL_IDLE).len(), 1);
        p.live.get_mut(&id).unwrap().busy = false;
        p.live.get_mut(&id).unwrap().next_poll = 0;
        p.watched = Some(id);
        assert_eq!(due(&mut p, 200).len(), 1);
        assert_eq!(p.live.values().next().unwrap().next_poll, 200 + POLL_VIEW);
    }
}
