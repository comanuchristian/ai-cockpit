// Test der Verschlüsselung in Node (gleicher Code wie im Browser).
//   node relay/test/crypto-compat.mjs            → Hin- und Rückweg, Manipulation wird erkannt
//   node relay/test/crypto-compat.mjs --fixture  → Testdaten für den Rust-Test `kompatibel_mit_webcrypto`
import assert from "node:assert/strict";
import { generateDeviceKey, seal, open, mailboxOf, b64u, unb64u } from "../public/crypto.js";

const mac = await generateDeviceKey();
const phone = await generateDeviceKey();
const mailbox = await mailboxOf("token");

if (process.argv.includes("--fixture")) {
  const env = await seal({
    privJwk: phone.jwk, pub: phone.pub, dev: phone.dev, peerPub: mac.pub,
    mailbox, dir: "to-mac", payload: { hallo: "Welt äöü" },
  });
  console.log(`    const FIXTURE_MAC_SECRET: &str = "${mac.jwk.d}";`);
  console.log(`    const FIXTURE_PHONE_PUB: &str = "${phone.pub}";`);
  console.log(`    const FIXTURE_MAILBOX: &str = "${mailbox}";`);
  console.log(`    const FIXTURE_ENVELOPE: &str = r#"${JSON.stringify(env)}"#;`);
  console.log(`    const FIXTURE_MAILBOX_OF_TOKEN: &str = "${mailbox}";`);
  process.exit(0);
}

const payload = { type: "ping", text: "äöü ✓" };
const env = await seal({ privJwk: phone.jwk, pub: phone.pub, dev: phone.dev, peerPub: mac.pub, mailbox, dir: "to-mac", payload, withPub: true });
assert.equal(env.pub, phone.pub);
assert.deepEqual(await open({ privJwk: mac.jwk, peerPub: phone.pub, mailbox, dir: "to-mac", env }), payload);
await assert.rejects(open({ privJwk: mac.jwk, peerPub: phone.pub, mailbox, dir: "to-phone", env }));
await assert.rejects(open({ privJwk: mac.jwk, peerPub: phone.pub, mailbox: "x", dir: "to-mac", env }));
const ct = unb64u(env.ct); ct[3] ^= 1;
await assert.rejects(open({ privJwk: mac.jwk, peerPub: phone.pub, mailbox, dir: "to-mac", env: { ...env, ct: b64u(ct) } }));
console.log("crypto ok");
