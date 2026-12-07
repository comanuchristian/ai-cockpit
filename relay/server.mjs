// AI-Cockpit Relay: Briefkasten zwischen Smartphone und Cockpit.
//
// Der Server speichert nur verschlüsselte Pakete und kann sie nicht lesen (Schlüssel liegen
// auf Handy und Rechner, siehe public/crypto.js). Außerdem liefert er die Web-App (public/) aus.
//
//   POST   /api/inbox/:box            Handy legt einen Auftrag ab (jeder, der das Postfach kennt)
//   GET    /api/inbox/:box?wait=25    Cockpit holt ab (Long-Polling), braucht das Token
//   DELETE /api/inbox/:box/:id        Cockpit löscht Erledigtes, braucht das Token
//   PUT    /api/status/:box/:dev      Cockpit legt den Stand für ein Gerät ab, braucht das Token
//   GET    /api/status/:box/:dev      Handy liest seinen Stand
//   DELETE /api/status/:box/:dev      Cockpit entfernt ein Gerät, braucht das Token
//   PUT    /api/push/:box/:dev        Cockpit hinterlegt das Push-Token eines Geräts, braucht das Token
//   POST   /api/push/:box/:dev        Cockpit schickt eine verschlüsselte Mitteilung, braucht das Token
//   GET    /api/plan/:box             Cockpit fragt seinen Tarif ab (plans.mjs), braucht das Token
//   GET    /api/plan/:box/portal      Link ins Kundenportal (Abo verwalten), braucht das Token
//   POST   /api/paddle/webhook        Abo-Änderungen von Paddle (signiert)
//
// Postfach = base64url(SHA-256(Token)). Der Server speichert kein Token, er prüft nur den Hash.
// Ohne Abhängigkeiten, Node ≥ 20. Einstellungen per Umgebung: PORT, DATA_DIR,
// TRUST_PROXY=1 (hinter einem Reverse-Proxy: Client-IP aus dem letzten X-Forwarded-For-Eintrag).

import http from "node:http";
import { createHash, randomBytes, timingSafeEqual } from "node:crypto";
import { promises as fs, createReadStream } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import * as plans from "./plans.mjs";
import { deliver, validRegistration, pushAvailable } from "./push.mjs";

const PORT = Number(process.env.PORT || 8787);
const HERE = path.dirname(fileURLToPath(import.meta.url));
const DATA = path.resolve(process.env.DATA_DIR || path.join(HERE, "data"));
const PUBLIC = path.join(HERE, "public");
const TRUST_PROXY = process.env.TRUST_PROXY === "1";

const MAX_MESSAGE = 64 * 1024; // ein Auftrag
const MAX_STATUS = 1024 * 1024; // ein Stand
const MAX_MESSAGES = 200; // je Postfach
const MESSAGE_TTL = 7 * 24 * 3600 * 1000; // Aufträge verfallen nach 7 Tagen
const BOX_TTL = 90 * 24 * 3600 * 1000; // ungenutzte Postfächer nach 90 Tagen weg
const MAX_WAIT = 30; // Sekunden Long-Polling
const RATE = 300; // Anfragen je Minute und IP
const MAX_PUSH_ENV = 4096; // eine Mitteilung (Apple erlaubt 4 KB je Push)
const PUSH_PER_HOUR = 120; // Mitteilungen je Postfach und Stunde

const BOX_RE = /^[A-Za-z0-9_-]{43}$/;
const DEV_RE = /^[A-Za-z0-9_-]{22}$/;
const ID_RE = /^[0-9]{13}-[a-f0-9]{12}$/;

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".webmanifest": "application/manifest+json",
  ".svg": "image/svg+xml",
  ".png": "image/png",
};

// Wartende Abholer je Postfach (Long-Polling)
const waiters = new Map();

function b64u(buf) {
  return Buffer.from(buf).toString("base64url");
}

function boxDir(box) {
  return path.join(DATA, box);
}

function send(res, code, body, headers = {}) {
  const data = body === undefined ? "" : typeof body === "string" ? body : JSON.stringify(body);
  res.writeHead(code, {
    "Content-Type": typeof body === "string" ? "text/plain; charset=utf-8" : "application/json",
    "Cache-Control": "no-store",
    ...headers,
  });
  res.end(data);
}

