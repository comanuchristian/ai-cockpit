// Web-App fürs Smartphone: koppeln, Stand ansehen, Aufträge schicken.
// Alles, was den Server verlässt, ist mit crypto.js verschlüsselt. Die Schlüssel liegen nur hier
// im Speicher des Browsers (localStorage) und im AI-Cockpit auf dem Rechner.

import { generateDeviceKey, seal, open, b64u, unb64u } from "./crypto.js";

const STORE = "aic.pairings";
const PENDING = "aic.pending";
const POLL_MS = 4000;

const STATUS = {
  needs_input: "Rückfrage",
  waiting: "fertig",
  working: "arbeitet",
  starting: "startet",
  exited: "beendet",
};
const ORDER = { needs_input: 0, waiting: 1, working: 2, starting: 3, exited: 4 };

const $main = document.getElementById("main");
const $sub = document.getElementById("sub");
const $dot = document.getElementById("dot");

let pairings = load(STORE, []);
let current = pairings[0] || null;
let status = null; // entschlüsselter Stand vom Rechner
let statusError = null;
let lastKey = "";
let tab = "sessions";
let dirty = false;
const drafts = new Map(); // Entwürfe je Sitzung, überstehen das Neuzeichnen
const openReplies = new Set();
let pending = load(PENDING, []); // abgeschickte Aufträge ohne Rückmeldung
let form = { kind: "task", projectId: "", title: "", text: "", start: true };

function load(key, fallback) {
  try {
    return JSON.parse(localStorage.getItem(key)) ?? fallback;
  } catch {
    return fallback;
  }
}
function save() {
  localStorage.setItem(STORE, JSON.stringify(pairings));
  localStorage.setItem(PENDING, JSON.stringify(pending));
}

/** Kleiner Helfer zum Bauen von Elementen; Text immer als textContent (kein HTML). */
function h(tag, props = {}, ...children) {
  const el = document.createElement(tag);
  for (const [k, v] of Object.entries(props)) {
    if (k === "class") el.className = v;
    else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
    else if (v === true) el.setAttribute(k, "");
    else if (v !== false && v != null) el.setAttribute(k, v);
  }
  for (const c of children.flat()) {
    if (c == null || c === false) continue;
    el.append(c instanceof Node ? c : document.createTextNode(String(c)));
  }
  return el;
}

let toastTimer;
function toast(text, err = false) {
  document.querySelector(".toast")?.remove();
  const t = h("div", { class: "toast" + (err ? " err" : "") }, text);
  document.body.append(t);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => t.remove(), 4500);
}

function ago(ts) {
  const s = Math.max(0, Math.round(Date.now() / 1000 - ts));
  if (s < 60) return "gerade eben";
  if (s < 3600) return `vor ${Math.round(s / 60)} min`;
  if (s < 86400) return `vor ${Math.round(s / 3600)} h`;
  return new Date(ts * 1000).toLocaleDateString("de-DE");
}

function newId() {
  return b64u(globalThis.crypto.getRandomValues(new Uint8Array(12)));
}

// ---------- Verbindung ----------

async function api(path, opts = {}) {
  const res = await fetch(path, { ...opts, headers: { "Content-Type": "application/json", ...(opts.headers || {}) } });
  if (!res.ok) {
    const body = await res.json().catch(() => ({}));
    throw Object.assign(new Error(body.error || `HTTP ${res.status}`), { status: res.status });
  }
  return res.status === 204 ? null : res.json();
}

/** Auftrag verschlüsseln und ins Postfach legen. */
async function sendOrder(p, { label, ...payload }, { withPub = false } = {}) {
  const msg = { id: newId(), ts: Math.floor(Date.now() / 1000), ...payload };
  const env = await seal({
    privJwk: p.jwk, pub: p.pub, dev: p.dev, peerPub: p.macPub,
    mailbox: p.box, dir: "to-mac", payload: msg, withPub,
  });
  await api(`api/inbox/${p.box}`, { method: "POST", body: JSON.stringify(env) });
  pending.push({ id: msg.id, box: p.box, label: label || "Auftrag", at: msg.ts });
  pending = pending.slice(-20);
  save();
  return msg.id;
}

