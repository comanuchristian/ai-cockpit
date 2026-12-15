# AI-Cockpit für Android

Native Fernbedienung (Kotlin, Jetpack Compose, Material 3) für das AI-Cockpit auf dem Rechner.
Gleicher Aufbau wie die iPhone-App: „Jetzt“ (was braucht mich), Projekte, Aufgaben, Mehr; Neues über „+“.
Sitzungen ansehen und beantworten (auch Auswahl-Rückfragen), archivieren, am Gerät ausblenden,
Kanban-Aufgaben anlegen und als erledigt markieren, mehrere gekoppelte Rechner, Push-Mitteilungen.
Verbindliches Protokoll: [`../PROTOKOLL.md`](../PROTOKOLL.md). Paket: `de.comanu.aicockpit`.

## Aufbau

| Datei | Inhalt |
|---|---|
| `core/Crypto.kt` | Ende-zu-Ende-Verschlüsselung nur mit der Plattform-Kryptografie (JCA): P-256-ECDH, HKDF-SHA256, AES-256-GCM |
| `core/Storage.kt` | Schlüsselpaar (privat eingepackt mit AndroidKeyStore-Schlüssel), gekoppelte Rechner, offene Aufträge |
| `core/Relay.kt` | HTTP zum Relay (OkHttp): Auftrag ablegen, Stand lesen |
| `core/Push.kt` | Firebase Cloud Messaging: Token an alle Rechner melden, Daten-Nachricht entschlüsseln und anzeigen |
| `core/Logic.kt`, `core/Models.kt` | Kopplungs-Link, Aufträge (auch `archive`, `taskDone`, `answer`), Stand (tolerant gegen unbekannte Felder), Kanban-Spalten |
| `core/Overview.kt` | Ordnen wie in PROTOKOLL.md („Ordnen in den Apps“): Sitzung → Rückfrage/Fertig/Arbeitet/Ruht/Erledigt, Ausblenden, Projekte nach Ordnern, Suche |
| `AppViewModel.kt`, `MainActivity.kt` | Zustand: Bereiche mit eigenem Verlauf (Zurück-Taste), Ausblendungen je Rechner, Aufträge; QR-Scan, App Link |
| `ui/Screens.kt` | Rahmen: Kopfzeile mit „+“ (Blatt „Neu“), Bereiche Jetzt · Projekte · Aufgaben · Mehr, Koppeln |
| `ui/SessionScreens.kt` | „Jetzt“, „Erledigt & ruhend“, Sitzungsdetail (Rückfrage beantworten, Archivieren, Antwortfeld) |
| `ui/ProjectScreens.kt`, `ui/TaskScreens.kt` | Projekte (Aktiv, Ordner, Projektseite) und Aufgaben (Spalten, Filter, Erledigte) |
| `ui/Components.kt`, `ui/Theme.kt` | Gemeinsame Bausteine, Farben |

## Bauen und testen

JDK von Android Studio verwenden, Android-SDK-Pfad in `local.properties` (wird nicht eingecheckt):

```bash
cd mobile/android
export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"
echo "sdk.dir=$HOME/Library/Android/sdk" > local.properties
./gradlew testDebugUnitTest      # Krypto gegen mobile/testvektoren.json + Logik
./gradlew assembleDebug          # Debug-APK
./gradlew bundleRelease          # App Bundle für Google Play
```

Ausprobieren ohne laufendes AI-Cockpit (Emulator, Debug-Build – nur dort ist `http` für
`localhost`/`10.0.2.2` erlaubt):

```bash
node relay/server.mjs &                                   # Relay auf Port 8787
node relay/test/fake-cockpit.mjs http://127.0.0.1:8787    # gibt einen Kopplungs-Link aus
adb reverse tcp:8787 tcp:8787
adb shell am start -a android.intent.action.VIEW -d "'<Kopplungs-Link>'" -n de.comanu.aicockpit/.MainActivity
```

## Firebase (Push) einrichten

1. In der Firebase-Konsole ein Projekt wählen bzw. anlegen und eine Android-App mit dem Paket
   `de.comanu.aicockpit` registrieren.