/** Token aus `Authorization: Bearer …` passt zum Postfach? */
function authorized(req, box) {
  const m = /^Bearer ([A-Za-z0-9_-]{20,200})$/.exec(req.headers.authorization || "");
  if (!m) return false;
  const a = Buffer.from(b64u(createHash("sha256").update(m[1]).digest()));
  const b = Buffer.from(box);
  return a.length === b.length && timingSafeEqual(a, b);
}

async function readBody(req, limit) {
  const chunks = [];
  let size = 0;
  for await (const c of req) {
    size += c.length;
    if (size > limit) throw Object.assign(new Error("Zu groß"), { status: 413 });
    chunks.push(c);
  }
  return Buffer.concat(chunks).toString("utf8");
}

/** Paket grob prüfen (Aufbau, keine Inhalte – die sind verschlüsselt). */
function validEnvelope(env) {
  const str = (v, max) => typeof v === "string" && v.length <= max && /^[A-Za-z0-9_-]*$/.test(v);
  return (
    env && env.v === 1 && DEV_RE.test(env.dev) && str(env.salt, 64) && str(env.iv, 32) && str(env.ct, MAX_STATUS * 2) &&
    (env.pub === undefined || str(env.pub, 200))
  );
}

async function listInbox(box) {
  const dir = path.join(boxDir(box), "inbox");
  let names = [];
  try {
    names = (await fs.readdir(dir)).filter((n) => n.endsWith(".json")).sort();
  } catch {
    return [];
  }
  const out = [];
  for (const n of names) {
    try {
      out.push({ id: n.slice(0, -5), env: JSON.parse(await fs.readFile(path.join(dir, n), "utf8")) });
    } catch {}
  }
  return out;
}

async function touch(box) {
  await fs.mkdir(boxDir(box), { recursive: true });
  const t = new Date();
  await fs.utimes(boxDir(box), t, t).catch(() => {});
}

function wake(box) {
  const list = waiters.get(box);
  if (!list) return;
  waiters.delete(box);
  for (const fn of list) fn();
}

// Einfache Begrenzung je IP gegen Missbrauch
const hits = new Map();
function limited(req) {
  // Den letzten Eintrag hängt der eigene Proxy an; frühere kann der Absender fälschen.
  const fwd = TRUST_PROXY ? (req.headers["x-forwarded-for"] || "").split(",").pop().trim() : "";
  let ip = (fwd || req.socket.remoteAddress || "").replace(/^::ffff:/, "");
  // IPv6: ein Anschluss hat ein ganzes /64-Netz, deshalb danach zählen
  if (ip.includes(":")) ip = ip.split(":").slice(0, 4).join(":");
  const minute = Math.floor(Date.now() / 60000);
  const h = hits.get(ip);
  if (!h || h.minute !== minute) {
    // Alte Minuten wegräumen, damit die Liste nicht wächst
    if (hits.size > 10000) for (const [k, v] of hits) if (v.minute !== minute) hits.delete(k);
    hits.set(ip, { minute, n: 1 });
    return false;
  }
  return ++h.n > RATE;
}

// Geräte je Postfach in Kopplungs-Reihenfolge (devices.json). Erlaubt sind die ersten N laut Tarif –
// so verlieren nach einer Kündigung die zuletzt hinzugekommenen Geräte den Zugang, nicht die ersten.
async function deviceList(box) {
  try {
    return JSON.parse(await fs.readFile(path.join(boxDir(box), "devices.json"), "utf8"));
  } catch {
    // Ältere Postfächer: aus vorhandenen Ständen übernehmen
    const names = (await fs.readdir(boxDir(box)).catch(() => [])).filter((n) => /^status-.{22}\.json$/.test(n));
    return names.map((n) => n.slice(7, -5));
  }
}
async function saveDeviceList(box, list) {
  await fs.mkdir(boxDir(box), { recursive: true });
  await fs.writeFile(path.join(boxDir(box), "devices.json"), JSON.stringify(list));
}
async function deviceAllowed(box, dev, register) {
  const list = await deviceList(box);
  if (!list.includes(dev)) {
    if (!register) return true; // unbekannt: GET liefert ohnehin 404
    list.push(dev);
    await saveDeviceList(box, list);
  }
  const { devices } = await plans.planOf(box);
  return list.indexOf(dev) < devices;
}
async function forgetDevice(box, dev) {
  const list = await deviceList(box);
  if (list.includes(dev)) await saveDeviceList(box, list.filter((d) => d !== dev));
}

