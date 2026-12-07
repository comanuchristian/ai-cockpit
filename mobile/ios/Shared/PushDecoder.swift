// Entschlüsselt die Nutzlast einer Push-Mitteilung (gemeinsam für App und Extension).
// APNs-Nutzlast: {"aps": {...}, "box": "…", "env": {Umschlag}}

import CryptoKit
import Foundation

struct PushMessage: Equatable {
    var kind: String
    var title: String
    var body: String
    var sessionId: String?
}

enum PushDecoder {
    static func decode(userInfo: [AnyHashable: Any],
                       key: P256.KeyAgreement.PrivateKey?,
                       now: Date = Date(),
                       computer: (String) -> Computer?) -> (PushMessage, box: String)? {
        guard let key, let box = userInfo["box"] as? String, let pc = computer(box) else { return nil }
        // `env` kommt normalerweise als Objekt, zur Sicherheit auch als JSON-Text
        var envObj: Any? = userInfo["env"]
        if let text = envObj as? String, let data = text.data(using: .utf8) {
            envObj = try? JSONSerialization.jsonObject(with: data)
        }
        guard let env = Envelope(json: envObj),
              let peer = try? CockpitCrypto.publicKey(from: pc.macPub),
              let obj = try? CockpitCrypto.openJSON(env, priv: key, peer: peer, box: box, dir: .toPhone)
        else { return nil }
        // Älter als einen Tag: vermutlich erneut eingespielt, nicht anzeigen
        if let ts = JSONValue.double(obj["ts"]), now.timeIntervalSince1970 - ts > 24 * 3600 { return nil }
        let title = (obj["title"] as? String) ?? ""
        let body = (obj["body"] as? String) ?? ""
        guard !title.isEmpty || !body.isEmpty else { return nil }
        let msg = PushMessage(kind: (obj["kind"] as? String) ?? "",
                              title: title.isEmpty ? "AI-Cockpit" : title,
                              body: body,
                              sessionId: JSONValue.string(obj["sessionId"]))
        return (msg, box)
    }
}

/// Kleine Helfer für nachsichtiges Lesen von JSON-Werten.
enum JSONValue {
    /// Zeichenkette oder Zahl als Text; sonst nil.
    static func string(_ v: Any?) -> String? {
        switch v {
        case let s as String: return s
        case let n as NSNumber: return n.stringValue
        default: return nil
        }
    }

    static func double(_ v: Any?) -> Double? {
        switch v {
        case let n as NSNumber: return n.doubleValue
        case let s as String: return Double(s)
        default: return nil
        }
    }

    static func bool(_ v: Any?) -> Bool? {
        switch v {
        case let n as NSNumber: return n.boolValue
        default: return nil
        }
    }
}
