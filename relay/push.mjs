// Push-Mitteilungen an die Handy-Apps: APNs (iOS) und Firebase Cloud Messaging (Android).
// Ohne Abhängigkeiten. Der Relay reicht nur den verschlüsselten Umschlag weiter; Titel und Text
// entschlüsselt erst das Handy (siehe mobile/PROTOKOLL.md).
//
// Einstellungen per Umgebung (fehlt etwas, ist die jeweilige Plattform aus):
//   APNS_TEAM_ID, APNS_KEY_ID, APNS_KEY_FILE (.p8), APNS_TOPIC (Bundle-ID, Standard de.comanu.aicockpit)
//   FCM_SERVICE_ACCOUNT_FILE (JSON-Schlüssel eines Dienstkontos mit Rolle „Firebase Cloud Messaging API Admin“)

import http2 from "node:http2";
import { createSign, createPrivateKey } from "node:crypto";
import { readFileSync } from "node:fs";

const env = process.env;

function b64uJson(o) {
  return Buffer.from(JSON.stringify(o)).toString("base64url");
}

/** Signiertes JWT (ES256 für APNs, RS256 für Google). */
export function jwt(header, claims, key, alg) {
  const input = `${b64uJson(header)}.${b64uJson(claims)}`;
  const s = createSign("SHA256");
  s.update(input);
  const sig = alg === "ES256" ? s.sign({ key, dsaEncoding: "ieee-p1363" }) : s.sign(key);
  return `${input}.${sig.toString("base64url")}`;
}

// ---------- APNs ----------

const apns = (() => {
  if (!env.APNS_TEAM_ID || !env.APNS_KEY_ID || !env.APNS_KEY_FILE) return null;
  try {
    return {
      team: env.APNS_TEAM_ID,
      keyId: env.APNS_KEY_ID,
      key: createPrivateKey(readFileSync(env.APNS_KEY_FILE)),
      topic: env.APNS_TOPIC || "de.comanu.aicockpit",
      token: null,
      tokenAt: 0,
      sessions: {},
    };
  } catch (e) {
    console.error("APNs-Schlüssel nicht lesbar:", e.message);
    return null;
  }
})();

function apnsToken() {
  // Apple verlangt ein neues Token höchstens alle 20–60 Minuten
  if (!apns.token || Date.now() - apns.tokenAt > 40 * 60 * 1000) {
    apns.token = jwt({ alg: "ES256", kid: apns.keyId }, { iss: apns.team, iat: Math.floor(Date.now() / 1000) }, apns.key, "ES256");
    apns.tokenAt = Date.now();
  }
  return apns.token;
}

function apnsSession(sandbox) {
  const host = sandbox ? "https://api.sandbox.push.apple.com" : "https://api.push.apple.com";
  let s = apns.sessions[host];
  if (!s || s.closed || s.destroyed) {
    s = http2.connect(host);
    s.on("error", () => {});
    s.setTimeout(10 * 60 * 1000, () => s.close());
    apns.sessions[host] = s;
  }
  return s;
}

function sendApns(reg, box, envelope) {
  const body = JSON.stringify({
    aps: { alert: { title: "AI-Cockpit", body: "Neue Mitteilung" }, "mutable-content": 1, sound: "default" },
    box,
    env: envelope,
  });
  return new Promise((resolve) => {
    let req;
    try {
      req = apnsSession(!!reg.sandbox).request({
        ":method": "POST",
        ":path": `/3/device/${reg.token}`,
        authorization: `bearer ${apnsToken()}`,
        "apns-topic": apns.topic,
        "apns-push-type": "alert",
        "apns-priority": "10",
        "apns-expiration": String(Math.floor(Date.now() / 1000) + 24 * 3600),
        "content-type": "application/json",
      });
    } catch (e) {
      return resolve({ ok: false, error: e.message });
    }
    let status = 0;
    let data = "";
    req.setTimeout(15000, () => req.close(http2.constants.NGHTTP2_CANCEL));
    req.on("response", (h) => (status = h[":status"]));
    req.on("data", (c) => (data += c));
    req.on("error", (e) => resolve({ ok: false, error: e.message }));
    req.on("close", () => {
      if (status === 200) return resolve({ ok: true });
      let reason = "";
      try {
        reason = JSON.parse(data).reason;
      } catch {}
      // Token ungültig oder App gelöscht → nicht mehr verwenden
      const gone = status === 410 || reason === "BadDeviceToken" || reason === "Unregistered" || reason === "DeviceTokenNotForTopic";
      resolve({ ok: false, gone, error: `APNs ${status} ${reason}` });
    });
    req.end(body);
  });
}

