# AI-Cockpit – Projekt-Einstieg für Claude

Open-Source-App (MIT): projektorientiertes Cockpit für KI-Agenten-Sitzungen.
Projekte sind wie ein Ordnersystem sortiert (z. B. Kunden, Verein, Privat). Ein Projekt kann mehrere Ordner haben.
Alle laufenden Sitzungen erscheinen in einer Übersicht mit Status. Mac zuerst, GitHub als Heimat.

Es ist ein Tool für die Community, deshalb nur neutrale Beispiele (Kunde A, Webshop …) in App und Doku.
Persönliche Hinweise einzelner Entwickler gehören in `CLAUDE.local.md` (wird nicht eingecheckt).

**Zu Beginn jeder Session:** `README.md` und `docs/ROADMAP.md` lesen, bei Bedarf `docs/ARCHITEKTUR.md` (Technik) und
`docs/BEDIENUNG.md` (Nutzung). Nach der Arbeit `docs/ROADMAP.md` aktualisieren; neue Funktionen auch in
`docs/BEDIENUNG.md`, technische Änderungen (Dateien, Ereignisse, Abläufe) in `docs/ARCHITEKTUR.md`.

## Arbeitsweise
- Deutsch (Code-Kommentare und Doku ebenfalls).
- Außerhalb von Kanban-Aufgaben wird erst committet und gepusht, wenn der Nutzer es sagt. Kanban-Aufgaben schließt du
  selbst ab (siehe unten).
- Der Speicher muss begrenzt bleiben. Anlass für das Projekt war Warp, das mit herdr auf 80 GB RAM wuchs.
  Verlauf deshalb immer deckeln (Kern: `SCROLLBACK_BYTES`, Ansicht: xterm `scrollback`).

## Abschluss von Kanban-Aufgaben (dieses Repo)
Ist eine Kanban-Aufgabe im Worktree (`.worktrees/…`, Branch `ai-cockpit/…`) fertig, schließe sie ohne Rückfrage ab:
1. Review aller Änderungen des Branches (`git diff main...HEAD`): Fehler, Randfälle, Sicherheit, Speicherbegrenzung.
2. Gefundene Probleme beheben, dann testen: `npx tsc --noEmit`, `npx vite build`, bei Änderungen im Kern
   `cd src-tauri && cargo test`. Schlägt etwas fehl, erst beheben.
3. Doku nachziehen (`docs/ROADMAP.md`, ggf. `docs/BEDIENUNG.md`, `docs/ARCHITEKTUR.md`) und auf dem Branch committen.
4. `main` in den Branch holen (`git merge main`), Konflikte so lösen, dass beide Seiten erhalten bleiben, erneut testen
   und committen.
5. Im Haupt-Repository (Pfad aus der Startnachricht, dort ist `main` ausgecheckt) den Branch zusammenführen
   (`git merge --no-ff <branch>`) und `main` nach `origin` pushen.
6. Kurz zusammenfassen: Ergebnis des Reviews, was getestet wurde, was offen bleibt.

Abbrechen und nachfragen (AskUserQuestion), wenn im Haupt-Repository nicht `main` ausgecheckt ist, dort nicht
committete Änderungen liegen, die das Zusammenführen berühren, oder der Push abgelehnt wird. Kein `--force`.

## Neue Version veröffentlichen (Release)
Ablauf (Version hochzählen, Tag `v<Version>`, `scripts/release.sh --upload`): `website/README.md`.
**Pflicht bei jedem Release:** ein Popup „Neu in Version <X>“, das nach dem Update einmalig erscheint und die neuen
Funktionen zeigt, je Funktion kurz beschrieben und mit Screenshot. Text und Screenshots gehören zum Release-Commit
(Screenshots mit neutralen Beispieldaten, keine echten Projekte/Kunden). Ohne dieses Popup kein Release.
Inhalte: `src/whatsnew.ts` (neue Version oben ergänzen), Bilder in `src/assets/whatsnew/<Version>-<name>.png`;
Technik und Weg zu den Screenshots: `docs/ROADMAP.md` (Popup „Neu in Version X“).

