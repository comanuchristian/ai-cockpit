// Abgleich mit der Referenz-Umsetzung (relay/public/crypto.js) über mobile/testvektoren.json.

import CryptoKit
import XCTest
@testable import AICockpit

final class CryptoTests: XCTestCase {
    private var vectors: [String: Any] = [:]

    override func setUpWithError() throws {
        let url = try XCTUnwrap(Bundle(for: Self.self).url(forResource: "testvektoren", withExtension: "json"),
                                "testvektoren.json fehlt im Test-Bundle")
        vectors = try XCTUnwrap(JSONSerialization.jsonObject(with: Data(contentsOf: url)) as? [String: Any])
    }

    private func dict(_ path: String...) throws -> [String: Any] {
        var cur: Any = vectors
        for p in path { cur = try XCTUnwrap((cur as? [String: Any])?[p], "Feld \(p) fehlt") }
        return try XCTUnwrap(cur as? [String: Any])
    }

    private func str(_ d: [String: Any], _ k: String) throws -> String {
        try XCTUnwrap(d[k] as? String, "Feld \(k) fehlt")
    }

    private func privKey(_ who: String) throws -> P256.KeyAgreement.PrivateKey {
        let raw = try XCTUnwrap(Base64URL.decode(try str(try dict(who), "priv")))
        XCTAssertEqual(raw.count, 32)
        return try P256.KeyAgreement.PrivateKey(rawRepresentation: raw)
    }

    private var box: String { vectors["box"] as? String ?? "" }

    func testKeysDeviceIdAndMailbox() throws {
        let phone = try privKey("phone"), mac = try privKey("mac")
        XCTAssertEqual(CockpitCrypto.publicKeyString(phone.publicKey), try str(try dict("phone"), "pub"))
        XCTAssertEqual(CockpitCrypto.publicKeyString(mac.publicKey), try str(try dict("mac"), "pub"))
        XCTAssertEqual(CockpitCrypto.deviceId(phone.publicKey), try str(try dict("phone"), "dev"))
        XCTAssertEqual(CockpitCrypto.deviceId(phone.publicKey).count, 22)
        XCTAssertEqual(CockpitCrypto.mailbox(ofToken: try XCTUnwrap(vectors["token"] as? String)), box)
    }

    /// Stand/Push vom Cockpit: mit Handy-Schlüssel + Cockpit-Schlüssel öffnen.
    func testOpenToPhoneEnvelope() throws {
        let phone = try privKey("phone")
        let macPub = try CockpitCrypto.publicKey(from: try str(try dict("mac"), "pub"))
        let env = try XCTUnwrap(Envelope(json: try dict("toPhone", "env")))
        let obj = try CockpitCrypto.openJSON(env, priv: phone, peer: macPub, box: box, dir: .toPhone)
        XCTAssertEqual(obj as NSDictionary, try dict("toPhone", "plain") as NSDictionary)

        // Falsche Richtung oder falsches Postfach → Fehler
        XCTAssertThrowsError(try CockpitCrypto.open(env, priv: phone, peer: macPub, box: box, dir: .toMac))
        XCTAssertThrowsError(try CockpitCrypto.open(env, priv: phone, peer: macPub, box: "x" + box.dropFirst(), dir: .toPhone))
    }

    /// Auftrag vom Handy: ECDH ist symmetrisch, also mit beiden Schlüsselpaaren zu öffnen.
    func testOpenToMacEnvelope() throws {
        let phone = try privKey("phone"), mac = try privKey("mac")
        let env = try XCTUnwrap(Envelope(json: try dict("toMac", "env")))
        XCTAssertEqual(env.pub, try str(try dict("phone"), "pub"))
        let plain = try dict("toMac", "plain") as NSDictionary

        // So, wie das Cockpit ihn öffnet
        let asMac = try CockpitCrypto.openJSON(env, priv: mac, peer: phone.publicKey, box: box, dir: .toMac)
        XCTAssertEqual(asMac as NSDictionary, plain)
        // Und mit den Schlüsseln des Handys
        let macPub = try CockpitCrypto.publicKey(from: try str(try dict("mac"), "pub"))
        let asPhone = try CockpitCrypto.openJSON(env, priv: phone, peer: macPub, box: box, dir: .toMac)
        XCTAssertEqual(asPhone as NSDictionary, plain)
        XCTAssertEqual(asPhone["text"] as? String, "Grüße ✓ – mehrzeilig\nzweite Zeile")
    }

    /// Mit gleichem salt/iv muss exakt derselbe Chiffretext entstehen wie in der Referenz.
    func testSealReproducesReferenceCiphertext() throws {
        let phone = try privKey("phone"), mac = try privKey("mac")
        for (name, dir, priv, peer) in [("toMac", Direction.toMac, phone, mac.publicKey),
                                        ("toPhone", Direction.toPhone, mac, phone.publicKey)] {
            let ref = try XCTUnwrap(Envelope(json: try dict(name, "env")))
            // Achtung: dev ist in beiden Richtungen das Handy. Für to-phone verschlüsselt das Cockpit,
            // deshalb hier über die Bytes gehen und die AAD des Handys nachbilden.
            let plainBytes = try CockpitCrypto.open(ref, priv: priv, peer: peer, box: box, dir: dir)
            let key = try CockpitCrypto.packetKey(priv: priv, peer: peer,
                                                  salt: try XCTUnwrap(Base64URL.decode(ref.salt)), dir: dir)
            let sealed = try AES.GCM.seal(plainBytes, using: key,
                                          nonce: AES.GCM.Nonce(data: try XCTUnwrap(Base64URL.decode(ref.iv))),
                                          authenticating: CockpitCrypto.aad(box: box, dev: ref.dev, dir: dir))
            XCTAssertEqual(Base64URL.encode(sealed.ciphertext + sealed.tag), ref.ct, name)
        }
        // Und über die öffentliche seal-Funktion (Handy → Cockpit)
        let ref = try XCTUnwrap(Envelope(json: try dict("toMac", "env")))
        let bytes = try CockpitCrypto.open(ref, priv: phone, peer: mac.publicKey, box: box, dir: .toMac)
        let mine = try CockpitCrypto.seal(plaintext: bytes, priv: phone, peer: mac.publicKey, box: box, dir: .toMac,
                                          withPub: true, salt: Base64URL.decode(ref.salt), iv: Base64URL.decode(ref.iv))
        XCTAssertEqual(mine, ref)
    }