async function fetchStatus() {
  if (!current) return;
  try {
    const env = await api(`api/status/${current.box}/${current.dev}`);
    const s = await open({ privJwk: current.jwk, peerPub: current.macPub, mailbox: current.box, dir: "to-phone", env });
    // Nur neu zeichnen, wenn sich inhaltlich etwas geändert hat (sonst gehen Tipper ins Leere)
    const { ts, ...content } = s;
    const key = JSON.stringify(content);
    const same = key === lastKey && statusError === null;
    lastKey = key;
    status = s;
    statusError = null;
    if (!current.confirmed) {
      current.confirmed = true;
      save();
    }
    // Erledigte Aufträge aus der Warteliste nehmen und melden
    const done = new Map((s.results || []).map((r) => [r.id, r]));
    const still = [];
    for (const p of pending) {
      const r = done.get(p.id);
      if (p.box === current.box && r) toast((r.ok ? "✓ " : "✗ ") + r.text, !r.ok);
      else if (Date.now() / 1000 - p.at < 7 * 86400) still.push(p);
    }
    if (still.length !== pending.length) {
      pending = still;
      save();
    }
    if (same) return renderHeader();
  } catch (e) {
    statusError =
      e.status === 404
        ? current.confirmed
          ? "Kein Stand vom Rechner – wurde das Gerät dort entfernt?"
          : "Warte auf den Rechner … (AI-Cockpit muss laufen)"
        : e.status
          ? `Relay: ${e.message}`
          : e.name === "OperationError"
            ? "Stand lässt sich nicht entschlüsseln – bitte neu koppeln."
            : "Keine Verbindung zum Relay";
  }
  render();
}

// ---------- Koppeln ----------

function guessName() {
  const ua = navigator.userAgent;
  if (/iPhone/.test(ua)) return "iPhone";
  if (/iPad/.test(ua)) return "iPad";
  if (/Android/.test(ua)) return "Android";
  return "Smartphone";
}

function parsePairLink() {
  const m = /#pair=([A-Za-z0-9_-]+)/.exec(location.hash);
  if (!m) return null;
  try {
    const d = JSON.parse(new TextDecoder().decode(unb64u(m[1])));
    if (!/^[A-Za-z0-9_-]{43}$/.test(d.m) || !d.k || !d.t) return null;
    return { box: d.m, macPub: d.k, token: d.t, macName: d.n || "Rechner" };
  } catch {
    return null;
  }
}

function renderPair(link) {
  let name = guessName();
  const btn = h("button", { class: "primary", onclick: go }, "Koppeln");
  $main.replaceChildren(
    h("div", { class: "card" },
      h("h3", {}, `Mit „${link.macName}“ koppeln`),
      h("p", { class: "hint" },
        "Dieses Gerät erzeugt jetzt einen eigenen Schlüssel. Aufträge werden damit verschlüsselt, " +
        "nur dein AI-Cockpit kann sie öffnen. Der Server sieht nichts davon."),
      h("label", {}, "Name dieses Geräts"),
      h("input", { value: name, oninput: (e) => (name = e.target.value) }),
      h("p", {}, btn),
      h("button", { class: "link", onclick: () => { history.replaceState(null, "", location.pathname); start(); } }, "Abbrechen"),
    ),
  );
  async function go() {
    btn.disabled = true;
    try {
      const key = await generateDeviceKey();
      const p = {
        box: link.box, macPub: link.macPub, macName: link.macName,
        jwk: key.jwk, pub: key.pub, dev: key.dev, name: name.trim() || "Smartphone", confirmed: false,
      };
      await sendOrder(p, { type: "pair", token: link.token, name: p.name, label: "Kopplung" }, { withPub: true });
      pairings = pairings.filter((x) => x.box !== p.box);
      pairings.unshift(p);
      current = p;
      save();
      history.replaceState(null, "", location.pathname);
      toast("Kopplung geschickt – der Rechner bestätigt gleich.");
      start();
    } catch (e) {
      btn.disabled = false;
      toast("Koppeln fehlgeschlagen: " + e.message, true);
    }
  }
}