## Aufbau
| Pfad | Inhalt |
|---|---|
| `src-tauri/src/lib.rs` | Tauri-Befehle, App-Zustand, Fenster |
| `src-tauri/src/store.rs` | Projektbaum (Gruppen/Projekte), JSON-Speicherung |
| `src-tauri/src/archive.rs` | Archiv: Einträge, Fälligkeit, Claude im Hintergrund fragen (`--fork-session --no-session-persistence`) |
| `src-tauri/src/reminders.rs` | Archiv-Befehle und Wächter (jede Minute: Wiedervorlagen, Prüfaufträge) |
| `src-tauri/src/tasks.rs` | Kanban-Aufgaben: Worktree in `<repo>/.worktrees/`, Sitzung mit Aufgabe als Startnachricht (Abschluss regelt das Projekt selbst) |
| `src-tauri/src/workflow.rs` | Abschluss-Workflow des Projekts erkennen (CLAUDE.md/AGENTS.md … nach Commit, Zusammenführen, Push durchsuchen); Hinweis beim Aufgabenstart |
| `src-tauri/src/update.rs` | Aktualisieren per Button: macOS aus dem Quellcode (Fingerabdruck `source_hash.rs`, bauen, Paket tauschen); Windows über GitHub-Releases (Installer laden, still installieren); neu starten |
| `src-tauri/src/platform.rs` | Unterschiede macOS/Windows (Shell/`claude`, Hook-Befehl, `--hook`-Modus); Gegenstück `src/platform.ts` |
| `src-tauri/src/indicators.rs` | Menüleiste (◆ ?Rückfragen ⟳arbeiten ✓fertig + Sitzungsmenü) und Dock-Zahl |
| `src-tauri/src/drives.rs` | Externe Laufwerke: am Pfad erkennen, getrennte Projekte ausblenden, wartende Sitzungen beim Anschließen fortsetzen (Wächter alle 3 s) |
| `src-tauri/src/cleanup.rs`, `src/CleanupSettings.tsx` | Aufräumen: Build-Ordner (`target`, `.angular` …) in ruhenden Arbeitskopien automatisch löschen, in allen Projekten auf Knopfdruck (Einstellungen → Speicherplatz) |
| `src-tauri/src/sessions.rs` | PTY-Sitzungen, Verlauf, Status aus Claude-Hooks (`$AI_COCKPIT_EVENTS`) |
| `src-tauri/src/processes.rs`, `src/SessionProcesses.tsx` | Dev-Server/Browser einer Sitzung (über `AI_COCKPIT_SESSION` in der Umgebung, Ports per `lsof`) auf den Kanban-Karten, beenden per ✕ |
| `src-tauri/src/browser.rs` | Cockpit-Browser: ein Fenster je Sitzung (Dev-Server), eigenes Profil (Cookies/Cache) je Sitzung, gelöscht mit der Aufgabe; Anzeige in `src/SessionProcesses.tsx` |
| `src-tauri/src/paste.rs` | Bild aus der Zwischenablage (⌘V im Terminal) als Temp-Datei ablegen, Pfad wird eingefügt (`TerminalView.tsx`) |
| `src-tauri/src/remote.rs`, `src/RemoteSettings.tsx` | Fernsteuerung vom Smartphone: Koppeln per QR, Aufträge beim Relay abholen, Ende-zu-Ende-verschlüsselt (Krypto-Gegenstück `crypto.js der Web-App`) |
| *(privat)* | Relay-Server + Web-App fürs Handy, Push, Tarife/Paddle und Betrieb liegen im **privaten** Repo `ai-cockpit-relay` (nicht hier einchecken; keine Server-Angaben in dieses öffentliche Repo) |
| `mobile/` | Handy-Apps nativ: `ios/` (SwiftUI), `android/` (Compose); Schnittstelle verbindlich in `mobile/PROTOKOLL.md` |
| `src-tauri/src/peers.rs`, `src/peers.ts`, `src/PeerView.tsx`, `src/PeerSettings.tsx` | Andere Rechner: Sitzungen eines zweiten AI-Cockpits von hier steuern (dieses Cockpit in der Rolle des Handys) |
| `src-tauri/src/projectfacts.rs`, `src/TicketPicker.tsx`, `src/ProjectfactsSettings.tsx` | projectfacts-Gerätezugang (Einstellungen) und Auswahl eigener offener Tickets bei „+ Aufgabe“ |
| `src-tauri/src/usage.rs`, `src/UsagePanel.tsx` | Nutzung des Claude-Abos (% der 5-h-/Wochengrenze) unten in der Seitenleiste |
| `src-tauri/src/whatsnew.rs`, `src/whatsnew.ts`, `src/WhatsNewDialog.tsx` | Popup „Neu in Version X“ nach Updates (Inhalte + Screenshots je Version) |
| `src/App.tsx` | Hauptlayout: Übersicht, Projektansicht, Terminalbereich |
| `src/Sidebar.tsx` | Projektbaum mit Drag & Drop und Rechtsklick-Menü (Umbenennen, Farbe, Verschieben, Löschen) |
| `src/ProjectWizard.tsx` | Assistent „Neues Projekt“ (Bereich → Name → Ordner → Zusammenfassung) |
| `src/themes.ts` | Farbschemata (je hell + dunkel, inkl. 16 Terminalfarben) – neues Schema hier ergänzen |
| `src/theme.ts` | Einstellungen Farbschema + Erscheinungsbild (System/Hell/Dunkel), CSS-Variablen, xterm-Farben |
| `src-tauri/src/logo.rs`, `src/ProjectIcon.tsx` | Projektlogo aus den Ordnern (oder selbst gewählt) als Symbol, sonst Monogramm |
| `src/colors.ts`, `src/ColorPicker.tsx` | Projektfarben (feste Palette, Vererbung vom Ordner) und Farbauswahl |
| `src/Icons.tsx` | SVG-Symbole der Oberfläche (statt Emojis) – neues Symbol hier ergänzen; App-Symbol: `src-tauri/icons/app-icon.svg` (macOS) + `app-icon-windows.svg`, Größen erzeugt `scripts/icons.sh` |
| `src/SettingsDialog.tsx` | Einstellungsdialog (⚙ unten links oder ⌘,) |
| `src/notify.ts` | Mac-Mitteilungen bei Rückfrage / fertig |
| `src/ArchiveDialog.tsx`, `src/ArchivePanel.tsx` | Archivieren mit Wiedervorlage/Prüfauftrag/Vorschlag; Anzeige „Meldet sich“ und Archiv |
| `src/KanbanBoard.tsx` | Kanban-Ansicht pro Projekt und in der Gesamtübersicht (Umschalter Liste/Kanban) |
| `src/OfficeView.tsx` | Büro-Ansicht der Gesamtübersicht (Ordner = Trakt mit Flur, Projekt = Büro, Sitzung = Person), SVG ohne 3D-Bibliothek |
| `src/TaskImages.tsx` | Screenshots in Aufgaben: ⌘V ins Detailfeld, `[Bild: …]`-Markierung, Vorschau |
| `src/pins.tsx` | Anheften: angeheftete Aufgaben/Sitzungen oben in Kanban-Spalte und Liste (Kern: `pinned` in tasks/sessions) |
| `src/search.tsx` | Suche in Liste und Kanban (Projekte, Aufgaben, Sitzungen; ⌘F), Zustand in `App.tsx` |
| `src/TerminalView.tsx` | xterm.js-Ansicht einer Sitzung |
| `src-tauri/src/chat.rs`, `src/ChatView.tsx`, `src/ChatParts.tsx`, `src/Markdown.tsx` | Chatfenster (Gespräch aus Claudes JSONL, Diff, Gedanken, Kopieren, Kürzel) |
| `src-tauri/src/editor.rs` | Chatfenster: `@`-Dateisuche, Dateien im Editor öffnen |
| `src-tauri/src/skills.rs`, `src/SkillsDialog.tsx` | Skills im Chat: „/“-Vorschläge und Übersicht (Projekt, persönlich, Plugins) |
| `src-tauri/src/voice.rs`, `src/voice.tsx`, `src/VoiceSettings.tsx` | Spracheingabe (Mikrofon + Whisper offline, Feature `voice`, braucht cmake; `scripts/tauri-voice.mjs`) |
| `src-tauri/src/assistant.rs`, `src/AssistantWindow.tsx` | Sprachassistent (Stufen 1–4): schwebendes Fenster, globales Kürzel ⌘⇧Leertaste, Fragen zum Stand an `claude -p`, Vorlesen, Aktionen nach „Ja“ über `remote::perform`, Gesprächsmodus mit VAD (`voice_speech`), freihändig mit Rufname (`assistant_wake`, Thread in `voice.rs`); Konzept `docs/KONZEPT-SPRACHASSISTENT.md` |
| `src-tauri/src/assistant_claude.rs` | Claude-Aufruf des Sprachassistenten: vorgewärmter Prozess, ohne Hooks/MCP/CLAUDE.md (Tempo) |
| `src-tauri/src/assistant_settings.rs` | Einstellungen per Sprachassistent ändern: Liste der änderbaren Einstellungen, Prüfung (neue Einstellung/neues Farbschema dort ergänzen) |
| `src-tauri/src/piper.rs`, `src/SpeechVoiceSettings.tsx` | Stimme fürs Vorlesen: Systemstimmen (macOS `say`) oder Piper-Stimmen (offline, sherpa-onnx 1.13.8 + Stimme werden bei Bedarf geladen, feste Prüfsumme) |
| `src/TerminalPopup.tsx` | Temporäres Terminal als Popup (Button „Terminal“ im Kanban), Schließen beendet die Shell |
| `src/SessionTitle.tsx` | Sitzungstitel per Doppelklick/Stift umbenennen (Kern: `rename_session`) |
| `src/api.ts` | Typen und Aufrufe des Rust-Kerns |
| `website/` | Landingpage comanu.de/ai-cockpit + `ai-cockpit/install.sh`; Einbau in die Website: `website/README.md` |
| `scripts/release.sh` | Release: Universal-App als ZIP, Windows-Installer aus dem GitHub-Release, `latest.txt` (`--upload` lädt auf den Server) |

