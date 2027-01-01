# Protokoll Handy ⇄ Relay ⇄ AI-Cockpit (Version 1)

Gilt für die Web-App, die nativen Apps (`mobile/ios`, `mobile/android`) und den Kern (`src-tauri/src/remote.rs`).
Ein anderes AI-Cockpit kann ebenfalls die Rolle des Handys übernehmen (`src-tauri/src/peers.rs`). Referenz-Umsetzung der Verschlüsselung: `remote.rs` (Rust) und die Web-App (WebCrypto).
Testdaten zum Abgleich: `mobile/testvektoren.json`.

## Begriffe

| Begriff | Bedeutung |
|---|---|
| Relay | Briefkasten-Server, z. B. `https://relay.comanu.de` (das Cockpit nutzt nur diesen) |
| Postfach (`box`) | base64url(SHA-256(Token des Cockpits)), 43 Zeichen. Nur das Cockpit kennt das Token |
| Gerät (`dev`) | base64url(erste 16 Byte von SHA-256(öffentlicher Schlüssel des Handys, roh 65 Byte)), 22 Zeichen |
| base64url | ohne `=`-Auffüllung |

## Verschlüsselung

- Schlüssel: P-256. Öffentliche Schlüssel **roh, unkomprimiert (65 Byte, beginnt mit 0x04)**, base64url.
- Gemeinsames Geheimnis: ECDH → x-Koordinate (32 Byte).
- Je Paket: `salt` = 16 Zufallsbytes, `iv` = 12 Zufallsbytes.
  Schlüssel = HKDF-SHA256(ikm = Geheimnis, salt, info = `"ai-cockpit/v1/" + dir`, Länge 32).
- AES-256-GCM, Zusatzdaten (AAD) = UTF-8 von `"1|" + box + "|" + dev + "|" + dir`,
  Chiffretext `ct` = Ciphertext **mit angehängtem 16-Byte-Tag** (wie WebCrypto).
- `dir`: `to-mac` (Handy → Cockpit, Aufträge) oder `to-phone` (Cockpit → Handy, Stand und Push).
- `dev` ist in **beiden** Richtungen die Kennung des Handys.
- Umschlag (JSON): `{"v":1,"dev":"…","salt":"…","iv":"…","ct":"…"}`, beim Koppeln zusätzlich `"pub":"<Handy-Schlüssel>"`.
- Inhalt (Klartext) ist immer UTF-8-JSON.

## Koppeln

Das Cockpit zeigt einen QR-Code mit dem Link `<relay>/pair#pair=<base64url(JSON)>`, JSON:
`{"m": box, "k": öffentlicher Schlüssel des Cockpits, "t": Einmal-Code, "n": Rechnername}`.
Der Teil nach `#` geht nie an einen Server. Gültig 10 Minuten, nur einmal.

Die App (Universal Link / App Link auf `https://relay.comanu.de/pair`, sonst QR-Scan oder Link einfügen)
erzeugt ihr Schlüsselpaar (einmal je App-Installation, für alle Rechner gleich oder je Rechner – beides geht),
und schickt den Auftrag `pair` **mit** `pub` im Umschlag. Relay-Adresse = alles vor `/pair` bzw. vor `/#`.
Gekoppelt ist das Gerät, sobald ein Stand (`GET /api/status/…`) zu lesen ist; das Ergebnis des
`pair`-Auftrags steht in `results`.

## Aufträge (Handy → Cockpit)

`POST <relay>/api/inbox/<box>` mit dem Umschlag als Rumpf (`Content-Type: application/json`), max. 64 KB.
Antwort `201 {"id": …}`. `404` = Postfach unbekannt (Cockpit läuft nicht oder Fernsteuerung aus).

Klartext: `{"id": <eindeutig, z. B. UUID>, "ts": <Unix-Sekunden>, "type": …, …}`.
Älter als 7 Tage oder > 10 min in der Zukunft wird verworfen, ebenso doppelte `id`.

| `type` | Felder | Wirkung |
|---|---|---|
| `pair` | `token` (Einmal-Code), `name` (Gerätename, z. B. „iPhone“) | Koppeln |
| `task` | `projectId`, `title`, `description`, `start` (bool) | Kanban-Aufgabe anlegen, ggf. starten |
| `session` | `projectId`, `text` | Neue Claude-Sitzung mit erster Nachricht |
| `send` | `sessionId`, `text` | Nachricht an laufende Sitzung (wird gesendet, sobald Claude wartet) |
| `archive` | `sessionId` | Sitzung archivieren (Prozess endet, Gespräch bleibt im Archiv des Cockpits) |
| `taskDone` | `taskId` | Kanban-Aufgabe als erledigt markieren |
| `answer` | `sessionId`, `questions` (Fragetexte, wie angezeigt), `answers` (je Frage Liste der gewählten Options-Indizes, 0-basiert) | Rückfrage (`AskUserQuestion`) beantworten. Passen `questions` nicht mehr zu den aktuellen Fragen, wird nichts getippt. Einfachauswahl: genau ein Index |
| `ping` | – | Frischen Stand anfordern |
| `view` | `sessionId` (oder `null`) | Diese Sitzung ist am Gerät geöffnet: Ihr Gespräch kommt als `chat` im Stand mit. Gilt 6 min, danach erneuern. Kein Eintrag in `results` |
| `approve` | `sessionId`, `tool` (`{name, detail}` wie in `pendingTool`), `allow` (bool) | Erlaubnis-Abfrage beantworten. Nur wenn am Rechner freigegeben (`canApprove`) und die Abfrage noch dieselbe ist |
| `stop` | `sessionId` | Claude anhalten (Esc), nur solange die Sitzung arbeitet |
| `unpair` | – | Gerät meldet sich selbst ab |
| `push` | `platform` (`ios`/`android`), `token` (APNs-Gerätetoken hex bzw. FCM-Token), `sandbox` (bool, nur iOS: Entwicklungs-Build) | Push-Mitteilungen einschalten; leeres `token` schaltet aus |