function renderWelcome() {
  $sub.textContent = "nicht gekoppelt";
  $main.replaceChildren(
    h("div", { class: "card" },
      h("h3", {}, "Mit deinem AI-Cockpit verbinden"),
      h("ol", { class: "steps" },
        h("li", {}, "Am Rechner im AI-Cockpit die Einstellungen öffnen (Zahnrad unten links)."),
        h("li", {}, "Unter „Smartphone“ die Adresse dieses Servers eintragen und „Smartphone koppeln“ wählen."),
        h("li", {}, "Den QR-Code mit der Kamera dieses Geräts scannen."),
      ),
      h("p", { class: "hint" },
        "Tipp: Danach über „Teilen → Zum Home-Bildschirm“ als App ablegen."),
    ),
  );
}

// ---------- Ansichten ----------

function projectPath(id) {
  return status?.projects?.find((p) => p.id === id)?.path || "(Projekt gelöscht)";
}

function sessionCard(s) {
  const canSend = s.agent === "claude" && s.status !== "exited";
  // Eingeklappt das Ende zeigen: Dort steht meist das Ergebnis oder Claudes Frage.
  const long = s.reply && s.reply.length > 320;
  const shown = long && !openReplies.has(s.id) ? "… " + s.reply.slice(-320).replace(/^\S*\s/, "") : s.reply;
  const reply = s.reply
    ? h("div", {
        class: "reply" + (long ? " long" : ""),
        title: long ? "Tippen für die ganze Antwort" : null,
        onclick: () => { if (!long) return; openReplies.has(s.id) ? openReplies.delete(s.id) : openReplies.add(s.id); render(true); },
      }, shown)
    : null;
  const questions = (s.questions || []).map((q) =>
    h("div", { class: "question" },
      h("b", {}, q.question),
      h("ul", {}, (q.options || []).map((o) => h("li", {}, o.label + (o.description ? ` – ${o.description}` : "")))),
      h("span", { class: "hint" }, "Auswahl bitte am Rechner treffen."),
    ),
  );
  let send = null;
  if (canSend && s.status !== "needs_input") {
    const ta = h("textarea", {
      placeholder: s.status === "waiting" ? "Antwort an Claude …" : "Nachricht (wartet, bis Claude fertig ist) …",
      oninput: (e) => drafts.set(s.id, e.target.value),
    });
    ta.value = drafts.get(s.id) || "";
    const btn = h("button", {
      class: "primary",
      onclick: async () => {
        const text = ta.value.trim();
        if (!text) return;
        btn.disabled = true;
        try {
          await sendOrder(current, { type: "send", sessionId: s.id, text, label: s.title });
          drafts.delete(s.id);
          ta.value = "";
          toast("Verschlüsselt verschickt.");
        } catch (e) {
          toast("Senden fehlgeschlagen: " + e.message, true);
        }
        btn.disabled = false;
      },
    }, "Senden");
    send = h("div", { class: "send" }, ta, btn);
  }
  return h("div", { class: "card" },
    h("div", { class: "row" },
      h("div", { class: "grow" },
        h("h3", {}, s.title),
        h("div", { class: "meta" }, `${projectPath(s.projectId)} · ${ago(s.lastActivity)}`),
      ),
      h("span", { class: "pill " + s.status }, s.agent === "shell" && s.status !== "exited" ? "Terminal" : STATUS[s.status] || s.status),
    ),
    questions,
    reply,
    send,
  );
}

function renderSessions() {
  const list = (status.sessions || []).slice().sort(
    (a, b) => (ORDER[a.status] ?? 9) - (ORDER[b.status] ?? 9) || b.lastActivity - a.lastActivity,
  );
  if (!list.length) return [h("div", { class: "empty" }, "Keine laufenden Sitzungen. Starte eine unter „Neu“.")];
  return list.map(sessionCard);
}

