# Roadmap

## Stand (02.12.2026): v0.1, erster lauffähiger Prototyp
Doku: [BEDIENUNG.md](BEDIENUNG.md) (Nutzung), [ARCHITEKTUR.md](ARCHITEKTUR.md) (Technik).

- [x] Projektbaum (Ordner/Projekte, verschachtelt, Drag & Drop, umbenennen, löschen), gespeichert in
      `~/Library/Application Support/de.neufeld.aicockpit/projects.json`
- [x] Fix (02.12.): Ordner und Projekte lassen sich wieder auf die oberste Ebene ziehen. Vorher zählte nur ein
      Ablegen exakt auf der leeren Fläche des Baums; jetzt auch auf „Übersicht“ und auf Projekte (= in deren Ordner).
      Entscheidung: „Übersicht“ als festes Ziel, weil bei vollem Baum kaum freie Fläche bleibt.
      Offen: nur per Typprüfung geprüft, Ziehen in der Dev-App noch nicht ausprobiert.
- [x] Projekte mit mehreren verknüpften Ordnern (Ordnerauswahl, Arbeitsverzeichnis festlegen)
- [x] Verknüpfung eines Ordners lösen (✕) nur nach Rückfrage (02.12.), mit Hinweis, wenn es das Arbeitsverzeichnis
      bzw. der einzige Ordner ist (Tauri-Dialog `ask`, wie beim Entfernen von Projekten). Entscheidung: Im Assistenten
      „Neues Projekt“ bleibt das Entfernen ohne Rückfrage, weil dort noch nichts gespeichert ist.
      Offen: nur per Typprüfung geprüft, in der Dev-App noch nicht ausprobiert.
- [x] Claude-/Terminal-Sitzungen im PTY, Anzeige mit xterm.js
- [x] Sitzungen nach Neustart der App fortsetzen (`sessions.json`; Claude mit `--resume` und fester `--session-id`, Terminals als neue Shell)
- [x] Button „Sitzung starten“ statt „Claude starten“ (03.12.), auch im Assistenten „Neues Projekt“ und im
      Sitzungstitel (z. B. „Webshop Sitzung 1“; bestehende Sitzungen behalten ihren Namen). Entscheidung: anbieterneutral benennen, weil weitere KI-Anbieter
      dazukommen sollen; intern heißt der Agent weiter `claude`. Später: Anbieter wählbar (Einstellung oder Auswahl
      am Button). Offen: nur per Typprüfung geprüft, in der Dev-App noch nicht ausprobiert.
- [x] Status über Claude-Code-Hooks (getestet: SessionStart → UserPromptSubmit → Stop → SessionEnd)
- [x] Übersicht aller Sitzungen, Zähler „wartet auf dich“ im Baum und im Fenstertitel
- [x] Sitzung in eigenem Fenster öffnen
- [x] Produktiv- und Dev-Version parallel: `npm run app:dev` nutzt `src-tauri/tauri.dev.conf.json`
      (Kennung `de.neufeld.aicockpit.dev`, eigener Datenordner, „(dev)“ im Fenstertitel); `npm run app:build` baut die .app
- [x] Assistent „Neues Projekt“ (Bereich → Name → Ordner → Zusammenfassung, optional Claude direkt starten), Start-Buttons bei leerem Cockpit
- [x] Farbschemata (02.12.): comanu (Standard), GitHub, Solarized, Catppuccin, Tokyo Night, Gruvbox, Rosé Pine,
      Nord, One, Dracula, jeweils hell + dunkel inkl. Terminalfarben. Eigene Einstellung „Erscheinungsbild“:
      System (folgt macOS, Standard) / Hell / Dunkel. Gespeichert in `settings.json`, wirkt sofort in allen Fenstern
      und auf die macOS-Titelleiste. Dialog über ⚙ unten links oder ⌘,.
- [x] Status sichtbar machen (02.12.): Rückfragen per `AskUserQuestion`/`ExitPlanMode` erkannt, nach erteilter
      Erlaubnis wieder „arbeitet“ (`PostToolUse`), Leerlauf-Erinnerung zählt nicht mehr als Rückfrage (Tests in
      `sessions.rs`). Menüleiste ◆ mit Zählern und Sitzungsmenü, Dock-Zahl = Rückfragen, Mac-Mitteilungen bei
      Rückfrage/fertig (Einstellungen), Anzeigen im Projektbaum, Fenstertitel mit Zählern.
- [x] Archiv mit Wiedervorlage (02.12.): Archivieren beendet den Prozess, Gespräch bleibt (`archive.json`).
      Stufe 1 Termin, Stufe 2 Prüfauftrag (Hintergrund-`claude -p --resume … --fork-session --no-session-persistence`,
      Schreibwerkzeuge gesperrt, meldet sich nur bei `"neu": true`), Stufe 3 Vorschlag von Claude beim Archivieren.
      Wächter-Thread prüft jede Minute. Vorschlag „archivieren?“ nach 1 Tag ohne Eingabe/Statuswechsel (Später/Nie).
      Menüleiste ⏰, Dock-Zahl und Mitteilungen auch für Wiedervorlagen.
- [x] Projektfarbe im Kanban (23.12.): Karten (Aufgaben und Sitzungen) zeigen die Farbe des Projekts bzw. des Ordners
      dezent als 3-px-Streifen oben und 5 % Tönung (`.kanban-card.colored`, CSS-Variable `--project-color`). Oben statt
      links, weil der linke Streifen die Spalte „Rückfrage“ markiert. Auch in der Projektansicht (bekommt dafür `nodes`).
- [x] Kanban pro Projekt (02.12.): Umschalter Liste/Kanban, Aufgaben in `tasks.json`, Start legt Worktree
      `<repo>/.worktrees/<name>` auf Branch `ai-cockpit/<name>` an (`.git/info/exclude`), Claude bekommt die Aufgabe als
      erste Nachricht. Ohne Git direkt im Projektordner. „Übernehmen“ = `git merge --no-ff` in den aktuellen Branch des
      Haupt-Repos + Worktree/Branch entfernen; Löschen verwirft Worktree und Branch.
- [x] Aktualisieren per Button (02.12.): Fingerabdruck des Quellcodes beim Bauen eingebettet (`build.rs`), Prüfung
      beim Start/alle 10 min/Fensterfokus, Bauen im Hintergrund mit Live-Ausgabe, Neustart tauscht das `.app`-Paket
      per Hilfsskript (mit Rückfallebene) und setzt Sitzungen fort. Nur Produktivversion.
- [x] Fix (02.12.): Sitzungen erben keine Claude-Variablen mehr (`CLAUDECODE`, `CLAUDE_CODE_*` …), wenn die App aus einer
      Claude-Sitzung heraus gestartet wurde. Sonst hielt Claude sie für Unter-Sitzungen, speicherte keinen Verlauf,
      und nach dem Update-Neustart begannen sie leer statt fortgesetzt zu werden.
      Geprüft (02.12.): Nach dem Update um 12:27 bekommt eine in der Produktivversion neu gestartete Sitzung ihre
      Verlaufsdatei `~/.claude/projects/<ordner>/<claudeId>.jsonl`. Hinweis: Claude legt die Datei erst nach der
      ersten Nachricht an – Sitzungen ohne Eingabe haben noch keine.
      **Noch prüfen:** ob eine solche Sitzung ein weiteres Update übersteht (Ereignis `SessionStart` mit
      `source: resume` statt `startup` in `events/<id>.jsonl`).
- [x] Vertrauensfrage beim Start als Rückfrage (02.12.): Claude fragt bei unbekannten Ordnern (auch `--add-dir`,
      Antwort gilt nur für die Sitzung), ob man ihnen vertraut, und meldet sich vorher nicht per Hook. Die Sitzung
      stand deshalb unauffällig auf „startet“. Jetzt erkennt der Kern die Frage am Bildschirmtext (`shows_trust_prompt`).
- [x] Zusatzordner-Frage automatisch bestätigen (07.12.): Claude fragt bei verknüpften Zusatzordnern (`--add-dir`), die
      nicht als vertrauenswürdig gespeichert sind, in jeder Sitzung neu („Your answer holds for this session“). Der Kern
      antwortet jetzt selbst mit ↓ + Enter („Yes, add it“, `add_dir_step`). Getestet gegen Claude Code 2.1.337 mit zwei
      Zusatzordnern. Zu frühe Tasten verwirft Claude, daher 800 ms Wartezeit. Die Frage zum Startordner bleibt bewusst
      eine Rückfrage (einmalig je Ordner, Sicherheitsentscheidung). Hängt von Claudes Bildschirmtext ab: Ändert Claude
      ihn, erscheint die Frage wieder als Rückfrage (kein Fehlverhalten, nur nicht mehr automatisch).
- [x] Kanban reagiert sofort, auch unter Windows (08.12.): Nach einem Klick passierte lange nichts, weil das Board
      erst nach dem Neuladen der Aufgaben umsprang und der Kern dabei je Aufgabe nacheinander zwei Git-Aufrufe machte
      (unter Windows langsam). Jetzt: Git-Prüfungen parallel, restliche Kanban-Befehle und „Sitzung schließen“ nicht
      mehr auf dem Haupt-Thread, sofortige Rückmeldung auf der Karte (Kreisel, gesperrte Buttons, Karte steht schon in
      der Zielspalte, Druckeffekt), überholte Listen werden verworfen. Offen: auf echtem Windows ausprobieren
      (geprüft nur mit Typprüfung, Build und `cargo test` auf dem Mac).
- [x] Fix (15.12.): Kanban-Karten springen nach einem Klick nicht mehr hin und her (vor allem unter Windows). Die
      vorläufige Zielspalte endete mit der ersten neuen Aufgabenliste, auch wenn die Sitzungsliste noch fehlte: Beim
      Start sprang die Karte „In Arbeit“ → „Prüfen“ → „In Arbeit“, und die neue Sitzung stand kurz zusätzlich als
      „Sitzung ohne Aufgabe“ da (doppelt). Jetzt gilt die Zielspalte, bis die Daten die Karte dort zeigen; die Sitzung
      einer startenden Aufgabe wird nicht doppelt gezeigt; überholte Sitzungslisten werden verworfen.
      Offen: auf echtem Windows ausprobieren (geprüft mit Typprüfung und Build auf dem Mac).
- [x] Kanban zeigt alle Sitzungen (07.12.): Sitzungen ohne Aufgabe erscheinen als eigene Karten (Terminal-Symbol)
      in der Spalte ihres Status (arbeitet → In Arbeit, Rückfrage, fertig → Prüfen, beendet → Erledigt), im Projekt-
      und im Gesamt-Board („Alle Aufgaben und Sitzungen“). Klick öffnet das Terminal rechts, ✕ beendet/entfernt.
      Entscheidung: nicht in „Offen“ und nicht verschiebbar, die Spalte ergibt sich allein aus dem Status.
      Offen: nur per Typprüfung/Build geprüft, in der Dev-App noch nicht ausprobiert.
- [x] Kanban: Repo ohne Commit (02.12.): Start legt den ersten Commit „Erster Stand“ automatisch an
      (ohne Rückfrage; ohne Git-Identität als „AI-Cockpit“), dann den Worktree.
- [x] Kanban: Konflikte beim Übernehmen (02.12.): Die Meldung war leer, weil Git Konflikte auf stdout meldet. Jetzt
      nennt die App die betroffenen Dateien und lässt auf Wunsch Claude in der Aufgabe `main` hineinholen, die
      Konflikte lösen und committen. Ursache ist meist die Doku (ROADMAP/BEDIENUNG), die jede Aufgabe mitpflegt.
- [x] Kanban: „Übernehmen“ nur bei Änderungen (02.12.): Ohne neue Commits und ohne offene Änderungen im Worktree
      verschwindet der Button, die Karte zeigt „keine Änderungen“ (`hasChanges`).
- [x] Moderne Symbole (02.12.): Emojis und Unicode-Zeichen in der Oberfläche durch einheitliche SVG-Strichsymbole
      ersetzt (`src/Icons.tsx`, Formen nach Lucide), die sich der Farbe des Schemas anpassen. Eigenes App-Symbol
      (dunkle Kachel mit drei Sitzungen in den Statusfarben) statt des Tauri-Standardlogos, Quelle `src-tauri/icons/app-icon.svg`.
      Menüleiste (◆ ?n ⟳n ✓n) bleibt Text.