// Mitteilungen je Postfach und Stunde begrenzen
const pushCount = new Map();
function pushLimited(box) {
  const hour = Math.floor(Date.now() / 3600000);
  const c = pushCount.get(box);
  if (!c || c.hour !== hour) {
    pushCount.set(box, { hour, n: 1 });
    return false;
  }
  return ++c.n > PUSH_PER_HOUR;
}

/** Universal Links (iOS): Kopplungs-Links /pair öffnen die App. APPLE_APP_IDS = „TEAM.bundle“, kommagetrennt. */
function appleAssociation() {
  const ids = (process.env.APPLE_APP_IDS || "").split(",").map((s) => s.trim()).filter(Boolean);
  return { applinks: { details: ids.length ? [{ appIDs: ids, components: [{ "/": "/pair" }] }] : [] } };
}

/** App Links (Android). ANDROID_PACKAGE, ANDROID_CERT_SHA256 (Fingerabdrücke, kommagetrennt). */
function androidLinks() {
  const prints = (process.env.ANDROID_CERT_SHA256 || "").split(",").map((s) => s.trim()).filter(Boolean);
  if (!prints.length) return [];
  return [
    {
      relation: ["delegate_permission/common.handle_all_urls"],
      target: { namespace: "android_app", package_name: process.env.ANDROID_PACKAGE || "de.comanu.aicockpit", sha256_cert_fingerprints: prints },
    },
  ];
}

