// Ende-zu-Ende-Verschlüsselung Handy ⇄ AI-Cockpit nach mobile/PROTOKOLL.md (Version 1).
// Gegenstücke: relay/public/crypto.js (Browser) und src-tauri/src/remote.rs (Rust).
// Nur CryptoKit, keine fremden Bibliotheken.
//
//   ECDH (P-256) → x-Koordinate (32 Byte) → HKDF-SHA256(salt, info "ai-cockpit/v1/<dir>") → AES-256-GCM
//   AAD = "1|<box>|<dev>|<dir>", ct = Chiffretext + 16-Byte-Tag

import CryptoKit
import Foundation

/// Richtung eines Pakets.
enum Direction: String {
    case toMac = "to-mac"      // Handy → Cockpit (Aufträge)
    case toPhone = "to-phone"  // Cockpit → Handy (Stand und Push)
}

enum CryptoError: Error, LocalizedError {
    case badVersion
    case badEncoding
    case badPublicKey

    var errorDescription: String? {
        switch self {
        case .badVersion: return "Unbekannte Version"
        case .badEncoding: return "Ungültige Daten"
        case .badPublicKey: return "Ungültiger Schlüssel"
        }
    }
}

/// Umschlag, wie er über das Relay läuft. Unbekannte Felder werden beim Lesen ignoriert.
struct Envelope: Codable, Equatable {
    var v: Int
    var dev: String
    var salt: String
    var iv: String
    var ct: String
    var pub: String?

    /// Aus einem beliebigen JSON-Objekt (z. B. aus der Push-Nutzlast).
    init?(json: Any?) {
        guard let d = json as? [String: Any],
              let v = d["v"] as? Int, let dev = d["dev"] as? String,
              let salt = d["salt"] as? String, let iv = d["iv"] as? String, let ct = d["ct"] as? String
        else { return nil }
        self.init(v: v, dev: dev, salt: salt, iv: iv, ct: ct, pub: d["pub"] as? String)
    }

    init(v: Int, dev: String, salt: String, iv: String, ct: String, pub: String? = nil) {
        self.v = v; self.dev = dev; self.salt = salt; self.iv = iv; self.ct = ct; self.pub = pub
    }

    /// JSON-Text des Umschlags (ohne `pub`, wenn nicht gesetzt).
    func jsonData() throws -> Data {
        let enc = JSONEncoder()
        enc.outputFormatting = [.sortedKeys, .withoutEscapingSlashes]
        return try enc.encode(self)
    }
}

enum CockpitCrypto {
    /// Öffentlicher Schlüssel roh, unkomprimiert (65 Byte, 0x04 …), base64url.
    static func publicKeyString(_ key: P256.KeyAgreement.PublicKey) -> String {
        Base64URL.encode(key.x963Representation)
    }

    static func publicKey(from b64: String) throws -> P256.KeyAgreement.PublicKey {
        guard let raw = Base64URL.decode(b64), raw.count == 65, raw.first == 0x04 else {
            throw CryptoError.badPublicKey
        }
        do { return try P256.KeyAgreement.PublicKey(x963Representation: raw) } catch { throw CryptoError.badPublicKey }
    }

    /// Geräte-Kennung = base64url(erste 16 Byte von SHA-256(öffentlicher Schlüssel roh)), 22 Zeichen.
    static func deviceId(_ key: P256.KeyAgreement.PublicKey) -> String {
        let hash = SHA256.hash(data: key.x963Representation)
        return Base64URL.encode(Data(hash.prefix(16)))
    }

    /// Postfach = base64url(SHA-256(Token)). Braucht nur der Test – das Handy kennt das Token nie.
    static func mailbox(ofToken token: String) -> String {
        Base64URL.encode(Data(SHA256.hash(data: Data(token.utf8))))
    }

    static func aad(box: String, dev: String, dir: Direction) -> Data {
        Data("1|\(box)|\(dev)|\(dir.rawValue)".utf8)
    }

