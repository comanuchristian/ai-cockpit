# Bedienung

Diese Anleitung erklärt AI-Cockpit aus Sicht der Nutzerin bzw. des Nutzers. Technische Details stehen in
[ARCHITEKTUR.md](ARCHITEKTUR.md).

## 1. Grundbegriffe

| Begriff | Bedeutung |
|---|---|
| **Ordner** (Ordner-Symbol) | Zum Sortieren, z. B. nach Kunde oder Lebensbereich. Beliebig verschachtelbar. |
| **Projekt** (Würfel-Symbol) | Ein Vorhaben mit einem oder mehreren verknüpften Verzeichnissen auf der Festplatte. Der erste ist das Arbeitsverzeichnis (Haus-Symbol), die weiteren gibt das Cockpit Claude zusätzlich frei. |
| **Sitzung** | Ein laufendes Claude Code oder ein normales Terminal in einem Projekt. |
| **Aufgabe** | Eine Karte im Kanban-Board eines Projekts. Gestartet bekommt sie ihre eigene Sitzung. |
| **Archiv** | Beendete, aber aufbewahrte Sitzungen, die sich per Wiedervorlage wieder melden. |

## 2. Projekte anlegen und ordnen

- **Erstes Projekt:** Bei leerem Cockpit startet der Assistent „Neues Projekt“ (Bereich → Name → Ordner →
  Zusammenfassung). Am Ende kann Claude direkt gestartet werden.
- **Weitere:** unten links „+ Ordner“ bzw. „+ Projekt“. Neues landet im gerade gewählten Ordner.
  Oder **Rechtsklick auf einen Ordner** → „Neuer Unterordner“ (wird angelegt und kann gleich benannt werden) bzw.
  „Neues Projekt hier …“ (öffnet den Assistenten mit diesem Ordner als Bereich).
- **Umbenennen:** Eintrag auswählen und dann noch einmal auf den Namen klicken (wie im Finder), per Doppelklick
  oder per Rechtsklick → „Umbenennen“. Enter übernimmt, Escape bricht ab.
- **Verschieben:** Eintrag ziehen und
  - auf einem **Ordner** ablegen → landet darin (zugeklappte Ordner klappen auf, wenn man kurz darüber verweilt),
  - auf einem **Projekt** ablegen → landet im selben Ordner wie dieses Projekt,
  - auf der Leiste **„Hier ablegen: oberste Ebene“** (erscheint beim Ziehen oben im Baum), auf **„Übersicht“** oder
    im freien Bereich → oberste Ebene.
  Ohne Ziehen: **Rechtsklick** → „Eine Ebene höher“ oder „Verschieben nach“ mit der Liste aller Ordner.
- **Farbe:** Rechtsklick auf einen Ordner oder ein Projekt im Baum → „Farbe …“, oder „Farbe“ in der Projekt-/Ordneransicht.
  Projekte ohne eigene Farbe erben die ihres Ordners (z. B. alle Projekte von „Kunde A“ blau). Die Farbe erscheint am
  Symbol im Baum, als Streifen links an jeder Sitzung und jedem Archiveintrag (Übersicht, Ordner, Projekt) und als Punkt
  im Kopf der geöffneten Sitzung. In der Kanban-Gesamtübersicht ist das Projektsymbol auf jeder Karte eingefärbt.
  Das Feld ✕ entfernt die eigene Farbe.
- **Verzeichnisse:** In der Projektansicht „+ Ordner verknüpfen“. Das Haus-Symbol macht ein Verzeichnis zum Arbeitsverzeichnis,
  ✕ löst die Verknüpfung nach einer Rückfrage (auf der Festplatte wird nichts gelöscht).
- **Löschen:** Papierkorb unten links. Laufende Sitzungen des Eintrags werden beendet, Dateien bleiben unangetastet.

## 3. Sitzungen

- **Starten:** In der Projektansicht „Sitzung starten“ oder „Terminal“. „Sitzung starten“ öffnet eine KI-Sitzung im
  Arbeitsverzeichnis – derzeit mit Claude Code; weitere KI-Anbieter sollen folgen, der Button bleibt derselbe.
  „Terminal“ ist ein **dauerhaftes Terminal**: eine eigene Sitzung wie ein Chat, nur ohne Claude. Es steht in der Sitzungsliste (mit einem Quadrat statt
  Statuspunkt, Status „Terminal“) und wird nach einem Neustart wieder geöffnet.
