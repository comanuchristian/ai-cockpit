# AI-Cockpit Relay

Briefkasten zwischen Smartphone und AI-Cockpit, dazu die Web-App fürs Handy.

```
Smartphone (Web-App)  ── verschlüsselter Auftrag ──▶  Relay  ◀── holt ab ──  AI-Cockpit (Mac/Windows)
                      ◀── verschlüsselter Stand ───        ── legt ab ──▶
```

Das Cockpit muss dafür von außen nicht erreichbar sein; es fragt selbst beim Relay nach
(Long-Polling, eine offene Anfrage alle 25 s). Der Server speichert nur Chiffretext.

## Betreiben

Voraussetzung: Node ≥ 20, **HTTPS** (die Verschlüsselung im Browser, WebCrypto, gibt es nur auf
sicheren Seiten). Keine npm-Pakete nötig.

```bash
node relay/server.mjs                 # Port 8787, Daten in relay/data
PORT=9000 DATA_DIR=/var/lib/aic-relay node relay/server.mjs
```

Mit Docker (hinter einem Reverse-Proxy, der HTTPS macht, z. B. Caddy, Traefik, Nginx Proxy Manager):

```bash
cd relay && docker compose up -d --build   # lauscht auf 127.0.0.1:8787
```

Wichtig für den Proxy: Anfragen bis 30 s offen lassen (Long-Polling), Rumpf bis 1 MB.
Hinter einem Proxy `TRUST_PROXY=1` setzen, damit die Anfragebremse je IP die echte Absender-IP nimmt
(letzter `X-Forwarded-For`-Eintrag, den der Proxy selbst anhängt).
Das ausgelieferte AI-Cockpit nutzt fest den Relay `https://relay.comanu.de` (betrieben von comanu); eine eigene
Adresse lässt sich dort nicht eintragen. Zum Entwickeln und Testen lässt sich eine Debug-Version des Cockpits mit
`AI_COCKPIT_RELAY=http://127.0.0.1:8787` auf einen lokalen Relay umlenken.

Ein Relay kann beliebig viele Cockpits bedienen; jedes hat sein eigenes Postfach.

## Einstellungen (Umgebung)

| Variable | Zweck |
|---|---|
| `PORT`, `DATA_DIR`, `TRUST_PROXY=1` | Port, Datenordner, Absender-IP vom Reverse-Proxy übernehmen |
| `APNS_TEAM_ID`, `APNS_KEY_ID`, `APNS_KEY_FILE`, `APNS_TOPIC` | Push an iOS (Schlüssel .p8 aus dem Apple-Entwicklerkonto) |
| `FCM_SERVICE_ACCOUNT_FILE` | Push an Android (Dienstkonto-JSON aus Firebase) |
| `APPLE_APP_IDS`, `ANDROID_PACKAGE`, `ANDROID_CERT_SHA256` | Universal Links / App Links der Handy-Apps |
| `PLANS=1`, `FREE_DEVICES`, `PRO_DEVICES` | Tarife einschalten (ohne: alles frei, z. B. selbst betrieben) |
| `PADDLE_ENV`, `PADDLE_WEBHOOK_SECRET`, `PADDLE_API_KEY`, `CHECKOUT_URL` | Abo über Paddle (`plans.mjs`) |

Push braucht eigene Handy-Apps (Apple/Google stellen nur an registrierte Apps zu). Wer selbst betreibt und die
offiziellen Apps nutzt, bekommt deshalb keine Mitteilungen über sein eigenes Relay – Aufträge und Stand gehen aber.

## Schnittstelle

