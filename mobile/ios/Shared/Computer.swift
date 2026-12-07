// Gekoppelte Rechner. Liegen in den UserDefaults der App-Gruppe, damit die
// Notification Service Extension zu einem Postfach (`box`) den Schlüssel des Rechners findet.

import Foundation

struct Computer: Codable, Identifiable, Equatable, Hashable {
    /// Relay-Adresse ohne Schrägstrich am Ende, z. B. https://relay.comanu.de
    var relay: String
    /// Postfach des Cockpits (43 Zeichen)
    var box: String
    /// Öffentlicher Schlüssel des Cockpits (base64url, 65 Byte roh)
    var macPub: String
    /// Name des Rechners
    var name: String
    /// Name dieses Geräts, wie er im Cockpit erscheint
    var deviceName: String
    /// Mindestens einmal einen Stand gelesen → Kopplung bestätigt
    var confirmed: Bool = false
    /// Zuletzt an diesen Rechner geschicktes Push-Token (leer = noch keins)
    var pushToken: String = ""

    var id: String { box }

    init(relay: String, box: String, macPub: String, name: String, deviceName: String,
         confirmed: Bool = false, pushToken: String = "") {
        self.relay = relay; self.box = box; self.macPub = macPub; self.name = name
        self.deviceName = deviceName; self.confirmed = confirmed; self.pushToken = pushToken
    }

    // Nachsichtig lesen: ältere oder spätere Versionen dürfen nicht zum Absturz führen.
    init(from decoder: Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        relay = try c.decode(String.self, forKey: .relay)
        box = try c.decode(String.self, forKey: .box)
        macPub = try c.decode(String.self, forKey: .macPub)
        name = (try? c.decode(String.self, forKey: .name)) ?? "Rechner"
        deviceName = (try? c.decode(String.self, forKey: .deviceName)) ?? "iPhone"
        confirmed = (try? c.decode(Bool.self, forKey: .confirmed)) ?? false
        pushToken = (try? c.decode(String.self, forKey: .pushToken)) ?? ""
    }
}

enum ComputerStore {
    private static let key = "computers.v1"

    static var defaults: UserDefaults {
        UserDefaults(suiteName: AppIDs.appGroup) ?? .standard
    }

    static func load() -> [Computer] {
        guard let data = defaults.data(forKey: key),
              let list = try? JSONDecoder().decode([Computer].self, from: data) else { return [] }
        return list
    }

    static func save(_ list: [Computer]) {
        if let data = try? JSONEncoder().encode(list) { defaults.set(data, forKey: key) }
    }

    static func computer(forBox box: String) -> Computer? {
        load().first { $0.box == box }
    }
}