## Befehle
```bash
source ~/.cargo/env
npm run app:dev     # Entwicklungsversion „AI-Cockpit (dev)“ (eigene Kennung/Daten, s. u.)
npm run app:build   # Produktivversion bauen → src-tauri/target/release/bundle/macos/AI-Cockpit.app
cd src-tauri && cargo check   # cargo test: Statuserkennung, Archiv, Worktrees, Workflow-Prüfung
npx tsc --noEmit
npm run app:build:windows   # nur unter Windows: Installer bauen
```

Daten der App: `~/Library/Application Support/de.neufeld.aicockpit/` (projects.json, settings.json, sessions.json, archive.json, tasks.json, claude-hooks.json, events/).

**Produktiv und Entwicklung getrennt:** Wer AI-Cockpit mit AI-Cockpit entwickelt, arbeitet in der
installierten Produktivversion (`/Applications/AI-Cockpit.app`), getestet in `npm run app:dev`.
Die Dev-Version nutzt `src-tauri/tauri.dev.conf.json` (Kennung `de.neufeld.aicockpit.dev`, eigener
Datenordner, Titel „AI-Cockpit (dev)“). Ihr Neustart beendet daher nicht die Sitzungen der Produktivversion.
Nie `npm run tauri dev` ohne diese Config starten.