    static func packetKey(priv: P256.KeyAgreement.PrivateKey, peer: P256.KeyAgreement.PublicKey,
                          salt: Data, dir: Direction) throws -> SymmetricKey {
        // CryptoKit liefert als gemeinsames Geheimnis die x-Koordinate (32 Byte) – wie WebCrypto deriveBits.
        let secret = try priv.sharedSecretFromKeyAgreement(with: peer)
        return secret.hkdfDerivedSymmetricKey(using: SHA256.self, salt: salt,
                                              sharedInfo: Data("ai-cockpit/v1/\(dir.rawValue)".utf8),
                                              outputByteCount: 32)
    }

    /// Verschlüsselt Klartext-Bytes. `salt`/`iv` nur für Tests vorgeben, sonst zufällig.
    static func seal(plaintext: Data, priv: P256.KeyAgreement.PrivateKey, peer: P256.KeyAgreement.PublicKey,
                     box: String, dir: Direction, withPub: Bool = false,
                     salt: Data? = nil, iv: Data? = nil) throws -> Envelope {
        let pub = priv.publicKey
        let dev = deviceId(pub)
        let salt = salt ?? randomBytes(16)
        let iv = iv ?? randomBytes(12)
        let key = try packetKey(priv: priv, peer: peer, salt: salt, dir: dir)
        let sealed = try AES.GCM.seal(plaintext, using: key, nonce: AES.GCM.Nonce(data: iv),
                                      authenticating: aad(box: box, dev: dev, dir: dir))
        return Envelope(v: 1, dev: dev, salt: Base64URL.encode(salt), iv: Base64URL.encode(iv),
                        ct: Base64URL.encode(sealed.ciphertext + sealed.tag),
                        pub: withPub ? publicKeyString(pub) : nil)
    }

    /// Verschlüsselt ein JSON-Objekt (Wörterbuch).
    static func seal(json: [String: Any], priv: P256.KeyAgreement.PrivateKey, peer: P256.KeyAgreement.PublicKey,
                     box: String, dir: Direction, withPub: Bool = false) throws -> Envelope {
        let data = try JSONSerialization.data(withJSONObject: json, options: [.withoutEscapingSlashes])
        return try seal(plaintext: data, priv: priv, peer: peer, box: box, dir: dir, withPub: withPub)
    }

    /// Entschlüsselt ein Paket der Gegenseite zu Klartext-Bytes. Wirft bei falschem Schlüssel oder veränderten Daten.
    static func open(_ env: Envelope, priv: P256.KeyAgreement.PrivateKey, peer: P256.KeyAgreement.PublicKey,
                     box: String, dir: Direction) throws -> Data {
        guard env.v == 1 else { throw CryptoError.badVersion }
        guard let salt = Base64URL.decode(env.salt), let iv = Base64URL.decode(env.iv),
              let ct = Base64URL.decode(env.ct), ct.count >= 16, iv.count == 12
        else { throw CryptoError.badEncoding }
        let key = try packetKey(priv: priv, peer: peer, salt: salt, dir: dir)
        let sealed = try AES.GCM.SealedBox(nonce: AES.GCM.Nonce(data: iv),
                                           ciphertext: ct.prefix(ct.count - 16), tag: ct.suffix(16))
        return try AES.GCM.open(sealed, using: key, authenticating: aad(box: box, dev: env.dev, dir: dir))
    }

    /// Entschlüsselt zu einem JSON-Objekt.
    static func openJSON(_ env: Envelope, priv: P256.KeyAgreement.PrivateKey, peer: P256.KeyAgreement.PublicKey,
                         box: String, dir: Direction) throws -> [String: Any] {
        let data = try open(env, priv: priv, peer: peer, box: box, dir: dir)
        guard let obj = try JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            throw CryptoError.badEncoding
        }
        return obj
    }

    static func randomBytes(_ n: Int) -> Data {
        var bytes = [UInt8](repeating: 0, count: n)
        _ = SecRandomCopyBytes(kSecRandomDefault, n, &bytes)
        return Data(bytes)
    }
}