async function api(req, res, parts, url) {
  const [, kind, box, sub] = parts; // ["api", "inbox"|"status"|"push"|"plan", box, id|dev|"portal"]
  if (!BOX_RE.test(box || "")) return send(res, 400, { error: "Ungültiges Postfach" });

  if (kind === "inbox") {
    if (req.method === "POST" && !sub) {
      const env = JSON.parse(await readBody(req, MAX_MESSAGE));
      if (!validEnvelope(env)) return send(res, 400, { error: "Ungültiges Paket" });
      // Nur in Postfächer, die ein Cockpit schon abholt – sonst könnte jeder beliebig viele anlegen
      if (!(await fs.stat(boxDir(box)).catch(() => null))) return send(res, 404, { error: "Postfach unbekannt – läuft das AI-Cockpit mit eingeschalteter Fernsteuerung?" });
      const dir = path.join(boxDir(box), "inbox");
      await fs.mkdir(dir, { recursive: true });
      if ((await fs.readdir(dir)).length >= MAX_MESSAGES) return send(res, 429, { error: "Postfach voll" });
      const id = `${Date.now()}-${randomBytes(6).toString("hex")}`;
      await fs.writeFile(path.join(dir, id + ".json"), JSON.stringify(env));
      await touch(box);
      wake(box);
      return send(res, 201, { id });
    }
    if (!authorized(req, box)) return send(res, 401, { error: "Nicht berechtigt" });
    if (req.method === "GET" && !sub) {
      await touch(box);
      let items = await listInbox(box);
      const wait = Math.min(Number(url.searchParams.get("wait")) || 0, MAX_WAIT);
      if (!items.length && wait > 0) {
        await new Promise((resolve) => {
          const timer = setTimeout(done, wait * 1000);
          function done() {
            clearTimeout(timer);
            const l = waiters.get(box);
            if (l) l.delete(done);
            resolve();
          }
          if (!waiters.has(box)) waiters.set(box, new Set());
          waiters.get(box).add(done);
          req.on("close", done);
        });
        if (res.destroyed) return;
        items = await listInbox(box);
      }
      return send(res, 200, items);
    }
    if (req.method === "DELETE" && sub && ID_RE.test(sub)) {
      await fs.rm(path.join(boxDir(box), "inbox", sub + ".json"), { force: true });
      return send(res, 204);
    }
    return send(res, 405, { error: "Nicht erlaubt" });
  }

  if (kind === "status") {
    if (!DEV_RE.test(sub || "")) return send(res, 400, { error: "Ungültiges Gerät" });
    const file = path.join(boxDir(box), `status-${sub}.json`);
    if (req.method === "GET") {
      if (!(await deviceAllowed(box, sub, false))) return send(res, 402, { error: "Gerät über der Grenze des Tarifs" });
      try {
        return send(res, 200, await fs.readFile(file, "utf8"), { "Content-Type": "application/json" });
      } catch {
        return send(res, 404, { error: "Noch kein Stand" });
      }
    }
    if (!authorized(req, box)) return send(res, 401, { error: "Nicht berechtigt" });
    if (req.method === "PUT") {
      // Grenze vor dem Lesen des Rumpfs prüfen
      if (!(await deviceAllowed(box, sub, true))) {
        await fs.rm(file, { force: true });
        return send(res, 402, { error: "Gerät über der Grenze des Tarifs" });
      }
      const env = JSON.parse(await readBody(req, MAX_STATUS));
      if (!validEnvelope(env) || env.dev !== sub) return send(res, 400, { error: "Ungültiges Paket" });
      await touch(box);
      await fs.writeFile(file + ".tmp", JSON.stringify(env));
      await fs.rename(file + ".tmp", file);
      return send(res, 204);
    }
    if (req.method === "DELETE") {
      await fs.rm(file, { force: true });
      await fs.rm(path.join(boxDir(box), `push-${sub}.json`), { force: true });
      await forgetDevice(box, sub);
      return send(res, 204);
    }
    return send(res, 405, { error: "Nicht erlaubt" });
  }

  if (kind === "push") {
    if (!DEV_RE.test(sub || "")) return send(res, 400, { error: "Ungültiges Gerät" });
    if (!authorized(req, box)) return send(res, 401, { error: "Nicht berechtigt" });
    const file = path.join(boxDir(box), `push-${sub}.json`);
    if (req.method === "PUT") {
      const reg = JSON.parse(await readBody(req, 8192));
      if (!validRegistration(reg)) return send(res, 400, { error: "Ungültige Registrierung" });
      await touch(box);
      await fs.writeFile(file, JSON.stringify({ platform: reg.platform, token: reg.token, sandbox: !!reg.sandbox }));
      return send(res, 204);
    }
    if (req.method === "DELETE") {
      await fs.rm(file, { force: true });
      return send(res, 204);
    }
    if (req.method === "POST") {
      const { env } = JSON.parse(await readBody(req, MAX_PUSH_ENV + 512));
      if (!validEnvelope(env) || env.dev !== sub || JSON.stringify(env).length > MAX_PUSH_ENV) {
        return send(res, 400, { error: "Ungültige Mitteilung" });
      }
      if (!(await plans.planOf(box)).push) return send(res, 402, { error: "Mitteilungen sind in diesem Tarif nicht enthalten" });
      if (pushLimited(box)) return send(res, 429, { error: "Zu viele Mitteilungen" });
      let reg;
      try {
        reg = JSON.parse(await fs.readFile(file, "utf8"));
      } catch {
        return send(res, 404, { error: "Gerät hat keine Mitteilungen eingeschaltet" });
      }
      const r = await deliver(reg, box, env);
      if (r.gone) await fs.rm(file, { force: true });
      return r.ok ? send(res, 202, { ok: true }) : send(res, r.gone ? 410 : 502, { error: r.error || "Zustellung fehlgeschlagen" });
    }
    return send(res, 405, { error: "Nicht erlaubt" });
  }

  if (kind === "plan") {
    if (!authorized(req, box)) return send(res, 401, { error: "Nicht berechtigt" });
    if (req.method !== "GET") return send(res, 405, { error: "Nicht erlaubt" });
    if (sub === "portal") {
      const url = await plans.portalUrl(box);
      return url ? send(res, 200, { url }) : send(res, 404, { error: "Kein Abo" });
    }
    return send(res, 200, { ...(await plans.describe(box)), pushPlatforms: pushAvailable });
  }
  return send(res, 404, { error: "Unbekannt" });
}

