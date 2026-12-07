// Erzeugt mobile/testvektoren.json: feste Schlüssel und Pakete beider Richtungen, damit die nativen
// Apps (iOS/Android) ihre Verschlüsselung in Tests gegen die Referenz (crypto.js) prüfen können.
//   node relay/test/testvektoren.mjs > mobile/testvektoren.json
import { generateDeviceKey, seal, open, mailboxOf, b64u, unb64u } from "../public/crypto.js";

const mac = await generateDeviceKey();
const phone = await generateDeviceKey();
const token = "testtoken-nicht-geheim";
const box = await mailboxOf(token);
const toMac = { id: "a1", ts: 1765000000, type: "send", sessionId: "s1", text: "Grüße ✓ – mehrzeilig\nzweite Zeile" };
const toPhone = { kind: "needs_input", title: "Kunde A / Webshop", body: "Sitzung 1: Claude hat eine Rückfrage", sessionId: "s1", ts: 1765000000 };
const envToMac = await seal({ privJwk: phone.jwk, pub: phone.pub, dev: phone.dev, peerPub: mac.pub, mailbox: box, dir: "to-mac", payload: toMac, withPub: true });
const envToPhone = await seal({ privJwk: mac.jwk, pub: mac.pub, dev: phone.dev, peerPub: phone.pub, mailbox: box, dir: "to-phone", payload: toPhone });
// Selbstprobe
await open({ privJwk: mac.jwk, peerPub: phone.pub, mailbox: box, dir: "to-mac", env: envToMac });
await open({ privJwk: phone.jwk, peerPub: mac.pub, mailbox: box, dir: "to-phone", env: envToPhone });
const priv = (jwk) => b64u(unb64u(jwk.d)); // privater Skalar, 32 Byte
console.log(JSON.stringify({
  hinweis: "Testdaten, keine echten Schlüssel. Erzeugt mit relay/test/testvektoren.mjs",
  token, box,
  mac: { priv: priv(mac.jwk), pub: mac.pub },
  phone: { priv: priv(phone.jwk), pub: phone.pub, dev: phone.dev },
  toMac: { plain: toMac, env: envToMac },
  toPhone: { plain: toPhone, env: envToPhone },
}, null, 2));