- [x] Einheitliches App-Symbol (03.12.): Windows bekommt eine eigene Variante desselben Motivs ohne macOS-Rand
      und Schatten (`app-icon-windows.svg` → `icon.ico`), vorher wirkte es in Taskleiste/Mitteilungen klein und anders.
      Alle Größen erzeugt `scripts/icons.sh`. Update und `install.sh` melden das Paket bei macOS neu an
      (`lsregister -f`), damit Mitteilungen nicht das alte, zwischengespeicherte Symbol zeigen.
      Offen: Auf einem echten Windows-Rechner prüfen (erst ab dem nächsten Release sichtbar); Windows kann alte
      Symbole im eigenen Symbol-Cache noch eine Weile zeigen.
- [x] Windows-Unterstützung (02.12.): `platform.rs` bündelt die Unterschiede. Claude direkt statt über Login-Shell,
      Terminals in PowerShell, Hooks über `ai-cockpit.exe --hook` (unabhängig von Git Bash/cmd), Taskleisten-Symbol mit
      Tooltip statt Menüleisten-Text, Strg statt ⌘, Strg+C/V im Terminal, keine aufblitzenden Konsolenfenster.
      Update-Button nur macOS. `npm run app:build:windows` baut den Installer (NSIS). Windows-Kern per
      `cargo check --target x86_64-pc-windows-msvc` auf dem Mac geprüft (ohne Warnungen).
      **Noch offen:** Test auf einem echten Windows-Rechner (Start, Claude-Sitzung, Hook-Status, Kanban-Worktree,
      Prüfauftrag); falls Claude Hooks dort in PowerShell ausführt, braucht der Hook-Befehl ein vorangestelltes `&`.
- [x] Windows: Kanban-Worktree bei langen Pfaden (02.12.): `git worktree add` brach mit „Filename too long“ /
      „Could not reset index file to revision 'HEAD'“ ab (260-Zeichen-Grenze, Worktree liegt tiefer als das Repo).
      Git läuft unter Windows jetzt mit `core.longpaths=true` (Aufruf + Repo-Konfiguration); ein gescheiterter
      Versuch räumt Worktree und Branch wieder ab. Reste älterer Versuche („a branch named … already exists“):
      vorhandener Branch wird weiterverwendet, verwaister Worktree-Ordner entfernt (Test `worktree_trotz_resten_…`).
- [x] Windows: Aktualisieren per Button (02.12., ab 0.1.2): Prüft das neueste GitHub-Release (Umleitung von
      `/releases/latest`, 15 min Zwischenspeicher), lädt `AI-Cockpit-Windows-Setup.exe` und installiert beim Neustart
      still (`/S`) per PowerShell, danach Neustart. Version auf 0.1.2 gesetzt. **Noch offen:** Test auf echtem Windows
      (erst möglich, wenn nach 0.1.2 eine weitere Version veröffentlicht ist).
- [x] Landingpage + Installation (02.12.): `website/ai-cockpit.html` (im Stil der Firmenwebsite, nutzt deren CSS/JS),
      Installationsskript `website/ai-cockpit/install.sh` (`curl -fsSL https://comanu.de/ai-cockpit/install.sh | bash`:
      Version aus `latest.txt`, SHA-256-Prüfung, laufende App auf Nachfrage beenden, Tausch in `/Applications`, Hinweis
      falls Claude Code fehlt), `scripts/release.sh` (Universal-App als ZIP + `latest.txt`, `--upload` per scp).
      Skript lokal gegen eine Attrappe getestet (Erstinstallation, Update, falsche Prüfsumme). Seite im Browser geprüft
      (Desktop + schmal). Einstellungen zeigen bei installierter App statt Quellpfad den Hinweis auf den Befehl.
      Live seit 02.12.: Website-Commit `377b8a2` (comanu-website), Server-Volume
      Download-Ordner auf dem Webserver eingehängt, Release 0.1.0 (Universal, ad-hoc signiert) hochgeladen.
      Hinweis: Die Website-Dateien sind Kopien – Quelle bleibt `website/` hier, nach Änderungen ins Website-Repo kopieren.
- [x] Terminal dauerhaft und temporär (02.12.): „Terminal“ ist eine eigene Sitzung wie ein Chat (Status „Terminal“,
      eigenes Zeichen, zählt nicht mehr als „arbeitet“). Neu: temporäres Terminal per Button „Terminal“ / ⌘J (Strg+J) unten im
      Arbeitsbereich, im Ordner der angezeigten Sitzung (Worktree), minimierbar, nicht gespeichert; „Behalten“
      macht es dauerhaft.
- [x] Terminal-Button im Kanban (09.12.): Im Kopf einer Aufgabe/Sitzung im Board öffnet „Terminal“ ein temporäres
      Terminal als Popup (Ordner der Sitzung bzw. Worktree); Schließen (✕, Klick daneben, `exit`) beendet die Shell.
      Entscheidung: Escape schließt nicht (braucht das Terminal), nicht minimierbar/behaltbar – bewusst einfach.
      Offen: nur per Typprüfung/Build geprüft, in der Dev-App noch nicht ausprobiert.
- [x] projectfacts-Ticket als Aufgabe (09.12.): In den Einstellungen Adresse, Gerätebenutzer und Gerätepasswort
      eines projectfacts-Gerätezugangs hinterlegen (wird beim Speichern geprüft, `projectfacts.json`, 0600). Danach
      zeigt „+ Aufgabe“ den Button „Ticket“: Auswahl der **eigenen** offenen Tickets (Verantwortlicher = Benutzer des
      Gerätezugangs, Status mit Zuständigkeit ≠ „niemand“), die 60 zuletzt geänderten, Suche in projectfacts
      (`search*=`). Die Wahl füllt Titel `[Nummer] Betreff` und Beschreibung (Kunde, Kontakt, Projekt, Status, Text der
      ersten Anfrage, max. 4000 Zeichen). Entscheidungen: Zugang in einer Datei statt Schlüsselbund (läuft auch unter
      Windows, wie `remote.json`); Details nur für Tickets aus der eigenen Liste; Knopf nur sichtbar, wenn eingerichtet;
      nur lesend, am Ticket ändert das Cockpit nichts. Geprüft: Kern per Echttest (`cargo test pf_echt -- --ignored`)
      gegen eine echte Instanz, Typprüfung, Build. Offen: Oberfläche in der Dev-App ausprobieren; Ticket-Nummer als
      eigenes Feld der Aufgabe (z. B. Link zurück ins Ticket) und Rückmeldung ans Ticket wären mögliche nächste Schritte.
- [x] Ticketauswahl mit Vorschlägen und Filtern (15.12.): Oben bis zu 5 Vorschläge (höchste Priorität, dann früheste
      Fälligkeit), Dropdowns Priorität/Kunde/Projekt/Status und Sortierung nach Priorität. Der Kern liefert dafür
      Priorität, Fälligkeit und Projekt je Ticket. Entscheidungen: Vorschläge in der Ticketauswahl statt eigener
      Spalte „Backlog“ im Kanban (Tickets gehören keinem Cockpit-Projekt, eine Spalte stünde in jedem Board und müsste
      ständig projectfacts abfragen); berechnet auf den geladenen 60 zuletzt geänderten Tickets, weil die API nicht nach
      Priorität sortieren kann. Annahme: höhere Zahl = höhere Priorität (in projectfacts prüfen). Geprüft: Echttest des
      Kerns, `cargo test`, Typprüfung, Build. Nachtrag: Die Auswahl ist jetzt ein eigenes Fenster über dem Board – in
      der schmalen Kanban-Spalte war für Filter und Betreffs kein Platz (im Browser-Testaufbau geprüft).
      Offen: in der echten App ausprobieren; eigene Spalte „Backlog“ als Ausbau, falls gewünscht.
- [x] Rechtsklick auf einen Ordner (03.12.): „Neuer Unterordner“ (klappt den Ordner auf, Namensfeld sofort aktiv) und
      „Neues Projekt hier …“ (Assistent mit diesem Ordner vorausgewählt). Nur bei Ordnern, nicht bei Projekten.
      Technik: `onAdd` gibt bei Ordnern die neue Id zurück, damit die Seitenleiste direkt ins Umbenennen springt.
      **Noch offen:** in der Dev-App ausprobieren – bisher nur per `tsc` geprüft.
- [x] Projektbaum bedienbarer (02.12.): Klick auf den Namen eines ausgewählten Eintrags benennt ihn um (verzögert,
      Doppelklick geht weiter). Verschieben: Ablegen auf einem Projekt = in dessen Ordner, Ablageleiste „oberste Ebene“
      beim Ziehen, zugeklappte Ordner klappen beim Verweilen auf, ungültige Ziele werden nicht hervorgehoben.
      Rechtsklick-Menü: Umbenennen, Farbe …, Eine Ebene höher, Verschieben nach (alle Ordner), Löschen. Beim
      Zusammenführen mit den Projektfarben (die vorher direkt per Rechtsklick kamen) wurde die Farbwahl ein Menüeintrag;
      „Übersicht“ als Ablageziel für die oberste Ebene aus main bleibt erhalten.
      Entscheidungen: Umbenennen per Klick erst nach 0,45 s, damit ein Doppelklick nicht doppelt auslöst; Ablagezone
      wird erst nach dem Drag-Start eingeblendet, weil WebKit sonst das Ziehen abbrechen kann. Nur Frontend (`Sidebar.tsx`).
      **Noch offen:** in der App (`npm run app:dev`) ausprobieren – bisher nur per `tsc`, `vite build` und `cargo check` geprüft. Grenzen: Reihenfolge
      bleibt alphabetisch (Ordner vor Projekten), kein manuelles Sortieren; Menühöhe wird geschätzt, um am unteren
      Fensterrand nicht abgeschnitten zu werden; keine Tastaturbedienung (Enter/F2) zum Umbenennen.
- [x] Kanban: Rückfragen mit Auswahl direkt auf der Karte (02.12.): Fragen und Optionen aus `AskUserQuestion`
      (auch mehrere Fragen, Einfach-/Mehrfachauswahl) stehen auf der Karte und über dem Terminal der Aufgabe.
      Antworten weiterhin im Terminal; Antworten per Klick wäre ein möglicher nächster Schritt.
- [x] Kanban in der Gesamtübersicht (02.12.): Umschalter Liste/Kanban auch bei „Alle Sitzungen“. Das Board zeigt die
      Aufgaben aller Projekte, jede Karte mit Projektpfad (Klick öffnet das Projekt). Neue Aufgaben bekommen dort eine
      Projektauswahl. Kein Backend-Umbau nötig (`KanbanBoard` mit `project = null`).
      Entscheidung: dasselbe Board wiederverwenden statt eigener Übersichtskomponente, damit alle Aktionen
      (Starten, Abschließen, Nur zusammenführen, Konflikte) an einer Stelle gepflegt werden.
      Aufgaben gelöschter Projekte (bleiben in `tasks.json`) erscheinen dort als „(Projekt gelöscht)“ ohne Link und
      lassen sich löschen; Starten scheitert bei ihnen mit Meldung.
      **Noch offen:** in `npm run app:dev` ansehen (bisher nur Typprüfung); Kanban auch für Ordner (Bereiche) und
      ein Projektfilter im Gesamt-Board wären mögliche nächste Schritte.
- [x] Umschalter Liste/Kanban an fester Stelle (03.12.): steht links vor dem Titel (CSS `order: -1` in `.kanban-top`),
      damit er beim Wechsel zwischen schmaler Liste und breitem Board nicht nach rechts springt. Nur Symbole,
      Name als Tooltip, neben ▦ die Zahl offener Aufgaben.
      **Noch offen:** in `npm run app:dev` ansehen (bisher nur Typprüfung).

- [x] Kanban: Abschließen (02.12.): Button „✓ Abschließen“ in „Prüfen“ schickt Claude den Auftrag für ein
      vollständiges Review mit Commit; ist Claude fertig, führt das Cockpit den Branch zusammen und pusht den
      Ziel-Branch (Upstream bzw. `origin`). Fehler stehen auf der Karte und kommen als Mitteilung. Startnachrichten
      gehen jetzt auch beim Fortsetzen einer Sitzung (`initial_prompt` mit `--resume`). Tests: `pushen`,
      `abschluss_auftrag_einzeilig`. **Noch im echten Ablauf testen** (Dev-Version).
