# AI-Cockpit

**Projektorientiertes Cockpit für KI-Agenten-Sitzungen** (Claude Code, Shell, später weitere Agenten).

Die bestehenden Tools (herdr, Orca, Conductor …) denken in Git-Repositories und Branches.
AI-Cockpit denkt in **Projekten**, so wie man tatsächlich arbeitet: nach Kunden, Firmen und
Lebensbereichen sortiert, und ein Projekt kann aus **mehreren Ordnern** bestehen.

```
📁 Kunde A
   └─ ◆ Webshop         → ~/Code/webshop + ~/Documents/Kunde A
        ├─ 🔵 Claude 1   arbeitet
        └─ 🟠 Claude 2   Rückfrage
📁 Verein
📁 Privat
```

**Dokumentation:** [Bedienung](docs/BEDIENUNG.md) · [Architektur](docs/ARCHITEKTUR.md) · [Roadmap](docs/ROADMAP.md) · [Konzept Sprachassistent](docs/KONZEPT-SPRACHASSISTENT.md)

## Installation
Mehr dazu und alle Wege auf [comanu.de/ai-cockpit](https://comanu.de/ai-cockpit). Voraussetzung ist jeweils
[Claude Code](https://docs.anthropic.com/de/docs/claude-code/overview).

### macOS
Im Terminal:

```bash
curl -fsSL https://comanu.de/ai-cockpit/install.sh | bash
```

Das Skript lädt die aktuelle Version (Apple Silicon und Intel), prüft die Prüfsumme und legt die App nach
`/Applications`. Aktualisieren: denselben Befehl erneut ausführen. Alternativ als ZIP von der Website oder als
`.dmg` unter [GitHub-Releases](https://github.com/comanuchristian/ai-cockpit/releases/latest/download/AI-Cockpit-macOS.dmg) (beim ersten Start *Rechtsklick → Öffnen* bzw.
*Systemeinstellungen → Datenschutz & Sicherheit → „Trotzdem öffnen“*).

### Windows 10/11
Installer herunterladen und ausführen:
[AI-Cockpit-Windows-Setup.exe](https://github.com/comanuchristian/ai-cockpit/releases/latest/download/AI-Cockpit-Windows-Setup.exe) (immer die neueste Version von
[GitHub-Releases](https://github.com/comanuchristian/ai-cockpit/releases/latest)). Der Installer ist noch nicht
signiert; zeigt SmartScreen „Der Computer wurde durch Windows geschützt“: *Weitere Informationen → Trotzdem ausführen*.
Aktualisieren: den neuen Installer über die alte Version installieren. Projekte und Einstellungen bleiben erhalten.


## Funktionen (v0.1)
- **Projektbaum wie ein Dateisystem:** Ordner beliebig verschachteln, per Drag & Drop oder Rechtsklick verschieben, per Klick auf den Namen umbenennen.
- **Projekte mit mehreren verknüpften Ordnern.** Der erste Ordner ist das Arbeitsverzeichnis, die weiteren werden Claude per `--add-dir` freigegeben.
- **Assistent „Neues Projekt“:** Bereich wählen, Namen vergeben, Ordner verknüpfen, optional Claude direkt starten.
- **Sitzungen starten:** Claude Code oder ein normales Terminal, direkt im Projekt. Beim Beenden der App gespeichert und beim nächsten Start fortgesetzt (Claude mit `claude --resume`). Dazu ein **temporäres Terminal** per Button „Terminal“ oder ⌘J (Strg+J), das unten aufklappt, sich minimieren lässt und nicht gespeichert wird.
- **Übersicht aller Sitzungen** über alle Projekte, sortiert nach Dringlichkeit: *Rückfrage*, *fertig*, *arbeitet*, *beendet*. Anzeigen im Projektbaum (? Rückfragen, pulsierend = arbeitet, grün = fertig) und im Fenstertitel.
- **Status auch außerhalb der App:** ◆ in der Menüleiste mit Zählern (? Rückfrage · ⟳ arbeitet · ✓ fertig) und einem Menü aller Sitzungen, Zahl der Rückfragen am Dock-Symbol, Mac-Mitteilungen bei Rückfrage und wenn eine Sitzung fertig ist (abschaltbar).
- **Archiv mit Wiedervorlage:** Sitzungen archivieren (Prozess endet, Gespräch bleibt und wird mit `claude --resume` fortgesetzt). Sie melden sich wieder per Termin, per Prüfauftrag (Claude prüft regelmäßig im Hintergrund auf einer Kopie des Gesprächs, ob es Neues gibt) und Claude schlägt beim Archivieren Notiz, Termin und Prüffrage selbst vor. Sitzungen, die über einen Tag unberührt sind, schlägt das Cockpit zum Archivieren vor.
- **Kanban-Ansicht pro Projekt:** Aufgaben anlegen; jede gestartete Aufgabe bekommt eine eigene Claude-Sitzung, bei Git-Projekten in einem eigenen Worktree auf eigenem Branch (`<repo>/.worktrees/`, nur lokal ignoriert). Spalten Offen / In Arbeit / Rückfrage / Prüfen / Erledigt folgen dem Sitzungsstatus. Klick auf eine Karte öffnet den Chat. Wie eine Aufgabe abgeschlossen wird (Review, Commit, Zusammenführen, Push), regelt jedes Projekt selbst in seinen Vorgaben für Claude (z. B. `CLAUDE.md`); fehlt dort ein Schritt, weist das Cockpit beim Start der Aufgabe darauf hin und schlägt einen Absatz vor.
- **Kanban in der Gesamtübersicht:** Umschalter Liste/Kanban auch bei „Alle Sitzungen“; ein Board mit den Aufgaben aller Projekte, jede Karte mit ihrem Projekt (Klick öffnet es), neue Aufgaben mit Projektauswahl.
- **Nutzung des Claude-Abos** unten in der Seitenleiste: wie viel Prozent des 5-Stunden-Fensters und der Wochengrenze verbraucht sind und wann sie zurückgesetzt werden (dieselben Zahlen wie `/usage`).
- **Vom Smartphone aus arbeiten:** Aufgaben anlegen und starten, Claude antworten, Stand aller Sitzungen sehen – über den AI-Cockpit Relay, Ende-zu-Ende verschlüsselt (nur dein Cockpit kann die Aufträge öffnen). Koppeln per QR-Code unter *Einstellungen → Smartphone*, Relay: [README des Relay-Repos](README des Relay-Repos).
- **Anderen Rechner steuern:** Sitzungen eines zweiten Rechners mit AI-Cockpit von hier aus sehen, beantworten und starten, Ende-zu-Ende verschlüsselt (*Einstellungen → Andere Rechner*).
- **Eigene Fenster** pro Sitzung, z. B. für einen zweiten Monitor.
- **Farbschemata mit Hell/Dunkel:** comanu (Standard), GitHub, Solarized, Catppuccin, Tokyo Night, Gruvbox, Rosé Pine, Nord, One, Dracula. Das Erscheinungsbild ist eine eigene Einstellung: *System* folgt dem Hell-/Dunkelmodus von macOS, *Hell* oder *Dunkel* legen es fest. Einstellungen über das Zahnrad unten links oder ⌘,.
- **Aktualisieren per Button:** Die App erkennt Änderungen an ihrem Quellcode, baut die neue Version im Hintergrund und startet auf Knopfdruck neu; Sitzungen werden fortgesetzt.
- **Begrenzter Speicher:** maximal 4 MB Verlauf pro Sitzung im Kern und 5.000 Zeilen pro Terminal-Ansicht.

## Windows
AI-Cockpit läuft auch unter Windows 10/11. Unterschiede zum Mac:
- Der Status steht im **Infobereich der Taskleiste** (◆-Symbol unten rechts, Zähler im Tooltip, Klick zeigt das Sitzungsmenü). Eine Zahl am Taskleisten-Symbol wie im Dock gibt es nicht.
- Tastenkürzel mit **Strg** statt ⌘ (z. B. Strg+, für die Einstellungen). Im Terminal kopiert Strg+C markierten Text (ohne Markierung bricht es wie gewohnt ab), Strg+V fügt ein.
- Terminal-Sitzungen laufen in **PowerShell** (PowerShell 7, falls installiert). Claude Code wird direkt gestartet (`claude.exe` vom Installer oder `claude.cmd` von npm, gesucht im PATH).
- **Aktualisieren per Button** (ab 0.1.2) lädt den Installer der neuesten Version von GitHub-Releases und installiert ihn beim Neustart ohne Rückfragen.

Voraussetzungen: [Claude Code für Windows](https://code.claude.com/docs/en/setup) inkl. Git for Windows (Git Bash), Microsoft Edge WebView2 (bei Windows 11 vorhanden).

## Wie der Status erkannt wird
Kurzfassung, Details in [docs/ARCHITEKTUR.md](docs/ARCHITEKTUR.md).

AI-Cockpit startet Claude Code mit `--settings <hooks.json>`. Die Hooks (`SessionStart`, `UserPromptSubmit`,
`PreToolUse`, `PostToolUse`, `Stop`, `Notification`, `SessionEnd`) hängen das Ereignis an eine Datei pro Sitzung an
(`$AI_COCKPIT_EVENTS`). Der Kern liest diese Datei und leitet daraus den Status ab. Es wird also nichts geraten oder aus der Bildschirmausgabe geschätzt.
Außerhalb des Cockpits tun die Hooks nichts, weil die Variable dann fehlt.
Unter Windows ruft der Hook die App selbst auf (`ai-cockpit.exe --hook`), damit er unabhängig von der Shell funktioniert, in der Claude Code Hooks ausführt.

| Ereignis | Status |
|---|---|
| Eingabe abgeschickt, Werkzeug startet/endet | arbeitet |
| Rückfrage mit Auswahl (`AskUserQuestion`), Plan zur Freigabe (`ExitPlanMode`), Erlaubnis-Abfrage | Rückfrage |
| Antwort fertig (`Stop`) | fertig, wartet auf dich |
| Leerlauf-Erinnerung nach 60 s | ändert nichts |

## Entwickeln
Voraussetzungen: Rust (`rustup`), Node.js ≥ 20, auf dem Mac die Xcode Command Line Tools,
unter Windows die „Desktopentwicklung mit C++“ aus den Visual Studio Build Tools. Für die Spracheingabe
zusätzlich `cmake` (Mac: `brew install cmake`); ohne cmake bauen `app:dev`/`app:build` die App ohne Spracheingabe.

```bash
npm install
npm run app:dev       # Entwicklungsversion „AI-Cockpit (dev)“
npm run app:build     # Produktivversion als .app in src-tauri/target/release/bundle/macos
npm run app:build:windows   # Windows: Installer (.exe) in src-tauri/target/release/bundle/nsis
npm run tauri build   # alle Pakete des Systems (.app / .dmg bzw. .msi / .exe)
scripts/release.sh    # macOS-ZIP (+ Windows-Installer aus dem GitHub-Release) + latest.txt (siehe website/README.md)
cd src-tauri && cargo test   # Tests des Rust-Kerns
```

### Neue Version veröffentlichen
Mac (Installationsbefehl/ZIP auf comanu.de): `scripts/release.sh --upload`, siehe `website/README.md`.
Erst den Tag `v<Version>` pushen und den GitHub-Lauf abwarten: Dann lädt `release.sh` auch den Windows-Installer
aus dem Release mit auf comanu.de (ohne ihn zeigt die Website statt des Windows-Buttons „wird gerade bereitgestellt“).

Windows (und zusätzlich `.dmg`): Der Workflow `.github/workflows/release.yml` baut auf GitHub das Mac-Paket (`.dmg`, universal) und den
Windows-Installer (`.exe`) und hängt beide an ein Release. Auslöser ist ein Versions-Tag:

```bash
git tag v0.1.0 && git push origin v0.1.0
```

oder von Hand unter *Actions → Release → Run workflow*. Die Dateien haben feste Namen
(`AI-Cockpit-macOS.dmg`, `AI-Cockpit-Windows-Setup.exe`), damit Download-Links auf
`…/releases/latest/download/<datei>` immer die neueste Version liefern. Vorher die Version in
`package.json`, `src-tauri/tauri.conf.json` und `src-tauri/Cargo.toml` anheben.

### Produktiv- und Entwicklungsversion nebeneinander
AI-Cockpit lässt sich gut in AI-Cockpit entwickeln. Dafür arbeitest du in der installierten
Produktivversion und testest Änderungen mit `npm run app:dev`. Die Entwicklungsversion nutzt
`src-tauri/tauri.dev.conf.json`:

- eigene Kennung `de.neufeld.aicockpit.dev` und damit eigener Datenordner (Projekte, Einstellungen, Archiv, Aufgaben)
- „(dev)“ im Fenstertitel, damit sich die Fenster nicht verwechseln lassen

So beendet ein Neustart der Entwicklungsversion nicht die Sitzungen, in denen du gerade arbeitest.
Starte deshalb nicht `npm run tauri dev` ohne diese Konfiguration.

Technik: [Tauri 2](https://tauri.app) (Rust-Kern + Web-Oberfläche), React + TypeScript, xterm.js, portable-pty.

## Lizenz
MIT
