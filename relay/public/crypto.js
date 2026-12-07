// Ende-zu-Ende-Verschlüsselung zwischen Smartphone und AI-Cockpit (Gegenstück: src-tauri/src/remote.rs).
//
// Verfahren (nur WebCrypto, keine Bibliothek):
//   Schlüssel:   P-256 (ECDH), Gerät und Cockpit haben je ein festes Schlüsselpaar.
//   Gemeinsam:   ECDH(Gerät, Cockpit) → x-Koordinate (32 Byte)
//   Je Paket:    HKDF-SHA256(salt = 16 Zufallsbytes, info = "ai-cockpit/v1/<richtung>") → AES-256-GCM-Schlüssel
//                12 Byte Zufalls-IV, AAD = "1|<postfach>|<gerät>|<richtung>"
//   Richtung:    "to-mac" (Aufträge) bzw. "to-phone" (Status)
// Der Relay-Server sieht nur Postfach, Geräte-Kennung und Chiffretext.
// Läuft im Browser und in Node ≥ 20 (globalThis.crypto).

const subtle = globalThis.crypto.subtle;
const enc = new TextEncoder();
const dec = new TextDecoder();

export function b64u(bytes) {
  let s = "";
  for (const b of new Uint8Array(bytes)) s += String.fromCharCode(b);
  return btoa(s).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function unb64u(str) {
  const s = atob(str.replace(/-/g, "+").replace(/_/g, "/"));
  return Uint8Array.from(s, (c) => c.charCodeAt(0));
}

export function randomBytes(n) {
  return globalThis.crypto.getRandomValues(new Uint8Array(n));
}

/** Neues Schlüsselpaar des Geräts. Privater Schlüssel als JWK (zum Speichern), öffentlicher roh (65 Byte). */
export async function generateDeviceKey() {
  const kp = await subtle.generateKey({ name: "ECDH", namedCurve: "P-256" }, true, ["deriveBits"]);
  const jwk = await subtle.exportKey("jwk", kp.privateKey);
  const pub = new Uint8Array(await subtle.exportKey("raw", kp.publicKey));
  return { jwk, pub: b64u(pub), dev: await deviceId(pub) };
}

/** Geräte-Kennung = erste 16 Byte von SHA-256(öffentlicher Schlüssel), base64url (22 Zeichen). */
export async function deviceId(pubRaw) {
  const h = new Uint8Array(await subtle.digest("SHA-256", pubRaw));
  return b64u(h.slice(0, 16));
}

/** Postfach = SHA-256(Zugangs-Token des Cockpits), base64url (43 Zeichen). */
export async function mailboxOf(token) {
  return b64u(await subtle.digest("SHA-256", enc.encode(token)));
}

async function sharedSecret(privJwk, peerPubB64) {
  const priv = await subtle.importKey("jwk", privJwk, { name: "ECDH", namedCurve: "P-256" }, false, ["deriveBits"]);
  const pub = await subtle.importKey("raw", unb64u(peerPubB64), { name: "ECDH", namedCurve: "P-256" }, false, []);
  return new Uint8Array(await subtle.deriveBits({ name: "ECDH", public: pub }, priv, 256));
}

async function packetKey(shared, salt, dir) {
  const base = await subtle.importKey("raw", shared, "HKDF", false, ["deriveKey"]);
  return subtle.deriveKey(
    { name: "HKDF", hash: "SHA-256", salt, info: enc.encode("ai-cockpit/v1/" + dir) },
    base,
    { name: "AES-GCM", length: 256 },
    false,
    ["encrypt", "decrypt"],
  );
}

function aad(mailbox, dev, dir) {
  return enc.encode(`1|${mailbox}|${dev}|${dir}`);
}

/**
 * Verschlüsselt `payload` (Objekt) für die Gegenseite.
 * `withPub`: öffentlichen Schlüssel mitschicken (nur beim Koppeln nötig).
 */
export async function seal({ privJwk, pub, dev, peerPub, mailbox, dir, payload, withPub = false }) {
  const salt = randomBytes(16);
  const iv = randomBytes(12);
  const key = await packetKey(await sharedSecret(privJwk, peerPub), salt, dir);
  const ct = await subtle.encrypt(
    { name: "AES-GCM", iv, additionalData: aad(mailbox, dev, dir) },
    key,
    enc.encode(JSON.stringify(payload)),
  );
  const env = { v: 1, dev, salt: b64u(salt), iv: b64u(iv), ct: b64u(ct) };
  if (withPub) env.pub = pub;
  return env;
}

/** Entschlüsselt ein Paket der Gegenseite. Wirft bei falschem Schlüssel oder veränderten Daten. */
export async function open({ privJwk, peerPub, mailbox, dir, env }) {
  if (env.v !== 1) throw new Error("Unbekannte Version");
  const key = await packetKey(await sharedSecret(privJwk, peerPub), unb64u(env.salt), dir);
  const pt = await subtle.decrypt(
    { name: "AES-GCM", iv: unb64u(env.iv), additionalData: aad(mailbox, env.dev, dir) },
    key,
    unb64u(env.ct),
  );
  return JSON.parse(dec.decode(pt));
}