- [x] Download für Mac und Windows (02.12.): Workflow `.github/workflows/release.yml` baut bei einem Tag `v*` auf
      GitHub das `.dmg` (universal, ad hoc signiert) und den Windows-Installer (NSIS) und hängt sie mit festen Namen
      an ein Release. Mac weiter über `install.sh`/ZIP von comanu.de (siehe oben); Windows über feste Links:
      `https://github.com/comanuchristian/ai-cockpit/releases/latest/download/AI-Cockpit-macOS.dmg` und
      `…/AI-Cockpit-Windows-Setup.exe`. README-Abschnitt „Installation“ um Windows ergänzt (inkl. SmartScreen-Hinweis),
      Einstellungsdialog verlinkt bei heruntergeladenen Versionen auf die Releases.
      Landingpage `website/ai-cockpit.html`: Installieren mit Abschnitten „Mac“ und „Windows 10/11“ (Anker `#windows`), Windows-Button verlinkt auf
      GitHub-Releases (inzwischen ersetzt, s. „Windows-Download auf der Website repariert“), FAQ/Metadaten auf „macOS und Windows“. Im Browser geprüft (schmal).
      Erstes Release ausgelöst: `v0.1.1` (s. u.).
- [x] Windows-Download auf der Website repariert (02.12.): Der Button zeigte auf
      `github.com/…/releases/latest/download/AI-Cockpit-Windows-Setup.exe` → **404**, weil es noch kein Release gibt
      (Workflow und `main` sind nicht auf GitHub gepusht); zudem war die Live-Seite noch die alte Fassung ohne Windows.
      Jetzt wie beim Mac über comanu.de: `scripts/release.sh` holt den Installer aus dem GitHub-Release (oder
      `--windows <exe>`), lädt ihn als `AI-Cockpit-<Version>-windows-setup.exe` hoch und trägt `WIN_FILE` in `latest.txt` ein.
      Die Seite zeigt den Button nur, wenn `WIN_FILE` da ist, sonst „wird gerade bereitgestellt“.
      **Erledigt (02.12.):** Release **0.1.1** – Tag `v0.1.1` auf GitHub, erster Workflow-Lauf: Windows-Build grün
      (NSIS, ~8 Min.). Installer per `scripts/release.sh --upload --windows <exe>` auf comanu.de, Seite im Website-Repo
      (Commit `ccd740d`). Live: `latest.txt` mit `WIN_FILE`, Button „Für Windows herunterladen“ statt Hinweis.
      Entscheidung: neue Version 0.1.1 statt Windows zu 0.1.0 nachzureichen (gleicher Quellstand für beide Pakete).
      Tag sitzt auf dem Kanban-Branch-Commit (kommt per `merge --no-ff` unverändert nach `main`). GitHub-Release v0.1.1
      enthält zusätzlich `.dmg` und `.exe`. Ablauf/Abkürzung: `website/README.md`, „Neue Version veröffentlichen“.
      Offen: Installer auf einem echten Windows-PC testen; der Kanban-Branch liegt noch auf GitHub (kann gelöscht
      werden); Workflow-Warnung „Node.js 20 deprecated“ (Actions `@v4` bei Gelegenheit anheben).
      Grenze: Der Windows-Installer ist unsigniert (SmartScreen-Hinweis bleibt).
- [x] Release **0.1.5** (07.12.): Version angehoben (`package.json`, `tauri.conf.json`, `Cargo.toml`), Tag `v0.1.5`
      auf GitHub (Workflow baut `.dmg` + Windows-Installer), danach `scripts/release.sh --upload` für comanu.de.
      Enthält alles seit 0.1.4 (u. a. Fernsteuerung, Projektlogos, externe Laufwerke, Dev-Server im Kanban).
      Damit ist auch „Aktualisieren per Button“ unter Windows (ab 0.1.2) erstmals von einer älteren Version aus testbar.
      `package-lock.json` bewusst nicht angefasst (Wurzel-Version dort egal für `npm ci`).
- [x] Popup „Neu in Version X“ (15.12., ab 0.1.8): erscheint einmalig nach einem Update im Hauptfenster, je Funktion
      Text + Screenshot, „Außerdem“ für kleinere Verbesserungen; erneut über Einstellungen → Version → „Neu in dieser
      Version“. Inhalte in `src/whatsnew.ts`, Bilder in `src/assets/whatsnew/` (werden mitgebaut). Der Kern merkt sich die
      zuletzt gestartete Version (`last-version.txt`, `whatsnew.rs`); fehlt die Datei, aber es gibt Daten, war es ein
      Update von ≤ 0.1.7. Neuinstallation zeigt nichts. Wirkt damit gleich für Mac (Button, `install.sh`) und Windows
      (Installer). Screenshots entstehen im Browser mit nachgebildetem Kern (`@tauri-apps/api/mocks`) und neutralen
      Daten, die Handy-Ansicht aus der Web-App mit Beispielstand. Offen: Testaufbau für Screenshots als Skript ins Repo
      legen (diesmal nur vorübergehend angelegt).
- [x] Release **0.1.11** (17.12.): Animationen (Telio-Stil) und Vollbild-Korrektur; Tag `v0.1.11`, danach
      `scripts/release.sh --upload`. 0.1.10 wurde nur als GitHub-Release gebaut, nicht auf comanu.de geladen (0.1.11
      folgte direkt; das Popup zeigt beim Sprung von 0.1.9 beide Versionen).
- [x] **Spracheingabe** (18.12.): Mikrofon-Knopf im Chat (⌘⇧M) und bei Aufgaben, Erkennung offline mit Whisper
      (whisper.cpp über `whisper-rs`, Aufnahme mit `cpal`), Modelle bei Bedarf laden, Einstellungen „Spracheingabe“.
      Am Remotedesktop über durchgereichtes Mikrofon. Geprüft: `cargo test` mit und ohne Feature, echte Erkennung
      (`whisper_echt`: deutscher Satz per `say`, Modell base, 0,5 s), Intel-Teil der Mac-App baut, Probebau Mac + Windows bei GitHub (`check.yml`) grün, WebKit-Test des
      Ablaufs mit nachgestelltem Kern. **Offen:** echte Mikrofon-Aufnahme in der App (Mac und Windows/Remotedesktop),
      Mikrofon-Erlaubnis nach Updates aus dem Quellcode.
- [x] **Fix: Bauen mit Spracheingabe** (21.12.): `app:build` (Update-Knopf) scheiterte in whisper.cpp an
      `std::filesystem` (Mindest-macOS 10.13). Jetzt `minimumSystemVersion` 10.15 in `tauri.conf.json`;
      `tauri-voice.mjs` räumt den von CMake gemerkten alten Wert (CMakeCache) aus früheren Fehlversuchen weg.
- [x] **Aufgabe mit Skill starten** (18.12.): „Skill“ bei „+ Aufgabe“ und in der offenen Aufgabe; Startnachricht
      beginnt mit `/<skill>`. Geprüft: `cargo test` (Namensprüfung), WebKit-Test mit Beispieldaten (Auswahl,
      Anzeige auf der Karte), echter Claude-Start mit `/context` als Startnachricht führt den Befehl aus.
      Offen: Handy-Aufträge (`remote.rs`) haben noch keinen Skill.
- [x] **Sprachassistent schneller** (31.12.): Hauptursache war der Claude-Aufruf (6–10 s, lud Hooks, MCP-Server und
      CLAUDE.md mit). Jetzt ohne Ballast und vorgewärmt (~1,1 s), Satz wird schon in der Sprechpause erkannt, kürzere
      Endpause (~1,3 statt ~1,6 s). Vom Satzende bis zur Stimme rechnerisch ~3 statt ~9–13 s. Geprüft: `cargo test`,
      echte Aufrufe (`assistant_echt`, `warm_echt`, `vorab_echt`, `rufname_echt`). **Offen:** in der App mit echtem
      Mikrofon; Windows; ob die kürzere Endpause Sätze mit Denkpausen abschneidet (dann `SEG_END_MS` erhöhen).
      Beobachtet, schon vorher so: Folgt die Frage ohne Pause auf „Cockpit“, lässt Whisper den Namen bei künstlicher
      Stimme (`say`) manchmal weg, dann gilt der Satz als nicht gemeint.
- [x] Release **0.1.16** (31.12.): Sprachassistent schneller. Popup mit einem Screenshot (Chrome headless,
      nachgebildeter Kern, Beispieldaten). Auf comanu.de folgt sie direkt auf 0.1.13.
- [x] Release **0.1.15** (31.12.): „Gehört“ schon beim Sprechen, Büro-Ansicht, Einstellungen per Sprache, Ansagen,
      Korrektur „Andere reden nur“. Popup mit drei Screenshots (Chrome headless, nachgebildeter Kern, Beispieldaten).
- [x] Release **0.1.14** (23.12.): Suche in Liste und Kanban. Popup mit einem Screenshot (Chrome headless,
      nachgebildeter Kern, Beispieldaten Webshop/Kunde A/Verein).
- [x] Release **0.1.13** (23.12.): Sprachassistent, Spracheingabe, Aufgabe mit Skill, Anheften, Projektfarbe auf den
      Karten, Piper-Stimmen, MCP-Server ohne Rückfrage. Popup mit vier Screenshots (WebKit, nachgebildeter Kern,
      Beispieldaten Webshop/Kunde A/Verein). Erstes Release mit whisper.cpp (Feature `voice`) in Mac- und Windows-Build.
- [x] Release **0.1.12** (18.12.): Skills im Chat (Vorschläge, Übersicht), Windows-Start mit npm-Installation.
      Tag `v0.1.12` (erstes Release mit dem neuen Workflow: jeder Build lädt einzeln hoch), danach
      `scripts/release.sh --upload`.
- [x] **Windows: Start scheiterte mit „Der Befehl "C:\Program" …“** (18.12.): bei Claude Code aus npm
      (`claude.cmd` unter `C:\Program Files\…`) zerlegte `cmd.exe` die Befehlszeile. Jetzt wird das Ziel der
      `.cmd`-Datei direkt gestartet (`platform::claude_launch`), für Sitzungen und Archiv-Fragen. Geprüft:
      `cargo test` (npm-Datei auflösen, node daneben/im PATH, .exe-Ziel, unbekannter Aufbau), Rumpf auf dem Mac
      kompiliert (Windows-Check scheitert lokal an `llvm-rc`). **Offen:** auf einem Windows-Rechner mit npm-Installation
      bestätigen.
- [x] **Skills im Chat** (18.12.): „/“ schlägt neben den Befehlen alle Skills und eigenen Befehle vor (Projekt,
      persönlich, Plugins – `skills.rs`); Übersicht „Skills“ unten rechts mit Erklärung, Suche und „Verwenden“.
      Geprüft: `cargo test` (Kopf lesen, Quellen/Vorrang, Plugins an/aus), Echttest gegen die eigene Einrichtung
      (`cargo test skills_echt -- --ignored --nocapture`), Oberfläche in WebKit mit nachgebildetem Kern. **Offen:**
      Aufruf `/skill …` per Einfügen in der echten App bestätigen.
- [x] **Release-Workflow robuster** (17.12.): Jeder Build (Mac, Windows) legt das GitHub-Release an bzw. ergänzt es
      selbst; der gemeinsame Release-Schritt entfiel. Vorher fiel das ganze Release aus, wenn der Mac-Build in GitHubs
      Warteschlange abgebrochen wurde (0.1.8, 0.1.10) – Windows-Geräte bekamen dann kein Update. Wirkt ab dem nächsten
      Tag.
- [x] **Bewegung** (17.12.): Hover/Animationen nach Telio-Vorbild, zentral am Ende von `App.css` (Knöpfe heben sich,
      Symbole federn, Listeneinträge rücken, Dialoge/Popups/Chat-Einträge gleiten herein, Rückfrage-Knöpfe leuchten);
      `prefers-reduced-motion` schaltet ab. Geprüft in WebKit (Playwright).
