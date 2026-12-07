// Tests für Tarife, Paddle-Webhook, Gerätegrenze und Push-Endpunkte.
//   node --test relay/test/relay.test.mjs
import { test, before, after } from "node:test";
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { createHmac, createHash, randomBytes } from "node:crypto";
import { verifySignature } from "../plans.mjs";

const PORT = 18000 + Math.floor(Math.random() * 1000);
const BASE = `http://127.0.0.1:${PORT}`;
const SECRET = "pdl_ntfset_test";
const data = mkdtempSync(path.join(tmpdir(), "aic-relay-"));
let proc;

const token = randomBytes(32).toString("base64url");
const box = createHash("sha256").update(token).digest("base64url");
const auth = { Authorization: `Bearer ${token}` };
const env = (dev) => ({ v: 1, dev, salt: "AAAAAAAAAAAAAAAAAAAAAA", iv: "AAAAAAAAAAAAAAAA", ct: "AAAA" });
const dev = (n) => createHash("sha256").update("dev" + n).digest().subarray(0, 16).toString("base64url");
const call = (method, p, body, headers = {}) =>
  fetch(BASE + p, { method, headers: { "Content-Type": "application/json", ...headers }, body: body === undefined ? undefined : typeof body === "string" ? body : JSON.stringify(body) });

function signed(body, ts = Math.floor(Date.now() / 1000)) {
  const h1 = createHmac("sha256", SECRET).update(`${ts}:${body}`).digest("hex");
  return { "Paddle-Signature": `ts=${ts};h1=${h1}` };
}