function taskColumn(t) {
  if (t.state === "done" || t.merged) return "Erledigt";
  if (t.state === "open") return "Offen";
  const s = status.sessions?.find((x) => x.id === t.sessionId);
  if (!s) return "In Arbeit";
  return { needs_input: "Rückfrage", waiting: "Prüfen", exited: "Prüfen" }[s.status] || "In Arbeit";
}

function renderTasks() {
  const tasks = status.tasks || [];
  if (!tasks.length) return [h("div", { class: "empty" }, "Noch keine Aufgaben.")];
  const cols = ["Rückfrage", "Prüfen", "In Arbeit", "Offen", "Erledigt"];
  const out = [];
  for (const c of cols) {
    const items = tasks.filter((t) => taskColumn(t) === c);
    if (!items.length) continue;
    out.push(h("div", { class: "section-title" }, `${c} (${items.length})`));
    for (const t of items.slice(0, c === "Erledigt" ? 10 : 100)) {
      out.push(h("div", { class: "card" },
        h("h3", {}, t.title),
        h("div", { class: "meta" }, projectPath(t.projectId)),
      ));
    }
  }
  return out;
}

function renderNew() {
  const projects = status.projects || [];
  if (!projects.length) return [h("div", { class: "empty" }, "Im AI-Cockpit gibt es noch keine Projekte.")];
  if (!projects.some((p) => p.id === form.projectId)) form.projectId = projects[0].id;
  const set = (k) => (e) => { form[k] = e.target.type === "checkbox" ? e.target.checked : e.target.value; };
  const btn = h("button", { class: "primary", onclick: submit }, "Verschlüsselt senden");
  async function submit() {
    const title = form.title.trim();
    const text = form.text.trim();
    if (form.kind === "task" && !title) return toast("Bitte einen Titel angeben.", true);
    if (form.kind === "session" && !text) return toast("Bitte eine Nachricht eingeben.", true);
    btn.disabled = true;
    try {
      if (form.kind === "task") {
        await sendOrder(current, { type: "task", projectId: form.projectId, title, description: text, start: form.start, label: title });
      } else {
        await sendOrder(current, { type: "session", projectId: form.projectId, text, label: "Neue Sitzung" });
      }
      form = { ...form, title: "", text: "" };
      toast("Verschlüsselt verschickt.");
      tab = form.kind === "task" ? "tasks" : "sessions";
      render(true);
    } catch (e) {
      toast("Senden fehlgeschlagen: " + e.message, true);
      btn.disabled = false;
    }
  }
  const kind = h("div", { class: "tabs" },
    h("button", { class: form.kind === "task" ? "on" : "", onclick: () => { form.kind = "task"; render(true); } }, "Kanban-Aufgabe"),
    h("button", { class: form.kind === "session" ? "on" : "", onclick: () => { form.kind = "session"; render(true); } }, "Neue Sitzung"),
  );
  const select = h("select", { onchange: set("projectId") }, projects.map((p) => h("option", { value: p.id }, p.path)));
  select.value = form.projectId;
  const title = h("input", { placeholder: "z. B. Login-Fehler beheben", oninput: set("title") });
  title.value = form.title;
  const text = h("textarea", {
    placeholder: form.kind === "task" ? "Beschreibung (optional)" : "Was soll Claude tun?",
    oninput: set("text"),
  });
  text.value = form.text;
  return [
    kind,
    h("div", { class: "card" },
      h("label", {}, "Projekt"), select,
      form.kind === "task" ? [h("label", {}, "Titel"), title] : null,
      h("label", {}, form.kind === "task" ? "Beschreibung" : "Erste Nachricht an Claude"), text,
      form.kind === "task"
        ? h("label", { class: "check" },
            h("input", { type: "checkbox", checked: form.start, onchange: set("start") }),
            "Gleich starten (eigener Worktree und Sitzung)")
        : null,
      h("p", {}, btn),
      h("p", { class: "hint" }, "Der Auftrag wird auf diesem Gerät verschlüsselt. Nur dein AI-Cockpit kann ihn öffnen."),
    ),
  ];
}