Texte max. 20 000 Zeichen.

## Stand (Cockpit → Handy)

`GET <relay>/api/status/<box>/<dev>` → Umschlag (`to-phone`), `404` solange keiner da ist.
Abfragen alle ~4 s, solange die App im Vordergrund ist. Klartext:

```json
{
  "ts": 1765000000, "computer": "Rechnername",
  "projects": [{"id": "p1", "path": "Kunde A / Webshop"}],
  "sessions": [{"id": "s1", "projectId": "p1", "title": "…", "agent": "claude",
                "status": "working|waiting|needs_input|exited|…", "lastActivity": 1765000000,
                "questions": [{"question": "…", "header": "…", "multiSelect": false,
                               "options": [{"label": "…", "description": "…"}]}],
                "reply": "letzte Antwort von Claude (gekürzt) oder null"}],
  "tasks": [{"id": "t1", "projectId": "p1", "title": "…", "state": "open|started|done",
             "sessionId": null, "merged": false, "archived": false}],
  "results": [{"id": "<Auftrags-id>", "ok": true, "text": "…", "at": 1765000000}],
  "push": {"enabled": true, "allowed": true}
}
```

`push.allowed = false`: Das Relay stellt für dieses Cockpit keine Mitteilungen zu. Die App zeigt das
sachlich an (**keine Preise, keine Kauf-Links** – Store-Regeln).

Zusätzlich (nutzt bisher nur die Steuerung von einem anderen Rechner, `peers.rs`; fehlt bei älteren Cockpits):
`canApprove` (bool), je Sitzung `pendingTool` (`{name, detail}`, nur bei offener Erlaubnis-Abfrage) und
`chat` (`{sessionId, items, truncated}`, Einträge wie `ChatItem` in `src/api.ts`, höchstens 150 KB).

Unbekannte Felder und Status-Werte ignorieren bzw. neutral anzeigen. `archived: true` = im Kanban weggeräumt
(nur bei erledigten Aufgaben): nicht anzeigen.

## Ordnen in den Apps (einheitlich iOS, Android, Web-App)

Jede Sitzung kommt in genau eine Gruppe (Reihenfolge = Wichtigkeit):

| Gruppe | Regel (in dieser Reihenfolge prüfen) |
|---|---|
| Rückfrage | `status = needs_input` (nie ausblenden) |
| Erledigt | `status = exited`; oder ihre Aufgabe (`tasks[].sessionId`) ist `done`/`merged`; oder am Gerät ausgeblendet und `lastActivity` seitdem unverändert |
| Ruht | `agent = shell`; `waiting` mit `lastActivity` älter als 24 h; unbekannter Status |
| Fertig – ansehen | `waiting` |
| Arbeitet | `working`, `starting` |

Ausblenden („Erledigt“ per Wischen) ist nur lokal: gespeichert wird je Rechner Sitzungs-id → `lastActivity` beim
Ausblenden; ändert sich `lastActivity`, ist die Sitzung wieder da. „Archivieren“ schickt dagegen `archive` an den
Rechner. Kanban-Spalte einer Aufgabe: `done` oder `merged` → Erledigt, `open` → Offen, sonst nach dem Status ihrer
Sitzung (`needs_input` → Rückfrage, `working`/`starting` → In Arbeit, sonst und ohne Sitzung → Prüfen).
Projekte: Pfad `A / B / Name` → Ordner `A / B`, Name `Name`.

## Push-Mitteilungen

Das Cockpit verschlüsselt jede Mitteilung (`to-phone`, gleiche Regeln) und gibt sie dem Relay; das
Relay stellt sie über APNs bzw. FCM zu und sieht nur Chiffretext. Klartext:
`{"kind": "needs_input|done|result", "title": "Kunde A / Webshop", "body": "Sitzung 1: Claude hat eine Rückfrage", "sessionId": "s1", "ts": …}`

- **iOS** (APNs): `{"aps": {"alert": {"title": "AI-Cockpit", "body": "Neue Mitteilung"}, "mutable-content": 1, "sound": "default"}, "box": "…", "env": {Umschlag}}`.
  Eine Notification Service Extension entschlüsselt und ersetzt Titel/Text; der Schlüssel liegt dafür
  in einer gemeinsamen Keychain-Gruppe. Misslingt es, bleibt der neutrale Text stehen.
- **Android** (FCM, nur Daten-Nachricht, hohe Priorität): `data = {"box": "…", "env": "<Umschlag als JSON-Text>"}`.
  Der `FirebaseMessagingService` entschlüsselt und zeigt die Mitteilung selbst an.
- Tippen auf die Mitteilung öffnet die App bei der Sitzung `sessionId`.

## Kennungen

| | Wert |
|---|---|
| iOS Bundle-ID | `de.comanu.aicockpit` (Team `KXL5SZDVAJ`), Extension `de.comanu.aicockpit.notify` |
| App-Gruppe / Keychain-Gruppe | `group.de.comanu.aicockpit` / `KXL5SZDVAJ.de.comanu.aicockpit` |
| Android-Paket | `de.comanu.aicockpit` |
| Universal/App Links | `https://relay.comanu.de/pair` (`/.well-known/apple-app-site-association`, `/.well-known/assetlinks.json` liefert das Relay) |
