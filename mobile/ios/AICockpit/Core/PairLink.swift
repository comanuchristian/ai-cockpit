// Kopplungs-Link aus dem QR-Code des Cockpits:
//   <relay>/pair#pair=<base64url(JSON)>   JSON: {"m": box, "k": Cockpit-Schlüssel, "t": Einmal-Code, "n": Rechnername}
// Relay-Adresse = alles vor "/pair" bzw. vor "/#".

import Foundation

struct PairLink: Equatable {
    var relay: String
    var box: String
    var macPub: String
    var token: String
    var name: String

    static func parse(_ input: String) -> PairLink? {
        let text = input.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let hashIdx = text.firstIndex(of: "#") else { return nil }
        let before = String(text[..<hashIdx])
        let fragment = String(text[text.index(after: hashIdx)...])

        // Relay-Adresse bestimmen
        var relay: String
        if let r = before.range(of: "/pair", options: .backwards), before[r.upperBound...].allSatisfy({ $0 == "/" }) {
            relay = String(before[..<r.lowerBound])
        } else {
            relay = before
        }
        while relay.hasSuffix("/") { relay.removeLast() }
        guard isAllowedRelay(relay) else { return nil }

        // Fragment: pair=<daten>, ggf. neben anderen Teilen (&)
        guard let part = fragment.split(separator: "&").first(where: { $0.hasPrefix("pair=") }) else { return nil }
        let payload = String(part.dropFirst("pair=".count))
        guard payload.range(of: "^[A-Za-z0-9_-]+$", options: .regularExpression) != nil,
              let data = Base64URL.decode(payload),
              let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              let box = obj["m"] as? String, box.range(of: "^[A-Za-z0-9_-]{43}$", options: .regularExpression) != nil,
              let macPub = obj["k"] as? String, (try? CockpitCrypto.publicKey(from: macPub)) != nil,
              let token = obj["t"] as? String, !token.isEmpty
        else { return nil }
        var name = (obj["n"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if name.isEmpty { name = "Rechner" }
        return PairLink(relay: relay, box: box, macPub: macPub, token: token, name: name)
    }

    /// https für jeden Host; http nur für localhost (Entwicklung).
    static func isAllowedRelay(_ s: String) -> Bool {
        guard let url = URL(string: s), let host = url.host, !host.isEmpty,
              url.query == nil, url.fragment == nil, url.user == nil else { return false }
        switch url.scheme?.lowercased() {
        case "https": return true
        case "http": return ["localhost", "127.0.0.1", "::1"].contains(host.lowercased())
        default: return false
        }
    }
}