    /// Eigene Pakete hin und zurück, mit frischen Schlüsseln.
    func testRoundTripWithFreshKeys() throws {
        let phone = P256.KeyAgreement.PrivateKey(), mac = P256.KeyAgreement.PrivateKey()
        let msg: [String: Any] = ["id": "x1", "ts": 1_765_000_000, "type": "task", "projectId": "p1",
                                  "title": "Login-Fehler beheben", "description": "Kunde A / Webshop – Ümlaute ✓",
                                  "start": true]
        let env = try CockpitCrypto.seal(json: msg, priv: phone, peer: mac.publicKey, box: box, dir: .toMac)
        XCTAssertNil(env.pub)
        XCTAssertEqual(env.dev, CockpitCrypto.deviceId(phone.publicKey))
        XCTAssertEqual(Base64URL.decode(env.salt)?.count, 16)
        XCTAssertEqual(Base64URL.decode(env.iv)?.count, 12)
        let back = try CockpitCrypto.openJSON(env, priv: mac, peer: phone.publicKey, box: box, dir: .toMac)
        XCTAssertEqual(back as NSDictionary, msg as NSDictionary)

        // Über JSON-Text (wie über das Relay)
        let wire = try JSONSerialization.jsonObject(with: env.jsonData())
        let env2 = try XCTUnwrap(Envelope(json: wire))
        XCTAssertEqual(env2, env)

        // Verändertes Paket → Fehler
        var bad = env
        bad.ct = Base64URL.encode(Data(Base64URL.decode(env.ct)!.reversed()))
        XCTAssertThrowsError(try CockpitCrypto.open(bad, priv: mac, peer: phone.publicKey, box: box, dir: .toMac))
        var wrongVersion = env
        wrongVersion.v = 2
        XCTAssertThrowsError(try CockpitCrypto.open(wrongVersion, priv: mac, peer: phone.publicKey, box: box, dir: .toMac))
    }

    /// Push-Nutzlast wie von APNs (env als Objekt und als Text) entschlüsseln.
    func testPushDecoder() throws {
        let vectorTime = Date(timeIntervalSince1970: 1765000100)
        // Zu alt: verworfen
        XCTAssertNil(PushDecoder.decode(userInfo: ["box": box, "env": try dict("toPhone", "env")], key: try privKey("phone"),
                                        now: Date(timeIntervalSince1970: 1765000000 + 2 * 86400)) { _ in
            Computer(relay: "https://relay.example.org", box: self.box, macPub: (try? self.str(try self.dict("mac"), "pub")) ?? "",
                     name: "Büro", deviceName: "iPhone")
        })
        let phone = try privKey("phone")
        let pc = Computer(relay: "https://relay.example.org", box: box,
                          macPub: try str(try dict("mac"), "pub"), name: "Büro", deviceName: "iPhone")
        let envObj = try dict("toPhone", "env")
        let info: [AnyHashable: Any] = ["aps": ["alert": ["title": "AI-Cockpit", "body": "Neue Mitteilung"]],
                                        "box": box, "env": envObj]
        let (msg, b) = try XCTUnwrap(PushDecoder.decode(userInfo: info, key: phone, now: vectorTime) { $0 == pc.box ? pc : nil })
        XCTAssertEqual(b, box)
        XCTAssertEqual(msg, PushMessage(kind: "needs_input", title: "Kunde A / Webshop",
                                        body: "Sitzung 1: Claude hat eine Rückfrage", sessionId: "s1"))

        let text = String(data: try JSONSerialization.data(withJSONObject: envObj), encoding: .utf8)!
        let info2: [AnyHashable: Any] = ["box": box, "env": text]
        XCTAssertNotNil(PushDecoder.decode(userInfo: info2, key: phone, now: vectorTime) { _ in pc })

        // Unbekanntes Postfach oder kein Schlüssel → nil (neutraler Text bleibt)
        XCTAssertNil(PushDecoder.decode(userInfo: info, key: phone, now: vectorTime) { _ in nil })
        XCTAssertNil(PushDecoder.decode(userInfo: info, key: nil, now: vectorTime) { _ in pc })
        XCTAssertNil(PushDecoder.decode(userInfo: ["box": box], key: phone, now: vectorTime) { _ in pc })
    }

    func testBase64URL() {
        for n in 0..<40 {
            let d = CockpitCrypto.randomBytes(n)
            let s = Base64URL.encode(d)
            XCTAssertFalse(s.contains("=") || s.contains("+") || s.contains("/"))
            XCTAssertEqual(Base64URL.decode(s), d)
        }
        XCTAssertNil(Base64URL.decode("a"))
    }
}