- [x] **Vollbild auf dem Mac** (17.12.): Schreibmarke und Hover fehlten im Vollbild. Vermutete Ursache: Web-Ansicht ist
      nach dem Wechsel nicht mehr First Responder, WebKit hält die Seite für inaktiv. Abhilfe: `on_window_event` in
      `lib.rs` ruft bei `Focused(true)`/`Resized` `Webview::set_focus` (= `makeFirstResponder`). **Offen:** in der
      echten App im Vollbild bestätigen.
- [x] Release **0.1.10** (17.12.): Version angehoben, Tag `v0.1.10` auf GitHub (Workflow baut `.dmg` + Windows-Installer),
      danach `scripts/release.sh --upload` für comanu.de. Enthält Chatfenster wie in VS Code (Kopieren an Code und
      Befehlen, Kürzel, @-Dateisuche, Dateien im Editor, Diff, Gedanken, Zurückspulen, Reiter).
- [x] Release **0.1.9** (17.12.): Version angehoben, Tag `v0.1.9` auf GitHub (Workflow baut `.dmg` + Windows-Installer),
      danach `scripts/release.sh --upload` für comanu.de. Enthält Chatfenster, Markieren = kopieren, Modell/Modus beim
      Start, Ticket-Filter Kanal/Status, Ticket-Titel mit Modul, kürzere Karten, Navigationsleiste im Cockpit-Browser.
- [x] Release **0.1.8** (15.12.): Version angehoben, Tag `v0.1.8` auf GitHub (Workflow baut `.dmg` + Windows-Installer),
      danach `scripts/release.sh --upload` für comanu.de. Enthält Ticket-Vorschläge/Filter, Cockpit-Browser unter Windows,
      Handy-Funktionen (Rückfragen beantworten, archivieren, erledigt), Kanban-Fix und erstmals das Popup.
- [x] Release **0.1.6** (08.12.): Version angehoben, Tag `v0.1.6` auf GitHub (Workflow baut `.dmg` + Windows-Installer),
      danach `scripts/release.sh --upload` für comanu.de. Enthält u. a. Kanban als Balken, sofortige Rückmeldung im
      Kanban (Windows), Relay fest auf relay.comanu.de, automatische Zusatzordner-Frage.
- [x] Release **0.1.7** (15.12.): Version angehoben, Tag `v0.1.7` auf GitHub (Workflow baut `.dmg` + Windows-Installer),
      danach `scripts/release.sh --upload` für comanu.de. Enthält u. a. projectfacts-Ticket bei neuer Aufgabe,
      Terminal-Popup im Kanban, Cockpit-Browser je Sitzung, erledigte Aufgaben archivieren, anklickbare Schritte im
      Projekt-Assistenten.
- [x] Kanban als Säulen oder Balken (08.12.): Zweiter Umschalter in der Kanban-Kopfzeile. *Balken* legt die Spalten
      untereinander, Karten darin nebeneinander (umbrechend, mind. 200 px). Entscheidung: eine Einstellung für alle
      Boards (nicht je Projekt), gespeichert in localStorage wie die Liste/Kanban-Wahl. In der App geprüft (15.12.).
- [x] Kanban: Dokumentieren vor dem Übernehmen (02.12.): „Übernehmen“ führt nicht mehr sofort zusammen, sondern
      schickt Claude zuerst den Auftrag, alles aus der Sitzung nach den Vorgaben des Projekts zu dokumentieren
      (Roadmap, Bedienung, Technik, Entscheidungen, offene Punkte) und zu committen; danach führt das Cockpit zusammen
      (ohne Push). Läuft über denselben Ablauf wie „Abschließen“ (`finishMode`), dessen Auftrag jetzt ebenfalls
      ausdrücklich die Doku enthält. Konflikte beim Zusammenführen merkt sich die Aufgabe (`conflicts`); die Karte zeigt
      dafür den Button „Konflikte lösen“. Nebenbei: nicht committete Änderungen blockieren das Übernehmen nicht mehr,
      weil Claude sie mitcommittet. Test: `uebernehmen_auftrag_dokumentiert`. **Noch im echten Ablauf testen** (Dev-Version).
- [x] Kanban: „Übernehmen“ heißt jetzt „Nur zusammenführen“ (02.12.): Der alte Name klang wie „Abschließen“, der
      Unterschied (kein Review, kein Push) war nicht erkennbar. „Abschließen“ bleibt der hervorgehobene Hauptbutton,
      „Nur zusammenführen“ ist eine kleine, unterstrichene Nebenoption (CSS-Klasse `subtle`). Ablauf unverändert.
- [x] Kanban: Sitzung erledigter Aufgaben schließen (03.12.): Button „Sitzung schließen“ in der Spalte „Erledigt“
      (Karte und Detailkopf), auch ohne Zusammenführen. Ruft nur `close_session` auf; Worktree, Branch und Gespräch
      bleiben, damit „Nur zusammenführen“ bzw. Wieder öffnen später noch geht. Rückfrage nur, wenn die Sitzung noch läuft.
      Offen: nur per Typprüfung geprüft, in der Dev-App noch nicht ausprobiert.
- [x] Projekte farblich markieren (02.12.): Farbe je Ordner/Projekt (`color` in `projects.json`, 11 feste Farben),
      Auswahl per Rechtsklick → „Farbe …“ im Baum oder in der Projekt-/Ordneransicht, Projekte erben die Farbe ihres Ordners.
      Sichtbar am Baumsymbol, als Streifen an Sitzungs- und Archivzeilen, im Kopf der Sitzung und in der
      Kanban-Gesamtübersicht als eingefärbtes Projektsymbol (kein Streifen, den nutzt dort die Spalte „Rückfrage“).
      Noch nicht in der Menüleiste (Sitzungsmenü; die Tauri-Menüs bieten keine Textfarben).
      Entscheidung: feste Palette statt Farbwähler und unabhängig vom Farbschema, damit ein Projekt überall gleich
      aussieht; Anzeige als Streifen, damit sie nicht mit den Statusfarben (Punkt) verwechselt wird.
      Test: `farbe_optional_und_abwaertskompatibel` (`store.rs`). Nur per Typprüfung/Tests geprüft, **noch in der
      Dev-Version ansehen** (hell + dunkel).
- [x] Bilder per ⌘V einfügen (02.12.): Bild aus der Zwischenablage → Temp-Datei (`paste.rs`), ins Terminal kommt der
      Pfad (bracketed paste), Claude Code macht daraus einen Bild-Anhang. Entscheidung: Pfad statt ^V an Claude
      weiterzureichen, weil das auch in Terminals, unter Windows und ohne Claudes Zwischenablage-Zugriff funktioniert;
      Text in der Zwischenablage hat Vorrang. Tests in `paste.rs`. **Noch in der Dev-Version ausprobieren**
      (liefert WKWebView das Bild im `paste`-Ereignis? erkennt Claude den Pfad?).
      Grenzen: Bilder über 30 MB werden abgelehnt; in Finder kopierte Bild*dateien* kommen als Text (Dateiname) an,
      nicht als Bild; unbekannte Bildformate werden als `.png` gespeichert.
- [x] Screenshots in Kanban-Aufgaben (02.12.): ⌘V im Titel- oder Detailfeld („+ Aufgabe“ und Bearbeiten) legt das Bild
      dauerhaft unter `<Datenordner>/task-images/` ab und fügt `[Bild: <pfad>]` in die Details ein; Vorschau mit
      Vergrößern/Entfernen (`src/TaskImages.tsx`), Karte zeigt „[Bild]“. Startnachricht bittet Claude, die Bilder mit
      Read anzusehen. Entscheidung: eigener Ordner statt Temp, weil Aufgaben oft erst Tage später starten; Pfad als
      Text statt Anhang-Feld, damit `tasks.json` unverändert bleibt und Claude die Bilder ohne Sonderweg bekommt.
      Aufräumen: Bilder, die keine Aufgabe mehr enthält, nach 1 Tag Schonfrist (bei Anlegen/Ändern/Löschen).
      Tests: `bildpfade_aus_beschreibung`, `raeumt_nur_unbenutzte_aufgabenbilder_weg` (`paste.rs`).
      **Noch in der Dev-Version ausprobieren.** Grenzen: wie beim Terminal (30 MB, Finder-Dateien kommen als Text);
      laufende Sitzungen bekommen neue Bilder über ⌘V im Terminal.
- [x] Nutzung des Abos anzeigen (02.12.): Unten in der Seitenleiste „Claude-Nutzung“ mit Balken für das
      5-Stunden-Fenster und die Woche (aufgeklappt alle Grenzen, „noch x % frei“, Zurücksetz-Zeitpunkt, Aktualisieren).
      Quelle: derselbe Dienst wie `/usage` (`api/oauth/usage`) mit der Anmeldung von Claude Code (Schlüsselbund bzw.
      `~/.claude/.credentials.json`), Abfrage per `curl`, 60 s Zwischenspeicher, Oberfläche alle 5 min/bei Fokus.
      Entscheidung: abgelaufene Tokens nicht selbst erneuern (würde Claude Code abmelden), stattdessen Hinweis.
      Tests: `grenzen_aus_antwort`, `anmeldedaten_lesen` (`usage.rs`). Review: Zeitangaben mit Mikrosekunden werden
      vor dem Parsen gekürzt (WebKit lehnt sie sonst ab).
      **Noch offen:** echte Abfrage in `npm run app:dev` prüfen (in der Entwicklungssitzung war der Zugriff auf den
      Schlüsselbund gesperrt, deshalb nur mit Beispielantwort getestet; evtl. fragt macOS beim ersten Mal nach
      Schlüsselbund-Zugriff). Mögliche Erweiterung: Prozent auch in der Menüleiste.
- [x] Sitzungen umbenennen (03.12.): Doppelklick auf den Titel (Sitzungsliste oder Kopfzeile über der Sitzung) oder
      Stift-Symbol; Enter speichert, Esc bricht ab. Kern: `rename_session` (speichert in `sessions.json`, meldet
      `sessions-changed`, aktualisiert Menüleiste und Titel eines eigenen Fensters). Claude bekommt den neuen Namen
      beim nächsten Fortsetzen über `--name`, die laufende Claude-Sitzung behält ihren internen Namen.
      Entscheidung: Archiveinträge behalten den Titel vom Zeitpunkt des Archivierens; Kanban-Karten zeigen weiter
      den Aufgabentitel. Review: Namen werden im Kern bereinigt (Steuerzeichen → Leerzeichen, höchstens 120 Zeichen,
      leer = Fehler; Test `sitzungsname_bereinigen`), weil sie in Menüleiste, Fenstertitel und `--name` landen.
      Übergabe an Claude ist unkritisch (`"$@"`, kein Shell-Quoting). **Noch in der Dev-Version ausprobieren**
      (geprüft: `tsc`, `cargo test`).
- [x] Kanban ohne „Keine Rückmeldung“ unter Windows (03.12.): Die Git-lastigen Kanban-Befehle (`list_tasks`,
      `start_task`, `resolve_conflicts`, `merge_task`, `finish_task`, `delete_task`) liefen synchron auf dem
      Haupt-Thread, der auch das Fenster zeichnet. Unter Windows dauern Worktree anlegen und `git status` je Aufgabe
      (bei jedem `tasks-changed`) oft Sekunden – das Fenster fror ein. Jetzt laufen sie über `off_main`
      (`spawn_blocking`) im Hintergrund; ein Sperrschloss `TASK_OPS` arbeitet Starten/Abschließen/Löschen
      nacheinander ab, damit z. B. ein Doppelklick keinen zweiten Worktree anlegt. **Noch unter Windows ausprobieren**
      (geprüft: `cargo test`, `tsc`).