// ---------- FCM ----------

const fcm = (() => {
  if (!env.FCM_SERVICE_ACCOUNT_FILE) return null;
  try {
    const sa = JSON.parse(readFileSync(env.FCM_SERVICE_ACCOUNT_FILE, "utf8"));
    return { sa, key: createPrivateKey(sa.private_key), token: null, until: 0 };
  } catch (e) {
    console.error("FCM-Dienstkonto nicht lesbar:", e.message);
    return null;
  }
})();

async function fcmToken() {
  if (fcm.token && Date.now() < fcm.until) return fcm.token;
  const now = Math.floor(Date.now() / 1000);
  const assertion = jwt(
    { alg: "RS256", typ: "JWT" },
    {
      iss: fcm.sa.client_email,
      scope: "https://www.googleapis.com/auth/firebase.messaging",
      aud: "https://oauth2.googleapis.com/token",
      iat: now,
      exp: now + 3600,
    },
    fcm.key,
    "RS256",
  );
  const res = await fetch("https://oauth2.googleapis.com/token", {
    method: "POST",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({ grant_type: "urn:ietf:params:oauth:grant-type:jwt-bearer", assertion }),
    signal: AbortSignal.timeout(15000),
  });
  if (!res.ok) throw new Error(`Google-Anmeldung ${res.status}`);
  const j = await res.json();
  fcm.token = j.access_token;
  fcm.until = Date.now() + (j.expires_in - 300) * 1000;
  return fcm.token;
}

async function sendFcm(reg, box, envelope) {
  try {
    const res = await fetch(`https://fcm.googleapis.com/v1/projects/${fcm.sa.project_id}/messages:send`, {
      method: "POST",
      headers: { Authorization: `Bearer ${await fcmToken()}`, "Content-Type": "application/json" },
      body: JSON.stringify({
        message: {
          token: reg.token,
          data: { box, env: JSON.stringify(envelope) },
          android: { priority: "HIGH", ttl: "86400s" },
        },
      }),
      signal: AbortSignal.timeout(15000),
    });
    if (res.ok) return { ok: true };
    const text = await res.text();
    const gone = res.status === 404 || /UNREGISTERED|INVALID_ARGUMENT.*registration/i.test(text);
    return { ok: false, gone, error: `FCM ${res.status}` };
  } catch (e) {
    return { ok: false, error: e.message };
  }
}

// ---------- Schnittstelle ----------

export const pushAvailable = { ios: !!apns, android: !!fcm };

/** Registrierung eines Geräts prüfen: `{platform, token, sandbox}`. */
export function validRegistration(r) {
  if (!r || typeof r !== "object") return false;
  if (r.platform === "ios") return typeof r.token === "string" && /^[0-9a-fA-F]{32,200}$/.test(r.token);
  if (r.platform === "android") return typeof r.token === "string" && /^[A-Za-z0-9_:\-.]{20,4096}$/.test(r.token);
  return false;
}

/** Mitteilung zustellen. Ergebnis `{ok, gone?, error?}`; `gone` = Registrierung löschen. */
export async function deliver(reg, box, envelope) {
  if (reg.platform === "ios") return apns ? sendApns(reg, box, envelope) : { ok: false, error: "APNs nicht eingerichtet" };
  if (reg.platform === "android") return fcm ? sendFcm(reg, box, envelope) : { ok: false, error: "FCM nicht eingerichtet" };
  return { ok: false, gone: true, error: "Unbekannte Plattform" };
}
