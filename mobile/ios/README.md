# AI-Cockpit für iPhone (SwiftUI)

Native Fernsteuerung für das AI-Cockpit: Sitzungen ansehen und beantworten, Kanban-Aufgaben und neue
Sitzungen anlegen, Mitteilungen bei Rückfragen. Gleicher Funktionsumfang wie die Web-App
(`relay/public/`). Protokoll und Verschlüsselung: [`../PROTOKOLL.md`](../PROTOKOLL.md) – verbindlich.

- iOS 17+, nur Apple-Frameworks (CryptoKit, AVFoundation, UserNotifications), **keine** Fremdpakete.
- Projekt per [XcodeGen](https://github.com/yonaskolb/XcodeGen) aus `project.yml`; `AICockpit.xcodeproj` wird nicht eingecheckt.

## Aufbau

| Pfad | Inhalt |
|---|---|
| `Shared/` | Gemeinsam für App und Extension: Verschlüsselung (`CockpitCrypto`), Schlüssel im Schlüsselbund (`DeviceKey`), gekoppelte Rechner in der App-Gruppe (`Computer`), Push entschlüsseln (`PushDecoder`) |
| `AICockpit/Core/` | Zustand (`AppModel`: Abfrage alle 4 s im Vordergrund, Aufträge, Push-Token), Relay-Zugriff, Kopplungs-Link, Stand (nachsichtig gelesen) |
| `AICockpit/Core/Overview.swift` | Ordnen für die Übersicht: Sitzung → Rückfrage/fertig/arbeitet/ruht/erledigt, Projekte nach Ordnern, Suche |
| `AICockpit/Views/` | Jetzt + Sitzung (`SessionsView`), Projekte, Aufgaben, Neu (Blatt über „+“), Mehr, Koppeln (QR-Scanner, Link einfügen) |
| `NotifyExtension/` | Notification Service Extension: ersetzt „Neue Mitteilung“ durch den entschlüsselten Text |
| `AICockpitTests/` | Abgleich mit `../testvektoren.json` (Referenz `relay/public/crypto.js`), Kopplungs-Link, Stand |
| `app-icon-ios.svg` | Quelle des App-Symbols (randlos, ohne Transparenz); PNG mit `qlmanage -t -s 1024` erzeugt |

## Bauen und testen

```bash
cd mobile/ios
xcodegen generate
# Tests im Simulator (ohne Signatur; DerivedData nicht im iCloud-Ordner)
xcodebuild -project AICockpit.xcodeproj -scheme AICockpit \
  -destination 'platform=iOS Simulator,name=iPhone 17 Pro' \
  -derivedDataPath /tmp/aic-ios-dd CODE_SIGNING_ALLOWED=NO test
open AICockpit.xcodeproj   # in Xcode starten
```

**Hinweis Simulator:** Ganz ohne Signatur gibt es keinen Schlüsselbund – die App kann dann nicht koppeln.
Zum Ausprobieren im Simulator ad-hoc signieren:
`… CODE_SIGN_STYLE=Manual CODE_SIGN_IDENTITY=- DEVELOPMENT_TEAM= build`.
Nur in Debug-Builds: Startargument `-debugPairLink "<Kopplungs-Link>"` öffnet die Kopplung direkt
(z. B. gegen ein lokales Relay `http://localhost:8787`).

## Einrichtung bei Apple (einmalig, Team KXL5SZDVAJ)

Im Developer-Portal (Certificates, Identifiers & Profiles):

1. **App-Gruppe** `group.de.comanu.aicockpit` anlegen.
2. **App ID** `de.comanu.aicockpit` mit den Fähigkeiten *Push Notifications*, *Associated Domains*,
   *App Groups* (obige Gruppe). Keychain Sharing braucht keine eigene Fähigkeit – die Gruppe
   `KXL5SZDVAJ.de.comanu.aicockpit` steht in den Entitlements und ist durch das Team-Präfix gedeckt.
3. **App ID** `de.comanu.aicockpit.notify` (Extension) mit *App Groups* (gleiche Gruppe).
4. **APNs-Schlüssel** (.p8) für das Relay – vorhandenen Team-Schlüssel nutzen oder neu anlegen; liegt nur auf dem Server, nie im Repo.
   Debug-Builds melden `sandbox: true`, das Relay muss sie über den Sandbox-Server zustellen.
5. Das Relay muss unter `https://relay.comanu.de/.well-known/apple-app-site-association` die
   `appID` `KXL5SZDVAJ.de.comanu.aicockpit` mit dem Pfad `/pair` ausliefern (Universal Link).

In App Store Connect: App mit Bundle-ID `de.comanu.aicockpit` anlegen. Exportrecht: nur
Standard-Verschlüsselung des Betriebssystems (`ITSAppUsesNonExemptEncryption = false` ist gesetzt).
Store-Regel: In der App gibt es **keine Preise und keine Kauf-Links**; ist ein Rechner nicht für
Mitteilungen freigeschaltet, steht dort nur ein sachlicher Hinweis.

## Veröffentlichen (TestFlight / App Store)

App in App Store Connect: „AI-Cockpit Remote“ (Bundle-ID `de.comanu.aicockpit`). Ein neuer Build braucht eine
höhere `CURRENT_PROJECT_VERSION` (bzw. `MARKETING_VERSION` für eine neue Version) in `project.yml`.

```bash
cd mobile/ios && xcodegen generate
xcodebuild -project AICockpit.xcodeproj -scheme AICockpit -configuration Release \
  -destination 'generic/platform=iOS' -archivePath /tmp/AICockpit.xcarchive \
  -allowProvisioningUpdates archive
# ExportOptions.plist: method app-store-connect, destination upload, teamID KXL5SZDVAJ
xcodebuild -exportArchive -archivePath /tmp/AICockpit.xcarchive \
  -exportOptionsPlist ExportOptions.plist -allowProvisioningUpdates
```

Anmeldung über das in Xcode hinterlegte Apple-Konto (mit API-Schlüssel scheiterte die Signatur). Nach der
Verarbeitung (wenige Minuten) erscheint der Build in TestFlight:
- **Interne Tester** (Mitglieder des Teams) testen sofort.
- **Externe Tester** (beliebige E-Mail-Adressen) erst nach Apples Beta-Prüfung des Builds (Stunden bis ein Tag);
  dafür braucht es Prüfangaben (Kontakt, Testhinweise), Testbeschreibung, Feedback-Adresse und Datenschutz-Link
  (`https://comanu.de/datenschutz.html#ai-cockpit`). Danach kommt die Einladung per E-Mail, installiert wird über
  die App TestFlight.

## Datenschutz (für „App-Datenschutz“ in App Store Connect)

- Keine Konten, keine Analyse, keine Werbung, keine Fremd-SDKs.
- Aufträge, Stand und Mitteilungstexte sind Ende-zu-Ende-verschlüsselt (P-256/HKDF/AES-GCM).
  Das Relay sieht nur Postfach-Kennung, Geräte-Kennung (aus dem öffentlichen Schlüssel) und Chiffretext.
- Der private Schlüssel liegt nur im Schlüsselbund des Geräts (Gruppe für die Mitteilungs-Erweiterung).
- Das Push-Token (Geräte-ID) geht verschlüsselt an das eigene AI-Cockpit und von dort ans Relay,
  das es zur Zustellung über APNs braucht. Apple sieht nur den neutralen Text „Neue Mitteilung“.
- Kamera nur zum Scannen des Kopplungs-QR-Codes, keine Aufnahmen werden gespeichert.
- Angabe in App Store Connect: *Kennungen → Geräte-ID* (App-Funktionalität, nicht mit Identität verknüpft, kein Tracking).