- [x] Kanban: „Abschließen“ und „Nur zusammenführen“ ausgebaut (03.12.): Wie eine Aufgabe abgeschlossen wird
      (Review, Doku, Commit, Zusammenführen, Push), entscheidet jeder selbst mit dem Workflow seines Projekts in der
      Sitzung bzw. in den Vorgaben für Claude. Entfernt: Buttons „Abschließen“, „Nur zusammenführen“, „Konflikte lösen“,
      „Abbrechen“ und im Kern `finish_task`, `merge_task`, `resolve_conflicts`, `cancel_finish`, `on_session_status`,
      `push` (samt Tests `pushen`, `abschluss_auftrag_einzeilig`, `uebernehmen_auftrag_dokumentiert`). Die
      Startnachricht nennt jetzt Branch, Ausgangs-Branch und Haupt-Repo und verweist für den Abschluss auf die Vorgaben
      des Projekts. Neu: `workflow.rs` prüft vor dem ersten Start einer Aufgabe (nur Git-Projekte), ob CLAUDE.md,
      AGENTS.md, Skills usw. Committen, Zusammenführen und Pushen beschreiben; sonst Hinweis mit fehlenden bzw.
      eingeschränkten Schritten (z. B. „Pushes nur auf Anweisung“) und Vorschlag für die `CLAUDE.md`, Buttons
      „Trotzdem starten“/„Abbrechen“ (einmal je Projekt bis zum App-Neustart). Löschen warnt nur noch bei Änderungen,
      die nicht im Haupt-Repo sind. Entscheidung: Stichwortprüfung statt Claude im Hintergrund zu fragen – schnell,
      kostenlos, vorhersagbar; dafür kann sie sich irren (z. B. „nicht vergessen zu pushen“ gilt als Einschränkung).
      Bewertet wird je Absatz/Listenpunkt, Tabellenzeilen zählen nicht. Am echten Repo geprüft: meldet
      Commit/Push „nur auf Anweisung“ und fehlendes Zusammenführen. Tests: `einschraenkungen`, `stichwoerter_und_absaetze`, `vollstaendiger_workflow`, `fehlende_und_eingeschraenkte_schritte`,
      `einbindungen_skills_und_global`, `ohne_git_kein_hinweis`. **Noch in der Dev-Version ausprobieren**
      (geprüft: `cargo test`, `tsc`). Mögliche Erweiterung: Hinweis auch im Projekt (nicht nur beim Start), Button
      „Vorschlag in CLAUDE.md übernehmen“.
      Review (04.12.): `@pfad.md`-Einbindungen mit Satzzeichen am Ende („siehe @docs/ABLAUF.md.“) werden jetzt erkannt;
      der Hinweis sagt bei eingeschränkten Schritten, dass die widersprechende Stelle mit angepasst werden muss
      (sonst zählt der neue Absatz zwar als „gefunden“, Claude hat aber zwei sich widersprechende Regeln).
      `cargo check --target x86_64-pc-windows-msvc` lief auf dem Mac nicht durch (`tauri-winres` braucht einen
      Windows-Ressourcen-Compiler) – Umgebungsproblem, der neue Code ist plattformneutral; Windows-Build über GitHub prüfen.
      Bekannte Grenze: Wörter wie „keine“/„nicht“ im selben Absatz machen einen Schritt zur Einschränkung, auch wenn sie
      sich auf etwas anderes beziehen („keine Rückfrage, einfach pushen“).
- [x] Cockpit-Browser je Sitzung (14.12.): Klick auf eine Server-Marke einer Kanban-Karte bzw. einen Port in „Läuft
      nebenher“ öffnet `http://localhost:<port>` in einem Fenster des Cockpits statt im Standardbrowser (Pfeil daneben:
      weiterhin Standardbrowser). Je Sitzung ein Fenster mit **eigenem Profil** (Cookies, Anmeldungen, Cache), das
      Schließen und Neustarts übersteht und mit der Aufgabe bzw. per Papierkorb gelöscht wird. Fenstertitel
      „Aufgabe · Seitentitel“, offene Fenster als Marke auf der Karte (Klick holt nach vorn). Entscheidungen: eigenes
      Fenster statt in die Kanban-Ansicht eingebettet (eingebettete Webviews sind in Tauri noch `unstable`, und ein
      eigenes Fenster lässt sich auf einen zweiten Monitor legen); Profil aus der Sitzungs-Id abgeleitet statt
      gespeichert (keine zusätzliche Datei); keine Kernrechte für die Fenster. Geprüft: `cargo test` (`browser::tests`),
      `tsc`, `vite build`.
      Windows (15.12.): Damit der Browser dort nutzbar ist, erkennt `processes.rs` Dev-Server jetzt auch unter Windows
      (`sysinfo` für Prozesse samt `AI_COCKPIT_SESSION`, `netstat` für Ports, `taskkill /T` zum Beenden); Fensterprofil
      über WebView2, Tastenkürzel mit Strg. Geprüft: `cargo check --target x86_64-pc-windows-msvc` auf dem Mac (mit
      Ersatz-`llvm-rc` aus dem Scratchpad, der nur die leere Ressourcendatei anlegt – reicht für `check`, nicht zum
      Bauen), Tests `windows_namen_und_netstat`, `windows_baum_bis_zur_sitzungsgrenze`.
      **Offen:** in der Dev-App ausprobieren (Fenster, Profiltrennung, Löschen); auf echtem Windows testen (Dev-Server
      aus Claudes Git-Bash erkannt? Umgebung lesbar? Profil löschbar?); Adresszeile/Zurück-Knöpfe; Claude kann den Cockpit-Browser
      nicht selbst steuern (chrome-devtools nutzt weiter Chrome) – mögliche Erweiterung: Bildschirmfoto/Konsole der
      Seite an die Sitzung geben; Profile nur beendeter Sitzungen ohne Aufgabe bleiben liegen.
- [x] Projektlogo als Symbol (03.12.): Projekte zeigen im Baum, im Kopf der Projekt-/Kanban-Ansicht und auf den
      Kanban-Karten ihr Logo statt des Würfelsymbols. Der Kern (`logo.rs`) sucht in den verknüpften Ordnern an üblichen
      Orten (`logo.*`, `public/logo.*`, `assets/logo.*`, Favicons, `src-tauri/icons/icon.png` …), dann frei bis Tiefe 3
      nach `logo*`-Bildern (ohne `node_modules`, `target`, versteckte Ordner). Höchstens 512 KB, SVG/PNG/WebP/JPG/ICO,
      als Data-URL an die Oberfläche. Ohne Logo: Monogramm (Anfangsbuchstaben, „Kunde A“ → „KA“) auf der Projektfarbe,
      ohne Farbe eine feste Farbe aus dem Namen. Eigenes Logo per Rechtsklick „Logo wählen …“ oder in der Projektansicht
      (Feld `logo` in `projects.json`), „Automatisch“ setzt zurück. Entscheidung: Monogramm statt eines geratenen
      Themensymbols, weil es jedes Projekt unterscheidbar macht. Neu gesucht wird beim Zurückkehren ins Fenster
      (höchstens einmal pro Minute).
      Review (05.12.): freie Suche auf 3000 Einträge begrenzt (Projekt auf riesigem Ordner, z. B. Benutzerordner,
      hätte sonst jede Minute viel Platte gelesen), Symlink-Ordner werden nicht betreten (keine Schleifen). Fehlt das
      selbst gewählte Bild später, wird wieder in den Ordnern gesucht. Lässt sich ein Bild nicht anzeigen (defektes
      SVG), erscheint das Monogramm statt einer leeren Fläche. Sicherheit: `project_logo` liest auch bei frei
      übergebenem Pfad nur Bilddateien (Endung) bis 512 KB; SVGs laufen über `<img>`, dort wird kein Skript ausgeführt.
      Grenzen: Gefundene Logos bleiben bis zum nächsten Neusuchen im Speicher (je Projekt höchstens ~700 KB als
      Data-URL); bei Logos in Weiß auf Transparent kann das Symbol im hellen Schema schlecht sichtbar sein.
      **Noch in der Dev-Version ausprobieren** (geprüft: `cargo test` inkl. 5 Logo-Tests, `tsc`, `vite build`).
- [x] Projekte auf externen Laufwerken (04.12.): Erkennung am Pfad (Mac `/Volumes/…`, Windows andere Laufwerke und
      `\\server\freigabe`), Laufwerkssymbol im Baum. Getrennt → Projekt ausgeblendet (Hinweiszeile unter dem Baum
      zum Einblenden, Einstellung „Externe Laufwerke“), Starten mit verständlicher Meldung gesperrt, Prüfaufträge
      warten. Sitzungen, deren Laufwerk beim App-Start fehlt, warten in `sessions.json` und laufen beim Anschließen
      weiter (Wächter alle 3 s, Ereignis `drives-changed`).
      Entscheidungen: Ausblenden statt Fehler, aber mit sichtbarem Zähler, damit nichts „verschwindet“ ohne Hinweis;
      automatisch erkannt statt Häkchen „extern“, weil der Pfad es eindeutig verrät. Laufende Sitzungen werden beim
      Abziehen nicht beendet (Claude könnte gerade schreiben).
      Review (05.12.): Wächter setzt wartende Sitzungen bei jeder Änderung fort, nicht nur bei „getrennt → da“
      (sonst blieben sie liegen, wenn das Laufwerk zwischen App-Start und erster Prüfung kam); `\\?\C:\…`-Pfade
      unter Windows nicht mehr fälschlich als Netzlaufwerk erkannt (Test ergänzt). Grenze: Wartende Sitzungen
      sind in der Oberfläche nur als Zahl im Projekt-Hinweis sichtbar und lassen sich nicht einzeln beenden.
      Review nach Zusammenführen mit main (07.12.): Projektlogos auf dem Laufwerk werden neu gesucht, sobald sich
      ändert, welche Laufwerke fehlen (vorher Monogramm bis zum nächsten Fensterfokus nach ≥ 1 min). Nicht bei jedem
      `drives-changed`, weil das auch bei jedem Speichern des Projektbaums kommt.
      **Noch offen:** mit echtem USB-Stick in `npm run app:dev` ausprobieren (geprüft: `cargo test`, `tsc`);
      Windows-Test; Netzlaufwerke, die beim Abfragen hängen, sind nicht abgefangen.
- [x] Abschluss-Workflow für Kanban-Aufgaben dieses Repos (07.12.): in `CLAUDE.md` beschrieben – Review, Korrektur,
      Tests (`tsc`, `vite build`, ggf. `cargo test`), Doku, Commit, `main` hereinholen, in `main` zusammenführen und
      pushen, ohne Rückfrage. Gilt nur für dieses Repo, nicht als Vorgabe des Produkts für andere Projekte.
- [x] Projekt anklicken zeigt sofort eine Sitzung (04.12.): die zuletzt in diesem Projekt gewählte, sonst die erste
      der Liste (`selectNode` in `App.tsx`, gemerkt im `localStorage` unter `ai-cockpit.lastSession`). Gilt für den
      Projektbaum und „Projekt öffnen“ im Kanban. Ohne Sitzungen bleibt die bisherige Ansicht. Entscheidungen:
      Rechtsklick (Kontextmenü) wählt das Projekt nur aus und wechselt die Sitzung nicht, damit z. B. Umbenennen
      nicht die laufende Ansicht wegreißt; Einträge gelöschter Projekte werden beim nächsten Speichern entfernt
      (Speicher bleibt begrenzt). Sitzungs-IDs überstehen den Neustart, die Auswahl also auch. **Noch in der
      Dev-Version ausprobieren** (geprüft: `tsc`, `vite build`).
- [x] Erledigte Aufgaben archivieren (14.12.): Archiv-Button auf erledigten Karten und „Alle archivieren“ in der
      Spalte „Erledigt“; archivierte Aufgaben sind ausgeblendet, der Filter „Archiv“ im Board-Kopf zeigt sie wieder
      (mit „Zurückholen“). Entscheidungen: eigenes Feld `archived` statt neuem Zustand, damit „Erledigt“ und
      „Wieder öffnen“ unverändert bleiben; Worktree/Branch bleiben (entfernt erst Löschen); laufende Sitzungen werden
      beim Archivieren nach Rückfrage beendet (Speicher); Filter global für alle Boards. Archivierte Aufgaben gehen
      nicht ans Handy. **Noch in der Dev-Version ausprobieren** (geprüft: `tsc`, `vite build`, `cargo test`).
- [x] Chat-Antworten als riesiger Kasten (23.12.): Die Klasse `.assistant` des Sprachassistent-Fensters
      (`height: 100vh`, Hintergrund) traf auch die Antworten im Chat (`chat-msg assistant`); jede Antwort wurde ein
      fensterhoher grauer Kasten. Umbenannt in `.assistant-window`. Geprüft: Nachbau des Chats mit echtem Gespräch
      im Browser, `tsc`, `vite build`.