- **Temporäres Terminal:** Der Button „Terminal“ oben rechts über der Sitzung (oder **⌘J**, unter Windows **Strg+J**)
  klappt unten ein Terminal auf – im Ordner der gerade angezeigten Sitzung (bei Kanban-Aufgaben also in deren
  Worktree), sonst im Projektordner. Erneut ⌘J bzw. der Pfeil nach unten **minimiert** es zu einer schmalen Leiste;
  die Shell läuft weiter, ein Klick auf die Leiste öffnet sie wieder. ✕ (oder `exit`) beendet es. Es erscheint nicht
  in der Übersicht, nicht in Menüleiste/Dock und wird nach einem Neustart nicht wieder geöffnet. Mit „Behalten“
  (Stecknadel) wird daraus ein dauerhaftes Terminal.
- **Ansehen:** Klick auf eine Sitzung zeigt sie rechts. Das Pfeil-Symbol (↗) öffnet sie in einem eigenen Fenster (z. B. zweiter Monitor).
- **Bilder einfügen:** Ein Bild in der Zwischenablage (z. B. Bildschirmfoto mit ⌘⇧⌃4) mit **⌘V** (Windows: **Strg+V**)
  ins Terminal einfügen. AI-Cockpit legt es als Datei im Temp-Ordner ab und fügt den Pfad ein; Claude Code hängt das
  Bild daraus an („[Image #1]“). Abgelegte Bilder werden nach einem Tag gelöscht. Enthält die Zwischenablage auch Text,
  wird der Text eingefügt.
- **Umbenennen:** Doppelklick auf den Namen der Sitzung (in der Liste oder in der Kopfzeile über dem Terminal)
  oder das Stift-Symbol. **Enter** speichert, **Esc** bricht ab. Der Name (höchstens 120 Zeichen) bleibt auch nach einem Neustart
  erhalten; Claude selbst sieht ihn erst, wenn die Sitzung das nächste Mal fortgesetzt wird.
- **Beenden:** ✕ an der Sitzung.
- **App beenden:** Die Sitzungen enden mit der App, werden beim nächsten Start aber **automatisch fortgesetzt**:
  Claude-Gespräche mit ihrem Verlauf (`claude --resume`), Terminals als neue Shell im selben Ordner.

### Status

| Anzeige | Bedeutung |
|---|---|
| 🟠 **Rückfrage** | Claude fragt etwas (Auswahldialog), legt einen Plan zur Freigabe vor, braucht eine Erlaubnis oder fragt beim Start, ob du einem Ordner vertraust. |
| 🔵 **arbeitet** (pulsiert) | Claude ist beschäftigt. |
| 🟢 **fertig, wartet auf dich** | Claude hat geantwortet und wartet auf die nächste Eingabe. |
| ⚪ startet / ⚫ beendet | Selbsterklärend. |

Der Status kommt direkt aus Claude Code (über sogenannte Hooks), nicht aus geratener Bildschirmausgabe.
Einzige Ausnahme: Die **Vertrauensfrage beim Start** („Is this a directory you created or one you trust?“) kommt,
bevor Claude Hooks ausführt. Sie erkennt das Cockpit am Bildschirmtext. Claude stellt sie für jeden Ordner, in dem
noch nicht gearbeitet wurde, auch für zusätzliche Projektordner, und die Antwort gilt oft nur für diese eine Sitzung.

**Wo man ihn sieht:**
- **Übersicht** (oben links „Übersicht“): alle Sitzungen, die dringendsten zuerst.
- **Projektbaum:** hinter jedem Ordner/Projekt `?n` (orange, Rückfragen), eine pulsierende Zahl (arbeiten), eine
  grüne Zahl (fertig).
- **Fenstertitel:** z. B. „AI-Cockpit – 1 Rückfrage · 2 arbeiten“.
- **Menüleiste:** ◆ mit Zählern, z. B. `◆ ?1 ⏰1 ⟳2 ✓3` (? Rückfrage, ⏰ Wiedervorlage, ⟳ arbeitet, ✓ fertig).
  Ein Klick zeigt alle Sitzungen; ein Klick auf eine Sitzung springt direkt hinein.
- **Dock:** Zahl am App-Symbol = Rückfragen + fällige Wiedervorlagen.
- **Windows:** statt Menüleiste das ◆-Symbol im Infobereich der Taskleiste (unten rechts, ggf. unter „^“). Die Zähler
  stehen im Tooltip, ein Klick zeigt das Sitzungsmenü. Eine Zahl am Taskleisten-Symbol gibt es nicht.
- **Mitteilungen:** bei einer Rückfrage und wenn eine Sitzung fertig ist (nicht, wenn man die Sitzung gerade vor sich
  hat). Abschaltbar in den Einstellungen.

**Grenzen:** Bricht man Claude mit Esc ab, zeigt die Sitzung „arbeitet“, bis die nächste Eingabe kommt (Claude Code
meldet den Abbruch nicht). Stellt Claude eine Frage nur im normalen Text, erscheint das als „fertig“.

## 4. Archiv und Wiedervorlage

Für Projekte, die gerade ruhen, z. B. weil man auf eine Rückmeldung wartet.

**Archivieren:** Archivkasten-Symbol an einer Sitzung. Die Sitzung wird beendet (belegt keinen Speicher mehr), das Gespräch bleibt
erhalten. Im Dialog legst du fest, wann sie sich wieder meldet:

1. **Woran stehen wir?** Eine Notiz, z. B. „Warte auf Freigabe vom Kunden“.
2. **Wiedervorlage:** ohne Termin, morgen, in 3 / 5 Tagen, in 1 / 2 Wochen oder ein Datum. Gemeldet wird um 9 Uhr.
3. **Prüfauftrag** (nur Claude-Sitzungen): eine Frage, die Claude regelmäßig im Hintergrund prüft, z. B. „Ist die
   Mail von Kunde X zur Logo-Freigabe eingegangen?“, wahlweise alle 6 Stunden, täglich, alle 3 Tage oder wöchentlich.
   Gemeldet wird nur, wenn es Neues gibt.

Beim Öffnen des Dialogs schlägt **Claude selbst** Notiz, Termin und Prüffrage vor („✨ Vorschlag von Claude“). Was du
schon selbst eingetragen hast, überschreibt der Vorschlag nicht.

**Wenn sich eine Sitzung meldet:** Sie erscheint ganz oben unter „Meldet sich“ (Wecker-Symbol) mit dem Grund (Wiedervorlage oder
„Neuigkeiten: …“). Dazu kommen Mitteilung, ⏰ in der Menüleiste und Dock-Zahl. Möglichkeiten:
- **▶ Fortsetzen:** Claude macht mit vollem Gesprächsverlauf weiter, der Eintrag verlässt das Archiv.
- **In 3 Tagen wieder:** zurückstellen.
- **Gesehen:** Meldung entfernen, Eintrag bleibt im Archiv (ohne Termin).

**Archiv ansehen:** In der Übersicht, im Ordner oder im Projekt unten „▸ Archiv (n)“ aufklappen. Dort lassen sich
Wiedervorlagen bearbeiten (Stift), Prüfungen sofort starten (Lupe) und Einträge löschen (✕; das Claude-Gespräch selbst
bleibt in Claude Code erhalten).

**Vorschlag nach einem Tag:** Wurde eine Sitzung über einen Tag nicht angefasst (keine Eingabe, kein Statuswechsel),
schlägt die Übersicht vor, sie zu archivieren. „Später“ fragt morgen wieder, „Nie“ nicht mehr für diese Sitzung.

**Gut zu wissen zum Prüfauftrag:**
- Claude prüft auf einer **Kopie** des Gesprächs. Das Original wird nicht verändert, Schreibwerkzeuge sind gesperrt.
- Was Claude prüfen kann, hängt von seinen Werkzeugen und Freigaben ab (z. B. Mail-Zugriff). Im Hintergrund kann
  niemand Erlaubnis-Abfragen bestätigen.
- Jede Prüfung kostet etwas Claude-Nutzung.
- Prüfungen und Wiedervorlagen laufen nur, solange die App geöffnet ist. Verpasste Termine melden sich beim nächsten Start.

## 5. Kanban-Ansicht

Jedes Projekt hat oben links (vor dem Titel) den Umschalter **☰ / ▦** (Liste / Kanban; nur Symbole, der Name steht im Tooltip, daneben die Zahl offener Aufgaben). Er steht in beiden Ansichten an derselben Stelle, man kann also ohne Mausweg hin- und herschalten. Die Wahl merkt sich die App je Projekt.

**Gesamtübersicht als Kanban:** Auch die Übersicht „Alle Sitzungen“ hat diesen Umschalter. Im Kanban stehen dann
die Aufgaben **aller** Projekte in einem Board, jede Karte zeigt ihr Projekt (z. B. „Kunde A / Webshop“). Ein Klick
darauf öffnet das Projekt. Wer hier „+ Aufgabe“ wählt, sucht zuerst das Projekt aus (vorgeschlagen wird das zuletzt
gewählte). Aufgaben eines gelöschten Projekts erscheinen hier als „(Projekt gelöscht)“ und lassen sich löschen.
Alles andere – Starten, Rückfragen, Abschließen, Nur zusammenführen – funktioniert wie im Projekt-Board.

**Aufgabe anlegen:** „+ Aufgabe“ in der Spalte *Offen*, Titel und optional Details eintragen.
„Anlegen“ legt sie nur an, „Anlegen & starten“ startet sofort.

**Screenshots in der Aufgabe:** Ein Bild aus der Zwischenablage (z. B. Bildschirmfoto mit ⌘⇧⌃4) lässt sich mit
⌘V (Windows: Strg+V) in Titel oder Details einfügen, auch später beim Bearbeiten einer noch nicht laufenden Aufgabe.
In den Details erscheint dann `[Bild: <pfad>]`, darunter eine Vorschau (Klick vergrößert, ✕ entfernt das Bild).
Auf der Karte steht nur „[Bild]“. Beim Start bekommt Claude die Pfade mit dem Hinweis, sich die Bilder anzusehen.
Die Bilder liegen im Datenordner der App unter `task-images/` und werden gelöscht, sobald keine Aufgabe sie mehr
enthält (mit einem Tag Schonfrist für noch nicht gespeicherte Eingaben).

**Was beim Start passiert:**
- **Git-Projekt:** Das Cockpit legt einen eigenen **Worktree** an, eine zweite Arbeitskopie des Repositorys auf einem
  neuen Branch `ai-cockpit/<aufgabe>`, in `<repo>/.worktrees/`. So stören sich mehrere Aufgaben nicht gegenseitig
  und das Haupt-Repo bleibt unberührt. Der Ordner wird nur lokal ignoriert (`.git/info/exclude`), am Projekt ändert
  sich nichts.
- **Repository ohne Commit:** Ein Worktree braucht mindestens einen Commit. Fehlt er, legt das Cockpit
  automatisch einen ersten Commit „Erster Stand“ mit allen Dateien an (was in `.gitignore` steht, bleibt draußen).
- **Projekt ohne Git:** Die Aufgabe läuft direkt im Projektordner (Karte zeigt „ohne Worktree“).
- Claude startet mit der Aufgabe als erster Nachricht und der Bitte, am Ende auf dem Branch zu committen.

**Spalten** (wandern automatisch mit dem Status):

| Spalte | Bedeutung |
|---|---|
| Offen | angelegt, noch nicht gestartet |
| In Arbeit | Claude arbeitet |
| Rückfrage | Claude wartet auf dich |
| Prüfen | Claude ist fertig (oder die Sitzung ist beendet) – Ergebnis ansehen |
| Erledigt | von dir abgeschlossen |

**Chatten:** Klick auf eine Karte öffnet rechts die Sitzung. Ohne laufende Sitzung lässt sich dort die Aufgabe
bearbeiten und starten bzw. fortsetzen.

**Rückfragen mit Auswahl:** Stellt Claude Fragen mit Antwortmöglichkeiten, zeigt die Karte in der Spalte *Rückfrage*
alle Fragen samt Optionen, auch wenn es mehrere sind (○ = eine Antwort, ☐ = mehrere möglich). Geöffnet steht die
Liste zusätzlich mit den Erklärungen der Optionen über dem Terminal. Geantwortet wird im Terminal (Pfeiltasten oder
Zahl, dann Enter); danach verschwindet die Liste.

**Abschließen:**
- **✓ Abschließen** (in „Prüfen“, empfohlen): erledigt den Rest in einem Rutsch.
  1. Claude bekommt in der Sitzung den Auftrag für ein **vollständiges Review** aller Änderungen des Branches,
     behebt gefundene Probleme, lässt Tests/Builds laufen, **dokumentiert** alles aus der Sitzung (siehe „Nur zusammenführen“)
     und **committet**. Die Karte zeigt „Abschluss: Review läuft“.
     Rückfragen stellt Claude dabei wie gewohnt (Spalte „Rückfrage“).
  2. Ist Claude fertig, **führt das Cockpit den Branch zusammen** (wie „Nur zusammenführen“) und **pusht** den Ziel-Branch:
     in seinen Upstream, sonst nach `origin`. Ohne Remote wird nicht gepusht.
  3. Eine Mac-Mitteilung meldet das Ergebnis. Klappt etwas nicht (z. B. noch nicht committete Änderungen, Konflikt,
     Push abgelehnt), steht der Grund rot auf der Karte; dann in der Sitzung klären (bei Konflikten über
     **„Konflikte lösen“**) und erneut abschließen.
  Erscheint wie „Nur zusammenführen“ nur, wenn die Aufgabe etwas geändert hat. Ohne Git macht Claude nur das Review, danach ist die Aufgabe erledigt. Ist die Sitzung beendet, wird sie dafür
  fortgesetzt. **Abbrechen** beendet den Abschluss (die Sitzung läuft weiter).
- **Nur zusammenführen** (kleine, unterstrichene Nebenoption neben „Abschließen“): für den Fall, dass kein Review
  und (noch) kein Push gewünscht ist, z. B. bei kleinen Änderungen oder wenn erst mehrere Aufgaben gesammelt werden.
  Erscheint nur, wenn die Aufgabe etwas geändert hat (neue Commits oder offene Änderungen; sonst
  steht auf der Karte „keine Änderungen“). Läuft in zwei Schritten:
  1. Claude **dokumentiert** in der Sitzung alles, was dabei entstanden ist – nach den Vorgaben des Projekts
     (`CLAUDE.md`, README …; z. B. Roadmap, Bedienungs- und Technik-Doku), samt Entscheidungen, offenen Punkten und
     Grenzen – und **committet** alles. Die Karte zeigt „Zusammenführen: Doku läuft“. Ist schon alles dokumentiert,
     ändert Claude nichts.
  2. Ist Claude fertig, führt das Cockpit den Branch in den gerade ausgecheckten Branch des Haupt-Repos zusammen und
     entfernt Sitzung, Worktree und Branch. Eine Mitteilung meldet das Ergebnis. Ohne Review, ohne Push.
  Claude muss dafür auf eine Eingabe warten (nicht gerade arbeiten oder fragen); ist die Sitzung beendet, wird sie
  fortgesetzt. **Abbrechen** stoppt das Zusammenführen (die Sitzung läuft weiter).
- **Konflikte lösen:** erscheint, wenn das Zusammenführen an Konflikten gescheitert ist (dieselben Stellen wurden
  inzwischen auch im Haupt-Repo geändert, z. B. von einer anderen Aufgabe). Es wurde dann nichts verändert; der Grund
  steht rot auf der Karte. Der Button nennt die betroffenen Dateien und lässt Claude in der Aufgabe den aktuellen
  Stand holen, die Konflikte lösen und committen. Läuft die Sitzung nicht, wird sie fortgesetzt; der Auftrag geht
  raus, sobald Claude auf eine Eingabe wartet (nie in eine offene Rückfrage hinein). Danach erneut „Nur zusammenführen“ bzw.
  „Abschließen“.
- **✓ Erledigt:** nur als erledigt markieren, ohne Review und Zusammenführen (z. B. bei Projekten ohne Git). **↺** holt die Aufgabe zurück.
- **Sitzung schließen** (bei erledigten Aufgaben, auf der Karte und oben in der Detailansicht): beendet die Sitzung,
  auch wenn nicht zusammengeführt wurde. Worktree und Branch bleiben erhalten; „Nur zusammenführen“ und **↺** gehen
  weiterhin (das Gespräch wird dann fortgesetzt). Läuft Claude noch, fragt das Cockpit vorher nach.
- **✕ Löschen:** entfernt die Aufgabe; ein vorhandener Worktree samt Branch wird **verworfen**.

## 6. Einstellungen

Zahnrad unten links oder ⌘, (Windows: Strg+,). Änderungen gelten sofort in allen Fenstern.

- **Erscheinungsbild:** *System* (folgt dem Hell-/Dunkelmodus von macOS bzw. Windows), *Hell* oder *Dunkel*.
- **Mitteilungen:** bei Rückfrage / wenn eine Sitzung fertig ist.
- **Smartphone:** Fernsteuerung vom Handy (siehe unten).
- **Farbschema:** comanu (Standard), GitHub, Solarized, Catppuccin, Tokyo Night, Gruvbox, Rosé Pine, Nord, One,
  Dracula. Jedes hat eine helle und eine dunkle Variante, auch für die Terminalfarben. Welche gilt, entscheidet das
  Erscheinungsbild.

### Smartphone (Fernsteuerung)

Vom Handy aus arbeiten: Aufgaben fürs Kanban-Board anlegen (und gleich starten), eine neue Sitzung mit einer ersten
Nachricht starten, Claude in einer laufenden Sitzung antworten und sehen, was die Sitzungen gerade tun – inklusive
der letzten Antwort von Claude und offener Rückfragen.

Die Aufträge laufen über einen **Relay-Server** (ein Briefkasten im Internet) und sind **Ende-zu-Ende
verschlüsselt**: Das Handy verschlüsselt, nur dieses Cockpit kann entschlüsseln. Der Server sieht keine Inhalte.
Das Cockpit holt die Aufträge selbst ab, es muss also nicht aus dem Internet erreichbar sein; es muss aber laufen.

Einrichten:
1. Relay betreiben (einmalig, siehe [relay/README.md](../relay/README.md)) – oder ein vorhandenes nutzen.
2. *Einstellungen → Smartphone:* Adresse eintragen (z. B. `https://relay.example.com`), **Smartphone koppeln**.
3. Den QR-Code mit der Handykamera scannen, auf der Seite **Koppeln** tippen. Der Code gilt 10 Minuten und nur einmal.
4. Auf dem Handy über *Teilen → Zum Home-Bildschirm* als App ablegen.

Auf dem Handy:
- **Sitzungen:** Rückfragen oben, dann fertige, dann arbeitende. Lange Antworten zeigen ihr Ende; antippen klappt
  sie ganz auf. Nachrichten an eine Sitzung, die gerade arbeitet, gehen raus, sobald Claude fertig ist.
  Rückfragen mit Auswahl (z. B. Erlaubnis) bitte am Rechner beantworten.
- **Aufgaben:** Kanban-Stand aller Projekte.
- **Neu:** Kanban-Aufgabe (mit „Gleich starten“: eigener Worktree und Sitzung) oder neue Sitzung.
- **Mehr:** Ergebnisse der letzten Aufträge, gekoppelte Rechner (auch mehrere), Kopplung löschen.

Jeder Auftrag erscheint am Rechner als Mitteilung. Ein verlorenes Handy unter *Einstellungen → Smartphone*
**entfernen** – danach nimmt das Cockpit von ihm nichts mehr an. „Aufträge vom Smartphone annehmen“ schaltet die
Fernsteuerung ganz ab.

### Claude-Nutzung (Abo)

Unten in der Seitenleiste steht, wie viel Prozent der Nutzungsgrenzen deines Claude-Abos verbraucht sind – dieselben
Zahlen wie `/usage` in Claude Code:

- **5-Stunden-Fenster:** die laufende Grenze, die sich alle paar Stunden zurücksetzt.
- **Woche, alle Modelle** (und je nach Abo **Woche, Opus/Sonnet**): die Wochengrenze.

Der Balken ist bis 70 % in der Akzentfarbe, ab 70 % orange, ab 90 % rot. Ein Klick auf „Claude-Nutzung“ klappt
Details auf: alle Grenzen, wie viel noch frei ist, wann sie zurückgesetzt werden, Stand und „Aktualisieren“.
Die Zahlen werden alle 5 Minuten und beim Zurückkehren ins Fenster neu geholt.

Voraussetzung: Claude Code ist mit einem Abo angemeldet (`/login`), nicht nur mit einem API-Schlüssel. Steht dort
„Anmeldung abgelaufen“, reicht es, eine Claude-Sitzung zu starten; Claude Code erneuert die Anmeldung dann selbst.

## 7. Aktualisieren

Die App erkennt selbst, wenn sich ihr Quellcode seit dem Bauen geändert hat (beim Start, alle 10 Minuten und wenn
das Fenster wieder nach vorne kommt). Dann erscheint unten links **„⬆ Update verfügbar“**.

1. Klick darauf → **„⬆ Neue Version bauen“**. Die App baut im Hintergrund (`npm install` + `npm run app:build`),
   der Fortschritt läuft im Dialog mit. Das dauert einige Minuten; du kannst weiterarbeiten und den Dialog schließen.
2. Ist sie fertig, steht unten links **„↻ Update bereit – neu starten“**. Neu starten, wann es passt.
   Der Dialog warnt, wenn gerade Sitzungen arbeiten oder auf eine Antwort warten.
3. Beim Neustart beendet sich die App, die neue Version ersetzt die alte, und sie startet wieder. Laufende Sitzungen
   werden gespeichert und fortgesetzt; ein gerade laufender Arbeitsschritt von Claude bricht allerdings ab.

Das gilt für eine aus dem Quellcode gebaute App. Wer AI-Cockpit mit dem Installationsbefehl
(`curl -fsSL https://comanu.de/ai-cockpit/install.sh | bash`) installiert hat, aktualisiert, indem er den Befehl erneut
ausführt. Läuft die App dabei, fragt das Skript, ob es sie beenden darf; Sitzungen werden fortgesetzt.

Manuell: Zahnrad → „Version“ → „Nach Updates suchen“. Schlägt der Austausch fehl, bleibt die alte Version erhalten.
In der Entwicklungsversion (`npm run app:dev`) gibt es das nicht, sie aktualisiert sich selbst.
**Windows** (ab Version 0.1.2): Die App fragt bei GitHub nach, ob es eine neuere Version gibt (beim Start und
höchstens alle 15 Minuten). Dann erscheint unten links ebenfalls **„⬆ Update verfügbar“**.
1. Klick darauf → **„⬆ Herunterladen“** lädt den neuen Installer (ein paar Sekunden).
2. **„Jetzt neu starten“**: Die App beendet sich, installiert die neue Version ohne Rückfragen und startet wieder.
   Projekte, Einstellungen und Sitzungen bleiben erhalten.

Wer noch eine ältere Windows-Version hat, installiert einmal von Hand: `AI-Cockpit-Windows-Setup.exe` von
GitHub-Releases (siehe README „Installation“) über die alte Version installieren.

## 8. Speicher

AI-Cockpit begrenzt den Verlauf bewusst: höchstens 4 MB pro Sitzung im Kern und 5.000 Zeilen pro Terminal-Ansicht.
Archivierte Sitzungen belegen gar keinen Arbeitsspeicher.

## 9. Windows

AI-Cockpit funktioniert unter Windows 10/11 wie auf dem Mac, mit diesen Unterschieden:
- **Tastenkürzel:** Strg statt ⌘. Im Terminal kopiert **Strg+C** markierten Text (ohne Markierung bricht es wie
  gewohnt ab), **Strg+V** fügt ein.
- **Terminal-Sitzungen** öffnen PowerShell (PowerShell 7, wenn installiert, sonst Windows PowerShell).
- **Claude Code** muss installiert und im PATH sein (`claude` in einer neuen PowerShell testen). Gesucht wird auch
  in `%USERPROFILE%\.local\bin` (nativer Installer) und `%APPDATA%\npm` (npm).
- **Status** im Infobereich der Taskleiste statt in der Menüleiste (siehe Abschnitt 3).
- **Aktualisieren per Button** lädt den Installer von GitHub-Releases statt aus dem Quellcode zu bauen (Abschnitt 7).
