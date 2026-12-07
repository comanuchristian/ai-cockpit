// Tarife des Relay-Dienstes: kostenlos oder „Pro“ (Abo über Paddle).
//
// Nur aktiv mit PLANS=1. Ohne (selbst betriebenes Relay) ist alles freigeschaltet.
// Das Abo gehört zu einem Postfach: Das Cockpit öffnet die Kaufseite mit seinem Postfach,
// Paddle gibt es als `custom_data.box` an das Abo weiter und meldet Änderungen per Webhook.
//
// Einstellungen per Umgebung:
//   PLANS=1                     Tarife einschalten
//   FREE_DEVICES=1, PRO_DEVICES=5  Geräte je Postfach
//   PADDLE_ENV=sandbox|live     Test- oder Echtbetrieb
//   PADDLE_WEBHOOK_SECRET       Geheimnis des Webhook-Ziels (pdl_ntfset_…)
//   PADDLE_API_KEY              API-Schlüssel (für das Kundenportal: Abo kündigen, Zahlungsart ändern)
//   CHECKOUT_URL                Kaufseite (mit Paddle.js), bekommt ?box=… angehängt

import { createHmac, timingSafeEqual } from "node:crypto";
import { promises as fs } from "node:fs";
import path from "node:path";

const env = process.env;
export const PLANS = env.PLANS === "1";
const FREE_DEVICES = Number(env.FREE_DEVICES || 1);
const PRO_DEVICES = Number(env.PRO_DEVICES || 5);
const PADDLE_API = env.PADDLE_ENV === "live" ? "https://api.paddle.com" : "https://sandbox-api.paddle.com";
/** Abo-Zustände, in denen Pro gilt (past_due: Zahlung offen, Paddle versucht es noch) */
const ACTIVE = new Set(["active", "trialing", "past_due"]);
const BOX_RE = /^[A-Za-z0-9_-]{43}$/;

let dir = null;
export function init(dataDir) {
  dir = path.join(dataDir, "plans");
  return fs.mkdir(dir, { recursive: true });
}

/** Alle Abos eines Postfachs (je Abo eine Datei: `plans/<box>/<sub>.json`). */
async function subs(box) {
  const d = path.join(dir, box);
  const out = [];
  for (const n of await fs.readdir(d).catch(() => [])) {
    if (!n.endsWith(".json")) continue;
    try {
      out.push(JSON.parse(await fs.readFile(path.join(d, n), "utf8")));
    } catch {}
  }
  return out;
}

/** Maßgebliches Abo: das neueste aktive, sonst das zuletzt geänderte. Mehrere Abos (z. B. gekündigt und neu
 *  abgeschlossen, oder ein fremdes auf dasselbe Postfach) beeinflussen sich so nicht gegenseitig. */
async function load(box) {
  const all = (await subs(box)).sort((a, b) => String(b.occurred).localeCompare(String(a.occurred)));
  return all.find((p) => ACTIVE.has(p.status)) || all[0] || null;
}

/** Tarif eines Postfachs: `{pro, devices, push, status, until}`. */
export async function planOf(box) {
  if (!PLANS) return { plans: false, pro: true, devices: Infinity, push: true };
  const p = await load(box);
  const pro = !!p && ACTIVE.has(p.status);
  return {
    plans: true,
    pro,
    devices: pro ? PRO_DEVICES : FREE_DEVICES,
    push: pro,
    status: p?.status || null,
    until: p?.until || null,
    cancelAt: p?.cancelAt || null,
  };
}

/** Antwort für `GET /api/plan/:box` (nur das Cockpit). */
export async function describe(box) {
  const p = await planOf(box);
  return {
    plans: p.plans,
    pro: p.pro,
    devices: Number.isFinite(p.devices) ? p.devices : null,
    push: p.push,
    status: p.status ?? null,
    until: p.until ?? null,
    cancelAt: p.cancelAt ?? null,
    checkout: p.plans && env.CHECKOUT_URL ? `${env.CHECKOUT_URL}?box=${box}` : null,
    portal: p.plans && !!env.PADDLE_API_KEY && !!p.status,
  };
}

/** Signatur prüfen: `Paddle-Signature: ts=…;h1=…`, HMAC-SHA256 über „ts:Rumpf“. */
export function verifySignature(header, raw, secret, now = Date.now()) {
  if (!header || !secret) return false;
  const parts = Object.fromEntries(
    String(header)
      .split(";")
      .map((kv) => kv.split("=").map((s) => s.trim())),
  );
  const ts = Number(parts.ts);
  if (!ts || !parts.h1 || Math.abs(now / 1000 - ts) > 300) return false;
  const want = Buffer.from(createHmac("sha256", secret).update(`${parts.ts}:${raw}`).digest("hex"));
  const got = Buffer.from(String(parts.h1));
  return want.length === got.length && timingSafeEqual(want, got);
}

/** Webhook von Paddle verarbeiten. Gibt HTTP-Status zurück. */
export async function webhook(headers, raw) {
  if (!verifySignature(headers["paddle-signature"], raw, env.PADDLE_WEBHOOK_SECRET)) return 401;
  const ev = JSON.parse(raw);
  if (!String(ev.event_type || "").startsWith("subscription.")) return 200;
  const d = ev.data || {};
  const box = d.custom_data?.box;
  if (!BOX_RE.test(box || "")) {
    console.error("Paddle: Abo ohne Postfach", d.id);
    return 200; // nicht erneut senden lassen
  }
  if (!/^sub_[A-Za-z0-9]{1,64}$/.test(d.id || "")) return 200;
  const file = path.join(dir, box, d.id + ".json");
  let old = null;
  try {
    old = JSON.parse(await fs.readFile(file, "utf8"));
  } catch {}
  // Ältere Meldungen dürfen neuere nicht überschreiben (Paddle stellt nicht immer in Reihenfolge zu)
  if (old?.occurred && ev.occurred_at && ev.occurred_at < old.occurred) return 200;
  const rec = {
    subscription: d.id,
    customer: d.customer_id,
    status: d.status,
    until: d.current_billing_period?.ends_at || null,
    cancelAt: d.scheduled_change?.action === "cancel" ? d.scheduled_change.effective_at : null,
    occurred: ev.occurred_at || new Date().toISOString(),
  };
  await fs.mkdir(path.dirname(file), { recursive: true });
  await fs.writeFile(file + ".tmp", JSON.stringify(rec));
  await fs.rename(file + ".tmp", file);
  console.log(new Date().toISOString(), "Abo", d.status, box.slice(0, 6) + "…");
  return 200;
}

/** Kurzlebiger Link ins Paddle-Kundenportal (kündigen, Zahlungsart, Rechnungen). */
export async function portalUrl(box) {
  const p = await load(box);
  if (!p?.customer || !env.PADDLE_API_KEY) return null;
  const res = await fetch(`${PADDLE_API}/customers/${p.customer}/portal-sessions`, {
    method: "POST",
    headers: { Authorization: `Bearer ${env.PADDLE_API_KEY}`, "Content-Type": "application/json" },
    body: JSON.stringify({ subscription_ids: [p.subscription] }),
    signal: AbortSignal.timeout(15000),
  });
  if (!res.ok) throw Object.assign(new Error(`Paddle ${res.status}`), { status: 502 });
  return (await res.json()).data?.urls?.general?.overview || null;
}