before(async () => {
  proc = spawn(process.execPath, [path.join(import.meta.dirname, "..", "server.mjs")], {
    env: { ...process.env, PORT: String(PORT), DATA_DIR: data, PLANS: "1", PADDLE_WEBHOOK_SECRET: SECRET, APPLE_APP_IDS: "TEAM.de.example.app" },
    stdio: "ignore",
  });
  for (let i = 0; i < 50; i++) {
    try {
      if ((await fetch(BASE + "/healthz")).ok) return;
    } catch {}
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error("Relay startet nicht");
});
after(() => {
  proc.kill();
  rmSync(data, { recursive: true, force: true });
});

test("Signaturprüfung", () => {
  const ts = Math.floor(Date.now() / 1000);
  const h1 = createHmac("sha256", "s").update(`${ts}:{"a":1}`).digest("hex");
  assert.ok(verifySignature(`ts=${ts};h1=${h1}`, '{"a":1}', "s"));
  assert.ok(!verifySignature(`ts=${ts};h1=${h1}`, '{"a":2}', "s"));
  assert.ok(!verifySignature(`ts=${ts - 1000};h1=${h1}`, '{"a":1}', "s"));
  assert.ok(!verifySignature(undefined, "x", "s"));
});

test("Kopplungs-Link und App-Verknüpfung", async () => {
  assert.equal((await fetch(BASE + "/pair")).status, 200);
  const aasa = await (await fetch(BASE + "/.well-known/apple-app-site-association")).json();
  assert.deepEqual(aasa.applinks.details[0].appIDs, ["TEAM.de.example.app"]);
});

test("Kostenlos: ein Gerät, keine Mitteilungen; Pro nach Webhook", async () => {
  // Unbekanntes Postfach nimmt nichts an
  assert.equal((await call("POST", `/api/inbox/${box}`, env(dev(1)))).status, 404);
  assert.equal((await call("GET", `/api/inbox/${box}`, undefined, auth)).status, 200);

  let plan = await (await call("GET", `/api/plan/${box}`, undefined, auth)).json();
  assert.equal(plan.pro, false);
  assert.equal(plan.devices, 1);
  assert.equal((await call("GET", `/api/plan/${box}`)).status, 401);

  assert.equal((await call("PUT", `/api/status/${box}/${dev(1)}`, env(dev(1)), auth)).status, 204);
  assert.equal((await call("PUT", `/api/status/${box}/${dev(1)}`, env(dev(1)), auth)).status, 204, "vorhandenes Gerät darf weiter");
  assert.equal((await call("PUT", `/api/status/${box}/${dev(2)}`, env(dev(2)), auth)).status, 402);

  assert.equal((await call("PUT", `/api/push/${box}/${dev(1)}`, { platform: "ios", token: "ab".repeat(32) }, auth)).status, 204);
  assert.equal((await call("PUT", `/api/push/${box}/${dev(1)}`, { platform: "ios", token: "kein-hex" }, auth)).status, 400);
  assert.equal((await call("POST", `/api/push/${box}/${dev(1)}`, { env: env(dev(1)) }, auth)).status, 402);

  // Webhook: falsche Signatur abgelehnt, richtige schaltet Pro frei
  const ev = JSON.stringify({
    event_type: "subscription.created",
    occurred_at: new Date().toISOString(),
    data: { id: "sub_1", customer_id: "ctm_1", status: "active", custom_data: { box }, current_billing_period: { ends_at: "2027-01-01T00:00:00Z" } },
  });
  assert.equal((await call("POST", "/api/paddle/webhook", ev, { "Paddle-Signature": "ts=1;h1=00" })).status, 401);
  assert.equal((await call("POST", "/api/paddle/webhook", ev, signed(ev))).status, 200);
  plan = await (await call("GET", `/api/plan/${box}`, undefined, auth)).json();
  assert.equal(plan.pro, true);
  assert.equal(plan.devices, 5);
  assert.equal(plan.until, "2027-01-01T00:00:00Z");

  assert.equal((await call("PUT", `/api/status/${box}/${dev(2)}`, env(dev(2)), auth)).status, 204);
  assert.equal((await call("GET", `/api/status/${box}/${dev(2)}`)).status, 200);
  // Push freigeschaltet; APNs ist im Test nicht eingerichtet → Zustellung schlägt fehl (502), Gerät ohne Token → 404
  assert.equal((await call("POST", `/api/push/${box}/${dev(1)}`, { env: env(dev(1)) }, auth)).status, 502);
  assert.equal((await call("POST", `/api/push/${box}/${dev(2)}`, { env: env(dev(2)) }, auth)).status, 404);
  assert.equal((await call("POST", `/api/push/${box}/${dev(1)}`, { env: env(dev(2)) }, auth)).status, 400, "Umschlag muss zum Gerät passen");

  // Gekündigt → wieder kostenlos; ältere Meldung überschreibt nicht
  const cancel = JSON.stringify({
    event_type: "subscription.canceled",
    occurred_at: new Date(Date.now() + 1000).toISOString(),
    data: { id: "sub_1", customer_id: "ctm_1", status: "canceled", custom_data: { box } },
  });
  assert.equal((await call("POST", "/api/paddle/webhook", cancel, signed(cancel))).status, 200);
  assert.equal((await call("POST", "/api/paddle/webhook", ev, signed(ev))).status, 200);
  plan = await (await call("GET", `/api/plan/${box}`, undefined, auth)).json();
  assert.equal(plan.pro, false);

  // Neues Abo B; danach kommt noch eine Kündigung von A an → B bleibt gültig
  const b = JSON.stringify({
    event_type: "subscription.created",
    occurred_at: new Date(Date.now() + 2000).toISOString(),
    data: { id: "sub_2", customer_id: "ctm_1", status: "active", custom_data: { box } },
  });
  assert.equal((await call("POST", "/api/paddle/webhook", b, signed(b))).status, 200);
  const spaet = JSON.stringify({
    event_type: "subscription.canceled",
    occurred_at: new Date(Date.now() + 3000).toISOString(),
    data: { id: "sub_1", customer_id: "ctm_1", status: "canceled", custom_data: { box } },
  });
  assert.equal((await call("POST", "/api/paddle/webhook", spaet, signed(spaet))).status, 200);
  plan = await (await call("GET", `/api/plan/${box}`, undefined, auth)).json();
  assert.equal(plan.pro, true, "Kündigung eines alten Abos nimmt Pro nicht weg");

  // Alles gekündigt → nur das erste Gerät bleibt nutzbar
  const ende = JSON.stringify({
    event_type: "subscription.canceled",
    occurred_at: new Date(Date.now() + 4000).toISOString(),
    data: { id: "sub_2", customer_id: "ctm_1", status: "canceled", custom_data: { box } },
  });
  assert.equal((await call("POST", "/api/paddle/webhook", ende, signed(ende))).status, 200);
  assert.equal((await call("PUT", `/api/status/${box}/${dev(1)}`, env(dev(1)), auth)).status, 204);
  assert.equal((await call("PUT", `/api/status/${box}/${dev(2)}`, env(dev(2)), auth)).status, 402);
  assert.equal((await call("GET", `/api/status/${box}/${dev(2)}`)).status, 402);
  // Erstes Gerät entfernt → zweites rückt nach
  assert.equal((await call("DELETE", `/api/status/${box}/${dev(1)}`, undefined, auth)).status, 204);
  assert.equal((await call("PUT", `/api/status/${box}/${dev(2)}`, env(dev(2)), auth)).status, 204);
});
