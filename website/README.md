# Landingpage und Installation (comanu.de/ai-cockpit)

Die Seite **comanu.de/ai-cockpit** besteht aus drei Teilen:

| Teil | Datei hier | Ziel im Website-Repo (comanu.de) | Adresse |
|---|---|---|---|
| Landingpage | `ai-cockpit.html` | `ai-cockpit.html` | https://comanu.de/ai-cockpit |
| Stile der Seite | `assets/css/seite-ai-cockpit.css` | `assets/css/seite-ai-cockpit.css` | – |
| Installationsskript | `ai-cockpit/install.sh` | `ai-cockpit/install.sh` | https://comanu.de/ai-cockpit/install.sh |
| Kaufseite AI-Cockpit Pro (Paddle) | `ai-cockpit/abo.html` | `ai-cockpit/abo.html` | https://comanu.de/ai-cockpit/abo.html |
| App-Download (Mac-ZIP, Windows-Installer) | – (von `scripts/release.sh` erzeugt) | **nicht** im Repo, Ordner auf dem Server | https://comanu.de/ai-cockpit/download/ |

Die Seite ist für die comanu-Website gebaut: Sie nutzt deren `seite.css`, `seite-produkte.css`,
`seite.js`, Logo und Schriften und hält sich an deren Regeln (keine fremden Quellen, keine Cookies).
Hier im Repo liegt sie, damit Text, Skript und App zusammen gepflegt werden. Direkt aus diesem
Ordner geöffnet fehlen ihr deshalb die Stile.

## Ablauf für Besucher

1. Seite aufrufen, Befehl kopieren: `curl -fsSL https://comanu.de/ai-cockpit/install.sh | bash`
2. Das Skript liest `download/latest.txt` (Version, Dateiname, SHA-256), lädt die ZIP, prüft die
   Prüfsumme, beendet auf Nachfrage eine laufende AI-Cockpit-App und legt die neue nach
   `/Applications` (sonst `~/Applications`).
3. Fehlt Claude Code, zeigt es den Installationsbefehl dafür.

Warum ein Skript statt nur einer ZIP: Die App ist noch nicht bei Apple signiert/notarisiert.
Per Browser geladene Dateien bekommen ein Quarantäne-Kennzeichen, und macOS blockiert die App
beim ersten Start („kann nicht geöffnet werden“). Per `curl` geladene Dateien haben dieses
Kennzeichen nicht. Die ZIP gibt es trotzdem als Alternative (mit Hinweis „Rechtsklick → Öffnen“).

## Neue Version veröffentlichen

**Vorher:** Popup „Neu in Version <X>“ mit den neuen Funktionen (je kurz beschrieben, mit Screenshot) in
`src/whatsnew.ts` + `src/assets/whatsnew/` anlegen und committen – Pflicht bei jedem Release (siehe `CLAUDE.md`, „Neue Version veröffentlichen“).

```bash
# Version in src-tauri/tauri.conf.json, package.json und src-tauri/Cargo.toml hochzählen, dann:
scripts/release.sh            # baut Universal-App (Apple Silicon + Intel) → release/download/
scripts/release.sh --upload   # zusätzlich per scp auf den Server
```

`release/` steht in `.gitignore`. Der Upload lädt erst die Pakete, dann `latest.txt` –
so zeigt `latest.txt` nie auf eine Datei, die noch fehlt.

**Windows-Installer:** Der Mac kann ihn nicht bauen. Das erledigt der GitHub-Workflow
`.github/workflows/release.yml` beim Tag `v<Version>` (Datei `AI-Cockpit-Windows-Setup.exe` im Release).
`scripts/release.sh` holt ihn dort per `gh release download`, legt ihn als
`AI-Cockpit-<Version>-windows-setup.exe` neben die ZIP und trägt `WIN_VERSION`, `WIN_FILE`, `WIN_SHA256`
in `latest.txt` ein. Alternativ von Hand: `scripts/release.sh --upload --windows <Pfad zur Setup.exe>`.
Die Landingpage zeigt den Button „Für Windows herunterladen“ **nur**, wenn `WIN_FILE` in `latest.txt` steht;
sonst den Hinweis „wird gerade bereitgestellt“. So führt der Button nie ins Leere (früher: Link auf ein
GitHub-Release, das es noch nicht gab → 404).