- [x] MCP-Rückfrage in Worktrees (18.12.): „New MCP server found in this project“ erschien bei jeder Kanban-Aufgabe
      neu, weil Claude die Freigabe je Ordner speichert. Die Cockpit-Einstellungen (`claude-hooks.json`, per
      `--settings`) setzen jetzt `enableAllProjectMcpServers: true`. Geprüft: `cargo test`. Offen: unter Windows
      mit einer neuen Aufgabe bestätigen.
- [x] Onboarding zurück (10.12.): im Assistenten „Neues Projekt“ sind die erledigten Schritte oben (✓) jetzt
      Buttons und springen zu diesem Schritt zurück (Eingaben bleiben erhalten), zusätzlich zu „Zurück“ unten.
      **Noch in der Dev-Version ausprobieren** (geprüft: `tsc`, `vite build`).
- [x] Archivier-Vorschlag ansehen (07.12.): Klick auf den Namen einer zum Archivieren vorgeschlagenen Sitzung
      („Seit über einem Tag nicht angefasst“) öffnet sie rechts im Terminalbereich, wie ein Klick in der
      Sitzungsliste; die angesehene Zeile ist hervorgehoben. Ansehen zählt nicht als Eingabe, der Vorschlag bleibt
      also stehen, bis man archiviert, „Später“ oder „Nie“ wählt. Offen: nur per Typprüfung geprüft.

## Offene Organisation (Stand 02.12.2026)
- **GitHub:** öffentliches Repository seit 02.12.2026 (MIT-Lizenz).
- **Arbeitsweise seit 02.12.:** AI-Cockpit wird in AI-Cockpit entwickelt. Gearbeitet wird in der installierten
  Produktivversion `/Applications/AI-Cockpit.app` (gebaut am 02.12. per `npm run app:build`, dann nach `/Applications` kopiert).
  Getestet wird im Fenster „AI-Cockpit (dev)“ (`npm run app:dev`). Neue Produktivversion: in der App per Button
  „⬆ Update verfügbar“ (ab der ersten Version mit dieser Funktion; die allererste muss einmal von Hand gebaut und kopiert werden). Doku dazu in README (Abschnitt „Produktiv- und Entwicklungsversion nebeneinander“) und CLAUDE.md.
- **Werkzeuge** auf dem Mac installiert: Rust per rustup (`source ~/.cargo/env`), GitHub-CLI `gh`.
- **Community-Tool:** keine persönlichen Bereiche oder Beispiele (comanu usw.) in App oder README, nur neutrale Beispiele.
- **Verweis auf der Website des Entwicklers** (02.12., online): Abschnitt „AI-Cockpit“ in `produkte.html`
  (Anker `#ai-cockpit`) und Eintrag in `llms.txt` des Website-Repos. Ist das GitHub-Repo öffentlich, dort den
  Hinweis „erscheint in Kürze auf GitHub“ durch einen Link ersetzen.
- [x] Smartphone-Fernsteuerung, Ende-zu-Ende-verschlüsselt (03.12.): Vom Handy Kanban-Aufgaben anlegen (optional
      gleich starten), neue Sitzungen mit erster Nachricht starten, Claude in laufenden Sitzungen antworten, Stand aller
      Sitzungen und Aufgaben sehen. Kern `remote.rs`, Einstellungen → Smartphone (`RemoteSettings.tsx`, QR-Code).
      Entscheidungen: **Relay mit Abholen** statt direkter Verbindung (Rechner muss nicht aus dem Internet erreichbar
      sein; Long-Polling 25 s); P-256-ECDH + HKDF + AES-256-GCM (Rust: RustCrypto `p256` 0.13, `aes-gcm` 0.10,
      `hkdf` 0.12); Kopplungsdaten nur hinter `#` im QR-Link. Steuerzeichen aus Handy-Text werden entfernt, Text immer
      als „Einfügen“ gesendet. Getestet: `cargo test remote` (Verschlüsselung, Kopplung, Wiederholung/Alter).
      Relay-Server und Web-App liegen seit 15.12. im privaten Repo `ai-cockpit-relay` (dort auch Betrieb und Verlauf).
- [ ] Relay als Dienst mit Store-Apps (07.12., in Arbeit): fester Relay `relay.comanu.de` (nicht einstellbar),
      native Apps `mobile/ios` + `mobile/android` (Schnittstelle `mobile/PROTOKOLL.md`), verschlüsselte
      Push-Mitteilungen (Rückfrage / fertig) über APNs/FCM, Tarife beim Relay (kostenlos: 1 Gerät ohne Push; Pro:
      mehrere Geräte + Push), Kauf im Cockpit/auf der Website, die Handy-Apps zeigen keine Preise. Abo hängt am
      Postfach statt an einem Konto. Mehrere Rechner pro Handy gehen (Wechsel oben links bzw. unter *Mehr*).
      Offen: Test mit echten Geräten, Paddle live, Store-Einträge und Freigabe für alle. Betrieb: privates Repo.
- [x] iPhone-App übersichtlicher (09.12.): Tabs *Jetzt* (nur Rückfrage / fertig / arbeitet, kompakte Zeilen, Suche),
      *Projekte* (aktive oben, nach Ordnern gruppiert, Zähler, Projektseite mit Sitzungen + Aufgaben), *Aufgaben*
      (Projektfilter, Erledigte ausgelagert), Sitzung als eigene Seite mit Antwortfeld unten, „Neu“ als +-Knopf mit
      vorausgewähltem Projekt. Erledigtes verschwindet aus der Übersicht: beendet, Aufgabe erledigt/zusammengeführt,
      über 24 h „fertig“ ohne Reaktion, oder am Handy per Wischen ausgeblendet (kommt bei neuer Aktivität zurück).
      Fix: Aufgabe ohne Sitzung stand dauerhaft in „In Arbeit“, jetzt wie am Rechner „Prüfen“.
      Entscheidungen: alles nur in der App, kein Protokoll-Umbau; Ausblenden nur lokal (Archivieren vom Handy wäre ein
      neuer Auftragstyp). Getestet: `xcodebuild test` (neue Tests für Einordnung, Gruppierung, Suche), alle Ansichten
      im Simulator gegen lokales Relay + `Schein-Cockpit (Relay-Repo)` (Beispieldaten um Erledigtes ergänzt);
      Build 1.0.0 (2) zu TestFlight hochgeladen.
      15.12. erledigt: gleiche Struktur für Android und Web-App; neue Aufträge `archive` (Sitzung am Rechner
      archivieren), `taskDone` (Aufgabe erledigt), `answer` (Rückfrage mit Auswahl vom Handy beantworten – Tastenfolge
      live gegen Claude Code 2.1.347 geprüft: eine/mehrere Fragen, Einfach-/Mehrfachauswahl); im Kanban archivierte
      Aufgaben werden am Handy ausgeblendet. iOS-Build 1.0.0 (3) in TestFlight.
      Entscheidung (ändert die vom 03.12.): Rückfragen mit Auswahl doch vom Handy, weil Claude Code Ziffern direkt
      annimmt; abgesichert durch Abgleich der Fragetexte. Freitext und Erlaubnisfragen bleiben am Rechner.
      Offen: auf echten Geräten durchspielen (Antwort/Archivieren über das echte Cockpit, bisher nur Unit-Tests und
      Simulator/Schein-Cockpit); Android-Build in die Play Console laden; ab April 2027 iOS-Builds mit Xcode 27.
      Hängt an Claude Codes Bildschirmbedienung: Ändert sich die Tastenbelegung der Rückfrage, `answer_keys` anpassen.
- [x] Hintergrundprozesse in Aufgaben (07.12.): Dev-Server (Node, .NET, Python …) mit Port und Browser (z. B. Chrome
      per MCP), die eine Aufgabe gestartet hat, erscheinen als Marke auf der Karte und als Zeile „Läuft nebenher“ in der
      Aufgabe (Port öffnet den Browser, ✕ beendet). Löschen der Aufgabe beendet sie mit. Erkennung über die geerbte
      Umgebungsvariable `AI_COCKPIT_SESSION` (`processes.rs`), Abfrage alle 5 s.
      Entscheidung: Umgebung statt Prozessbaum, weil Claude Hintergrundbefehle in eigenen Shells startet, die sich
      lösen (Elternprozess 1) – über den Baum wären gerade die Dev-Server unsichtbar. Nur Prozesse mit Port und
      Browser, damit MCP-Server nicht stören.
      Geprüft: Tests (`processes.rs`) und Abfrage gegen echte Sitzungen (zwei `dotnet run`-Server mit Ports 5586/7217,
      ein von einer Sitzung gestartetes Docker). **Noch offen:** Oberfläche in `npm run app:dev` ansehen, Beenden im
      echten Ablauf testen; Windows seit 15.12. (siehe Cockpit-Browser); Prozesse, die die Variable bewusst löschen, bleiben unsichtbar.

## Nächste Schritte
1. **Praxistest im Alltag** und Feinschliff der Bedienung
2. **Hintergrunddienst:** Sitzungen sollen das Schließen der App überleben (wie der herdr-Server).
   Aktuell werden alle Sitzungen beim Beenden der App mit beendet.
