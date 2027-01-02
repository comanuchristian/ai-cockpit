# Architektur

Technischer Überblick für alle, die am AI-Cockpit mitentwickeln. Die Bedienung steht in [BEDIENUNG.md](BEDIENUNG.md).

## Bausteine

AI-Cockpit ist eine [Tauri-2](https://tauri.app)-App: ein **Rust-Kern** (Prozesse, Dateien, Systemfunktionen) und
eine **Web-Oberfläche** (React + TypeScript), die über *Befehle* (Oberfläche → Kern) und *Ereignisse*
(Kern → alle Fenster) miteinander sprechen.

```
┌──────────── Oberfläche (src/) ─────────────┐        ┌──────────── Kern (src-tauri/src/) ───────────┐
│ App.tsx  Sidebar  KanbanBoard  Dialoge     │ invoke │ lib.rs        Befehle, App-Zustand, Fenster   │
│ TerminalView (xterm.js)                    │ ─────► │ sessions.rs   PTY-Sitzungen, Status (Hooks)   │
│ theme.ts / notify.ts                       │ ◄───── │ archive.rs    Archiv, Claude im Hintergrund   │
└────────────────────────────────────────────┘ emit   │ reminders.rs  Archiv-Befehle, Wächter-Thread  │
                                                      │ tasks.rs      Kanban, Git-Worktrees           │
                                                      │ indicators.rs Menüleiste, Dock-Zahl           │
                                                      │ store.rs      Projektbaum                     │
                                                      └───────────────────────────────────────────────┘
```

## Dateien

| Pfad | Inhalt |
|---|---|
| `src-tauri/src/lib.rs` | Tauri-Befehle für Projekte/Sitzungen/Einstellungen, `AppState`, Start der App |
| `src-tauri/src/store.rs` | Projektbaum (Gruppen/Projekte), JSON-Speicherung |
| `src-tauri/src/sessions.rs` | PTY-Sitzungen, begrenzter Verlauf, Status aus Claude-Hooks, Fortsetzen nach Neustart |
| `src-tauri/src/voice.rs`, `src/voice.tsx`, `src/VoiceSettings.tsx` | Spracheingabe: Mikrofon (cpal), Whisper (whisper-rs), Modelle laden; Knopf/Ablauf; Einstellungen |
| `src-tauri/src/assistant.rs`, `src/AssistantWindow.tsx` | Sprachassistent: schwebendes Fenster, globales Kürzel, Lagebild → `claude -p`, Vorlesen |
| `src-tauri/src/assistant_settings.rs` | Einstellungen per Sprachassistent ändern (Liste, Prüfung, Eintragen) |
| `scripts/tauri-voice.mjs` | `app:dev`/`app:build`: schaltet das Feature `voice` ein, wenn cmake vorhanden ist |
| `src-tauri/src/archive.rs` | Archiv-Einträge, Fälligkeit, `ask_claude` (Claude im Hintergrund), Prompts |
| `src-tauri/src/paste.rs` | Bild aus der Zwischenablage als Temp-Datei ablegen (`<temp>/ai-cockpit-bilder/`, älter als 1 Tag wird gelöscht); `TerminalView` fängt das `paste`-Ereignis vor xterm ab und fügt den Pfad ein. Außerdem Aufgabenbilder: `save_task_image` legt dauerhaft in `<Datenordner>/task-images/` ab, `task_image_data` liefert die Vorschau (nur aus diesem Ordner), `cleanup_task_images` löscht Bilder, die keine Beschreibung mehr als `[Bild: …]` enthält (aufgerufen von `tasks.rs` bei Anlegen/Ändern/Löschen) |
| `src-tauri/src/drives.rs` | Externe Laufwerke: Erkennung am Pfad (`volume_of`), `usable_folders` (Fehler bei getrenntem Arbeitsverzeichnis, weitere Ordner werden weggelassen), Befehl `drive_status`, Wächter alle 3 s (nur Einhängepunkte) → `drives-changed`, setzt wartende Sitzungen fort |
| `src-tauri/src/processes.rs` / `src/SessionProcesses.tsx` | Hintergrundprozesse einer Sitzung (Dev-Server mit Port, Browser): Befehle `session_processes(ids)` und `stop_session_process(sessionId, pid)` / Abfrage alle 5 s, Marken auf der Karte, Zeile „Läuft nebenher“ in der Aufgabe |
| `src-tauri/src/chat.rs`, `src-tauri/src/editor.rs`, `src/ChatView.tsx`, `src/ChatParts.tsx`, `src/SessionView.tsx`, `src/Markdown.tsx`, `src/copy.ts` | Chatfenster: Gespräch aus Claudes JSONL lesen (`session_chat`), senden (`chat_send`), Rückfragen beantworten (`chat_answer`); Umschalter Chat/Terminal; Markieren = kopieren |
| `src/StartOptions.tsx` | Auswahl Modell/Modus beim Start (Sitzung, Aufgabe) |
| `src-tauri/src/browser.rs` | Cockpit-Browser: Fenster `browser-<sitzung>` je Sitzung mit externer Adresse und eigenem Profil (`profile_identifier` = erste 16 Byte von SHA-256 über die Sitzungs-Id). Befehle `open_session_browser(sessionId, sessionTitle, url)`, `session_browsers()`, `forget_session_browser(sessionId)`; Ereignis `browsers-changed` |
| `src-tauri/src/reminders.rs` | Archiv-Befehle und Wächter-Thread (Wiedervorlagen, Prüfaufträge) |
| `src-tauri/src/tasks.rs` | Kanban-Aufgaben, Worktree anlegen, Sitzung mit Aufgabe als Startnachricht, Verwerfen (kein Zusammenführen mehr) |
| `src-tauri/src/workflow.rs` | Abschluss-Workflow eines Projekts erkennen (`check_workflow`): Vorgabedateien lesen, Commit/Zusammenführen/Push per Stichwort prüfen |
| `src-tauri/src/platform.rs` | Unterschiede macOS/Windows: Shell bzw. `claude`-Programm, Persönlicher Ordner, Hook-Befehl, `--hook`-Modus |
| `src-tauri/src/indicators.rs` | Menüleisten-Symbol mit Zählern und Sitzungsmenü, Dock-Zahl |
| `src-tauri/src/update.rs` / `source_hash.rs` | Aktualisieren aus dem Quellcode / Fingerabdruck (auch von `build.rs` genutzt) |
| `src-tauri/src/remote.rs` | Fernsteuerung vom Smartphone: Schlüssel, Koppeln (QR-Code als SVG), Abholen beim Relay (Long-Polling per `curl`), Prüfen/Entschlüsseln/Ausführen der Aufträge, verschlüsselter Status je Gerät (siehe „Fernsteuerung“) |
| `src-tauri/src/whatsnew.rs` / `src/whatsnew.ts` / `src/WhatsNewDialog.tsx` | Popup „Neu in Version X“: Befehle `whats_new` (laufende Version + ab welcher Version zu zeigen ist) und `whats_new_seen` / Inhalte je Version mit Screenshots aus `src/assets/whatsnew/` / Anzeige im Hauptfenster (`App.tsx`) |
| `src-tauri/src/projectfacts.rs` / `src/ProjectfactsSettings.tsx` / `src/TicketPicker.tsx` | projectfacts-Tickets als Vorlage für Aufgaben (siehe „projectfacts“): Befehle `pf_state`, `pf_configure`, `pf_forget`, `pf_my_tickets(query, force)`, `pf_ticket(id)` / Abschnitt in den Einstellungen / Auswahl als eigenes Fenster aus dem Formular „+ Aufgabe“ (`NewTask` in `KanbanBoard.tsx`) |
| `src-tauri/src/usage.rs` | Nutzung des Claude-Abos: Anmeldedaten von Claude Code lesen, `api/oauth/usage` per `curl` abfragen, 60 s Zwischenspeicher |
| `src-tauri/build.rs` | Bettet Quellordner, Fingerabdruck und Bauzeit ein |
| `src/App.tsx` | Hauptlayout: Übersicht, Projektansicht (Liste/Kanban), Terminalbereich, Archiv |
| `src/Sidebar.tsx` | Projektbaum mit Drag & Drop, Rechtsklick-Menü (Umbenennen, Farbe → `ColorPopover`, Eine Ebene höher, Verschieben nach, Löschen) und Statusanzeigen. Verschieben läuft nur im Frontend über `onMove` (setzt `parentId`, speichert per `persist`), kein neuer Rust-Befehl. Ablegeziel: Ordner → hinein, Projekt → dessen Ordner, freie Fläche/Leiste „oberste Ebene“/„Übersicht“ → oberste Ebene (`parentId: null`). Zielprüfung in `canMoveTo` (nicht in sich selbst/eigene Unterordner/bisherigen Ort). Zeilen stoppen das Ereignis (`stopPropagation`), damit der Baum darunter nicht zusätzlich „oberste Ebene“ auslöst |
| `src/KanbanBoard.tsx` | Kanban-Ansicht eines Projekts oder aller Projekte (`project = null`, mit Projektzuordnung je Karte) mit Chat-Bereich; zeigt auch Sitzungen ohne Aufgabe als Karten (Spalte aus dem Status, `sessionColumn`); Darstellung Säulen/Balken (`KanbanLayout`, localStorage `ai-cockpit.kanbanLayout`, Umschalter in `App.tsx`, CSS-Klasse `kanban-rows`) |
| `src/TaskImages.tsx` | Bilder in Aufgaben: ⌘V in Titel/Details → `save_task_image`, Markierung `[Bild: …]`, Vorschau über `task_image_data` |
| `src/pins.tsx` | Anheften von Aufgaben/Sitzungen: `usePins` (sofortige Anzeige), `PinButton`, `PinMark`, `PinDivider`, `splitPinned` |
| `src/OfficeView.tsx` | Büro-Ansicht (`views["__overview__"] = "office"`): Trakte aus dem Projektbaum, `layoutRooms` verteilt Büros auf beide Seiten des Flurs und beginnt bei zu wenig Breite einen neuen Abschnitt. Gezeichnet als SVG in Schrägprojektion (`px`/`py`), bedient über HTML-Knöpfe darüber. Keine eigenen Daten, kein Kern-Befehl. Eine geöffnete Sitzung nutzt den normalen Terminalbereich (`.office-mode.with-session`). Filter „Leere Büros“: `localStorage` `ai-cockpit.officeEmptyRooms` |
| `src/search.tsx` | Suche in Liste und Kanban: `searchTerms`/`matchesTerms` (Wörter, alle müssen vorkommen; klein, ohne Akzente), `projectHits`, `SearchBox` (Esc leert), `ProjectHits`. Zustand `search` in `App.tsx` (nur im Speicher, gilt für alle Ansichten); `KanbanBoard` bekommt ihn als `query` und filtert nur die Spalten (geöffnete Karte bleibt). ⌘F/Strg+F fokussiert das sichtbare Feld (`searchRef` hängt nur am sichtbaren Feld, weil die Liste im Kanban ausgeblendet im DOM bleibt) |
| `src/ArchiveDialog.tsx` / `src/ArchivePanel.tsx` | Archivieren/Wiedervorlage bearbeiten; Anzeige „Meldet sich“ und Archiv |
| `src/ProjectWizard.tsx` | Assistent „Neues Projekt“ |
| `src/SettingsDialog.tsx` | Einstellungen (Zahnrad / ⌘,) |
| `src-tauri/src/peers.rs`, `src/peers.ts`, `src/PeerView.tsx`, `src/PeerSettings.tsx` | Andere Rechner steuern: dieses Cockpit als Gerät an einem anderen (siehe „Andere Rechner“) |
| `src/RemoteSettings.tsx` | Abschnitt „Smartphone“ in den Einstellungen: Ein/Aus, Tarif, Koppeln, Geräte (Relay fest) |
| *(privat)* | Relay-Server und Web-App fürs Handy: privates Repo `ai-cockpit-relay`; Schnittstelle `mobile/PROTOKOLL.md` |
| `src/Icons.tsx` | Alle Symbole der Oberfläche als SVG-Strichsymbole (`<Icon name=… />`, Formen nach Lucide, ISC). Neues Symbol dort ergänzen, keine Emojis im UI |
| `src-tauri/src/logo.rs` / `src/ProjectIcon.tsx` | Projektlogo: Suche in den Ordnern bzw. eigenes Bild, Befehl `project_logo` liefert eine Data-URL (max. 512 KB, nur Bildendungen, im Hintergrund-Thread; freie Suche bis Tiefe 3 und höchstens 3000 Einträge, ohne Symlink-Ordner) / Anzeige mit Zwischenspeicher, sonst Monogramm |
| `src/colors.ts` / `src/ColorPicker.tsx` | Farbmarkierung: feste Palette (unabhängig vom Farbschema), Vererbung vom Ordner (`effectiveColor`) / Farbfelder und Rechtsklick-Auswahl |
| `src/TerminalView.tsx` | xterm.js-Ansicht einer Sitzung |
| `src/theme.ts` / `src/themes.ts` | Einstellungen anwenden (CSS-Variablen, xterm-Farben) / Farbschemata |
| `src/UsagePanel.tsx` | Anzeige „Claude-Nutzung“ unten in der Seitenleiste (alle 5 min und bei Fensterfokus) |
| `src/notify.ts` | Mac-Mitteilungen bei Rückfrage / fertig |
| `src/update.ts` / `src/UpdateDialog.tsx` | Update-Prüfung (Start, alle 10 min, Fensterfokus) / Dialog mit Bau- bzw. Downloadausgabe |
| `src/platform.ts` | Mac oder nicht: Befehlstaste (⌘/Strg), Bezeichnungen |
| `src/api.ts` | Typen und Aufrufe des Rust-Kerns, Hilfsfunktionen |
| `scripts/release.sh` | Release bauen (Universal-App als ZIP + `latest.txt`), optional hochladen |
| `website/` | Landingpage, Stile und Installationsskript für die Download-Seite (Einbau: `website/README.md`) |

## Datenablage

Alles liegt im App-Datenordner `~/Library/Application Support/de.neufeld.aicockpit/`
(Windows: `%APPDATA%\de.neufeld.aicockpit\`)
(Dev-Version: `de.neufeld.aicockpit.dev`). JSON-Dateien werden **atomar** geschrieben (erst `*.json.tmp`, dann
umbenennen), damit bei einem Absturz nie eine halbe Datei entsteht.

| Datei | Inhalt |
|---|---|
| `projects.json` | Projektbaum (je Knoten optional `color`, Schlüssel aus `src/colors.ts`; bei Projekten optional `logo`, Pfad zu einem selbst gewählten Bild) |
| `settings.json` | Einstellungen der Oberfläche (Farbschema, Erscheinungsbild, Mitteilungen). Der Kern speichert nur und verteilt. |
| `sessions.json` | Offene Sitzungen für das Fortsetzen nach einem Neustart (inkl. Claude-Gesprächs-ID, eigene Ordner) |
| `archive.json` | Archivierte Sitzungen mit Notiz, Wiedervorlage, Prüfauftrag und letztem Prüfergebnis |
| `cleanup.json` | Letztes automatisches Aufräumen: Zeitpunkt, freigegebene Bytes, Summe |
| `tasks.json` | Kanban-Aufgaben aller Projekte (inkl. Worktree, Branch, Sitzung) |
| `peers.json` | Andere Rechner, die von hier gesteuert werden: Postfach, deren öffentlicher und je Rechner ein **eigener privater Schlüssel** (0600) |
| `remote.json` | Fernsteuerung: an/aus, **privater Schlüssel** und Postfach-Token des Cockpits, gekoppelte Geräte (öffentliche Schlüssel), offene Kopplung, schon ausgeführte Auftrags-Kennungen. Nur für den eigenen Benutzer lesbar (0600) |
| `last-version.txt` | Zuletzt gestartete Version (für das Popup „Neu in Version X“, `whatsnew.rs`) |
| `projectfacts.json` | projectfacts-Zugang: Adresse, Gerätebenutzer, **Gerätepasswort**, Id und Name des zugehörigen Benutzers. Nur für den eigenen Benutzer lesbar (0600). Das Passwort geht nie an die Oberfläche |
| `claude-hooks.json` | Hook-Konfiguration, die Claude per `--settings` bekommt (bei jedem Start neu geschrieben); enthält auch `enableAllProjectMcpServers: true`, damit die MCP-Server aus `.mcp.json` in Worktrees nicht jedes Mal neu freigegeben werden müssen |
| `whisper/ggml-*.bin` | Sprachmodelle der Spracheingabe (bei Bedarf geladen, `.part` = unvollständiger Download) |
| `events/<sitzung>.jsonl` | Hook-Ereignisse einer laufenden Sitzung (wird beim Entfernen der Sitzung gelöscht) |

Nur Bequemlichkeiten liegen im `localStorage` der Oberfläche: eine Kopie der Einstellungen (gegen Aufblitzen beim
Start) und die gewählte Ansicht (Liste/Kanban) je Projekt (Gesamtübersicht unter dem Schlüssel `__overview__`) sowie das
zuletzt gewählte Projekt beim Anlegen einer Aufgabe in der Gesamtübersicht und die zuletzt gewählte Sitzung je Projekt
(`ai-cockpit.lastSession`, genutzt von `selectNode` in `App.tsx` beim Klick auf ein Projekt).

## Sitzungen und Status

- Jede Sitzung ist ein **PTY** (Pseudo-Terminal, `portable-pty`) mit einer Login-Shell. Claude wird über
  `$SHELL -l -i -c 'exec claude "$@"'` gestartet, damit `PATH` wie im normalen Terminal gesetzt ist.
  **Windows** (`platform.rs`, `session_command`): keine Login-Shell. Claude wird direkt gestartet (`claude_program`:
  PATH mit PATHEXT, sonst `%USERPROFILE%\.local\bin\claude.exe` oder `%APPDATA%\npm\claude.cmd`), Terminals mit
  `pwsh`/`powershell.exe -NoLogo`. **Nie über `cmd.exe`:** Ist `claude` die `claude.cmd` von npm, liest
  `claude_launch`/`resolve_cmd_shim` das Ziel daraus (`node …\cli.js` bzw. eine `.exe`) und startet es direkt.
  Grund: Windows reicht `.cmd`-Dateien an `cmd.exe /c` weiter; bei Leerzeichen im Pfad (`C:\Program Files\…`) und
  weiteren Argumenten in Anführungszeichen (Startnachricht) entfernt `cmd` die äußeren Anführungszeichen →
  „Der Befehl "C:\Program" ist entweder falsch geschrieben …“; zudem wirken `&`/`%` aus der Nachricht als Befehle.
  Gilt für Sitzungen und `ask_claude`. `processes.rs` erkennt Claude daher auch als `node …@anthropic-ai/claude-code/…`.
  Das PTY ist dort ConPTY (über `portable-pty`). Hintergrundprogramme (`git`,
  `claude -p`) starten mit `CREATE_NO_WINDOW`, damit kein Konsolenfenster aufblitzt.
- Claude bekommt `--settings claude-hooks.json`, `--name <Titel>`, `--session-id <neue ID>` bzw. `--resume <ID>`
  und `--add-dir` für weitere Ordner. Kanban-Aufgaben bekommen zusätzlich die Aufgabe als erste Nachricht (nach `--`).
- **Status aus Hooks:** Jeder Hook hängt sein JSON an `$AI_COCKPIT_EVENTS` an (ohne die Variable tut er nichts, also
  auch nicht außerhalb des Cockpits). Auf macOS/Linux ist der Hook ein Shell-Einzeiler; auf Windows ruft er die App
  selbst auf (`"C:/…/ai-cockpit.exe" --hook`). `main.rs` prüft das als Erstes (`run_hook_if_requested`), hängt stdin an
  die Datei an und beendet sich ohne Fenster. Grund: Claude Code führt Hooks auf Windows je nach Einrichtung in Git
  Bash oder cmd aus; der Aufruf mit Pfad in Anführungszeichen und `/` funktioniert in beiden. Ein Thread pro Sitzung liest die Datei alle 400 ms (`status_for_event`):

  | Hook | Status |
  |---|---|
  | `SessionStart`, `Stop` | fertig (`waiting`) |
  | `UserPromptSubmit`, `PostToolUse`, `PreToolUse` (sonstige Werkzeuge) | arbeitet (`working`) |
  | `PreToolUse` mit `AskUserQuestion` / `ExitPlanMode` | Rückfrage (`needs_input`) |
  | `Notification` mit `permission_prompt` / `elicitation_dialog` | Rückfrage |
  | `Notification` mit `idle_prompt` (60-s-Erinnerung) | keine Änderung |
  | `SessionEnd` | beendet |

  Bei `PreToolUse` mit `AskUserQuestion` übernimmt der Kern `tool_input.questions` (Frage, Stichwort, `multiSelect`,
  Optionen) in `SessionInfo.questions` (`questions_for_event`). Jedes Ereignis, das nicht selbst Rückfrage ist
  (Antwort `PostToolUse`, neue Eingabe, `Stop`, Ende), leert die Liste. Die Kanban-Karte und der Chat-Bereich zeigen sie an.
  Ereignisse mit `session_id` aktualisieren die gemerkte Claude-Gesprächs-ID (wichtig nach `/clear`).
- **Terminals** (`agent: "shell"`) bekommen keine Hooks und bleiben auf `starting`; die Oberfläche zeigt sie als
  „Terminal“ (`statusLabel`) und zählt sie nicht als „arbeitet“.
- **Temporäres Terminal** (`start_temp_terminal`): Shell mit `temporary: true`, Ordner = Ordner der übergebenen
  Sitzung (z. B. Worktree), sonst des Projekts. `list()` und `save()` lassen temporäre Sitzungen aus, daher erscheinen
  sie weder in Übersicht/Menüleiste noch in `sessions.json`. Die Oberfläche hält die ID selbst (`App.tsx`, `temp`)
  und schließt den Bereich bei `session-status` = `exited`. `keep_session` macht daraus eine normale Sitzung.
  Im Kanban öffnet `TerminalPopup.tsx` denselben Befehl als Popup: Mount startet die Shell, Unmount
  (✕/Klick daneben/`exited`) ruft `close_session`; eine Antwort, die erst nach dem Schließen kommt, wird sofort beendet.
- **Umbenennen** (`rename_session` → `Sessions::rename`): bereinigt den Namen (`clean_title`: Steuerzeichen zu
  Leerzeichen, höchstens `MAX_TITLE_CHARS` = 120 Zeichen, leer = Fehler), setzt `title`, speichert `sessions.json`, sendet
  `sessions-changed` und frischt die Menüleiste auf; ein offenes Sitzungsfenster (`session-<id[..8]>`) bekommt den
  Titel per `set_title`. Claude erfährt den Namen erst beim nächsten Start/Fortsetzen (`--name`). Oberfläche:
  `src/SessionTitle.tsx` (Eingabefeld statt Titel), eingebunden in `App.tsx` (`titleOf`, Zustand `renaming`).
- **Vertrauensfrage beim Start:** Claude fragt bei unbekannten Ordnern (Startordner und `--add-dir`), ob man ihnen
  vertraut, und führt erst danach Hooks aus. Solange eine Claude-Sitzung `starting` ist, prüft der Lese-Thread die
  letzten `TRUST_SCAN_BYTES` der Ausgabe (`shows_trust_prompt`: Steuersequenzen werden zu Leerraum, dann Suche nach
  `TRUST_PHRASES`) und setzt `needs_input`. Nach der Antwort kommt `SessionStart` und der Status folgt wieder den Hooks.
  Die Frage zu `--add-dir`-Ordnern (gilt bei Claude nur je Sitzung) beantwortet der Lese-Thread selbst: Er sammelt
  die Ausgabe seit seinem letzten Schritt (`since_step`, höchstens `TRUST_SCAN_BYTES`), `add_dir_step` entscheidet
  „↓“ (Überschrift „Adding a new directory“ oder Hinweis „To add it, press ↓“ sichtbar) bzw. Enter (Auswahl steht auf
  „❯ Yes, add it“). Die Tasten schreibt ein kurzer Faden nach 800 ms bzw. 250 ms (Claude verwirft zu frühe Eingaben).
  Höchstens 4 Schritte je Zusatzordner; danach, und für die Frage zum Startordner, gilt wieder `needs_input`.
- **Speicher:** Verlauf im Kern höchstens `SCROLLBACK_BYTES` (4 MB), in der Ansicht xterm `scrollback` 5.000 Zeilen.
- **„Zuletzt angefasst“** (`lastActivity`) ändert sich bei jedem Statuswechsel und jeder Eingabe, nicht beim bloßen
  Hochfahren (Start → wartet) und nicht bei automatischen Meldungen des Terminals (Fokus, Maus; `is_terminal_report`). Daraus entsteht der
  Archivier-Vorschlag nach einem Tag; `snoozedUntil` stellt ihn zurück. Beides übersteht Neustarts.
- **Neustart:** Beim Beenden speichert `kill_all` die offenen Sitzungen in `sessions.json`, beim Start setzt
  `resume_saved_sessions` sie fort (Claude mit `--resume`, sofern das Gespräch gespeichert ist).

## Externe Laufwerke

Nichts wird gespeichert: Ob ein Projekt extern ist, folgt aus seinen Ordnern (`drives.rs`). Mac: `/Volumes/<Name>`,
außer dem Startvolume (Verweis auf `/`); Windows: Laufwerksbuchstabe ≠ `%SystemDrive%` oder UNC-Pfad; Linux:
`/media`, `/run/media`, `/mnt`. „Getrennt“ heißt: der Einhängepunkt fehlt. Maßgeblich ist das Arbeitsverzeichnis
(erster Ordner); fehlen nur weitere Ordner, startet die Sitzung ohne sie (`usable_folders`).

- **Fortsetzen nach Neustart:** `resume_saved_sessions` stellt Sitzungen mit getrenntem Laufwerk zurück
  (`Sessions::park`). Sie bleiben in `sessions.json` (`save` schreibt sie mit) und gehen nicht verloren. Kommt ein
  Laufwerk wieder, ruft der Wächter `resume_parked_sessions` auf – bei jeder Änderung des Laufwerksstands, auch in
  seiner ersten Runde (falls das Laufwerk zwischen App-Start und Wächter angeschlossen wurde); noch nicht erreichbare
  werden erneut zurückgestellt.
- **Windows-Pfade** mit `\\?\`-Präfix (z. B. aus `canonicalize`) werden vor der Erkennung normalisiert.
- **Starten:** `start_session`, `start_temp_terminal`, `start_task`, `restore_archive` melden „Das Laufwerk … ist
  nicht verbunden“. Prüfaufträge (`run_check`) werden still übersprungen und eine Minute später erneut versucht.
- **Oberfläche:** `drive_status` liefert nur Projekte mit externen Ordnern (`external`, `offline`, `volumes`,
  `missing`, `waitingSessions`). `Sidebar` blendet getrennte Projekte aus (Einstellung `hideOffline`, Standard an;
  das ausgewählte bleibt sichtbar), ebenso Ordner, die nur noch ausgeblendete Einträge enthalten.
- **Logos:** Ändert sich die Menge fehlender Laufwerke, ruft `App.tsx` `refreshProjectLogos()` auf, damit Logos
  von wieder angeschlossenen Laufwerken erscheinen (bei getrenntem Laufwerk zeigt `ProjectIcon` das Monogramm).
- Laufende Sitzungen werden beim Abziehen nicht beendet.

## Archiv und Wiedervorlage

- **Archivieren** speichert den Eintrag (Titel, Projekt, Claude-ID, eigene Ordner, Plan) und beendet die Sitzung.
  **Fortsetzen** startet sie mit derselben ID und `--resume` neu.
- **Wächter** (`reminders::start_watcher`): Thread, startet 20 s nach App-Start, dann jede Minute:
  1. Wiedervorlagen mit `remindAt <= jetzt` → `due`, Mitteilung.
  2. Prüfaufträge, deren Intervall abgelaufen ist (`check_due`) → nacheinander ausführen.
- **Claude im Hintergrund** (`archive::ask_claude`):
  `claude -p --resume <ID> --fork-session --no-session-persistence --output-format json --disallowedTools Edit Write NotebookEdit -- <Frage>`.
  `--fork-session` arbeitet auf einer Kopie, `--no-session-persistence` speichert die Kopie nicht. Zeitlimit 10 min
  für Prüfungen, 3 min für Vorschläge.
- **Antwortformat:** Die Prompts verlangen eine JSON-Zeile. Prüfung: `{"neu": bool, "zusammenfassung": "…"}`,
  Vorschlag: `{"notiz": "…", "tage": n|null, "pruefung": "…"|null}`. `extract_json` holt das letzte JSON-Objekt aus
  dem Antworttext. Nur `"neu": true` setzt die Meldung.

## Kanban und Worktrees

- **Start** (`tasks::start_task`): Ist das Arbeitsverzeichnis Teil eines Git-Repos (`git rev-parse --show-toplevel`),
  entsteht `git worktree add -b ai-cockpit/<slug>-<id6> <repo>/.worktrees/<slug>-<id6>`. `/.worktrees/` wird in
  `.git/info/exclude` eingetragen (lokal, ohne Änderung an `.gitignore`). Hat das Repo noch keinen Commit, legt
  `create_worktree` ihn automatisch an (`git add -A`, `git commit -m "Erster Stand"`; ohne eingerichtete Git-Identität
  mit `AI-Cockpit <ai-cockpit@localhost>`), erst nach dem Eintrag in `info/exclude`. Lag das Arbeitsverzeichnis in einem
  Unterordner des Repos, startet die Sitzung im selben Unterordner des Worktrees (Pfade werden vorher aufgelöst, weil
  macOS z. B. `/var` auf `/private/var` umleitet). Ohne Git läuft die Aufgabe im Projektordner.
  **Windows:** Alle Git-Aufrufe laufen mit `-c core.longpaths=true` (`git_cmd()`), und vor dem Anlegen wird
  `core.longpaths=true` in die Repo-Konfiguration geschrieben (gilt für alle Worktrees, also auch für Claudes eigene
  Git-Befehle). Sonst scheitert der Checkout tief verschachtelter Dateien an der 260-Zeichen-Grenze („Filename too long“).
  Schlägt `worktree add` fehl, werden halb angelegter Worktree und (selbst angelegter) Branch wieder entfernt.
  Reste eines früheren Versuchs stören nicht: Vor dem Anlegen `git worktree prune`, ein vorhandener Ordner
  `.worktrees/<name>` wird entfernt, und ein schon vorhandener Branch `ai-cockpit/<name>` wird weiterverwendet
  (`git worktree add <pfad> <branch>` statt `-b`), sodass Commits darauf erhalten bleiben.
- **Nicht auf dem Haupt-Thread:** Alle Kanban-Befehle mit Git-Aufrufen sind `async` und laufen über `off_main`
  (`tauri::async_runtime::spawn_blocking`). Synchrone Tauri-Befehle laufen sonst auf dem Haupt-Thread und frieren
  das Fenster ein, solange Git arbeitet (Windows: „Keine Rückmeldung“). `TASK_OPS` (Mutex) serialisiert Starten
  und Löschen; `start` selbst nimmt es nicht (kein Deadlock). Auch `create_task`, `update_task`, `set_task_state`
  und `close_session` laufen im Hintergrund (Dateischreiben bzw. Schließen der ConPTY kann unter Windows dauern).
  `list_tasks` prüft `has_changes` (zwei Git-Aufrufe je Aufgabe mit Worktree) parallel in bis zu 8 Threads.
- **Rückmeldung im Board:** `KanbanBoard.run` markiert die Karte sofort als beschäftigt (Kreisel, Buttons gesperrt,
  `kanban-card.busy`) und stellt sie vorläufig in die Zielspalte (`moved`; neu angelegte Aufgaben über `created`).
  Die Zielspalte gilt, bis die echten Daten die Karte dort zeigen (`accept`: zulässige Spalten je Karte, z. B. beim
  Start „In Arbeit“ oder „Rückfrage“), nicht schon bis zur nächsten Liste – Aufgaben- und Sitzungsliste kommen
  getrennt. Der Kreisel endet, wenn die Aktion fertig, die betroffene Liste da und jede Karte angekommen ist
  (spätestens 15 s danach). Während des Starts wird die neue Sitzung (Titel `☰ <Aufgabe>`) nicht zusätzlich als
  „Sitzung ohne Aufgabe“ gezeigt. `App.tsx` übernimmt bei `tasks-changed` und `sessions-changed` nur die Antwort
  der jüngsten `list_tasks`- bzw. `list_sessions`-Anfrage, damit Karten nicht zurückspringen.
- Die Sitzung merkt sich ihre **eigenen Ordner**, so bleibt sie auch nach Neustart oder Archivierung im Worktree.
- **Letzte Aktion** (`lastActivity` in `tasks.json`): gesetzt beim Anlegen, Bearbeiten, Starten und Statuswechsel der
  Aufgabe; endet oder schließt ihre Sitzung, übernimmt `tasks::session_ended` deren `lastActivity`. Die Oberfläche
  zeigt den späteren Wert von Aufgabe und Sitzung (`lastAction` in `api.ts`). Fehlt das Feld (ältere Daten), gilt beim
  Laden die Änderungszeit der Gesprächsdatei, sonst `createdAt`. Anheften und Archivieren zählen nicht.
- **Anheften** (`pinned` in `tasks.json` bzw. `SessionInfo`/`SavedSession` in `sessions.json`, fehlt in alten Daten
  = `false`): `set_task_pinned(id, pinned)` (sendet `tasks-changed`) und `set_session_pinned(id, pinned)`
  (`Sessions::set_pinned`, sendet `session-status`). Die Sitzung einer Aufgabe folgt der Aufgabe: Die Oberfläche
  liest und setzt dann `Task.pinned` (`src/pins.tsx`, `sessionPinKey`), nicht das Feld der Sitzung. `usePins` zeigt
  den neuen Wert sofort und verwirft ihn, sobald die Daten ihn bestätigen. Angeheftete stehen je Kanban-Spalte bzw.
  in der Liste (`sessionRows` in `App.tsx`) oben, danach `PinDivider`; die Reihenfolge innerhalb der Gruppen bleibt.
- **Archiv** (`archived` in `tasks.json`, fehlt in alten Daten = `false`): nur für erledigte Aufgaben.
  `set_tasks_archived(ids, archived)` setzt es für mehrere auf einmal und überspringt nicht erledigte;
  `set_task_state` mit anderem Zustand als `done` und `start` heben es auf. Die Oberfläche blendet archivierte
  Aufgaben aus (`KanbanBoard`: `visibleTasks`), außer der Filter „Archiv“ ist an (`showArchived`, `localStorage`
  `ai-cockpit.kanbanShowArchived`). Für die Zuordnung der Sitzungen zählen sie weiter, sonst erschiene ihre Sitzung
  als Karte „ohne Aufgabe“. Beim Archivieren beendet die Oberfläche noch laufende Sitzungen (nach Rückfrage), damit
  nichts unsichtbar weiterläuft. `remote.rs` schickt archivierte Aufgaben nicht ans Handy.
- **Automatisch erledigt** (`autoDone` in `tasks.json`, fehlt in alten Daten = `false`): `task_prompt` verlangt als
  letzte Zeile der Antwort `AUFGABE ERLEDIGT` (`DONE_LINE`), sobald alles fertig ist. Der Hook `Stop` liefert die
  letzte Antwort (`last_assistant_message`); `signal_for_event` prüft nur deren letzte nicht leere Zeile
  (`reports_done`). `sessions.rs` ruft vor dem Statuswechsel `session_signal` auf: gestartet → `done` mit `autoDone`.
  `UserPromptSubmit` öffnet eine so erledigte Aufgabe wieder (auch aus dem Archiv); von Hand erledigte bleiben
  erledigt. Ohne Schlusszeile bleibt es bei „Prüfen“.
- **Spalte** einer Karte ergibt sich in der Oberfläche aus `task.state` und dem Status der Sitzung (`columnOf`).
- **`hasChanges`** (nur beim Auflisten berechnet, `list_tasks` → `has_changes`): neue Commits auf dem Branch gegenüber
  `HEAD` des Haupt-Repos (`git rev-list --count HEAD..<branch>`) oder offene Änderungen im Worktree. Ohne Änderungen
  zeigt die Karte „keine offenen Änderungen“; die Löschen-Rückfrage warnt nur bei Änderungen vor Datenverlust.
- **Abschluss:** macht das Cockpit nicht (mehr). Das frühere „Abschließen“/„Nur zusammenführen“ (`finish_task`,
  `merge_task`, `resolve_conflicts`, `on_session_status`, `push`) wurde am 03.12.2026 ausgebaut: Jedes Projekt
  regelt Commit, Zusammenführen und Push in seinen Vorgaben für Claude. `task_prompt` nennt dafür Branch,
  Ausgangs-Branch und Pfad des Haupt-Repos und bittet, den Worktree nicht selbst zu entfernen. Das Feld `merged`
  bleibt nur zur Anzeige älterer Aufgaben; alte Felder (`finish`, `finishMode`, `finishError`, `conflicts`) in
  `tasks.json` ignoriert serde beim Laden.
- **Workflow-Prüfung** (`workflow.rs`, Befehl `check_workflow(projectId)`, im Hintergrund per `spawn_blocking`):
  Ohne Git → `complete`. Sonst sammelt `instruction_files` die Vorgabedateien wie Claude Code: `CLAUDE.md` im
  globalen Ordner (`CLAUDE_CONFIG_DIR` bzw. `~/.claude`), `CLAUDE.md`/`CLAUDE.local.md`/`.claude/CLAUDE.md`/`AGENTS.md`
  in jedem Projektordner und Repo-Hauptordner samt allen übergeordneten Ordnern, `.claude/commands/*.md` und
  `.claude/skills/*/SKILL.md` des Projekts, dazu `@pfad.md`-Einbindungen (bis drei Ebenen). `analyze` prüft je Schritt
  (`commit`, `merge` inkl. „zusammenführen“/„Pull Request“, `push`; wortweise per `mentions`, damit „Commitment“ nicht
  zählt) je Absatz bzw. Listenpunkt (`units`: umbrochene Sätze bleiben zusammen, Tabellenzeilen werden übersprungen):
  Treffer ohne Einschränkung → `found`; nur Treffer mit Einschränkung (Wörter wie „nicht“, „nie“, „never“, „not“; Wendungen wie „nur auf“, „only when“)
  → `restricted` mit Zeile und Datei; sonst `missing`. Dateien über 512 KB werden übersprungen.
  Die Oberfläche (`workflowOk` in `KanbanBoard.tsx`) ruft das vor dem **ersten** Start einer Aufgabe (`state = open`)
  auf und zeigt bei `!complete` einen `ask`-Dialog (`workflowHint`: fehlende/eingeschränkte Schritte, Vorschlag für
  `<repo>/CLAUDE.md`). „Trotzdem starten“ merkt sich das Projekt bis zum Neustart der App (Modul-`Set`); Fehler der
  Prüfung blockieren den Start nicht.
- **Löschen** (`delete_task`): Sitzung beenden, `git worktree remove --force`, `git branch -D`. Vorher beendet die
  Oberfläche noch laufende Hintergrundprozesse der Aufgabe (siehe unten).
- **Hintergrundprozesse** (`processes.rs`, macOS und Windows): Zuordnung über die Umgebungsvariable `AI_COCKPIT_SESSION`,
  die jeder aus der Sitzung gestartete Prozess erbt – auch solche mit Elternprozess 1 (Hintergrund-Shells von Claude,
  `cmd &`), die man über den Prozessbaum nicht mehr fände. Ablauf je Abfrage: `ps -axww -o pid,ppid,pgid,comm`,
  `ps -axww -o pid,args` und `ps -axwwE -o pid,args` (mit Umgebung; nur der Teil **nach** den Argumenten zählt, damit
  ein `grep AI_COCKPIT_SESSION=…` nicht trifft), dann `lsof -nP -iTCP -sTCP:LISTEN -a -p <pids> -F pn` für die Ports.
  Sichtbar sind Prozesse mit LISTEN-Port (`server`) und Browser-Hauptprozesse (`browser`, Liste `BROWSERS`); Prozesse
  unter einem Browser (Helper, crashpad), die Sitzung selbst und `claude` fallen weg. Anzeigename: Programm, bei
  Interpretern (`node`, `dotnet`, `python` …) plus Skript. Zusammen etwa 0,1–0,4 s, deshalb `spawn_blocking`.
  **Beenden** prüft die Zugehörigkeit neu und schickt `SIGTERM` an die ganze Prozessgruppe, wenn alle ihre Mitglieder
  zur Sitzung gehören oder keine lesbare Umgebung haben (zsh überschreibt sie) und weder Claude noch das Cockpit
  darin sind; sonst nur an den Prozess.
  **Windows:** Prozessliste samt Umgebung über die Bibliothek `sysinfo` (liest die Umgebung fremder Prozesse desselben
  Benutzers aus deren Speicher; nur Windows-Abhängigkeit), Programmnamen ohne `.exe` (`stem`). Ports aus
  `netstat -ano -p TCP` und `-p TCPv6`: lauschend = Gegenadresse mit Port 0, damit es in jeder Systemsprache klappt
  (`parse_netstat`). Beenden: `taskkill /T /F` auf den obersten Vorfahren, der noch zur Sitzung gehört (`tree_root`,
  nie Claude, die Sitzung selbst oder das Cockpit) – Windows kennt keine Prozessgruppen. Alle Aufrufe ohne Konsolenfenster.
- **Cockpit-Browser** (`browser.rs`): `WebviewWindowBuilder` mit `WebviewUrl::External`, nur `http`/`https`. Je Sitzung
  ein Fenster (Kennung `browser-<id>`, erneutes Öffnen navigiert und holt nach vorn). Das Startskript (`SHORTCUTS`,
  `initialization_script`) setzt Tastenkürzel und eine Navigationsleiste unten links (Shadow-DOM, nur oberster Rahmen,
  zurück/vor/neu laden/Adresse kopieren). Profil per
  `profile_identifier(sha256("ai-cockpit-browser:"+id)[..16])`: WKWebsiteDataStore unter macOS ≥ 14 (darunter fällt wry
  still auf das Standardprofil zurück), WebView2-Profil unter Windows. Das Profil bleibt nach dem Schließen erhalten
  und wird von `forget` gelöscht (`remove_profile`, nach 500 ms, wenn das Fenster weg ist) – aufgerufen von
  `delete_task` und vom Papierkorb in der Oberfläche. Offene Fenster stehen in einer Tabelle im Kern (Adresse nach
  `PageLoadEvent::Finished`, Seitentitel aus `on_document_title_changed`, entfernt bei `Destroyed`), jede Änderung sendet
  `browsers-changed`. Sicherheit: Die Fenster laden fremde Seiten und fallen bewusst nicht unter die Capability
  (`main`, `session-*`), haben also keinen Zugriff auf Kernbefehle. Ein kleines Init-Skript ergänzt ⌘R/⌘[/⌘].

## Aufräumen (Build-Ordner)

`cleanup.rs` löscht Build-Ordner, die niemand mehr braucht. Anlass: Jede Aufgabe hat eine eigene Arbeitskopie mit
eigenem `target` (2–34 GB), zusammen waren es rund 120 GB.

- **Erkennen** (`kind_of`): Name **und** Projektdatei daneben – `target` (Cargo.toml, pom.xml), `.angular` und
  ausgelagerter `angular-cache`, `build` (pubspec.yaml, build.gradle), `.next`, `.build` (Package.swift). Verweise
  (Symlinks) nie. In Git-Projekten zusätzlich nur, was ignoriert und nicht eingecheckt ist (`git_allows`). Bewusst nicht:
  `dist` (fertige Pakete), `bin`/`obj` (.NET, dort liegen manchmal lokale Datenbanken), `node_modules`.
- **Automatisch** (`start_watcher`, 2 min nach dem Start, dann stündlich; Einstellung `autoCleanup`, Standard an): nur
  `worktree` der Aufgaben aus `tasks.json`. Bedingung (`idle`): keine arbeitende/fragende Sitzung und kein offenes Terminal
  dort, kein Prozess aus dem Ordner (`lsof`), letzte Aktion **und** letzter Build älter als 1 h (Aufgabe erledigt) bzw.
  24 h. Fertige, nur wartende Sitzungen stören nicht, sonst würde kaum etwas frei. Direkt vor dem Löschen wird neu geprüft.
- **Auf Knopfdruck** (`cleanup_scan`, `cleanup_delete`): alle Projektordner bis 8 Ebenen tief, ohne
  Cloud-Ordner (`~/Library/CloudStorage`). Gesperrt, solange dort eine Sitzung arbeitet, ein Programm daraus läuft oder in
  den letzten 10 min gebaut wurde. Jeder Pfad wird vor dem Löschen erneut geprüft (`check_request`).
- **Sitzungen zuordnen** (`concerns`): Hauptordner und `.worktrees/<name>` gelten als getrennt.
- **Löschen** (`remove`): Inhalt erst in `.ai-cockpit-weg-<id>` im selben Ordner verschieben, dann löschen. Ein neuer Build
  findet so nie halbe Ergebnisse vor; unter Windows scheitert das Verschieben benutzter Dateien und alles kommt zurück.
  Reste nach einem Abbruch nimmt der nächste Lauf mit.

## Fenster-Fokus (macOS-Vollbild)

`lib.rs`, `on_window_event`: Bei `Focused(true)` und `Resized` wird die Web-Ansicht per `Webview::set_focus` wieder
First Responder des Fensters. Ohne das fehlten nach dem Wechsel ins Vollbild Schreibmarke und Hover-Effekte (WebKit
hält die Seite für inaktiv). Animationen/Hover zentral am Ende von `App.css` („Bewegung“), mit
`prefers-reduced-motion`.

## Chatfenster

`chat.rs` + `src/ChatView.tsx`: Claude-Sitzungen als Chat. Die Sitzung bleibt ein PTY wie bisher (Hooks, Status,
Fortsetzen, Handy); das Chatfenster ist nur eine zweite Ansicht.

- **Lesen:** `session_chat(id, rev)` liest Claudes Gesprächsdatei (`claude_transcript_path`, nach `/clear` die neue
  Gesprächs-ID). Zwischenspeicher je Sitzung: Lesestelle, angefangene Zeile, Einträge. Erstes Lesen nur die letzten
  3 MB (`FIRST_READ`, angeschnittene erste Zeile wird verworfen), danach nur Neues; wächst die Datei auf einmal um mehr
  als 16 MB oder schrumpft sie, wird neu begonnen. Zeilen über 24 MB (eingebettete Bilder) werden übersprungen.
  Höchstens 300 Einträge (`MAX_ITEMS`) à 12.000 Zeichen; Einträge geschlossener Sitzungen werden beim nächsten Aufruf
  verworfen. `rev` = gelesene Dateigröße, unverändert → `null` (die Oberfläche fragt alle 1,2 s und bei
  `session-status`).
- **Einträge** (`ChatItem`): `user` (eigene Texte; Zeilen mit `isMeta`, Sidechain-Einträge von Unteragenten und
  interne Einschübe, die mit `<` beginnen, entfallen), `assistant` (Text), `tool` (Name + Kurzfassung über
  `sessions::tool_detail`), `plan` (`ExitPlanMode`), `command` (`<command-name>`/`<local-command-stdout>`,
  `/compact`). Modell aus `message.model` der Antworten, Modus aus Zeilen `permission-mode`.
- **Schreiben:** `chat_send` → `Sessions::submit_text` (Bracketed Paste + 300 ms + Enter, Steuerzeichen entfernt, ein
  Sendevorgang zugleich; dieselbe Funktion nutzt das Handy). Abgelehnt bei beendeter Sitzung und offener Abfrage
  (`needs_input`), sonst landet der Text in der Abfrage. Während Claude arbeitet, stellt Claude Code die Nachricht
  selbst in die Warteschlange.
- **Rückfragen:** `chat_answer` = `remote::answer_question` (Ziffern je Option, wie vom Handy, mit Abgleich der
  Fragetexte). **Erlaubnisse:** `SessionInfo.pendingTool` kommt aus `PreToolUse` (Name + Kurzfassung), gelöscht bei
  `PostToolUse`/`Stop`/`UserPromptSubmit`/`SessionStart`/`SessionEnd`. „Erlauben“ sendet Enter (die erste Möglichkeit
  „Ja“ ist in Claude Code vorausgewählt), „Ablehnen“ Esc; alles andere im Terminal.
- **Ansicht:** `SessionView.tsx` (Umschalter Chat/Terminal, `localStorage` `aiCockpit.sessionView`, gilt überall). Das
  Terminal bleibt verbunden und wird nur ausgeblendet. Markdown ohne Bibliothek (`Markdown.tsx`, baut React-Elemente,
  kein HTML), Links öffnen im Standardbrowser.
- **Markieren = kopieren** (`copy.ts`): Chat per `mouseup` und `getSelection` (nicht in Eingabefeldern), Terminal per
  `term.getSelection()` beim Loslassen der Maus.
- **Kopieren per Klick:** Codeblöcke (`CodeBlock` in `Markdown.tsx`, Kopfzeile mit Sprache), `Code` im Text
  (`InlineCode`, nur ohne Markierung), Nachrichten, Bash-Befehle der Arbeitsschritte (nur ungekürzte – `tool_detail`
  macht eine Zeile daraus und kürzt auf 300 Zeichen mit „…“).
- **Eingabe** (`ChatView.tsx`, nur Oberfläche): ↑/↓-Verlauf aus den `user`-Einträgen plus eben Gesendetem (≤ 100);
  „/“-Vorschläge aus `SLASH` (nur Befehle ohne Auswahlmenü); Esc → `\x1b`, Umschalt+Tab → `\x1b[Z` an die PTY;
  Büroklammer → Dateidialog, fügt `@Pfad` ein; „@“ vor der Schreibmarke → `session_files` (nach 120 ms).
  `INTERACTIVE`-Befehle (`/rewind`, `/model` ohne Namen …) schalten nach dem Senden ins Terminal.
- **Denkschritte und Änderungen** (`chat.rs`): `thinking`-Blöcke mit Text → `ChatItem::Thinking` (leere, nur
  signierte entfallen); `Tool.diff` aus den Eingaben von Edit/MultiEdit/Write (`diff_of`, je Seite höchstens
  `MAX_DIFF` = 6.000 Zeichen). Anzeige `ChatParts.tsx` (`lineDiff`: längste gemeinsame Teilfolge, über 250.000
  Zellen nur alt/neu).
- **Dateien** (`editor.rs`): `session_files(id, query)` – Dateien im Arbeitsverzeichnis per `git ls-files` (sonst
  Ordnerlauf ohne `node_modules`/`.git`/`target` …, Tiefe 12), höchstens 50.000, zwischengespeichert 20 s für
  höchstens 4 Ordner; unscharfe Suche, 30 Treffer. `files_exist(id, paths)` (≤ 200) macht Pfade anklickbar
  (Oberfläche merkt sich ≤ 2.000, nicht gefundene alle 10 s neu). `open_in_editor(id, path, line)`: nur
  vorhandene Dateien (absolut, `~/` oder relativ zum Arbeitsverzeichnis); VS Code (`code -g datei:zeile`), sonst
  `open -t` (macOS) bzw. Notepad – nie das Öffnen des Systems, das Programme ausführen würde.
- **Aufgabe mit Skill** (`Task.skill`, `tasks::task_prompt`): Die Startnachricht beginnt mit `/<skill> `, Claude
  Code führt das als Befehl aus, der Rest der Nachricht ist sein Argument. Name nur über `skills::valid_skill`
  (Buchstaben, Ziffern, `-_.:`, kein führendes `-`), damit nichts die Nachricht verändert. Auswahl: `SkillChoice` in
  `KanbanBoard.tsx` → `SkillsDialog forTask` mit `project_skills(projectId)` (erster Projektordner); eingebaute
  Befehle dort nur `/review`, `/security-review`, `/init`.
- **Skills** (`skills.rs`, `SkillsDialog.tsx`): `session_skills(id)` sammelt Projekt (`<Arbeitsverzeichnis>/.claude/
  skills/*/SKILL.md`, `.claude/commands/**/*.md`), Persönlich (`~/.claude/…` bzw. `CLAUDE_CONFIG_DIR`) und
  eingeschaltete Plugins (`plugins/installed_plugins.json` × `enabledPlugins` aus Benutzer-/Projekt-Einstellungen,
  Aufruf `plugin:name`). Nur der Kopf je Datei (≤ 16 KB; `name`, `description`, `user-invocable`), ≤ 500 Einträge,
  gleicher Name: erste Quelle gewinnt. Oberfläche: „/“-Vorschläge = `BUILTIN` + Skills (`matchSlash`: Anfang, ab
  zwei Zeichen auch Teilwort), Übersicht mit Suche; geladen beim Öffnen des Chats und der Übersicht.
- **Reiter** (`App.tsx`, `.session-tabs`): Sitzungen des Projekts der aktiven Sitzung (ohne temporäre), „+“ =
  `startSession`.

## Spracheingabe

- **Bauen:** Cargo-Feature `voice` (`whisper-rs` = whisper.cpp, `cpal`). whisper.cpp braucht cmake, daher
  zuschaltbar: `scripts/tauri-voice.mjs` (hinter `app:dev`, `app:build`, `app:build:windows`) gibt
  `--features voice` mit, wenn `cmake` da ist (ergänzt `/opt/homebrew/bin`, `/usr/local/bin` im PATH); Release-Workflow
  und `release.sh` immer. Ohne Feature liefern die Befehle „nicht eingebaut“, `voice_state.available` ist `false`,
  die Oberfläche blendet die Knöpfe aus. `src-tauri/.cargo/config.toml` setzt `GGML_NATIVE=OFF`: whisper.cpp nicht
  für die CPU des Build-Rechners optimieren (sonst Absturz auf älteren Rechnern; x86 setzt AVX2 voraus).
  whisper.cpp nutzt `std::filesystem` (ab macOS 10.15), daher `bundle.macOS.minimumSystemVersion: "10.15"` in
  `tauri.conf.json`: `tauri build` setzt daraus `MACOSX_DEPLOYMENT_TARGET` (Standard 10.13 → Bau scheitert mit
  „'path' is unavailable: introduced in macOS 10.15“); `tauri dev` setzt es nicht, dort fiel es nicht auf.
  CMake übernimmt den Wert nur beim ersten Einrichten (CMakeCache); `tauri-voice.mjs` löscht deshalb unter macOS
  whisper-rs-sys-Build-Ordner, deren Cache noch ein Ziel unter 10.15 enthält.
- **Aufnahme** (`voice_start`/`voice_stop`/`voice_cancel`): eigener Thread mit `cpal`-Stream vom
  Standard-Eingabegerät (am Remotedesktop das durchgereichte Mikrofon), Kanäle → Mono, alle Tonformate über
  `FromSample`; Puffer höchstens 5 min (`MAX_SECS`), danach endet die Aufnahme. Pegel (RMS) in einer
  `AtomicU32` für `voice_level` (Oberfläche fragt alle 120 ms).
- **Erkennung** (`voice_stop`, im Hintergrund): mit Tiefpass auf 16 kHz (`Resampler`), nur Nullen → „Mikrofon-Zugriff?“, sehr leise →
  leerer Text. Modell laden → `full` (Beam Search, ≤ 8 Threads, `suppress_nst`, bei Deutsch ein Beispielsatz als
  `initial_prompt` für Zeichensetzung) → Segmente mit `no_speech_probability > 0.6` und typische
  Untertitel-Halluzinationen verwerfen → Modell freigeben. Nur eine Erkennung zur Zeit (`BUSY`).
- **Modelle** (`MODELS`): `base`, `small` (Standard), `turbo` (= large-v3-turbo q5_0) von Hugging Face
  `ggerganov/whisper.cpp`; `voice_download` lädt per `curl -C -` (setzt fort) nach `whisper/<datei>.part`, prüft
  SHA-256, benennt um; `voice_cancel_download` beendet curl. Auswahl und Sprache im `localStorage` (`voice.tsx`).
- **macOS:** `src-tauri/Info.plist` (wird ins Paket übernommen) mit `NSMicrophoneUsageDescription`;
  `entitlements.plist` mit `com.apple.security.device.audio-input` für Builds mit Hardened Runtime.
- **Oberfläche** (`voice.tsx`): `useDictation(onText)` (Ablauf: ggf. Modell laden nach Rückfrage → aufnehmen →
  erkennen), `DictateButton` (Status schwebend über dem Knopf; in Kanban-Formularen als eigene Zeile), `insertText`
  (an der Schreibmarke mit Leerzeichen). Chat: Knopf + ⌘⇧M/Strg+⇧M; „+ Aufgabe“: ohne Titel erster Satz → Titel;
  Esc (Capture-Phase) verwirft vor anderen Esc-Bedeutungen.

## Sprachassistent (Stufen 1 bis 4)

Konzept, Stufen und Modelltest: [KONZEPT-SPRACHASSISTENT.md](KONZEPT-SPRACHASSISTENT.md).
- **Fenster:** Label `assistant`, `index.html?assistant=1[&listen=1]`; `main.tsx` zeigt dann nur
  `AssistantWindow` (nicht die ganze App). Immer im Vordergrund, auf allen Schreibtischen, ohne Taskleisten-Eintrag,
  rechts oben auf dem Hauptbildschirm. Gebaut asynchron (`open_assistant` ist `async`, das Kürzel öffnet per
  `spawn`), nicht im Ereignis-Handler des Haupt-Threads (Windows-Hänger). Rechte: `capabilities/default.json`
  (`assistant`, `core:window:allow-close`).
- **Kürzel:** `tauri-plugin-global-shortcut`, ⌘⇧Leertaste bzw. Strg+⇧+Leertaste (`assistant::shortcut`).
  `apply_settings` meldet es beim Start und nach jedem `save_settings` an oder ab (`assistantShortcut`, Standard an).
  Belegt (anderes Programm oder die zweite Cockpit-Version, z. B. Dev neben Produktiv): nur Meldung im Log, Kürzel
  bleibt aus. Gedrückt: Fenster fehlt → öffnen mit `listen=1`; sonst zeigen und Ereignis `assistant-toggle`.
- **Ablauf im Fenster:** Aufnahme über `useDictation` (`voice.tsx`). Eigener Takt (150 ms) liest den Pegel: nach
  Sprache (≥ 0,015) und 1,5 s Stille (≤ 0,006) endet die Aufnahme, ohne Sprache nach 8 s wird sie verworfen.
  Schwellen sind Startwerte und müssen mit echten Mikrofonen nachjustiert werden. Ohne Feature `voice`: nur Tippen.
  Höchstens 40 Einträge im Fenster.
- **Fragen** (`assistant_ask`, im Hintergrund): Lagebild aus `remote::snapshot` (Projekte als Pfad, Sitzungen mit
  Status, Rückfragen, letzter Antwort gekürzt auf 600 Zeichen, Rückfragen zuerst; laufende Aufgaben und die
  letzten 10 erledigten; davor die nie gestarteten Aufgaben, siehe unten; gesamt ≤ 40.000 Zeichen) + bis zu 6 letzte Runden (nach 10 min vergessen, `assistant_reset`)
  → `assistant_claude::ask` (`claude -p --model <haiku|sonnet|opus> --tools ""`, siehe „Tempo“), 90 s Grenze. Antwort-JSON
  `{gemeint, antwort}`; ohne JSON gilt der Text als Antwort. Nur angesprochene Runden kommen ins Gedächtnis.
- **Tempo** (`assistant_claude.rs`, gemessen 31.12. am M1 Max): Früher lud `claude` je Frage auch CLAUDE.md, Hooks,
  Plugins, Skills und MCP-Server und dachte nach: 6–10 s. Jetzt `CLAUDE_CODE_SAFE_MODE=1` (als Variable, ältere
  Versionen ignorieren sie; die Anmeldung bleibt, anders als bei `--setting-sources ""`), `--strict-mcp-config` und
  eigener kurzer `--system-prompt`: ~1,8 s. Zusätzlich **vorgewärmt**: Der Prozess startet mit `--input-format
  stream-json`, sobald der Rufname fällt (`on_peek`), im Fenster gesprochen oder getippt wird (`assistant_warm`), und
  bekommt die Frage später: ~1,1 s. Höchstens ein wartender Prozess (~150 MB), einer je Frage, nach 2 min oder beim
  Schließen des Fensters beendet. Fällt er aus, folgt ein frischer Versuch. Vorlesen beginnt nach ~0,6 s
  (Piper „medium“; „high“ ~1,2 s). Ausprobiert und verworfen: Whisper mit Flash Attention (0,2 s schneller, überhörte
  aber im Test den Rufname).
- **Aufgaben ohne Sitzung:** `mark_unstarted` kennzeichnet nie gestartete Aufgaben (`Task::never_started`: offen, ohne
  Sitzung, Gespräch, Worktree, Ordner) und ergänzt ihre Beschreibung – nur für den Assistenten, der Stand fürs Handy
  bleibt gleich. Im Lagebild stehen sie vor den Sitzungen, damit die Kürzung sie nicht trifft: höchstens 80,
  Beschreibung je ≤ 600, zusammen ≤ 8.000 Zeichen. Löschen (`aufgabe_loeschen` → `Action::TaskDelete`) geht nur für
  sie; `tasks::delete_unstarted_blocking` prüft das unter `TASK_OPS` noch einmal (inzwischen gestartet → Fehler).
  Kein Handy-Auftrag (`Order`).
- **Aktionen (Stufe 2):** Das Lagebild enthält IDs (`[p…]`, `[s…]`, `[t…]`) und nummerierte Möglichkeiten der
  Rückfragen. Claude antwortet zusätzlich mit `aktionen` (`aufgabe`, `sitzung`, `nachricht`, `rueckfrage`,
  `archivieren`, `erledigt`, `aufgabe_loeschen`) und `bestaetigen`. `proposal_action` prüft jede gegen denselben Stand (IDs vorhanden,
  Rückfrage offen, Auswahl passt zu Anzahl/Möglichkeiten/Einfachauswahl, keine Nachricht an Terminals, Steuerzeichen
  raus via `remote::clean_text`) und schreibt die Beschreibung selbst – Ungültiges landet in `rejected`. Gültige
  Aktionen werden ein `Pending` (eine ID, gilt für die nächste angesprochene Äußerung und höchstens 3 min). Ausführen:
  `assistant_confirm(id)` (Knopf oder klares „Ja“, im Fenster per Muster erkannt) oder `bestaetigen: true` von Claude
  – nur ohne neue `aktionen` (Claude setzt es sonst auch zu neuen Vorschlägen), außer sie
  wiederholen genau den offenen Vorschlag (`same_steps`). `assistant_dismiss` verwirft.
  Ausgeführt wird über `remote::perform(app, Action, from_phone=false)`, dieselbe Funktion wie für die Handy-Aufträge
  (`Order` → `Action`), also mit denselben Prüfungen (Länge, Status der Sitzung, Senden erst wenn Claude wartet,
  Rückfrage-Tasten mit Abgleich der Fragetexte). Ergebnisse (`Outcome`) und Bestätigungen kommen ins Gedächtnis.
  Nach einem gesprochenen Vorschlag startet das Fenster nach dem Vorlesen einmal die Aufnahme.
- **Sitzung anzeigen** (`anzeigen` → `Step::Show`): gilt sofort wie harmlose Einstellungen (`immediate`), nur zusammen
  mit bestätigungspflichtigen Aktionen erst nach „Ja“. `shown_session` nimmt die Sitzungs-ID oder die ihrer Aufgabe;
  `indicators::focus_session` holt das Hauptfenster nach vorn und schickt `focus-session`. Dort wechselt
  `revealSession` (`App.tsx`) nötigenfalls das Projekt und öffnet im Kanban über `reveal` die Karte. Kein Handy-Auftrag.
- **Gesprächsmodus (Stufe 3, `assistantConversation`, Standard an):** Nach einer gesprochenen Frage startet das
  Fenster nach dem Vorlesen die Aufnahme erneut als „Nachhören“ (`followUp`): ohne Sprache nach 7 s still verworfen
  (`voice_cancel`, kein Text, keine Anfrage). Überhörtes hält das Gespräch höchstens 2× in Folge offen. „Pause“ /
  „Danke, das war's“ erkennt das Fenster per Muster (`isPause`/`isEnd`), ohne Claude.
- **VAD** (`voice.rs`): Silero `ggml-silero-v5.1.2.bin` (0,9 MB, `ggml-org/whisper-vad`, SHA-256 geprüft;
  `Model.repo` nennt jetzt das Repository je Modell). `voice_vad` lädt es ohne Rückfrage (einmal je Fenster
  angefordert – ein zweiter gleichzeitiger Download würde als „nicht verfügbar“ enden). Während der Aufnahme hält
  `LIVE` Puffer und Abtastrate; `voice_speech` nimmt die letzte Sekunde, rechnet auf 16 kHz um und lässt den VAD
  laufen (Kontext nur während der Aufnahme geladen, mit `stop` frei): Sprache, wenn eine der letzten 12
  Wahrscheinlichkeiten (je 32 ms ≈ 0,4 s) über 0,5 liegt. Das Fenster fragt alle 150 ms (nie zwei Anfragen
  gleichzeitig); Ende nach 0,9 s ohne Sprache (plus ~0,4 s Nachlauf des VAD). `None` (kein Modell, Fehler, Windows-Pfad mit Umlauten) → Lautstärke.
  Geprüft: `cargo test --features voice vad_echt -- --ignored` (Satz von `say` ja; Stille, Rauschen, Klicken nein).
- **Freihändig (Stufe 4, `assistantWake`, Standard aus):** Das Hauptfenster ruft `assistant_wake(enabled, name,
  model, language)` beim Start (nur wenn an) und bei jeder Änderung. `voice.rs` startet zwei Threads:
  - **Zuhörer** („rufname“, eigener Mikrofon-Stream, Eingang gedeckelt auf 15 s): `Segmenter` schneidet per VAD
    Sprachstücke aus (0,8 s Vorlauf, Ende nach 0,9 s ohne Sprache plus ~0,4 s Nachlauf des VAD, höchstens 15 s; Zeit in Tonproben, daher mit
    Datei testbar). Pausiert, solange das Cockpit selbst aufnimmt oder vorliest. Alle 3 s prüft er das Mikrofon
    (`Mic::stale`) und öffnet es neu, wenn das Gerät weg ist, 5 s keine Daten oder 60 s nur Nullen kommen oder im
    System ein anderes Mikrofon eingestellt ist. Ohne Mikrofon versucht er es weiter.
  - **Erkennung** (`recognize`): Warteschlange mit höchstens 2 Stücken, damit während der Erkennung weiter zugehört
    wird. Leise Stücke hebt `boost` an. Das Whisper-Modell (`MODEL`, nie zwei gleichzeitig) lädt schon bei
    Sprachbeginn und wird 60 s nach dem letzten Stück freigegeben (`KEEP_MODEL_S`); ohne Zuhörer lädt es
    beim Start einer Aufnahme (`preload`) und ist nach Erkennung oder Verwerfen sofort wieder frei (`release`). Vorbild ist `wake_prompt` (nennt den Namen; ohne versteht Whisper einzelne Rufe oft
    falsch). Bei undeutlichen Lauten plappert Whisper das Vorbild nach; `is_prompt_echo` verwirft das, bevor es als
    Frage gilt. Auf Apple Silicon rechnet Whisper auf der GPU (Feature `metal`, nur für dieses Ziel in `Cargo.toml`):
    etwa 0,6 s je Stück statt 3–20 s auf einer ausgelasteten CPU; gilt auch für die Spracheingabe. Intel-Macs und
    Windows rechnen auf der CPU. Metal verlangt, dass das Modell vor dem Prozessende frei ist (`voice::shutdown`).
  - **Vorab-Erkennung in der Sprechpause:** 0,2 s nach Beginn einer Pause geht das bisher Gesprochene schon an die
    Erkennung (`Segmenter::early`, höchstens 4× je Stück, nur bei schneller Erkennung). Endet das Stück ohne
    weitere Sprache, übernimmt `recognize` diesen Text (Kennung `early_id`) statt neu zu rechnen: spart ~0,7 s.
    Geht der Satz weiter, verfällt er. Tests: `vorab_in_der_sprechpause`, ignoriert `vorab_echt`.
  - **Früh anzeigen, dass er gehört hat:** 0,9 / 1,8 / 3,0 s nach Sprachbeginn (`PEEK_MS`) geht eine Kopie des offenen
    Stücks als Zwischenprobe an die Erkennung (nur die neueste, ganze Stücke gehen vor; keine mehr, sobald der Name
    fiel oder wenn die letzte Erkennung länger als 1,5 s dauerte). Steht der Rufname drin (`on_peek`), setzt der Kern
    `Call::Called` in `HEARD` und öffnet das Fenster ohne Fokus (`called=1`) bzw. sendet `assistant-heard`; das Fenster
    zeigt „gehört“. Beantwortet wird nur das ganze Stück (`on_heard`). Gilt es doch nicht dem Assistenten, nimmt
    `not_called` die Anzeige zurück, und ein nur dafür geöffnetes, unbenutztes Fenster schließt sich. Ohne
    Folgestück verfällt der Ruf nach 20 s (`CALL_FOR`).
  `wake_match` prüft, ob ein Satz des Stücks mit dem Rufname beginnt (bis zu zwei Füllwörter wie „Hey“ davor, grobe
  Lautschrift ck/c→k, ph→f, doppelte Buchstaben; ab 6 Buchstaben ein Fehler erlaubt; Name aus bis zu 3 Wörtern
  zusammengesetzt, „Cock-Pit“). Treffer: Rest in `HEARD`, Fenster öffnen bzw. `assistant-heard` senden; das Fenster
  holt die Frage mit `assistant_take_heard` ab (denkt es gerade nach, kommt sie danach dran). Nur Rufname → Fenster
  hört zu (`Call::Listen`, ebenfalls über `assistant_take_heard`); wird schon weitergesprochen, gilt stattdessen das nächste Stück als Frage (`ARMED`).
  Sonst wird der Text verworfen. Menüleiste: 🎙 über `indicators::set_listening`, nur solange das Mikrofon Ton
  liefert; der Grund für eine Störung steht über `assistant_wake_state` in den Einstellungen (Ereignis
  `assistant-wake-changed`). `voice::window_closed` verwirft die Aufnahme eines geschlossenen Fensters (sonst bliebe der
  Zuhörer pausiert), `voice::shutdown` gibt das Modell beim Beenden frei. Tests: `rufname` und ignoriert
  `rufname_echt` (WAV → Segmenter → Whisper → Treffer), `warteschlange_echt`, `mikrofon_echt`.
  Scheitert das Einschalten (offline, Sprachmodell fehlt), versucht es das Hauptfenster jede Minute wieder.
- **Güte der Erkennung** (gilt auch für die Spracheingabe): `Resampler` rechnet mit Tiefpass auf 16 kHz um (ohne
  klappen s/sch/f und Rauschen als Störton zurück), Whisper sucht mit Beam Search (5), und das Vorbild beginnt mit
  `assistant::vocabulary` (kurze Projekt- und Sitzungsnamen, zuletzt benutzte zuerst, ≤ 300 Zeichen, nur lokal).
  Messen: `guete_echt` (Wortfehler und erkannter Rufname über eigene Dateien).
- **Namenspflicht:** Ist `assistantWake` an, startet das Fenster nie von selbst eine Aufnahme (kein Nachhören, auch
  nicht nach „Soll ich …?“). `assistant_ask(called)`: gezielt angesprochen (Rufname, Kürzel, getippt) → der Prompt
  sagt Claude, dass es gemeint ist; `false` nur für Nachhören im Gesprächsmodus.
- **Ansagen (`assistantAnnounce`, ohne eigene Wahl wie `assistantWake`):** `notify.ts` (nur Hauptfenster) meldet
  fertige Sitzungen und Rückfragen an `assistant_announce` (sichtbare Sitzung nur nach ≥ 30 s Arbeit). Der Kern sammelt
  sie (höchstens 20, verfallen nach 10 min); der Thread „ansage“ läuft nur, solange etwas ansteht, und wartet auf 1,5 s
  Ruhe: keine Aufnahme, kein Vorlesen, keine laufende Frage, 3 s keine Sprache am Mikrofon (`voice::heard_speech`,
  höchstens 30 s). Erst dann liest er den Stand (arbeitet die Sitzung wieder, entfällt sie) und baut den Text
  (`announcement`, erster Satz der Antwort per `first_sentence`, ohne Claude-Aufruf). Ein offenes Fenster zeigt ihn
  (Ereignis `assistant-announced`), die nächste Frage bekommt ihn mit ins Lagebild (`ANNOUNCED`). `assistant_mute`
  (bei „Pause“/„sei still“) verwirft Ansagen, bis der Rufname oder eine Frage kommt.
- **Vorlesen** (`assistant_speak`/`assistant_speaking`/`assistant_stop_speaking`): ein Prozess zur Zeit, Text über
  die Standardeingabe (Markdown-Zeichen entfernt, ≤ 3000 Zeichen). macOS `/usr/bin/say -v <Stimme>`, Stimme aus
  `say -v ?` passend zur Sprache der Spracheingabe (Premium/Erweitert vor „Anna“ vor der ersten), oder die in den
  Einstellungen gewählte (`assistantVoice`, nur wenn installiert – sonst Liste einmal neu lesen, dann automatisch).
  Die Liste ist zwischengespeichert (`voice_list`), `assistant_voices(refresh)` liest sie neu (Einstellungsdialog
  bei Fokus, damit eine eben in den Systemeinstellungen geladene Stimme ohne Neustart erscheint) und liefert die
  de/en-Stimmen mit Qualität (premium/enhanced/standard, aus dem Namenszusatz; `parse_voices`).
  `open_voice_settings` öffnet `x-apple.systempreferences:com.apple.Accessibility-Settings.extension?SpokenContent`.
  Oberfläche: `src/SpeechVoiceSettings.tsx`. Windows: PowerShell mit `System.Speech` (Stimme nach Kultur
  `de*`/`en*`, keine Auswahl), **ungetestet**.
- **Piper-Stimmen** (`piper.rs`, nur macOS): `assistantVoice = "piper:<id>"` → `sherpa-onnx-offline-tts-play`
  (spielt ab, während es die nächsten Sätze erzeugt; Text als Argument, führende „-“ entfernt; WAV-Kopie in
  `$TMPDIR/ai-cockpit-vorlesen.wav`, wird jedes Mal überschrieben). Fehlt Stimme oder Programm → Systemstimme.
  `piper_download` lädt beim ersten Mal das Programm (sherpa-onnx **1.13.8** universal2, 44 MB; aus dem Paket bleiben
  nur `bin/sherpa-onnx-offline-tts-play` + `lib/libonnxruntime.dylib`, ~63 MB), dann die Stimme (Archiv aus den
  sherpa-onnx-Releases `tts-models`, enthält `espeak-ng-data`); beides mit fester SHA-256 über `voice::fetch`
  (gemeinsamer curl-Download mit der Spracheingabe, einer zur Zeit), Ereignis `piper-download`, Auspacken mit
  `/usr/bin/tar` in einen Zwischenordner. Ablage `<App-Daten>/piper/engine-1.13.8/`, `…/piper/voices/<id>/`;
  `piper_delete` löscht die Stimme, nach der letzten auch das Programm. Warum nicht Piper selbst: dessen Mac-Paket
  ist defekt (Intel-Programm, fehlende Bibliotheken); sherpa-onnx ab 2.0 hat kein eingebautes espeak mehr.
  Stimmen nur mit Lizenz CC0 (Thorsten high/medium, Ramona, Kerstin). Lizenzen: sherpa-onnx Apache-2.0, enthält
  espeak-ng (GPL-3) – wird zur Laufzeit geladen, nicht mit der App verteilt. Echttest:
  `PIPER_TEST=<Ordner mit engine.tar.bz2, thorsten-medium.tar.bz2> cargo test piper_echt -- --ignored`.
- **Einstellungen** (`settings.json`): `assistantShortcut`, `assistantSpeak`, `assistantVoice`, `assistantModel`,
  `assistantConversation`, `assistantWake`, `assistantWakeName`, `assistantAnnounce`.
- **Einstellungen per Sprache** (`assistant_settings.rs`, Aktion `einstellung` mit `name`/`wert`): Die Liste `SETTINGS`
  legt fest, was änderbar ist (Schlüssel wie in `theme.ts`, Farbschemata wie in `themes.ts`; Tests vergleichen beide –
  neues Schema auch in `THEMES` ergänzen). `overview` gibt Claude Stand und mögliche Werte, `parse` prüft den Vorschlag.
  Sind alle Aktionen einer Antwort harmlose Einstellungen (`immediate`), werden sie sofort ausgeführt und stehen in
  `done` (`confirmed: false`), sonst wird alles ein Vorschlag. `Change::confirm`: Freihändig einschalten, Rufname.
  Gespeichert wird über `update_settings` (`lib.rs`, auch für `save_settings`): ändert unter der Sperre nur die eine
  Einstellung und meldet `settings-changed`. Nicht über `remote::perform`, das Handy kann also nichts umstellen.
  Der alte Wert kommt ins Gedächtnis (für „mach das rückgängig“). Einstellungen im localStorage (Sprache und Modell
  der Spracheingabe) kennt der Kern nicht, deshalb nur im Dialog.

## Modell und Modus beim Start

`StartOptions.model`/`mode` → `--model` bzw. `--permission-mode`. Nur erlaubte Werte (`valid_model`: Kurznamen oder
`claude-…`; `valid_mode`: `manual`, `acceptEdits`, `auto`, `plan`, `dontAsk`, `bypassPermissions`, Stand Claude Code
2.1.348), sonst ohne. Gespeichert in `SavedSession` (Fortsetzen nach Neustart) und an Kanban-Aufgaben (`Task.model`/
`mode`, `create_task`/`update_task`). Oberfläche: `StartOptions.tsx`. Archivierte Sitzungen starten beim
Zurückholen ohne diese Wahl (Standard).

## projectfacts

`projectfacts.rs` spricht die REST-API einer projectfacts-Instanz an (`<adresse>/api/…`, OpenAPI unter
`/api/openapi.json`). HTTP per `curl` wie `usage.rs`: HTTP Basic mit Gerätebenutzer und -passwort, die Kopfzeilen
gehen über stdin (nicht in der Prozessliste), `-g` wegen `;`, `!` und `*` in den Adressen, Antworten max. 8 MB.

- **Prüfen beim Speichern:** `GET /api/device/<gerätebenutzer>` liefert `user` (Id + Name) – das ist „ich“.
- **Offene Status:** `GET /api/ticketstate` + je Status die Details; offen = `responsibility` ≠ `NONE`
  (geschlossene Status haben „niemand“). 1 h zwischengespeichert.
- **Eigene Tickets:** je offenem Status `GET /api/ticket;limit=60;sort=!changedate?owner=<ich>&state=<s>`
  (die API kennt nur einen Status je Abfrage), mit Suchtext zusätzlich `&search*=<text>` („enthält“). Zusammenführen,
  nach letzter Änderung sortieren, die 60 neuesten behalten, Details (`/api/ticket/<id>`) parallel laden (8 zugleich).
  Liste 60 s zwischengespeichert (je Suchtext).
- **Nur eigene Tickets:** `pf_ticket` liefert Details nur für Ids, die zuvor in einer eigenen Liste standen (Menge im
  Speicher, gedeckelt). Text der Anfrage aus dem ersten Ticketprozess (`firstProcess` → `content`, HTML → Text,
  max. 4000 Zeichen).
- **Priorität, Filter, Vorschläge:** `PfTicket` enthält `priority` (Zahl, oft leer; Annahme: höher = wichtiger),
  `due` (`dueDate`) und `project`. Die API kann nicht nach Priorität sortieren, daher rechnet die Oberfläche
  (`TicketPicker.tsx`) auf den geladenen max. 60 Tickets: Vorschläge = bis zu 5 Tickets mit Priorität oder Fälligkeit
  (Priorität absteigend, dann Fälligkeit, dann letzte Änderung); Dropdowns Priorität/Kunde/Projekt/Status aus den
  vorhandenen Werten (nur wenn es mindestens zwei gibt), Sortierung „Zuletzt geändert“/„Höchste Priorität“.
- **Kanal und Modul:** Der Kanal steht nicht im Ticket, die Liste lässt sich aber danach filtern. Darum je Kanal
  (`GET /api/ticketchannel`, 1 h zwischengespeichert) parallel `GET /api/ticket;limit=500;sort=!changedate?owner=<ich>&
  channel=<id>` (nur Ids) und den geladenen Tickets zuordnen; Fehler dabei ⇒ ohne Kanal. Modul = erste Kategorie
  (`categories`, kommagetrennt). Status-Filter der Oberfläche: Ausblendliste (mehrere), gespeichert in `localStorage`
  (`ai-cockpit.pf.hiddenStates`). Beschreibung der Aufgabe nur noch eine Zeile; Details holt Claude selbst.
- Echttest von Hand: `PF_HOST=… PF_USER=… PF_PASSWORD=… cargo test pf_echt -- --ignored --nocapture`.

## Anzeige außerhalb des Fensters

`indicators::refresh` wird nach jeder Änderung an Sitzungen oder Archiv aufgerufen. Es zeichnet nur neu, wenn sich
Sichtbares geändert hat (Hooks feuern bei jedem Werkzeug):
- Menüleisten-Titel `◆ ?n ⏰n ⟳n ✓n` und Menü (fällige Wiedervorlagen, Sitzungen nach Dringlichkeit, Öffnen, Beenden).
  Ein Klick schickt `focus-session` bzw. `show-overview` an das Hauptfenster.
- Dock-Zahl = Rückfragen + fällige Wiedervorlagen.
- Windows/Linux: Der Titel wird dort nicht angezeigt; das Symbol bekommt deshalb das App-Icon und die Zähler stehen im
  Tooltip. `set_badge_count` wirkt auf Windows nicht (Fehler wird ignoriert).

Mac-Mitteilungen bei Rückfrage/fertig kommen aus der Oberfläche (`notify.ts`, nur Hauptfenster, abhängig von den
Einstellungen), Mitteilungen zu Wiedervorlagen aus dem Kern (`reminders.rs`).

## Nutzung des Abos

`usage::subscription_usage` (Tauri-Befehl, `force` umgeht den Zwischenspeicher) liefert dieselben Zahlen wie `/usage`
in Claude Code:

1. **Anmeldedaten:** macOS-Schlüsselbund (`security find-generic-password -s "Claude Code-credentials" -w`), sonst
   `$CLAUDE_CONFIG_DIR/.credentials.json` bzw. `~/.claude/.credentials.json` (Windows/Linux). Gebraucht wird
   `claudeAiOauth.accessToken`; `subscriptionType` (z. B. „max“) erscheint in der Überschrift.
2. **Abfrage:** `GET https://api.anthropic.com/api/oauth/usage` mit `anthropic-beta: oauth-2025-04-20`, per `curl`
   (keine HTTP-Bibliothek nötig; Windows hat `curl.exe` seit 10/1803). Die Kopfzeilen samt Token gehen über stdin
   (`-H @-`), damit das Token nicht in der Prozessliste steht.
3. **Auswertung:** Jedes Objekt auf oberster Ebene mit `utilization` (Prozent) ist eine Grenze (`five_hour`,
   `seven_day`, `seven_day_opus`, `seven_day_sonnet` …, `null` = gilt nicht fürs Abo, `extra_usage` nur wenn
   eingeschaltet). Unbekannte Schlüssel werden mit ihrem Namen angezeigt, damit neue Grenzen nicht verschwinden.

Entscheidung: Das Cockpit erneuert abgelaufene Tokens **nicht** selbst. Das Erneuern tauscht das Refresh-Token und
könnte Claude Code abmelden. Ist das Token abgelaufen, meldet die Anzeige das; sobald eine Claude-Sitzung läuft,
erneuert Claude Code es. Der Endpunkt ist nicht offiziell dokumentiert (Claude Code und verbreitete Statuszeilen-Tools
nutzen ihn); ändert er sich, zeigt die Anzeige nur eine Fehlermeldung, der Rest der App ist nicht betroffen.

## Aktualisieren

`build.rs` bettet beim Bauen drei Werte ein: den Quellordner (`AI_COCKPIT_SOURCE_DIR`), einen Fingerabdruck des
Quellcodes (`AI_COCKPIT_SOURCE_HASH`, FNV-1a über Pfade und Inhalte) und die Bauzeit. Welche Dateien zählen, steht in
`src-tauri/src/source_hash.rs`. Diese Datei nutzen `build.rs` (per `include!`) und die App, damit beide gleich rechnen.
Ein Test prüft, dass der eingebettete Wert zum Quellcode passt.

- `check_update`: rechnet den Fingerabdruck neu; weicht er ab, ist ein Update verfügbar (dazu: Zahl der seit dem
  Bauen geänderten Dateien). In der Dev-Version (`debug_assertions`) immer „kein Update“.
- `start_update`: `$SHELL -l -c 'npm install && npm run app:build'` im Quellordner, Ausgabe zeilenweise als
  `update-progress`, Abschluss als `update-state`. Ergebnis: `src-tauri/target/release/bundle/macos/AI-Cockpit.app`.
- `install_update`: startet ein `/bin/sh`-Skript, das wartet, bis die App beendet ist, das laufende `.app`-Paket
  ersetzt (altes als `*.alt` zur Sicherheit, bei Fehler zurück) und es mit `open` startet. Dann `app.exit(0)`, wobei
  `kill_all` die Sitzungen für das Fortsetzen speichert.

Das gilt für macOS (`SUPPORTED`, `mode: "source"`).

**Windows** (`RELEASE_MODE`, `mode: "release"`) aktualisiert über GitHub-Releases:
- `check_update`: `curl` auf `https://github.com/comanuchristian/ai-cockpit/releases/latest` und nur die Umleitung
  (`%{redirect_url}` → `…/tag/vX.Y.Z`) lesen, ohne GitHub-API und deren Anfragegrenze. Ergebnis 15 min
  zwischengespeichert (`LATEST`). Update, wenn die Version zahlenweise größer ist als `CARGO_PKG_VERSION`.
  Daher müssen `Cargo.toml`, `tauri.conf.json` und `package.json` dieselbe Version wie der Tag haben.
- `start_update`: lädt `…/releases/download/v<Version>/AI-Cockpit-Windows-Setup.exe` per `curl -L --fail` nach
  `%TEMP%\AI-Cockpit-<Version>-Setup.exe` (unter 1 MB gilt als unvollständig).
- `install_update`: startet versteckt `powershell.exe`, das wartet, bis die App beendet ist, den Installer still
  ausführt (`/S`, NSIS installiert pro Benutzer, ohne Admin-Rechte) und dann die App (`current_exe`) neu startet.
  Danach `app.exit(0)`.

### Verteilung an andere (Installationsskript)
- `scripts/release.sh` baut die Universal-App (`--target universal-apple-darwin`), signiert das ganze Paket ad-hoc
  (`codesign --force --deep --sign -`; ohne das wäre nur die Programmdatei signiert und eine im Browser geladene ZIP
  gälte als „beschädigt“), packt sie mit `ditto` als
  `release/download/AI-Cockpit-<version>-macos-universal.zip` und schreibt `latest.txt` (`VERSION`, `FILE`, `SHA256`,
  `DATE`). `--upload` lädt alles per `scp` auf den Server (erst die Pakete, dann `latest.txt`).
- Windows-Installer: Den kann der Mac nicht bauen. `release.sh` holt `AI-Cockpit-Windows-Setup.exe` per
  `gh release download` aus dem GitHub-Release `v<version>` (oder nimmt `--windows <exe>`), legt ihn als
  `AI-Cockpit-<version>-windows-setup.exe` daneben und ergänzt `latest.txt` um `WIN_VERSION`, `WIN_FILE`, `WIN_SHA256`.
  Fehlt er, entfallen diese Zeilen (Warnung im Skript). `install.sh` liest nur `VERSION`/`FILE`/`SHA256` (Zeilenanfang),
  die `WIN_*`-Zeilen stören es nicht.
- Die Landingpage liest `latest.txt` per `fetch` und zeigt den Button „Für Windows herunterladen“ (`#winLink`, sonst
  `hidden`) nur, wenn `WIN_FILE` ein gültiger `.exe`-Name ist; sonst bleibt der Hinweis `#winHint` („wird gerade
  bereitgestellt“). Entscheidung: Download über comanu.de statt direkt auf `github.com/…/releases/latest/download/…`,
  weil dieser Link ohne vorhandenes Release ins Leere führt (404) und so beide Systeme denselben Weg nehmen.
- `website/ai-cockpit/install.sh` (ausgeliefert als https://comanu.de/ai-cockpit/install.sh) liest `latest.txt`
  (nur gelesen, nicht ausgeführt), prüft die Prüfsumme, beendet auf Nachfrage die laufende App
  (`tell application id "de.neufeld.aicockpit" to quit`) und tauscht das Paket in `/Applications` (sonst
  `~/Applications`). Per `curl` geladen trägt die ZIP kein Quarantäne-Kennzeichen, deshalb startet die noch nicht
  notarisierte App ohne Gatekeeper-Sperre.
- So installierte Apps finden ihren Quellordner nicht (`sourceFound: false`); die Einstellungen verweisen dann auf den
  Installationsbefehl.
- Landingpage `website/ai-cockpit.html` und Einbau in die Website: `website/README.md`.

Später: Tauri-Updater mit signierten, notarisierten GitHub Releases.

## Veröffentlichen (GitHub-Releases)

`.github/workflows/release.yml` läuft bei einem Tag `v*` (oder von Hand mit Tag-Angabe):
- Job `build` (Matrix `macos-latest`, `windows-latest`): `npm ci`, dann
  macOS `tauri build --target universal-apple-darwin --bundles dmg` mit `signingIdentity "-"` (ad hoc signiert,
  kein Apple-Zertifikat nötig; ohne Signatur meldet macOS heruntergeladene Apps als „beschädigt“),
  Windows `tauri build --bundles nsis`. Die Pakete werden in `AI-Cockpit-macOS.dmg` bzw.
  `AI-Cockpit-Windows-Setup.exe` umbenannt (feste Namen für `releases/latest/download/…`-Links).
- Job `release`: legt das Release mit automatischen Notizen an (falls nötig) und lädt beide Dateien hoch
  (`gh release upload --clobber`, ein erneuter Lauf ersetzt sie).

Solche Builds betten den Quellordner des CI-Rechners ein. Den gibt es beim Nutzer nicht, also ist
`source_found` falsch, und der Einstellungsdialog zeigt auf dem Mac statt des Update-Buttons den
Installationsbefehl (Windows nutzt den Release-Weg, s. „Aktualisieren“; der Link auf die Releases bleibt für andere Systeme (`RELEASES_URL` in `SettingsDialog.tsx`, geöffnet über
`tauri-plugin-opener`). Der Mac-Weg für Endnutzer bleibt `scripts/release.sh` + `install.sh` (comanu.de); das `.dmg`
im GitHub-Release ist eine Alternative. Der Windows-Installer aus dem Release wird von `scripts/release.sh` zusätzlich auf comanu.de
gespiegelt (s. „Verteilung an andere“).

## Fernsteuerung (Smartphone)

```
Handy (App/Web-App)  ─ POST /api/inbox ─▶  Relay (relay.comanu.de)  ◀─ GET ?wait=25 / DELETE ─  remote.rs
                      ◀ GET /api/status ──                            ◀─ PUT /api/status/<gerät> ─
```

- **Schlüssel:** Beim ersten Start erzeugt `remote.rs` ein P-256-Schlüsselpaar und ein Zufalls-Token
  (`remote.json`). Postfach = base64url(SHA-256(Token)); nur mit dem Token darf man es lesen/löschen.
- **Paket** (`Envelope`): `{v, dev, pub?, salt, iv, ct}`. Schlüssel je Paket: ECDH(Gerät, Cockpit) → HKDF-SHA256
  (`salt`, `info = "ai-cockpit/v1/to-mac"` bzw. `to-phone`) → AES-256-GCM, AAD `1|<postfach>|<gerät>|<richtung>`.
  Browser: nur WebCrypto (`crypto.js der Web-App`); Rust: `p256`, `hkdf`, `aes-gcm`. Der Test
  `kompatibel_mit_webcrypto` öffnet ein im Browser-Code erzeugtes Paket.
- **Koppeln:** `remote_pair` erzeugt einen Einmal-Code (10 min) und den Link `<relay>/pair#pair=<base64url-JSON {m, k, t, n}>`
  (`/pair` öffnet per Universal/App Link die Handy-App, sonst die Web-App)
  (Postfach, öffentlicher Schlüssel, Code, Rechnername); der Teil nach `#` geht nie an den Server. Das Handy schickt
  `{type:"pair", token, name}` mit seinem öffentlichen Schlüssel (`pub`); passt der Code, wird das Gerät gespeichert.
- **Aufträge** (`Order`, JSON mit `id`, `ts`, `type`): `task` (`create_task`, optional `tasks::start_blocking`),
  `session` (`start_project_session` mit Startnachricht), `send` (schreibt in die Sitzung, sobald sie „fertig“ ist;
  immer als Bracketed Paste ohne Steuerzeichen; nie in eine offene Rückfrage), `ping`, `push` (Push-Token beim Relay
  hinterlegen: `PUT /api/push/<postfach>/<gerät>`, `Device.push`). Abgelehnt werden unbekannte Geräte, Pakete
  älter als 7 Tage oder >10 min in der Zukunft und schon gesehene `id`s.
- **Status:** Alle 4 s wird ein Stand gebaut (Projekte mit Pfad, Sitzungen mit Status/Rückfragen und letzter Antwort
  aus der Claude-Verlaufsdatei – nur das Dateiende, zwischengespeichert nach Dateigröße –, Aufgaben, Ergebnisse
  der letzten Aufträge dieses Geräts) und je Gerät hochgeladen, wenn er sich geändert hat (sonst spätestens jede Minute).
- **HTTP** per `curl` wie in `usage.rs`: Token über stdin, Rumpf über eine Temp-Datei (0600). Bei Fehlern 20 s Pause.
- **Relay:** fest `DEFAULT_RELAY` (`https://relay.comanu.de`, betrieben von comanu), nicht einstellbar. Nur
  Entwicklungsversionen (Debug-Build) lassen sich per `AI_COCKPIT_RELAY=http://127.0.0.1:8787` auf einen lokalen Relay
  umlenken. Ein früher eingetragenes `relayUrl` in `remote.json` wird ignoriert.
- **Push:** `PushWatch` vergleicht im Upload-Takt die Status der Claude-Sitzungen (nicht temporäre): → `needs_input`
  = „Rückfrage“, `working` → `waiting` = „fertig“. `send_push` verschlüsselt `{kind, title, body, sessionId}` je
  Gerät mit `push` (`to-phone`) und schickt es an `POST /api/push/…`; der Relay stellt über APNs/FCM zu
  (`push.mjs des Relays`), das Handy entschlüsselt. 402 = nicht im Tarif, 404/410 = Token ungültig → `push = false`.
- **Tarif:** `refresh_plan` fragt alle 10 min `GET /api/plan/<postfach>` (`plans.mjs des Relays`): Gerätegrenze, Push
  erlaubt, Kauf-Link, Kundenportal (`remote_portal_url`). Relay ohne Tarife (404 oder `plans:false`) = alles frei.
  Bezahlt wird über Paddle auf `comanu.de/ai-cockpit/abo.html?box=…` (`website/`); Paddle meldet per Webhook an den Relay.
- **Handy-Apps:** nativ in `mobile/ios` (SwiftUI) und `mobile/android` (Compose); verbindlich ist `mobile/PROTOKOLL.md`,
  Testdaten beider Richtungen in `mobile/testvektoren.json` (`testvektoren.mjs (Relay-Repo)`).
  iOS ordnet den Stand nur auf dem Gerät (`Core/Overview.swift`: Sitzung → Rückfrage/fertig/arbeitet/ruht/erledigt,
  Projekte nach Ordnern aus dem Pfad „A / B“); Ausblenden merkt sich `dismissed.v1` (UserDefaults, je Rechner
  Sitzungs-id → `lastActivity`, Reste verworfener Sitzungen werden beim Abfragen entfernt). Android und Web-App
  (`overview.js der Web-App`) folgen derselben Regel (`mobile/PROTOKOLL.md`, „Ordnen in den Apps“).
- Aufträge `archive` (→ `reminders::archive_session` ohne Plan), `taskDone` (→ `tasks::set_state_blocking`),
  `answer` (→ `answer_keys`: Fragetexte müssen zu `SessionInfo.questions` passen, dann Tasten einzeln mit 400 ms
  Pause: Ziffer je Option, bei Mehrfachauswahl `→` nach der Frage, am Ende Enter auf „Submit answers“ außer bei
  genau einer Einfachauswahl-Frage; mit Claude Code 2.1.347 im PTY geprüft). Stand: `tasks[].archived`.
- Läuft nur bei eingeschalteter Fernsteuerung und (gekoppeltem Gerät oder offener Kopplung).

## Andere Rechner (Cockpit steuert Cockpit)

Der gesteuerte Rechner bleibt, was er fürs Handy ist (`remote.rs`); der steuernde übernimmt die Rolle des Handys
(`peers.rs`). Relay und Verschlüsselung sind unverändert, der Tarif des gesteuerten Rechners zählt ihn als ein Gerät.

- **Koppeln:** `peer_add` nimmt den Link aus `remote_pair`. Angenommen werden nur Links des eigenen Relays mit gültigem
  Postfach und Schlüssel. Erneutes Koppeln behält den Schlüssel, damit drüben kein zweites Gerät entsteht.
  `peer_remove` schickt `unpair`.
- **Stand:** Abfrage alle 4 s, solange der Rechner angezeigt wird (`peer_watch`), sonst alle 15 s; je Rechner ein Thread,
  nie zwei Abfragen gleichzeitig. Im Speicher liegt nur der letzte Stand (höchstens 2 MB, höchstens 10 Rechner). Ältere
  Stände (`ts`) werden ignoriert. Über 150 s alt = nicht erreichbar.
- **Gespräch:** `view` meldet die geöffnete Sitzung; `chat::recent` hängt das Ende des Gesprächs an den Stand dieses
  Geräts (150 KB; entfällt, wenn der Stand sonst über 700 KB wüchse). Ältere Cockpits kennen `view` nicht, dann zeigt
  die Ansicht nur die letzte Antwort.
- **Aufträge:** `peer_send` lässt nur bekannte Typen durch und gibt die Auftrags-ID zurück; `usePeerOrders` wartet bis
  45 s auf das passende `results`.
- **Erlaubnis-Abfragen:** `approve` wirkt nur mit `allow_approve` (Standard aus), bei unveränderter Abfrage und
  höchstens einmal in 10 s für dieselbe; danach Enter bzw. Esc wie im Chatfenster.

## Ereignisse (Kern → Fenster)

| Ereignis | Wann |
|---|---|
| `pty-output` | Neue Terminalausgabe (Base64) |
| `sessions-changed` | Sitzung gestartet, umbenannt oder entfernt |
| `session-status` | Status/Angaben einer Sitzung geändert |
| `settings-changed` | Einstellungen gespeichert |
| `archive-changed` | Archiv geändert (auch „prüft gerade“) |
| `tasks-changed` | Aufgaben geändert |
| `cleanup-changed` | Automatisch aufgeräumt (Speicherplatz in den Einstellungen) |
| `remote-changed` | Fernsteuerung: Gerät gekoppelt/entfernt, Verbindungsfehler, Einstellungen |
| `peers-changed` | Anderer Rechner: neuer Stand, Fehler, gekoppelt oder entfernt |
| `drives-changed` | Externes Laufwerk kam/ging, oder Projekte gespeichert (Ordner können extern geworden sein) |
| `focus-session` / `show-overview` | Klick im Menüleisten-Menü; `focus-session` auch „Zeig mir …“ an den Sprachassistenten |
| `update-progress` / `update-state` | Bauausgabe / Bauen fertig oder fehlgeschlagen |
| `assistant-announced` | Ansage beginnt (Text), offenes Assistent-Fenster zeigt sie |
| `assistant-toggle` | Kürzel gedrückt, Assistent-Fenster offen: zuhören / Aufnahme beenden / Vorlesen unterbrechen |
| `voice-download` | Spracheingabe: Fortschritt beim Laden eines Modells (`{ model, done, total }`) |

## Aussehen

`theme.ts` setzt aus der aktiven Variante des Farbschemas elf CSS-Variablen (`--bg`, `--panel`, `--accent` …);
alle weiteren Farben (Hover, Auswahl, Buttons) leitet `App.css` per `color-mix` ab. Bei „System“ folgt die Variante
`prefers-color-scheme`, die Titelleiste per `window.setTheme(null)`; bei Hell/Dunkel wird sie fest gesetzt.
App-Symbol: zwei Quellen mit demselben Motiv – `src-tauri/icons/app-icon.svg` (macOS: Kachel im macOS-Raster mit Rand und Schatten → `icon.icns`, `icon.png`) und `app-icon-windows.svg` (Windows/Linux: Kachel füllt die Fläche → `icon.ico`, übrige PNGs). Ohne eigene Windows-Variante wirkte das Symbol in Taskleiste, Startmenü und Mitteilungen klein und anders. Alle Größen erzeugt `scripts/icons.sh`; Motiv immer in beiden SVGs gleich ändern. `icon.icns` unterscheidet sich danach oft in ein paar Bytes ohne sichtbaren Unterschied; ohne Motivänderung nicht mit committen.

macOS speichert App-Symbole zwischen (LaunchServices, Mitteilungszentrale). Damit Mitteilungen und Dock nach einem Update nicht das alte Symbol zeigen, melden Update (`update.rs`) und `install.sh` das Paket nach dem Tausch mit `touch` und `lsregister -f` neu an.

Projektfarben sind bewusst **nicht** Teil des Farbschemas: Sie sollen in jedem Schema gleich aussehen. Sitzungs- und
Archivzeilen bekommen die Farbe als CSS-Variable `--pc` und zeigen sie als Innenschatten-Streifen links (verschiebt das
Layout nicht). Statusfarben (Punkt) und Projektfarbe (Streifen) bleiben dadurch unterscheidbar. Kanban-Karten der Gesamtübersicht färben
nur das Projektsymbol, weil der linke Streifen dort „Rückfrage“ bedeutet.

Neues Farbschema: Eintrag in `THEMES` (`src/themes.ts`) mit 11 Grundfarben und 16 Terminalfarben je Variante.

## Tests

```bash
cd src-tauri && cargo test   # Statuserkennung, Archiv-Fälligkeit, JSON aus Antworten, Worktree (echtes Test-Repo), Slugs, Fingerabdruck, Projektfarbe in projects.json, Logo-Suche, Nutzungsantwort/Anmeldedaten
npx tsc --noEmit             # Typprüfung der Oberfläche
```