function renderMore() {
  const results = (status?.results || []).slice().reverse();
  return [
    h("div", { class: "section-title" }, "Letzte Aufträge"),
    h("div", { class: "results" },
      results.length
        ? results.map((r) => h("div", { class: "card" + (r.ok ? "" : " bad") }, (r.ok ? "✓ " : "✗ ") + r.text, h("div", { class: "meta" }, ago(r.at))))
        : h("div", { class: "hint" }, "Noch keine."),
    ),
    h("div", { class: "section-title" }, "Gekoppelte Rechner"),
    pairings.map((p) =>
      h("div", { class: "card row" },
        h("div", { class: "grow" }, h("h3", {}, p.macName), h("div", { class: "meta" }, `als „${p.name}“`)),
        pairings.length > 1 && p !== current
          ? h("button", { onclick: () => { current = p; status = null; lastKey = ""; fetchStatus(); render(true); } }, "Wählen")
          : null,
        h("button", {
          onclick: () => {
            if (!confirm(`Kopplung mit „${p.macName}“ auf diesem Gerät löschen? Im AI-Cockpit das Gerät bitte ebenfalls entfernen.`)) return;
            pairings = pairings.filter((x) => x !== p);
            if (current === p) { current = pairings[0] || null; status = null; }
            save();
            start();
          },
        }, "Löschen"),
      ),
    ),
    h("p", { class: "hint" }, "Weiteren Rechner koppeln: dort den QR-Code scannen."),
  ];
}

function renderHeader() {
  if (!current) return;
  $sub.textContent = status ? `${status.computer || current.macName} · Stand ${ago(status.ts)}` : current.macName;
  $dot.className = "dot " + (statusError ? "err" : status ? "ok" : "");
}

/** Neu zeichnen; während der Eingabe nur vormerken, damit nichts verloren geht. */
function render(force = false) {
  if (parsePairLink()) return; // Kopplungsansicht nicht überschreiben
  if (!current) return renderWelcome();
  const a = document.activeElement;
  if (!force && a && $main.contains(a) && /^(INPUT|TEXTAREA|SELECT)$/.test(a.tagName)) {
    dirty = true;
    return;
  }
  dirty = false;
  renderHeader();
  if (!status) {
    $main.replaceChildren(h("div", { class: "empty" }, statusError || "Lade …"), ...renderMore().flat());
    return;
  }
  const waiting = (status.sessions || []).filter((s) => s.status === "needs_input" || s.status === "waiting").length;
  const tabs = h("div", { class: "tabs" },
    [["sessions", `Sitzungen${waiting ? ` (${waiting})` : ""}`], ["tasks", "Aufgaben"], ["new", "Neu"], ["more", "Mehr"]].map(([id, label]) =>
      h("button", { class: tab === id ? "on" : "", onclick: () => { tab = id; render(true); } }, label),
    ),
  );
  const body = { sessions: renderSessions, tasks: renderTasks, new: renderNew, more: renderMore }[tab]();
  $main.replaceChildren(
    ...[tabs, statusError ? h("p", { class: "hint" }, statusError) : null, ...body].flat().filter(Boolean),
  );
}

document.addEventListener("focusout", () => setTimeout(() => dirty && render(), 50));

let timer;
function start() {
  clearInterval(timer);
  const link = parsePairLink();
  if (link) return renderPair(link);
  render(true);
  if (!current) return;
  fetchStatus();
  timer = setInterval(() => document.visibilityState === "visible" && fetchStatus(), POLL_MS);
}
document.addEventListener("visibilitychange", () => document.visibilityState === "visible" && fetchStatus());
window.addEventListener("hashchange", start);
start();