3. **Geteilte Ansicht:** mehrere Sitzungen nebeneinander im Hauptfenster
4. **Frühere Claude-Gespräche eines Projekts** (außerhalb des Cockpits begonnen) anzeigen und fortsetzen
5. Weitere Agenten: Codex, Gemini CLI
6. Projekte aus vorhandenen `CLAUDE.md`-Strukturen importieren
7. Release-Build signieren/notarisieren (dann ZIP auch ohne „Rechtsklick → Öffnen“), GitHub Releases mit Tauri-Updater (Updates für die Community), Homebrew-Cask
8. Windows: Praxistest auf echtem Rechner, Update-Button für Windows, signierter Installer
9. **Mit dem Cockpit sprechen (Sprachassistent)** – Machbarkeit geprüft am 21.12., Konzept in
   [KONZEPT-SPRACHASSISTENT.md](KONZEPT-SPRACHASSISTENT.md): Fragen und Aktionen per Sprache, Cockpit erklärt, was
   passiert ist, und ignoriert Geräusche und Gespräche, die nicht ihm gelten. Ergebnis: machbar, in vier Stufen (Knopf →
   Aktionen mit Bestätigung → Gesprächsmodus mit VAD → freihändig). Baut auf Spracheingabe (`voice.rs`),
   Handy-Aufträgen (`remote.rs`) und Gesprächsdateien (`chat.rs`) auf. „Meint er mich?“ bleibt eine Einschätzung
   und ist nie ganz sicher. Entschieden (21.12.): Stimme offline; Modelltest Haiku/Sonnet/Opus je 6/6 richtig, Zeit 4–8 s (meist
   Startzeit von `claude`), Vorschlag Haiku. Entschieden: Variante B (schwebendes Fenster).
   **Stufe 1 umgesetzt (21.12.):** Assistent-Fenster (⌘⇧Leertaste in jedem Programm oder Mikrofon unten links),
   Fragen zum Stand per Sprache oder Tippen, Antwort wird vorgelesen (offline), Überhörtes blass. Nur lesend.
   Geprüft: `cargo test` (Lagebild, Antwort lesen, Stimmenwahl, Vorlesetext), Echttest gegen Claude
   (`cargo test assistant_echt -- --ignored`: Frage beantwortet in 6,1 s, Telefonsatz überhört in 4,6 s), Fenster in
   WebKit mit nachgebildetem Kern (Antwort, „Spricht“, „Überhört“). **Offen:** in der echten App ausprobieren
   (Kürzel aus anderem Programm, Mikrofon, automatisches Ende nach Sprechpause – Schwellen ggf. nachjustieren,
   Vorlesen); Windows-Vorlesen ungetestet; Dev- und Produktivversion teilen sich das Kürzel (wer zuerst startet).
   **Stufe 2 umgesetzt (21.12.):** Aktionen mit Bestätigung – Aufgabe anlegen (und starten), Sitzung starten,
   einer Sitzung schreiben, Rückfrage beantworten, archivieren, Aufgabe erledigt. Kern prüft Claudes Vorschläge und
   beschreibt sie selbst, ausgeführt erst nach „Ja“ (Knopf/gesprochen), gemeinsam mit den Handy-Aufträgen über
   `remote::perform`. Gefunden im Echttest: Claude setzt `bestaetigen` auch zu neuen Vorschlägen → zählt nur ohne
   neue Aktionen. Geprüft: `cargo test` (Vorschläge prüfen, Vorschlag gilt einmal), Echttest (Rückfrage → `rueckfrage`
   mit Auswahl 0, Aufgabe → `aufgabe` im richtigen Projekt, „Ja, passt so“ → bestätigt, Telefonsatz überhört), Fenster
   in WebKit (Karte, „Ja, bitte.“ führt aus). **Offen:** echte Ausführung aus der App (Rückfrage-Tasten, Aufgabe starten);
   ein „Ja“ an jemand anderen direkt nach „Soll ich …?“ würde als Zusage gelten (Karte zeigt aber vorher, was passiert).
   **Stufe 3 umgesetzt (21.12.):** Gesprächsmodus – nach jeder gesprochenen Antwort 7 s weiter zuhören, still
   aufhören, wenn nichts kommt; Sprache statt Lautstärke per Silero-VAD (0,9 MB, lädt von selbst), Tippen/Musik/Lüfter
   lösen nichts aus; Überhörtes hält höchstens 2× offen; „Pause“/„Danke, das war's“ ohne Claude. Geprüft: `cargo test`
   mit und ohne `voice`, `vad_echt` (Sprache ja; Stille, Rauschen, Klicken nein; 4 Prüfungen in 0,02 s), Muster für
   Ja/Nein/Pause/Ende (13 Beispiele), ganzes Gespräch in WebKit mit nachgebildetem Mikrofon (Frage → Antwort →
   weiterhören → Telefonsatz überhört → Nachfrage ohne Knopf → still beendet). **Offen:** mit echtem Mikrofon im
   Raum ausprobieren (VAD-Schwelle 0,5, Pause 1,2 s, Nachhören 7 s ggf. anpassen); Echo, wenn Lautsprecher sehr laut
   sind (Aufnahme startet erst nach dem Vorlesen, Nachhall kann aber kurz mitkommen).
   **Stufe 4 umgesetzt (21.12.):** freihändig mit Rufname (Standard aus, Rufname wählbar, 🎙 in der Menüleiste).
   Dauerzuhören im Kern: VAD schneidet Sprachstücke aus, Whisper offline, nur Sätze mit Rufname am Anfang gehen weiter.
   Geprüft: `rufname` (13 Fälle inkl. „Kokpit“, „Cock-Pit“, „Hey Cockpit“, „Das Cockpit im Flugzeug“ = nein),
   `rufname_echt` mit Datei (Rauschen + Telefonsatz + Klicken + „Cockpit, was ist gerade los bei mir?“ → genau zwei
   Stücke, beide richtig erkannt, 1,1 s mit Modell „base“), Fenster übernimmt die Frage (WebKit). **Offen:** mit
   echtem Mikrofon im Raum (Fehlauslöser, Rechenlast bei viel Gespräch im Raum, Akku), Windows ungetestet; ggf.
   kleineres Modell nur für den Rufname. Nächstes: schneller durch dauerhaften Claude-Prozess.
   **Rufname zuverlässiger (23.12.):** Ursachen, warum er oft nicht reagierte, gemessen mit `rufname_echt`: Während der
   Erkennung (3–10 s mit großem Modell) war er taub und verwarf alles; ein einzeln gerufener Name wurde falsch
   verstanden („Cockteach“, „Bitte“, „Kostik“); leise Rufe fielen weg; Name nach einem anderen Satz zählte nicht;
   getrenntes Mikrofon oder ein während der Aufnahme per Titelleiste geschlossenes Fenster machten ihn dauerhaft taub.
   Jetzt: Erkennung in eigenem Thread, Modell bleibt bis 60 s nach dem letzten Satz geladen, Vorbild mit dem Namen,
   Anhebung leiser Stücke, Mikrofon wird überwacht und neu geöffnet; auf Apple Silicon Erkennung auf der GPU (Metal,
   ca. 0,6 s, auch für die Spracheingabe). **Offen:** mit echtem Mikrofon im Raum
   (Headset-Wechsel, Ruhezustand), Windows; ähnlich Klingendes („Copilot“, „Komm mit“) kann wecken;
   „Hey Cockpit“ bei starkem Rauschen wird noch verfehlt („Helikopter“); Release-Build (universal) mit Metal bauen.
   **„Andere reden nur“ behoben (30.12.):** Diese Frage kam scheinbar von selbst beim Assistenten an. Whisper plapperte
   bei undeutlichen Lauten sein Vorbild (`wake_prompt`) nach. Halbsatz entfernt (Rufname im Vergleich mit
   `guete_echt` gleich gut erkannt), Nachgeplappertes verwirft jetzt `is_prompt_echo`. Test: `vorbild_nachgeplappert`.
   **Offen:** mit echtem Mikrofon ausprobieren.
   **Früher sehen, ob er gehört hat (31.12.):** Zwischenproben während des Sprechens; das Fenster zeigt „gehört“, bevor
   der Satz zu Ende ist. Gemessen mit `rufname_echt` (Apple Silicon, Dateien): „Cockpit, welche Sitzungen warten auf
   mich?“ nach 2,1 s statt 5,1 s, nur „Cockpit“ nach 2,1–2,7 s statt 3,3 s. Tests: `zwischenproben`, `frueh_gehoert`; Fenster
   im Browser mit nachgebildetem Kern (Frage, nur Rufname, Fehlalarm). **Offen:** mit echtem Mikrofon ausprobieren
   (Fehlalarme durch ähnliche Wörter, Rechenlast bei viel Gespräch im Raum).
   **Immer ansprechbar, nur mit Namen, meldet sich selbst (28.12.):** Mit Freihändig beginnt jede Anrede mit dem
   Rufname; das Nachhören ohne Namen entfällt (es schickte auch Gespräche im Raum an Claude). Ansagen: sagt laut
   Bescheid, wenn eine Sitzung fertig ist oder eine Rückfrage hat, sobald niemand redet; „Cockpit, sei still“ stoppt
   sie. Entscheidung: Kernaussage = erster Satz der Antwort, ohne eigenen Claude-Aufruf (kostet kein Kontingent).
   Geprüft: `cargo test` (Ansagetext, erster Satz), `tsc`, `vite build`. **Offen:** in der echten App anhören
   (Zeitpunkt, Länge, Häufigkeit); während des Vorlesens hört er weiter nicht auf den Namen.
   **Erkennung genauer (28.12.):** Umrechnung mit Tiefpass, Beam Search, Projekt-/Sitzungsnamen als Vorbild, Satzende
   erst nach 1,2 s Pause, Claude ordnet Verhörtes ähnlich klingenden Namen zu. Gemessen mit `guete_echt` (32 künstliche
   Aufnahmen mit Hall, Rauschen, leisem Pegel): 109 → 65–71 Wortfehler von 264, Fehlauslöser unverändert (1 von 32).
   Verglichen und verworfen: turbo q8 (kaum besser), large-v3 (61 statt 68, aber 1,3 statt 0,8 s), deutsches
   Turbo-Modell (78). **Offen:** mit echter Stimme messen.
   **Fix Release-Build mit Metal (28.12.):** `app:build` (und damit der Update-Knopf) scheiterte beim Linken
   (`___isPlatformVersionAtLeast` fehlt); `build.rs` bindet jetzt Apples `libclang_rt.osx.a` ein. Geprüft: `app:build`
   auf Apple Silicon. **Offen:** Universal-Build (`scripts/release.sh`).
   **Aufgaben ohne Sitzung (29.12.):** Der Assistent sieht offene, nie gestartete Aufgaben samt Beschreibung (im
   Lagebild vor den Sitzungen, eigene Obergrenzen) und kann sie nach „Ja“ löschen. Entscheidung: Gestartete Aufgaben
   löscht er nicht, weil Sitzung, Worktree und Branch mit verschwinden würden. Gefunden beim Messen: Mit dem längeren
   Prompt wiederholte Claude bei „Ja, passt so“ oft den Vorschlag, statt zu bestätigen (3 von 10 richtig); klarer
   formuliert wieder 10 von 10, und eine genaue Wiederholung zählt im Kern als Zusage. Geprüft: `cargo test`, `tsc`,
   `vite build`, Echttest `assistant_echt`. **Offen:** in der echten App ausprobieren.
   **Einstellungen per Sprache (29.12.):** Erscheinungsbild, Farbschema, Mitteilungen, externe Laufwerke und alles
   unter „Assistent“ lassen sich auf Zuruf ändern und abfragen. Entscheidung: gilt sofort, weil harmlos und leicht
   zurückzustellen („mach das rückgängig“); nur Freihändig einschalten und Rufname erst nach „Ja“. Geprüft:
   `cargo test` (Werte, Eintragen, Abgleich mit `theme.ts`/`themes.ts`), Echttest gegen Claude (dunkel, Mitteilung aus,
   Rufname, Frage nach dem Farbschema), `tsc`, `vite build`. **Offen:** in der echten App ausprobieren; Sprache und
   Modell der Spracheingabe (liegen im localStorage) gehen nur im Dialog.
   **Sitzungen öffnen (31.12.):** „Zeig mir die Login-Sitzung“ zeigt sie sofort im Hauptfenster. Entscheidung: ohne
   Rückfrage, weil es nichts ändert. Dabei behoben: Im Kanban blieb eine Sitzung aus dem Menüleisten-Menü unsichtbar,
   jetzt öffnet sich ihre Karte. Geprüft: `cargo test`, `tsc`, `vite build`, Echttest gegen Claude (`assistant_echt`:
   öffnen bzw. nur nachfragen), Chrome headless mit nachgebildetem Kern (Liste, Büro, Kanban je Projekt und gesamt,
   Projektwechsel). **Offen:** in der echten App mit Mikrofon; archivierte Sitzungen öffnen.
   **Stimme wählbar (21.12.):** Einstellungen → Assistent → Stimme: installierte Systemstimmen (Premium/Erweitert
   zuerst), „Probe hören“, „Systemeinstellungen öffnen“ zum Laden kostenloser Premium-Stimmen (z. B. Anna (Premium)),
   Liste wird beim Zurückkehren neu gelesen. Gewählte, aber fehlende Stimme → automatisch. Geprüft: `cargo test`
   (`stimme_waehlen` mit echten macOS-Namen wie „Eddy (Deutsch (Deutschland))“), Link in macOS 26 öffnet
   „Lesen & Sprechen“. **Offen:** Premium-Anna laden und in der App auswählen/anhören (Download nur per Hand in den
   Systemeinstellungen); Auswahl unter Windows.
   **Piper-Stimmen (23.12.):** natürlichere Offline-Stimmen zum Herunterladen (Thorsten high/medium, Ramona,
   Kerstin; CC0) über sherpa-onnx 1.13.8 (Piper-Mac-Paket defekt, sherpa-onnx 2.x ohne espeak). Gemessen für einen
   Satz von 6–7 s: Thorsten medium 0,2 s, high 1,3 s Rechenzeit (int8-Varianten auf dem Mac langsamer, nicht genommen).
   Geprüft: `cargo test` (Katalog, Argumentschutz), `piper_echt` (Auspacken der echten Archive, Vorlesen mit Thorsten,
   Programm endet von selbst), `cargo check --features voice`, `tsc`, `vite build`. **Offen:** Laden und Auswahl in der
   echten App (Fortschritt, Abbrechen), Klang/Tempo im Alltag, englische Piper-Stimme, Windows.

## Wünsche aus der Praxis (Feedback-Gespräch 16.12.2026)
Aus einer Vorführung mit einem Nutzer, der täglich mit Ticket-Aufgaben arbeitet. Umgesetzt am 16.12.
(Priorität laut Entwickler: Chatfenster zuerst).
- [x] **Chatfenster statt Terminal** (16.12.): Claude-Sitzungen erscheinen als Chat (Umschalter Chat | Terminal,
      gilt überall). Liest Claudes Gesprächsdatei, schreibt in dieselbe PTY-Sitzung; Rückfragen per Knopf,
      Erlaubnisse mit Erlauben/Ablehnen, Stopp, Modellwechsel (`/model`), Modus weiterschalten. Technik und Grenzen in
      ARCHITEKTUR.md („Chatfenster“). Entscheidung: **Ansicht über dem bestehenden PTY** statt Claude im
      Stream-JSON-Modus – Hooks, Fortsetzen, Handy und Terminal bleiben unverändert, und man kann jederzeit ins Terminal.
      Geprüft: `cargo test` (Leser, Begrenzung, Kürzen), Echttest gegen ~40 echte Gesprächsdateien
      (`cargo test chat_echt -- --ignored`), Oberfläche im Browser mit nachgebildetem Kern (Chat, Rückfrage,
      Erlaubnis, Ticketauswahl). **Offen:** in der echten App ausprobieren, vor allem „Erlauben“ (Enter auf der
      vorausgewählten ersten Möglichkeit) und „Ablehnen“ (Esc) bei Erlaubnis- und Plan-Abfragen; Anzeige des Modus nach
      „wechseln“ (Claude schreibt den neuen Modus erst mit der nächsten Nachricht in die Datei).
