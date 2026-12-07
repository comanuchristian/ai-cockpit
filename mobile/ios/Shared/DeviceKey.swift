// Schlüsselpaar dieser App-Installation (P-256), im Schlüsselbund mit gemeinsamer Zugriffsgruppe,
// damit die Notification Service Extension Mitteilungen entschlüsseln kann.

import CryptoKit
import Foundation
import Security

enum AppIDs {
    static let keychainGroup = "KXL5SZDVAJ.de.comanu.aicockpit"
    static let appGroup = "group.de.comanu.aicockpit"
    static let keyService = "de.comanu.aicockpit.devicekey"
    static let keyAccount = "p256-v1"
}

enum DeviceKey {
    /// Vorhandenen Schlüssel laden oder (nur in der App, `create: true`) einmalig erzeugen.
    static func load(create: Bool) -> P256.KeyAgreement.PrivateKey? {
        if let raw = read(), let key = try? P256.KeyAgreement.PrivateKey(rawRepresentation: raw) {
            return key
        }
        guard create else { return nil }
        let key = P256.KeyAgreement.PrivateKey()
        return store(key.rawRepresentation) ? key : nil
    }

    private static func baseQuery(group: Bool) -> [String: Any] {
        var q: [String: Any] = [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: AppIDs.keyService,
            kSecAttrAccount as String: AppIDs.keyAccount,
        ]
        if group { q[kSecAttrAccessGroup as String] = AppIDs.keychainGroup }
        return q
    }

    private static func read() -> Data? {
        // Erst in der gemeinsamen Gruppe; ohne Berechtigung (z. B. unsignierter Simulator) ohne Gruppe.
        for group in [true, false] {
            var q = baseQuery(group: group)
            q[kSecReturnData as String] = true
            q[kSecMatchLimit as String] = kSecMatchLimitOne
            var out: CFTypeRef?
            if SecItemCopyMatching(q as CFDictionary, &out) == errSecSuccess, let data = out as? Data {
                return data
            }
        }
        return nil
    }

    private static func store(_ data: Data) -> Bool {
        for group in [true, false] {
            var q = baseQuery(group: group)
            SecItemDelete(q as CFDictionary)
            q[kSecValueData as String] = data
            q[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            let status = SecItemAdd(q as CFDictionary, nil)
            if status == errSecSuccess { return true }
            NSLog("AI-Cockpit: Schlüsselbund (Gruppe: %@) meldet %d", group ? "ja" : "nein", Int(status))
            // Ohne Berechtigung für die Gruppe (z. B. unsignierter Simulator): ohne Gruppe versuchen
        }
        return false
    }
}