| Anfrage | Wer | Zweck |
|---|---|---|
| `POST /api/inbox/:box` | Handy | Auftrag ablegen (max. 64 KB, max. 200 je Postfach, 7 Tage; nur in Postfächer, die ein Cockpit schon abholt, sonst 404) |
| `GET /api/inbox/:box?wait=25` | Cockpit (Token) | Aufträge abholen, wartet bis zu 25 s auf neue |
| `DELETE /api/inbox/:box/:id` | Cockpit (Token) | Erledigten Auftrag löschen |
| `PUT /api/status/:box/:dev` | Cockpit (Token) | Stand für ein Gerät ablegen (max. 1 MB) |
| `GET /api/status/:box/:dev` | Handy | Stand lesen |
| `DELETE /api/status/:box/:dev` | Cockpit (Token) | Stand eines entfernten Geräts löschen |
| `PUT/DELETE /api/push/:box/:dev` | Cockpit (Token) | Push-Token eines Geräts hinterlegen/löschen (`{platform, token, sandbox}`) |
| `POST /api/push/:box/:dev` | Cockpit (Token) | Verschlüsselte Mitteilung zustellen (`{env}`, max. 4 KB, 120/h) |
| `GET /api/plan/:box[/portal]` | Cockpit (Token) | Tarif bzw. Link ins Paddle-Kundenportal |
| `POST /api/paddle/webhook` | Paddle (signiert) | Abo-Änderungen |
| `GET /pair`, `/.well-known/…` | – | Kopplungs-Link (Web-App) und Universal/App Links der Handy-Apps |
| `GET /healthz` | – | Lebenszeichen |

`:box` = base64url(SHA-256(Token)). Das Token kennt nur das Cockpit; der Server speichert es nicht,
er vergleicht nur den Hash. Ungenutzte Postfächer verschwinden nach 90 Tagen.

## Sicherheit

**Verschlüsselung** (`public/crypto.js`, Gegenstück `src-tauri/src/remote.rs`): Gerät und Cockpit haben je ein
P-256-Schlüsselpaar. Für jedes Paket: ECDH → HKDF-SHA256 (Zufalls-Salt, Richtung im `info`) → AES-256-GCM mit
Zufalls-IV; Postfach, Gerät und Richtung sind als Zusatzdaten (AAD) mit abgesichert.

**Koppeln:** Der QR-Code im Cockpit enthält Postfach, öffentlichen Schlüssel des Cockpits und einen Einmal-Code
(10 min gültig). Diese Angaben stehen hinter `#` im Link und gehen nie an den Server. Das Handy schickt seinen
öffentlichen Schlüssel mit dem Einmal-Code verschlüsselt zurück. Das Cockpit nimmt danach nur Aufträge an, die
mit dem Schlüssel eines gekoppelten Geräts verschlüsselt sind; Aufträge älter als 7 Tage oder doppelt
(gleiche Kennung) werden verworfen.

**Was der Server sieht:** Postfach-Kennung, Geräte-Kennung, Zeitpunkt und Größe der Pakete, IP-Adressen.
Nicht: Inhalte, Projektnamen, Texte, Antworten von Claude.

**Grenzen (ehrlich):**
- Die Web-App wird vom Relay ausgeliefert. Wer den Server übernimmt, könnte veränderten Code ausliefern, der
  die Schlüssel auf dem Handy abgreift (Grundproblem jeder Web-App mit Ende-zu-Ende-Verschlüsselung).
  Deshalb das Relay selbst betreiben oder einem Betreiber vertrauen, wie man ihm Code anvertrauen würde.
  Aufträge einschleusen kann ein Server-Betreiber ohne diesen Umweg nicht.
- Der Schlüssel des Handys liegt im Browser-Speicher (`localStorage`) der Web-App. Wer das entsperrte Handy hat,
  kann Aufträge schicken. Bei Verlust das Gerät im Cockpit unter *Einstellungen → Smartphone* entfernen.
- Aufträge starten Claude in deinen Projekten. Behandle das gekoppelte Handy wie einen Schlüssel zu deinem Rechner.

## Testen

```bash
node relay/test/crypto-compat.mjs                 # Verschlüsselung (Node, gleicher Code wie im Browser)
node --test relay/test/relay.test.mjs             # Tarife, Paddle-Webhook, Gerätegrenze, Push-Endpunkte
node relay/server.mjs & node relay/test/fake-cockpit.mjs
                                                  # Schein-Cockpit: druckt einen Kopplungs-Link für die Web-App
cd src-tauri && cargo test remote                 # Rust-Seite inkl. Kompatibilität mit WebCrypto
AIC_RELAY=http://127.0.0.1:8787 cargo test relay_ende_zu_ende -- --ignored   # gegen laufendes Relay
```