- [x] **Markieren = kopieren** (16.12.): im Chat und im Terminal; kurze Bestätigung „Kopiert“. Nicht in Eingabefeldern.
- [x] **Chatfenster wie in VS Code** (17.12.): Antworten als Fließtext, eigene Nachrichten als Kasten, Arbeitsschritte
      als Punktliste, Inhalt mittig begrenzt. Kopieren per Klick: Codeblöcke (Kopfzeile mit Sprache + „Kopieren“),
      `Code` im Text, Nachrichten, Bash-Befehle der Arbeitsschritte. Kürzel nach VS-Code-Vorbild: ↑/↓ frühere
      Nachrichten, „/“-Befehlsvorschläge, Esc stoppt, Umschalt+Tab Modus, Büroklammer hängt Dateien als `@Pfad` an;
      Übersicht über das Tastatur-Symbol. Geprüft: `tsc`, `vite build`, Ansicht im Browser mit nachgebildetem Kern.
      **Offen:** Eingabe-Kürzel in der echten App ausprobieren (Esc/Umschalt+Tab gehen an die PTY).
- [x] **Weitere Funktionen aus Claude in VS Code** (17.12.): `@`-Dateisuche beim Tippen (unscharf, `editor.rs`),
      Dateipfade in Antworten und Arbeitsschritten öffnen im Editor (VS Code an der Zeile, sonst Texteditor),
      Änderungen (Edit/Write) als Diff, Denkschritte aufklappbar, Zurückspulen über `/rewind` (Auswahl im Terminal),
      Sitzungen des Projekts als Reiter über der Sitzung. Geprüft: `cargo test` (Suche, Pfade, Diff/Gedanken im
      Leser), Echttest gegen echte Gesprächsdateien, `tsc`, `vite build`, Ansicht im Browser mit nachgebildetem Kern
      (Diff, Gedanken, Dateilinks, @-Liste). **Offen:** in der echten App ausprobieren – Öffnen in VS Code, Reiter,
      `/rewind` per Einfügen. Zurückspulen direkt im Chat (ohne Terminal) ginge nur mit eigener Checkpoint-Technik.
- [x] **Modell und Modus beim Start** (16.12.): freiwillig (Standard übergibt nichts), neben „Sitzung starten“, im
      Formular „+ Aufgabe“ und in der Aufgabe; alle Modi von Claude Code (Plan, Jede Änderung fragen, Änderungen
      annehmen, Automatisch, Ohne Rückfragen). Bleibt beim Fortsetzen nach Neustart erhalten.
- [x] **Ticketauswahl: Filter nach Kanal** (16.12.): Kanal je Ticket per Abfrage je Kanal (steht nicht im Ticket).
      Echttest gegen die echte Instanz: Kanäle „Support“, „Projektarbeit“, „Ideendatenbank“ werden zugeordnet.
- [x] **Ticketauswahl: Status ausblenden** (16.12.): mehrere Status per Häkchen weg, gespeichert.
- [x] **Titel bei Ticket-Aufgaben** (16.12.): `[Nummer] Modul – Betreff` (Modul = erste Kategorie); Beschreibung nur
      eine Zeile, Details holt Claude selbst aus dem Ticket. Ticketnummer von Hand im Titel (z. B. kopierter Befehl)
      wird beim Anlegen erkannt und ebenso umgestellt, der Text wandert in die Beschreibung.
- [x] **Anheften** (23.12.): Aufgaben und Sitzungen per Stecknadel anheften – im Kanban stehen sie in jeder Spalte
      oben, in der Liste ganz oben, jeweils durch eine gestrichelte Linie abgegrenzt. Gespeichert im Kern (`pinned` in
      `tasks.json`/`sessions.json`), übersteht Neustarts. Entscheidung: Die Sitzung einer Aufgabe folgt der Aufgabe
      (ein Zustand für Kanban und Liste); angeheftete Karten stehen in „Offen“ über „+ Aufgabe“; gekennzeichnet mit Stecknadel vor dem Titel, weil der Streifen oben die Projektfarbe zeigt.
      Offen: nur per Typprüfung, Build und `cargo test` geprüft, in `npm run app:dev` noch nicht angesehen; am Handy
      wird das Anheften (noch) nicht angezeigt.
- [x] **Suche in Liste und Kanban** (23.12.): Suchfeld im Kopf (⌘F/Strg+F, Esc leert) filtert Aufgaben und Sitzungen
      nach Titel, Beschreibung, Branch und Projektpfad; in der Gesamtübersicht passende Projekte als Knöpfe zum Öffnen.
      Entscheidung: eine Suche für alle Ansichten, nur im Speicher; reines Frontend (`src/search.tsx`), kein neuer
      Kern-Befehl. Gruppen-Ansicht hat (noch) kein Suchfeld. Offen: nur per Typprüfung und Build geprüft, in
      `npm run app:dev` noch nicht angesehen.
- [x] **Letzte Aktion und mehr Platz für Titel** (23.12.): Jede Kanban-Karte zeigt mit Uhr-Symbol, wann zuletzt etwas
      geschah (genaue Zeit im Tooltip), auch im Kopf der geöffneten Aufgabe; in der Liste steht die Zeit jetzt vorn in
      der Infozeile. Titel in der Liste nutzen die ganze Breite (bis zwei Zeilen), die Knöpfe liegen erst beim
      Darüberfahren rechts über der Infozeile. Entscheidung: `lastActivity` an der Aufgabe speichern, damit die Zeit
      das Schließen der Sitzung übersteht; Neustart der App und bloßes Anklicken/Scrollen zählen nicht als Aktion.
      Geprüft: Typprüfung, Build, `cargo test`, Ansicht im Browser mit nachgebildetem Kern; in der echten App offen.
- [x] **Büro-Ansicht** (30.12.): dritte Ansicht der Gesamtübersicht neben Liste und Kanban. Ordner = Trakt mit Flur,
      Projekt = Büro, Sitzung = Person am Schreibtisch (Hand oben = Rückfrage, Haken = fertig), Papierstapel = offene
      Aufgaben. Entscheidung: ruhige Schrägansicht als SVG statt echter 3D-Engine (keine Abhängigkeit, wenig Speicher,
      Beschriftung bleibt lesbar), keine Deko und kein Herumlaufen. Geprüft: Typprüfung, Build, Ansicht hell/dunkel in
      Chrome mit nachgebildetem Kern; in der echten App (WebKit) noch nicht angesehen.
- [x] **Andere Rechner steuern** (01.01.): Ein Cockpit koppelt sich per Link mit einem zweiten und steuert dessen
      Sitzungen (Gespräch, Nachricht, Auswahlfragen, Stopp, neue Sitzung/Aufgabe, Archivieren). Entscheidungen: gleicher
      Weg wie beim Handy (Relay, Protokoll um `view`, `approve`, `stop`, `unpair` ergänzt), keine Änderung am Relay;
      kein Terminal aus der Ferne. Erlaubnis-Abfragen aus der Ferne nur nach Freigabe am gesteuerten Rechner (Standard
      aus) – ergänzt die Entscheidung vom 15.12., dass sie am Rechner bleiben.
      Geprüft: `cargo test` (auch Kopplung und Auftrag durch beide Module), Typprüfung, Build, Ansicht in Chrome mit
      nachgebildetem Kern. **Offen:** mit zwei echten Rechnern über das echte Relay ausprobieren.
- [x] **Automatisch auf „Erledigt“** (01.01.): Die Startnachricht verlangt am Ende die Zeile `AUFGABE ERLEDIGT`; meldet
      Claude sie, setzt das Cockpit die Aufgabe auf „Erledigt“. Entscheidungen: feste Schlusszeile statt Deutung des
      Textes; eine neue Nachricht öffnet automatisch erledigte Aufgaben wieder, von Hand erledigte nicht; archiviert
      wird weiterhin von Hand. Geprüft: `cargo test`, Typprüfung, Build. **Offen:** in der echten App ausprobieren.
- [x] **Aufräumen** (02.01.): Das Cockpit löscht Build-Ordner in den Arbeitskopien ruhender Aufgaben von allein (1 h nach
      „Erledigt“, sonst nach 24 h) und zeigt unter Einstellungen → Speicherplatz die Build-Ordner aller Projekte zum
      Löschen. Anlass: rund 120 GB `target` in den Arbeitskopien, Festplatte voll. Entscheidungen: Hauptordner nie
      automatisch; fertige, nur wartende Sitzungen zählen nicht als Benutzung; `dist`, `bin`/`obj` und `node_modules` bleiben.
      Geprüft: `cargo test`, Typprüfung, Build, Suche auf echten Projekten (75 GB in 5 s, nur gelesen), Ansicht in Chrome mit
      nachgebildetem Kern. **Offen:** automatischer Lauf in der echten App, Windows.
- [x] **Kanban-Karten kürzer** (16.12.): Beschreibung nur noch in „Offen“, Titel höchstens drei Zeilen.
- [x] **Cockpit-Browser verbessert** (16.12.): Navigationsleiste unten links (zurück, vor, neu laden, Adresse kopieren).
      Offen: in der echten App ansehen (nur Syntax geprüft); Nutzen weiter erklären.
- [ ] Beobachtung: Bei Ticket-Aufgaben musste der Nutzer Claude mehrfach sagen, Push/Pull-Request selbst zu erledigen.
      Das regelt der Abschluss-Workflow des jeweiligen Projekts (CLAUDE.md); ob der Hinweis beim Aufgabenstart
      (`workflow.rs`) dort anschlägt, lässt sich nur im betroffenen Projekt prüfen.
- Positiv: Ticketfilter nach Priorität, Archivieren erledigter Sitzungen, dunkles Erscheinungsbild.

## Bekannte Grenzen v0.1
- Prüfaufträge laufen nur, solange die App läuft (Wächter im Prozess). Was Claude prüfen kann, hängt von seinen
  Werkzeugen und Freigaben ab; im Hintergrund kann niemand Erlaubnis-Abfragen bestätigen.
- Kanban: Kein Drag & Drop zwischen Spalten, Steuerung über Buttons. Zusammenführen macht Claude nach dem Workflow
  des Projekts; die Workflow-Prüfung beim Start sucht nur Stichwörter und kann sich irren.
- Nach `/clear` in einer Aufgabe merkt sich die Aufgabe noch die alte Gesprächs-ID für „Weiter“.
- Bricht man Claude mit Esc ab, meldet Claude Code kein `Stop`. Die Sitzung zeigt dann „arbeitet“, bis die nächste Eingabe kommt.
- Endet Claude mit einer Frage im normalen Text (ohne Auswahldialog), erscheint das als „fertig“, nicht als Rückfrage.
- Sitzungsprozesse leben nur, solange die App läuft. Beim Beenden (auch beim Aktualisieren der Produktivversion) enden sie
  und werden beim nächsten Start fortgesetzt; ein laufender Arbeitsschritt von Claude bricht dabei aber ab (bis zum Hintergrunddienst).
- Die Dev-Version startet mit leerem Projektbaum (eigener Datenordner); bei Bedarf `projects.json` aus dem Produktiv-Ordner kopieren.
- Nutzungsanzeige: Unter macOS mit eigenem `CLAUDE_CONFIG_DIR` legt Claude Code die Anmeldung unter einem anderen
  Schlüsselbund-Namen ab; dann meldet die Anzeige „Keine Claude-Anmeldung gefunden“. Der Nutzungsdienst ist nicht
  offiziell dokumentiert und kann sich ändern.
- Beim Öffnen einer Sitzung in einem neuen Fenster kann in seltenen Fällen ein kleines Stück Ausgabe doppelt erscheinen.