2. Die Werte aus der heruntergeladenen `google-services.json` **nicht** einchecken, sondern in
   `~/.gradle/gradle.properties` eintragen:
   ```properties
   aicFcmProjectId=…      # project_info.project_id
   aicFcmAppId=…          # client[0].client_info.mobilesdk_app_id
   aicFcmApiKey=…         # client[0].api_key[0].current_key
   aicFcmSenderId=…       # project_info.project_number
   ```
   Fehlen sie, baut die App trotzdem; Mitteilungen sind dann aus (Hinweis unter „Mehr“).
3. Das Relay braucht für dasselbe Firebase-Projekt ein Dienstkonto zum Senden (`FCM_SERVICE_ACCOUNT_FILE`, siehe `relay/README.md`).

Die App meldet ihr FCM-Token mit dem Auftrag `push` (`platform: "android"`) an jeden gekoppelten Rechner –
beim Start, bei neuem Token und nach jeder Kopplung. Push-Inhalte sind Ende-zu-Ende-verschlüsselt; die App
entschlüsselt sie selbst (`CockpitMessagingService`) und zeigt sie im Kanal „Sitzungen“.

## Google Play und App Links

- Upload-Schlüssel in `~/.gradle/gradle.properties`: `aicKeystore`, `aicKeystorePassword`, `aicKeyAlias`,
  `aicKeyPassword`. Ohne sie ist das Bundle unsigniert.
- **App Links** (`https://relay.comanu.de/pair` öffnet direkt die App): Das Relay liefert
  `/.well-known/assetlinks.json` aus den Umgebungsvariablen `ANDROID_CERT_SHA256` (SHA-256-Fingerabdrücke,
  kommagetrennt, Form `AB:CD:…`) und `ANDROID_PACKAGE` (Standard `de.comanu.aicockpit`). Einzutragen sind
  der Fingerabdruck des **App-Signaturschlüssels** aus der Play Console (Einstellungen → App-Integrität)
  und für eigene Testbuilds zusätzlich der des Upload- bzw. Debug-Schlüssels
  (`keytool -list -v -keystore ~/.android/debug.keystore -storepass android`).
- Ohne bestätigten App Link funktionieren QR-Scan in der App und „Link einfügen“ weiterhin.

**Veröffentlichen:** App „AI-Cockpit Remote“ in der Play Console, Play App Signing aktiv (Google signiert, wir laden
mit dem Upload-Schlüssel hoch). Für ein Update `versionCode` (und ggf. `versionName`) in `app/build.gradle.kts`
erhöhen, `./gradlew bundleRelease`, das Bundle `app/build/outputs/bundle/release/app-release.aab` unter
*Testen → Interner Test → Neuen Release erstellen* hochladen. Interne Tester stehen in einer Testerliste
(E-Mail-Adressen von Google-Konten) und installieren über den Test-Link aus der Play Console – sofort, ohne
Prüfung. Für den öffentlichen Store fehlen noch Store-Eintrag, Datensicherheit und Inhaltsbewertung.

## Datenschutz und Sicherheit

- Schlüsselpaar einmal je Installation; der private Schlüssel liegt nur verschlüsselt auf dem Gerät
  (eingepackt mit einem AES-Schlüssel aus dem AndroidKeyStore). Sicherung und Geräteübertragung sind
  ausgeschaltet (`allowBackup=false`, `data_extraction_rules.xml`): Auf einem neuen Gerät wird neu gekoppelt.
- Aufträge, Stand und Mitteilungen sind Ende-zu-Ende-verschlüsselt; das Relay sieht nur Postfach,
  Geräte-Kennung und Chiffretext. Keine Analyse- oder Werbe-Bibliotheken.
- QR-Scan über Google Play-Dienste (Google Code Scanner): Die App braucht keine Kamera-Berechtigung.
- Nur HTTPS; im Debug-Build zusätzlich `http` für `localhost`/`10.0.2.2` (lokales Relay).
- Fremde Relays sind erlaubt (selbst betrieben); die Relay-Adresse steht im Kopplungs-Link.
- Keine Preise oder Kauf-Links in der App. Ist ein Rechner nicht für Mitteilungen freigeschaltet
  (`push.allowed = false`), steht unter „Mehr“ nur ein sachlicher Hinweis.