async function serveStatic(req, res, url) {
  let rel = decodeURIComponent(url.pathname);
  if (rel === "/" || rel === "" || rel === "/pair") rel = "/index.html";
  const file = path.normalize(path.join(PUBLIC, rel));
  if (!file.startsWith(PUBLIC + path.sep)) return send(res, 404, "Nicht gefunden");
  try {
    const st = await fs.stat(file);
    if (!st.isFile()) throw new Error();
    res.writeHead(200, {
      "Content-Type": MIME[path.extname(file)] || "application/octet-stream",
      "Cache-Control": "no-cache",
      // Kein fremdes Skript, keine Einbettung: Die Web-App hält die Schlüssel.
      "Content-Security-Policy":
        "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
      "Referrer-Policy": "no-referrer",
      "X-Content-Type-Options": "nosniff",
    });
    createReadStream(file).pipe(res);
  } catch {
    send(res, 404, "Nicht gefunden");
  }
}

const server = http.createServer(async (req, res) => {
  try {
    if (limited(req)) return send(res, 429, { error: "Zu viele Anfragen" });
    const url = new URL(req.url, "http://relay");
    const parts = url.pathname.split("/").filter(Boolean);
    if (url.pathname === "/healthz") return send(res, 200, "ok");
    if (url.pathname === "/.well-known/apple-app-site-association") return send(res, 200, appleAssociation());
    if (url.pathname === "/.well-known/assetlinks.json") return send(res, 200, androidLinks());
    if (url.pathname === "/api/paddle/webhook" && req.method === "POST") {
      // Rohtext nötig: Die Signatur gilt für den Rumpf genau so, wie er ankommt
      return send(res, await plans.webhook(req.headers, await readBody(req, 256 * 1024)), {});
    }
    if (parts[0] === "api") return await api(req, res, parts, url);
    if (req.method !== "GET" && req.method !== "HEAD") return send(res, 405, "Nicht erlaubt");
    return await serveStatic(req, res, url);
  } catch (e) {
    // Unerwartete Fehler protokollieren (ohne Inhalte, die sind ohnehin verschlüsselt)
    if (!e.status && !(e instanceof SyntaxError)) console.error(new Date().toISOString(), req.method, req.url.split("?")[0], e.code || e.message);
    if (!res.headersSent) send(res, e.status || (e instanceof SyntaxError ? 400 : 500), { error: e.status ? e.message : "Fehler" });
  }
});

/** Abgelaufene Aufträge und verwaiste Postfächer entfernen (stündlich). */
async function cleanup() {
  const now = Date.now();
  let boxes = [];
  try {
    boxes = await fs.readdir(DATA);
  } catch {
    return;
  }
  for (const box of boxes.filter((b) => BOX_RE.test(b))) {
    const dir = boxDir(box);
    try {
      const st = await fs.stat(dir);
      if (now - st.mtimeMs > BOX_TTL) {
        await fs.rm(dir, { recursive: true, force: true });
        continue;
      }
      const inbox = path.join(dir, "inbox");
      for (const n of await fs.readdir(inbox).catch(() => [])) {
        if (now - Number(n.split("-")[0]) > MESSAGE_TTL) await fs.rm(path.join(inbox, n), { force: true });
      }
    } catch {}
  }
  hits.clear();
  const hour = Math.floor(Date.now() / 3600000);
  for (const [k, v] of pushCount) if (v.hour !== hour) pushCount.delete(k);
}

await fs.mkdir(DATA, { recursive: true });
await plans.init(DATA);
setInterval(cleanup, 3600 * 1000).unref();
cleanup();
server.requestTimeout = 0; // Long-Polling
server.headersTimeout = 20_000;
server.listen(PORT, () => console.log(`AI-Cockpit Relay auf Port ${PORT}, Daten in ${DATA}`));