Reihenfolge für ein Release mit Windows:
1. Version hochzählen, committen, `main` und Tag pushen: `git push origin main && git tag v0.1.0 && git push origin v0.1.0`
2. Auf GitHub warten, bis der **Windows-Teil** des Workflows „Release“ grün ist (`gh run watch`). Jeder Build lädt
   seine Datei selbst ins Release; ab dem Windows-Installer bekommen Windows-Geräte das Update. Hängt der Mac-Teil in
   GitHubs Warteschlange (kam mehrfach vor, er wird dann nach ~15 Min. abgebrochen), lokal bauen und nachreichen:
   `npx tauri build --target universal-apple-darwin --bundles dmg --config '{"bundle":{"macOS":{"signingIdentity":"-"}}}'`,
   dann die DMG als `AI-Cockpit-macOS.dmg` mit `gh release upload v<Version> … --clobber` hochladen (so bei 0.1.11).
3. `scripts/release.sh --upload` – lädt Mac-ZIP, Windows-Installer und `latest.txt` hoch.
4. Geänderte Seite ins Website-Repo kopieren (Schritt 1 unten), dort committen und pushen.

Abkürzung (so bei 0.1.1 gemacht): Der Tag darf auch auf einem Kanban-Branch sitzen (Branch pushen,
`git tag v0.1.1 && git push origin v0.1.1`); das Cockpit führt mit `merge --no-ff` zusammen, der getaggte
Commit landet also unverändert in `main`. Statt auf den ganzen Workflow (Mac-Teil ~11 Min.) zu warten, reicht der
fertige Windows-Teil (~8 Min.): `gh run download <Lauf-ID> -n Windows -D <Ordner>`, dann
`scripts/release.sh --upload --windows <Ordner>/AI-Cockpit-Windows-Setup.exe`. Die Mac-ZIP baut das Skript lokal.
Neue Version statt Nachreichen zur alten: Mac- und Windows-Paket kommen so aus demselben Quellstand
(`latest.txt` hat zwar getrennte `WIN_VERSION`, aber gleiche Versionen sind übersichtlicher).

## Einbau in die Website und Server

Einbau in comanu.de (nginx, Download-Ordner auf dem Server) ist Betriebswissen und steht nicht in diesem
öffentlichen Repo, sondern in `BETRIEB.md` des privaten Repos `ai-cockpit-relay`.

## Prüfen

```bash
curl -I https://comanu.de/ai-cockpit                         # 200, text/html
curl -s https://comanu.de/ai-cockpit/install.sh | head -3     # Skript als Text
curl -s https://comanu.de/ai-cockpit/download/latest.txt      # VERSION, FILE, SHA256 (+ WIN_* mit Windows)
AI_COCKPIT_DEST=/tmp/ai-cockpit-test AI_COCKPIT_OPEN=0 \
  bash -c "$(curl -fsSL https://comanu.de/ai-cockpit/install.sh)"   # Testinstallation ohne /Applications
```

## Kaufseite „AI-Cockpit Pro“ (`ai-cockpit/abo.html`)

Das Cockpit öffnet `https://comanu.de/ai-cockpit/abo.html?box=<Postfach>`; die Seite startet den Bezahl-Dialog
von Paddle und gibt das Postfach als `customData.box` mit. Paddle meldet das Abo per Webhook an den Relay
(`plans.mjs des Relays`). Die Seite liegt bewusst **nicht** auf dem Relay: Dort hält die Web-App fürs Handy ihre
Schlüssel, und ein fremdes Skript gehört nicht auf dieselbe Herkunft.

Vor dem Einsatz:
1. In der Datei `CLIENT_TOKEN`, `PRICE_ID` und `PADDLE_ENV` eintragen.
2. Die Website liefert sonst nur eigene Skripte aus. Für **nur diese Seite** braucht der Webserver eine
   eigene Content-Security-Policy, z. B. (nginx, im Website-Container):
   ```nginx
   location = /ai-cockpit/abo.html {
     add_header Content-Security-Policy "default-src 'self'; script-src 'self' 'unsafe-inline' https://cdn.paddle.com; style-src 'self' 'unsafe-inline'; img-src 'self' data: https:; connect-src 'self' https://*.paddle.com; frame-src https://*.paddle.com; frame-ancestors 'none'" always;
   }
   ```
   Die Paddle-Domains in der Sandbox prüfen (Browser-Konsole zeigt Blockaden) und ggf. ergänzen.
3. In Paddle die Domain `comanu.de` für den Checkout freigeben lassen (Paddle prüft dafür Produktseite,
   Preise, AGB und Widerrufsbelehrung).
