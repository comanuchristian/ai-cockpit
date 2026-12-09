// Schein-Cockpit zum Ausprobieren der Web-App ohne laufendes AI-Cockpit.
//   node relay/server.mjs &
//   node relay/test/fake-cockpit.mjs [http://127.0.0.1:8787]
// Gibt einen Kopplungs-Link aus, nimmt Aufträge an (nur Anzeige) und lädt einen Beispiel-Stand hoch.
import { generateDeviceKey, seal, open, mailboxOf, b64u, randomBytes } from "../public/crypto.js";

const base = (process.argv[2] || "http://127.0.0.1:8787").replace(/\/$/, "");
const mac = await generateDeviceKey();
const token = b64u(randomBytes(32));
const box = await mailboxOf(token);
const pairCode = b64u(randomBytes(16));
const devices = new Map(); // dev → pub
const results = [];
const auth = { Authorization: `Bearer ${token}` };

const link = { m: box, k: mac.pub, t: pairCode, n: "Test-Rechner" };
console.log("Kopplungs-Link:\n" + `${base}/#pair=${b64u(new TextEncoder().encode(JSON.stringify(link)))}\n`);

const now = () => Math.floor(Date.now() / 1000);
const t0 = now(); // feste Zeiten, damit sich der Stand nicht bei jedem Upload ändert
const snapshot = () => ({
  ts: now(),
  computer: "Test-Rechner",
  projects: [
    { id: "p1", path: "Kunde A / Webshop" },
    { id: "p2", path: "Verein / Website" },
    { id: "p3", path: "Kunde A / App" },
    { id: "p4", path: "Privat" },
  ],
  sessions: [
    { id: "s1", projectId: "p1", title: "Webshop Sitzung 1", agent: "claude", status: "waiting", lastActivity: t0 - 120, questions: [],
      reply: "Ich habe den Login-Fehler behoben.\n\n- Ursache: abgelaufenes Token wurde nicht erneuert\n- Tests laufen durch\n\nSoll ich das committen?" },
    { id: "s2", projectId: "p2", title: "☰ Startseite überarbeiten", agent: "claude", status: "needs_input", lastActivity: t0 - 30,
      questions: [{ question: "Welche Farbe soll der Kopf bekommen?", header: "Farbe", multiSelect: false,
        options: [{ label: "Blau", description: "wie bisher" }, { label: "Grün", description: "" }] }], reply: null },
    { id: "s3", projectId: "p1", title: "Webshop Sitzung 2", agent: "claude", status: "working", lastActivity: t0, questions: [], reply: "Ich schaue mir die Tests an …" },
    // Erledigtes und Ruhendes: steht in den Apps hinter „Erledigt & ruhend“
    { id: "s4", projectId: "p3", title: "App Sitzung 1", agent: "claude", status: "exited", lastActivity: t0 - 86400 * 3, questions: [], reply: "Erledigt." },
    { id: "s5", projectId: "p3", title: "☰ Anmeldung umbauen", agent: "claude", status: "waiting", lastActivity: t0 - 3600, questions: [], reply: "Die Anmeldung ist umgebaut und zusammengeführt." },
    { id: "s6", projectId: "p4", title: "Privat Sitzung 1", agent: "claude", status: "waiting", lastActivity: t0 - 86400 * 2, questions: [], reply: "Die Liste ist sortiert." },
    { id: "s7", projectId: "p4", title: "Terminal", agent: "shell", status: "working", lastActivity: t0 - 300, questions: [], reply: null },
  ],
  tasks: [
    { id: "t1", projectId: "p2", title: "Startseite überarbeiten", state: "started", sessionId: "s2", merged: false },
    { id: "t2", projectId: "p1", title: "Rechnungs-PDF prüfen", state: "open", sessionId: null, merged: false },
    { id: "t3", projectId: "p3", title: "Anmeldung umbauen", state: "done", sessionId: "s5", merged: true },
    { id: "t4", projectId: "p1", title: "Versandkosten anpassen", state: "started", sessionId: null, merged: false },
  ],
  results: results.slice(-30),
});

async function upload() {
  for (const [dev, pub] of devices) {
    const env = await seal({ privJwk: mac.jwk, pub: mac.pub, dev, peerPub: pub, mailbox: box, dir: "to-phone", payload: snapshot() });
    // `dev` im Paket ist das Gerät (wie im echten Cockpit)
    await fetch(`${base}/api/status/${box}/${dev}`, { method: "PUT", headers: { ...auth, "Content-Type": "application/json" }, body: JSON.stringify(env) });
  }
}

setInterval(upload, 4000);
for (;;) {
  const res = await fetch(`${base}/api/inbox/${box}?wait=25`, { headers: auth });
  for (const { id, env } of await res.json()) {
    const pub = devices.get(env.dev) || env.pub;
    try {
      const msg = await open({ privJwk: mac.jwk, peerPub: pub, mailbox: box, dir: "to-mac", env });
      if (!devices.has(env.dev)) {
        if (msg.type !== "pair" || msg.token !== pairCode) throw new Error("nicht gekoppelt");
        devices.set(env.dev, env.pub);
      }
      console.log("Auftrag:", msg);
      results.push({ id: msg.id, ok: true, text: `Angekommen: ${msg.type}`, at: now() });
      await upload();
    } catch (e) {
      console.log("Verworfen:", e.message);
    }
    await fetch(`${base}/api/inbox/${box}/${id}`, { method: "DELETE", headers: auth });
  }
}
