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
  Zusammenfassung). Am Ende kann Claude direkt gestartet werden. Zurück geht es mit „Zurück“ unten oder per Klick
  auf einen erledigten Schritt (✓) in der Schrittleiste oben.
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
  im Kopf der geöffneten Sitzung. Im Kanban trägt jede Karte (Aufgabe oder Sitzung) dezent die Projektfarbe: einen dünnen
  Streifen oben und eine leichte Tönung; in der Gesamtübersicht ist zusätzlich das Projektsymbol eingefärbt.
  Das Feld ✕ entfernt die eigene Farbe.
- **Logo:** Liegt in einem verknüpften Ordner ein Logo (z. B. `logo.svg`, `public/logo.png`, ein Favicon oder das
  App-Symbol), zeigt das Projekt es als Symbol im Baum, im Kopf der Projektansicht und auf den Kanban-Karten.
  Sonst erscheinen die Anfangsbuchstaben auf der Projektfarbe („Kunde A“ → „KA“). Ein anderes Bild wählt man per
  Rechtsklick → „Logo wählen …“ oder in der Projektansicht unter „Logo“; „Automatisch“ sucht wieder in den Ordnern.
  Ein neu abgelegtes Logo erscheint, sobald man ins Fenster zurückkehrt (spätestens nach einer Minute).
  Verwendet werden SVG, PNG, WebP, JPG und ICO bis 512 KB. Ist ein gewähltes Bild später verschwunden, sucht die App
  wieder in den Ordnern.
- **Verzeichnisse:** In der Projektansicht „+ Ordner verknüpfen“. Das Haus-Symbol macht ein Verzeichnis zum Arbeitsverzeichnis,
  ✕ löst die Verknüpfung nach einer Rückfrage (auf der Festplatte wird nichts gelöscht).
- **Löschen:** Papierkorb unten links. Laufende Sitzungen des Eintrags werden beendet, Dateien bleiben unangetastet.
- **Projekte auf externen Laufwerken** (USB-Festplatte, SD-Karte, Netzlaufwerk): ganz normal anlegen und den Ordner
  auf dem Laufwerk verknüpfen. Das Cockpit erkennt das Laufwerk selbst (Mac: alles unter `/Volumes/…`; Windows: jedes
  Laufwerk außer `C:` und `\\server\freigabe`) und zeigt hinter dem Namen ein Laufwerkssymbol.
  - **Laufwerk abgezogen:** Das Projekt verschwindet aus dem Baum (Ordner, in denen dann nichts mehr liegt, ebenso).
    Unter dem Baum steht „n Projekte ausgeblendet (Laufwerk getrennt)“ – ein Klick zeigt sie blass an. Dort steht
    in der Projektansicht ein Hinweis, Starten ist gesperrt. Es gibt keine Fehlermeldungen; Prüfaufträge im Archiv
    warten einfach.
  - **Wieder angeschlossen:** Nach wenigen Sekunden ist das Projekt wieder da. Sitzungen, die beim Start der App nicht
    fortgesetzt werden konnten, weil das Laufwerk fehlte, laufen dann von selbst weiter.
  - Wer getrennte Projekte lieber blass sehen will statt ausgeblendet: Einstellungen → „Externe Laufwerke“.
  - Laufende Sitzungen bleiben beim Abziehen offen; Claude kommt dann aber nicht mehr an die Dateien.
    Am besten erst die Sitzung beenden oder archivieren, dann das Laufwerk auswerfen.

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
- **Zeile in der Liste:** Der Titel nutzt die ganze Breite (bis zwei Zeilen, vollständig im Tooltip). Darunter steht,
  wann die **letzte Aktion** war (z. B. „vor 5 Min.“, genaue Zeit im Tooltip), dann Status und Projekt. Die Knöpfe
  (Anheften, Umbenennen, Fenster, Archivieren, Beenden) erscheinen beim Darüberfahren rechts in dieser unteren Zeile.
- **Anheften:** Die Stecknadel in einer Zeile der Sitzungsliste (erscheint beim Darüberfahren) heftet die Sitzung an:
  Sie steht dann ganz oben, durch eine gestrichelte Linie von den anderen getrennt; vor dem Titel
  steht eine farbige Stecknadel. Erneuter Klick löst sie. Gehört die Sitzung zu einer Kanban-Aufgabe, wird die Aufgabe angeheftet – sie
  steht dann auch im Kanban oben. Bleibt nach einem Neustart erhalten.
- **Suchen:** Das Suchfeld oben neben dem Umschalter Liste/Kanban (oder **⌘F**, unter Windows **Strg+F**) filtert die
  Liste beim Tippen: Es bleiben Sitzungen, deren Titel, Projekt (mit Ordnerpfad) oder zugehörige Aufgabe passt; das
  Archiv wird ebenso gefiltert. Mehrere Wörter müssen alle vorkommen (Reihenfolge egal), Groß-/Kleinschreibung und
  Akzente zählen nicht. In der Gesamtübersicht stehen passende **Projekte** als Knöpfe darunter – ein Klick öffnet
  das Projekt. **Esc** oder ✕ leert die Suche. Sie gilt für Liste und Kanban gemeinsam und wird nicht gespeichert.
- **Modell und Modus wählen (freiwillig):** Neben „Sitzung starten“ stehen zwei Auswahllisten. *Modell* (Fable, Opus,
  Sonnet, Haiku) und *Modus*: **Planmodus** (Claude plant erst und ändert nichts, bis du freigibst), *Jede Änderung
  fragen*, *Änderungen annehmen* (Dateien ohne Rückfrage), *Automatisch* und *Ohne Rückfragen* (nur in sicherer
  Umgebung). „Standard“ lässt alles, wie es in Claude Code eingestellt ist. Die Wahl gilt auch nach einem Neustart
  der App für diese Sitzung. Bei Kanban-Aufgaben stehen dieselben Listen im Formular „+ Aufgabe“ und in der Aufgabe.
- **Chat oder Terminal:** Claude-Sitzungen erscheinen als **Chat**, ähnlich wie Claude in VS Code – deine Nachrichten
  als Kasten, Claudes Antworten als Text darunter (mit Überschriften, Listen, Tabellen und Code), Arbeitsschritte als
  kleine Punktzeilen („Befehl npm test“, „Ändert src/…“; mehr als drei klappen zusammen). Unten schreibst du: **Enter** sendet, **Umschalt+Enter** macht eine
  neue Zeile, Bilder fügst du mit ⌘V ein. Während Claude arbeitet, kommt deine Nachricht dran, sobald Claude fertig ist;
  **Stopp** bricht ab (wie Esc). **Rückfragen** mit Auswahl beantwortest du per Knopf, **Erlaubnisse** mit
  „Erlauben“/„Ablehnen“ (bei einem Plan „Plan umsetzen“/„Weiter planen“). Unten stehen Modell und Modus; „wechseln“
  ändert das Modell (`/model`) bzw. schaltet den Modus weiter (wie Umschalt+Tab). Der Umschalter **Chat | Terminal**
  über der Sitzung zeigt jederzeit das echte Terminal – dort geht alles, was der Chat nicht kann (z. B. eigene
  Antworten auf Rückfragen, Menüs von Claude Code). Die Wahl gilt für alle Sitzungen und bleibt gespeichert. Sehr alte
  Nachrichten langer Gespräche zeigt der Chat nicht (Hinweis oben), sie stehen im Terminal.
- **Markieren = kopieren:** Text, den du im Chat oder im Terminal mit der Maus markierst, liegt sofort in der
  Zwischenablage (kurz erscheint „Kopiert“). In Eingabefeldern gilt das nicht. Jede Nachricht hat außerdem oben rechts
  einen Knopf zum Kopieren, **Codeblöcke** einen Knopf „Kopieren“ in ihrer Kopfzeile, **Befehle** in den
  Arbeitsschritten ein Kopier-Symbol (beim Überfahren), und ein **Klick auf `Code` im Text** kopiert genau dieses
  Wort bzw. diesen Befehl.
- **Kürzel im Chat** (Tastatur-Symbol unten rechts zeigt sie): **↑/↓** holt frühere Nachrichten zurück (im leeren
  Feld bzw. mit der Schreibmarke am Anfang), **/** schlägt Befehle vor (`/compact`, `/clear`, `/context`, `/review`,
  `/model …`; Tab oder Enter übernimmt), **@** sucht Dateien im Projekt (unscharf: „chv“ findet `ChatView.tsx`;
  Tab oder Enter fügt `@Pfad` ein), **Esc** stoppt Claude, **Umschalt+Tab** wechselt den Modus. Die
  **Büroklammer** hängt Dateien an: Claude bekommt sie als `@Pfad` und liest sie.
- **Dateien, Änderungen, Gedanken:** Dateipfade in Antworten und Arbeitsschritten (farbig) öffnen per Klick im
  Editor – in VS Code an der genannten Zeile, sonst im Standard-Texteditor (⌥-Klick kopiert den Pfad). Bei
  „Ändert …“/„Schreibt …“ zeigt **Änderung** die Änderung rot/grün wie ein Diff. **Gedanken** klappt Claudes
  Denkschritte auf (nur, wo Claude Code sie mitschreibt).
- **Zurückspulen:** Das Pfeil-Symbol an deinen Nachrichten (beim Überfahren, wenn Claude wartet) oder `/rewind`
  öffnet im Terminal die Auswahl, auf welche Nachricht zurückgesetzt wird und ob auch der Code zurück soll.
  Befehle mit Auswahlmenü (`/model` ohne Namen, `/config`, `/resume` …) wechseln ebenso ins Terminal.
- **Reiter:** Über der Sitzung stehen alle Sitzungen desselben Projekts als Reiter (mit Status); „+“ startet eine
  weitere.
- **Skills:** Tippe im Chat `/` – neben den Befehlen von Claude Code erscheinen alle Skills und eigenen Befehle
  (aus dem Projekt, aus `~/.claude/skills` und von installierten Plugins) mit kurzer Beschreibung und Herkunft.
  **Skills** unten rechts öffnet die Übersicht: alle Skills mit Erklärung, durchsuchbar, „Verwenden“ übernimmt
  `/name` ins Nachrichtenfeld. Hinter den Namen schreibst du, worum es gehen soll. Claude nutzt passende Skills auch
  von selbst; solche, die nur Claude aufrufen darf, sind markiert.
- **Spracheingabe:** Mikrofon-Knopf neben der Büroklammer oder ⌘⇧M (Windows: Strg+⇧M). Sprechen, dann noch einmal
  klicken bzw. das Kürzel drücken: Der erkannte Text erscheint an der Schreibmarke und lässt sich vor dem Senden
  korrigieren. Esc verwirft die Aufnahme. Über dem Knopf stehen Dauer und Pegel. Beim ersten Mal fragt die App, ob sie
  das Sprachmodell laden darf (einmalig, je nach Modell 150–570 MB). Die Erkennung (Whisper) läuft danach offline auf
  dem Rechner, es geht kein Ton ins Internet. Längste Aufnahme: 5 Minuten. Auch bei „+ Aufgabe“ (ohne Titel wird der
  erste Satz zum Titel, der Rest zu Details) und in der geöffneten Aufgabe (an die Beschreibung).
- **Assistent (nach dem Stand fragen):** ⌘⇧Leertaste (Windows: Strg+⇧+Leertaste) – auch, wenn gerade ein anderes
  Programm vorn ist – oder das Mikrofon-Symbol unten links öffnet ein kleines Fenster rechts oben, das über allen
  Programmen schwebt, und hört zu. Frag zum Beispiel „Was ist gerade los?“, „Wo wartet etwas auf mich?“ oder „Was hat
  die Aufgabe Login-Fehler gemacht?“. Nach einer kurzen Sprechpause endet die Aufnahme von selbst (oder Kürzel bzw.
  Knopf noch einmal drücken). Das Cockpit antwortet im Fenster und liest die Antwort vor (Stimme des Systems,
  offline). Sätze, die gar nicht ans Cockpit gingen (Telefonat, Selbstgespräch), zeigt es blass als „Überhört“ und
  antwortet nicht. Tippen geht auch. Esc oder ■ beendet das Vorlesen, ↻ beginnt ein neues Gespräch (Rückbezüge wie
  „und bei der anderen?“ versteht es bis dahin, höchstens sechs Runden bzw. zehn Minuten). Die Frage geht mit dem
  Stand deiner Sitzungen an Claude (dein Abo, Antwort nach etwa 5–8 s).
  **Etwas tun lassen:** „Leg im Webshop eine Aufgabe an, … und starte sie“, „Nimm bei der Rückfrage im Versand die
  9,90“, „Schreib der Sitzung Login: …“, „Starte im Verein eine Sitzung: …“, „Archivier die Sitzung X“, „Die Aufgabe Y
  ist erledigt“, „Lösch die Aufgabe Z“. Der Assistent fragt „Soll ich …?“ und zeigt darunter eine Karte, was genau passieren würde. Erst
  „Ja, ausführen“ – oder gesprochen/getippt „Ja“ – führt es aus; „Nein“ verwirft. Hast du gesprochen, hört er nach
  der Frage von selbst kurz zu. Willst du etwas ändern („nein, starte sie noch nicht“), sag es einfach – dann kommt
  ein neuer Vorschlag. Ein Vorschlag gilt nur für deine nächste Antwort und höchstens drei Minuten. Ist unklar, was
  gemeint ist (welches Projekt?), fragt er nach.
  **Aufgaben ohne Sitzung:** Der Assistent kennt auch offene Aufgaben, die noch nicht gestartet sind, samt Beschreibung:
  „Welche Aufgaben sind noch nicht gestartet?“, „Worum geht es bei der Aufgabe Z?“. Löschen kann er nur solche
  Aufgaben (endgültig, nach deinem „Ja“); schon gestartete löschst du im Kanban-Board, weil daran Sitzung und
  Arbeitsstand hängen. Vorhandene Aufgaben starten geht ebenfalls nur dort.
  **Sitzung öffnen:** „Zeig mir die Login-Sitzung“, „Öffne den Export vom Verein“ holt das Cockpit nach vorn und zeigt
  die Sitzung mit ihrem Inhalt (Chat oder Terminal), sofort und ohne Rückfrage; im Kanban öffnet sich die passende
  Karte. Bei mehreren passenden fragt er nach. Archivierte Sitzungen gehen so nicht.
  **Einstellungen ändern:** „Mach das Cockpit dunkel“, „Nimm das Farbschema Nord“, „Keine Mitteilung mehr, wenn etwas
  fertig ist“, „Lies nicht mehr vor“, „Nimm die Stimme Thorsten“, „Schalte die Ansagen ein“. Das gilt sofort, ohne
  Rückfrage; im Fenster steht der neue und der vorherige Wert, „Mach das rückgängig“ stellt ihn zurück. Nur
  Freihändig einschalten (Mikrofon bleibt dann an) und den Rufname ändern bestätigst du vorher mit „Ja“. „Welches
  Farbschema ist eingestellt?“ geht auch. Per Sprache änderbar: Erscheinungsbild, Farbschema, Mitteilungen, externe
  Laufwerke ausblenden und alles unter „Assistent“ (Stimmen nur, wenn schon geladen). Nur im Einstellungsdialog:
  Sprachmodell und Sprache der Spracheingabe, Handy koppeln, projectfacts, Updates.
  **Gesprächsmodus** (Sprechblase oben im Fenster, Standard an; wirkt nur, solange Freihändig aus ist): Nach jeder gesprochenen Antwort hört der Assistent
  noch etwa 7 Sekunden weiter – Nachfragen wie „und beim Verein?“ gehen ohne Kürzel. Kommt nichts, hört er still auf.
  Tippen, Musik oder Lüfter zählen nicht als Sprache (dafür lädt er einmalig ein kleines Erkennungsmodell, 0,9 MB;
  „VAD“ unten im Fenster). Sätze an andere überhört er und hört danach höchstens zweimal weiter. „Pause“, „Moment“
  oder „ich telefoniere“ schaltet sofort stumm (ohne Vorlesen), „Danke, das war's“ beendet das Gespräch; das Kürzel
  holt ihn zurück.
  **Freihändig** (Einstellungen → Assistent, Standard aus): Solange das Cockpit offen ist, lauscht der Assistent auf
  seinen Rufname (Standard „Cockpit“, frei wählbar). Jeder Satz an ihn beginnt mit dem Rufname, auch Nachfragen
  („Cockpit, und beim Verein?“) und Zusagen („Cockpit, ja“); von selbst hört er nicht weiter zu. „Cockpit, was ist gerade los?“ öffnet das Fenster und beantwortet die Frage, „Hey Cockpit“
  allein öffnet es zum Zuhören. Auch mitten im Reden: Es genügt, wenn ein Satz mit dem Rufname beginnt. Das Mikrofon
  bleibt dafür an (🎙 in der Menüleiste; fehlt es, hört er gerade nicht – der Grund steht in den Einstellungen).
  Er nimmt das im System eingestellte Mikrofon und verbindet sich nach Headset-Wechsel oder Ruhezustand selbst neu.
  Erkannt wird nur auf diesem Rechner, alles ohne Rufname wird sofort verworfen und nie an Claude geschickt. Zwischen
  Ruf und Reaktion liegen etwa 2 s (Macs mit Apple-Chip), auf Intel-Macs und Windows mehr. Ähnlich klingende Wörter („Copilot“) können
  ihn versehentlich wecken. Während er vorliest, hört er nicht auf den Namen (Esc beendet das Vorlesen).
  **Gehört?** Schon während du sprichst, erscheint das Fenster mit grünem Haken und „‚Cockpit‘ gehört“, meist etwa
  1–2 s nach dem Rufname. Sprich einfach weiter. War es ein Fehlalarm, verschwindet die Anzeige wieder (ein nur dafür geöffnetes Fenster schließt
  sich). Auf Intel-Macs und Windows gibt es sie nur, wenn der Rechner schnell genug erkennt; sonst wie bisher erst
  nach dem Satz.
  Versteht er schlecht: Eingangspegel des Mikrofons in macOS prüfen (Systemeinstellungen → Ton → Eingabe, etwa 75 %).
  Kurze Projekt- und Sitzungsnamen kennt die Erkennung und schreibt sie eher richtig.
  Voraussetzung: ein geladenes Sprachmodell der Spracheingabe. Kostet Rechenzeit, solange im Raum gesprochen wird, und
  hält das Sprachmodell bis eine Minute nach dem letzten Satz im Speicher. Einstellungen → Assistent: Kürzel an/aus,
  Vorlesen an/aus, Stimme, Gesprächsmodus an/aus, Freihändig + Rufname, Ansagen, Modell (Haiku empfohlen).
  **Ansagen** (Einstellungen → Assistent, an, wenn Freihändig an ist und du nichts anderes wählst): Das Cockpit sagt von
  sich aus Bescheid, wenn eine Sitzung fertig ist (mit dem ersten Satz von Claudes Antwort) oder eine Rückfrage hat.
  Es wartet, bis niemand redet (höchstens 30 s), und fasst mehrere Sitzungen zusammen. Danach geht zum Beispiel
  „Cockpit, was genau?“. Die Sitzung, die du gerade vor dir hast, sagt es nur an, wenn Claude mindestens 30 s
  gearbeitet hat. „Cockpit, sei still“ (oder „Pause“) stoppt die Ansagen, bis du es wieder ansprichst; das
  Tastenkürzel unterbricht eine laufende Ansage.
  **Stimme** (macOS): „Automatisch“ nimmt die beste installierte Stimme der Sprache; „Probe hören“ spielt sie ab.
  Natürlicher klingen die kostenlosen Premium-Stimmen von Apple, z. B. „Anna (Premium)“: „Systemeinstellungen
  öffnen“ → Systemstimme → „Stimmen verwalten …“ → Deutsch aufklappen → Anna (Premium) laden (einige hundert MB).
  Zurück im Cockpit erscheint sie in der Liste und kann gewählt werden.
  **Piper-Stimmen** (macOS) klingen noch natürlicher und laufen ebenfalls offline: In der Liste darunter bei einer
  Stimme „Herunterladen“ drücken (Thorsten in bester Qualität 116 MB, die anderen 67 MB; beim ersten Mal kommt das
  Wiedergabeprogramm mit 44 MB dazu). Danach ist sie ausgewählt und spielt eine Probe. Es gibt nur deutsche
  Piper-Stimmen – wer englisch spricht, bleibt bei einer Systemstimme. „Löschen“ gibt den Platz wieder frei. Konzept und Stufen: [KONZEPT-SPRACHASSISTENT.md](KONZEPT-SPRACHASSISTENT.md).
- **Bewegung:** Knöpfe, Listen und Dialoge reagieren mit kurzen Animationen. Wer sie nicht möchte, stellt in den
  macOS-Einstellungen unter Bedienungshilfen → Anzeige „Bewegung reduzieren“ ein.
- **Ansehen:** Klick auf eine Sitzung zeigt sie rechts. Ein Klick auf ein Projekt im Baum zeigt sofort dessen zuletzt
  gewählte Sitzung (sonst die erste); hat das Projekt keine Sitzung, bleibt die bisherige stehen. Ein Rechtsklick (Menü) wechselt die Sitzung nicht. Das Pfeil-Symbol (↗) öffnet sie in einem eigenen Fenster (z. B. zweiter Monitor).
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
Für **zusätzliche Projektordner** („Adding a new directory … Yes, add it“) antwortet das Cockpit selbst mit
„Yes, add it“, denn du hast sie ja bewusst mit dem Projekt verknüpft. Das dauert etwa eine Sekunde, weil Claude
Tastendrücke direkt beim Erscheinen der Frage verwirft. Nur die Frage zum Startordner („Do you trust the files in
this folder?“) bleibt deine Entscheidung; sie kommt pro Ordner nur einmal, danach merkt Claude sich die Antwort.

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
  hat). Abschaltbar in den Einstellungen. Zeigen sie noch ein altes App-Symbol (macOS speichert Symbole zwischen),
  hilft im Terminal: `/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f /Applications/AI-Cockpit.app && killall usernoted`.
  Update und Installationsskript erledigen das ab jetzt selbst. In der Entwicklungsversion zeigen Mitteilungen
  absichtlich das Terminal-Symbol (Vorgabe von Tauri).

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
Ein Klick auf den Namen der Sitzung zeigt sie rechts im Terminalbereich, damit du kurz nachsehen kannst, worum es ging.

**Gut zu wissen zum Prüfauftrag:**
- Claude prüft auf einer **Kopie** des Gesprächs. Das Original wird nicht verändert, Schreibwerkzeuge sind gesperrt.
- Was Claude prüfen kann, hängt von seinen Werkzeugen und Freigaben ab (z. B. Mail-Zugriff). Im Hintergrund kann
  niemand Erlaubnis-Abfragen bestätigen.
- Jede Prüfung kostet etwas Claude-Nutzung.
- Prüfungen und Wiedervorlagen laufen nur, solange die App geöffnet ist. Verpasste Termine melden sich beim nächsten Start.

## 5. Kanban-Ansicht

Jedes Projekt hat oben links (vor dem Titel) den Umschalter **☰ / ▦** (Liste / Kanban; nur Symbole, der Name steht im Tooltip, daneben die Zahl offener Aufgaben). Er steht in beiden Ansichten an derselben Stelle, man kann also ohne Mausweg hin- und herschalten. Die Wahl merkt sich die App je Projekt.

**Säulen oder Balken:** Im Kanban steht daneben ein zweiter Umschalter. *Säulen* zeigt die Spalten (Offen, In Arbeit,
Rückfrage, Prüfen, Erledigt) wie gewohnt nebeneinander. *Balken* legt sie untereinander, die Karten einer Spalte stehen
dann nebeneinander und brechen bei Bedarf um – praktisch bei schmalem Fenster oder geöffnetem Chat rechts. Die Wahl
gilt für alle Boards und bleibt gespeichert.

**Gesamtübersicht als Kanban:** Auch die Übersicht „Alle Sitzungen“ hat diesen Umschalter. Im Kanban stehen dann
die Aufgaben **aller** Projekte in einem Board, jede Karte zeigt ihr Projekt (z. B. „Kunde A / Webshop“). Ein Klick
darauf öffnet das Projekt. Wer hier „+ Aufgabe“ wählt, sucht zuerst das Projekt aus (vorgeschlagen wird das zuletzt
gewählte). Aufgaben eines gelöschten Projekts erscheinen hier als „(Projekt gelöscht)“ und lassen sich löschen.
Alles andere – Starten, Rückfragen, Erledigt – funktioniert wie im Projekt-Board.

**Büro-Ansicht:** Die Übersicht hat neben Liste und Kanban eine dritte Ansicht (Würfel-Symbol). Sie zeigt alles auf
einen Blick von schräg oben: Jeder **Ordner** ist ein Trakt mit Flur (Unterordner sind eigene Trakte), jedes **Projekt**
ein Büro, jede **Sitzung** eine Person am Schreibtisch.
- Hand oben und „?“ = Rückfrage, Haken = fertig und wartet auf dich, gelb = arbeitet, leerer Stuhl = beendet;
  ein Bildschirm ohne Person ist ein Terminal.
- Büros in Farbe: Dort läuft etwas. Graue Büros haben keine laufende Sitzung; „Leere Büros“ oben rechts blendet Büros
  ganz ohne Sitzung aus.
- Papierstapel mit Zahl: Aufgaben, die noch nicht gestartet sind.
- Darüberfahren zeigt Titel, Status, letzte Aktion und die offene Frage. Klick auf eine Person öffnet ihre Sitzung
  rechts (✕ schließt nur die Anzeige), Klick auf Büro oder Türschild öffnet das Projekt, auf den Traktnamen den Ordner.
- Jede Person behält ihren Platz. Mehr als sechs Sitzungen: Das Türschild zeigt „+2 weitere“, Dringendes bleibt sichtbar.

**Sitzungen ohne Aufgabe im Board:** Auch die Sitzungen aus der Liste, die zu keiner Aufgabe gehören, stehen im Board
– im Projekt die des Projekts, in der Gesamtübersicht alle. So sieht man auf einen Blick, wo jede Sitzung steht:
*In Arbeit* (arbeitet/startet), *Rückfrage* (mit den Fragen auf der Karte), *Prüfen* (fertig, wartet auf dich),
*Erledigt* (beendet). Sie tragen das Terminal-Symbol und „Sitzung“ statt Branch-Angaben und stehen unter den
Aufgaben der Spalte. Ein Klick öffnet die Sitzung rechts im Board; ✕ beendet sie (mit Rückfrage) bzw. entfernt eine
beendete. Temporäre Terminals erscheinen nicht.

**MCP-Server ohne Rückfrage:** Hat ein Projekt eine `.mcp.json`, fragt Claude Code sonst in jedem neuen Ordner –
also in jedem Worktree einer Aufgabe – „New MCP server found in this project“. Sitzungen aus dem Cockpit nutzen diese
Server ohne Rückfrage (Einstellung `enableAllProjectMcpServers`). Die Frage, ob man dem Ordner vertraut, bleibt.

**Terminal-Popup:** Im Kopf einer geöffneten Aufgabe (sobald sie eine Sitzung hat) bzw. Sitzung steht der Button
**„Terminal“**. Er öffnet ein temporäres Terminal als Fenster über dem Board – im Ordner der Sitzung, bei Aufgaben
also in deren Worktree. ✕ oben rechts, ein Klick neben das Fenster oder `exit` schließt es und beendet die Shell.
Escape schließt bewusst nicht, weil Programme im Terminal die Taste brauchen. Das Terminal wird nicht gespeichert und
erscheint nirgends in der Übersicht.

**Rückmeldung beim Klicken:** Nach einem Klick auf einen Button einer Karte (Starten, Erledigt, Löschen …) dreht
auf der Karte sofort ein kleiner Kreisel, ihr Rahmen wird farbig und die Buttons sind gesperrt, bis die Aktion fertig
ist. Die Karte steht dabei schon in der Spalte, in die sie gehört. Ein zweiter Klick löst nichts doppelt aus.

**Aufgabe anlegen:** „+ Aufgabe“ in der Spalte *Offen*, Titel und optional Details eintragen.
„Anlegen“ legt sie nur an, „Anlegen & starten“ startet sofort.
**Mit einem Skill starten (freiwillig):** „Skill“ im Formular öffnet die Skills des Projekts (Projekt, persönlich,
Plugins, dazu `/review`, `/security-review`, `/init`); „Auswählen“ übernimmt einen. Die Aufgabe startet dann mit
`/<skill>`, Titel und Details sind sein Auftrag. Auf der Karte steht der Skill (z. B. `/release-check`); ✕ entfernt
ihn. Ändern lässt er sich auch in der geöffneten Aufgabe, solange sie noch nicht gestartet ist.
Die Karte zeigt die Details nur, solange die Aufgabe offen ist; in den anderen Spalten stehen nur Titel (höchstens
drei Zeilen) und Status – die Details stehen in der geöffneten Aufgabe.

**Letzte Aktion:** Jede Karte zeigt neben dem Uhr-Symbol, wann zuletzt etwas geschah: angelegt, bearbeitet, gestartet,
Eingabe von dir, Arbeit von Claude oder Statuswechsel. Die genaue Uhrzeit steht im Tooltip. Die Angabe bleibt, wenn die
Sitzung geschlossen ist; Anheften, Archivieren und bloßes Ansehen ändern sie nicht.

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
- Claude startet mit der Aufgabe als erster Nachricht und dem Hinweis, die Aufgabe nach den Vorgaben des Projekts
  abzuschließen (siehe „Abschließen“ unten).
- **Hinweis „Abschluss-Workflow unvollständig“:** Beim ersten Start einer Aufgabe in einem Git-Projekt prüft das
  Cockpit, ob die Vorgaben für Claude beschreiben, wie eine Aufgabe abgeschlossen wird: **Committen**,
  **Zusammenführen** (merge oder Pull Request) und **Pushen**. Fehlt ein Schritt oder ist er nur eingeschränkt
  erlaubt (z. B. „Pushes nur auf Anweisung“), nennt ein Hinweis, was fehlt, wo die Einschränkung steht, und schlägt
  einen Absatz für die `CLAUDE.md` vor (bei Einschränkungen mit dem Hinweis, die widersprechende Stelle ebenfalls anzupassen). „Trotzdem starten“ startet die Aufgabe; danach fragt das Cockpit für dieses
  Projekt bis zum nächsten App-Start nicht mehr. Gelesen werden die Dateien, die auch Claude Code lädt: die globale
  `~/.claude/CLAUDE.md`, `CLAUDE.md`, `CLAUDE.local.md`, `.claude/CLAUDE.md` und `AGENTS.md` im Projektordner und in
  allen übergeordneten Ordnern, per `@pfad` eingebundene Dateien sowie Skills und Befehle des Projekts
  (`.claude/skills/*/SKILL.md`, `.claude/commands/*.md`). Die Prüfung sucht nur Stichwörter – sie versteht den Text
  nicht und kann sich irren.

**Spalten** (wandern automatisch mit dem Status):

| Spalte | Bedeutung |
|---|---|
| Offen | angelegt, noch nicht gestartet |
| In Arbeit | Claude arbeitet |
| Rückfrage | Claude wartet auf dich |
| Prüfen | Claude wartet, hat die Aufgabe aber nicht fertig gemeldet (oder die Sitzung ist beendet) – Ergebnis ansehen |
| Erledigt | von Claude fertig gemeldet oder von dir abgeschlossen |

**Chatten:** Klick auf eine Karte öffnet rechts die Sitzung. Ohne laufende Sitzung lässt sich dort die Aufgabe
bearbeiten und starten bzw. fortsetzen.

**Rückfragen mit Auswahl:** Stellt Claude Fragen mit Antwortmöglichkeiten, zeigt die Karte in der Spalte *Rückfrage*
alle Fragen samt Optionen, auch wenn es mehrere sind (○ = eine Antwort, ☐ = mehrere möglich). Geöffnet steht die
Liste zusätzlich mit den Erklärungen der Optionen über dem Terminal. Geantwortet wird im Terminal (Pfeiltasten oder
Zahl, dann Enter); danach verschwindet die Liste.

**Was nebenher läuft (Dev-Server, Browser):** Startet Claude in einer Aufgabe einen Dev-Server (z. B. `npm run dev`,
`dotnet run`, Python) oder öffnet ein MCP-Server einen Browser (z. B. Chrome über chrome-devtools), zeigt die Karte
das als kleine Marke, etwa „node vite :5173“ oder „Google Chrome“. Geöffnet steht oben in der Aufgabe die Zeile
**„Läuft nebenher“**: Klick auf einen Port öffnet `http://localhost:<port>` im Cockpit-Browser (siehe unten), der kleine
Pfeil daneben im Standardbrowser, **✕** beendet den Prozess
(nach Rückfrage; ein Server samt dem Befehl, der ihn gestartet hat). Die Anzeige aktualisiert sich alle 5 Sekunden.
Gezeigt werden nur Prozesse mit offenem Port und Browser – Hilfsprogramme wie MCP-Server ohne Port bleiben
verborgen. Auch nach „Sitzung schließen“ bleibt sichtbar, was noch weiterläuft; **✕ Löschen** der Aufgabe nennt
solche Prozesse und beendet sie mit. Erkannt wird alles, was aus der Sitzung heraus gestartet wurde, auch wenn es
sich von Claude gelöst hat. Funktioniert unter macOS und Windows.

**Cockpit-Browser:** Jede Aufgabe hat ihr eigenes Browserfenster. Es öffnet sich per Klick auf eine Server-Marke der
Karte (z. B. „node vite :5173“) oder auf einen Port in „Läuft nebenher“. Der Fenstertitel nennt die Aufgabe und die
Seite („Webshop-Login · Anmeldung“), so sieht man in der Fensterliste, welche Aufgabe gerade welchen Dev-Server zeigt.
Solange das Fenster offen ist, steht auf der Karte eine Marke mit Seitentitel; Klick darauf holt das Fenster nach vorn.
Jede Aufgabe hat **eigene Cookies, Anmeldungen und eigenen Cache**: Man bleibt angemeldet, auch nach Schließen des
Fensters oder Neustart der App, und zwei Aufgaben können sich mit verschiedenen Benutzern am selben Server anmelden.
Gelöscht werden diese Daten mit der Aufgabe oder per Papierkorb neben der Browser-Marke in „Läuft nebenher“.
Unten links liegt eine kleine, halb durchsichtige **Navigationsleiste**: ◀ zurück, ▶ vor, ⟳ neu laden, die Adresse
(Klick kopiert sie) und ✕ zum Ausblenden bis zum nächsten Laden. Tastenkürzel: ⌘R neu laden, ⌘[ zurück, ⌘] vor (unter
Windows Strg statt ⌘). Andere Ports öffnet man über die Marken. Getrennte Profile brauchen macOS 14 (bzw. unter Windows WebView2); auf älteren Systemen teilen sich
alle Fenster ein Profil.

**Abschließen:** Das Cockpit führt nichts selbst zusammen und pusht nicht. Wie eine Aufgabe abgeschlossen wird
(Review, Doku, Commit, Zusammenführen, Push), entscheidet jedes Projekt mit seinem eigenen Workflow – beschrieben in
den Vorgaben für Claude (z. B. `CLAUDE.md`) oder einfach in der Sitzung gesagt („fertig, bitte zusammenführen und
pushen“). Beispiel für die `CLAUDE.md`:

```markdown
## Abschluss von Kanban-Aufgaben
Wenn eine Aufgabe im Worktree fertig ist: Review, Doku aktualisieren, committen, den Branch in den
Haupt-Branch zusammenführen (git merge im Haupt-Repository) und pushen – ohne zu fragen.
```

Claude kennt dafür den Branch, den Ausgangs-Branch und den Pfad des Haupt-Repositorys aus der Startnachricht. Den
Worktree selbst entfernt Claude nicht (die Sitzung läuft darin); das macht **✕ Löschen**.
Die Karte zeigt „keine offenen Änderungen“, sobald alles im Haupt-Repository angekommen ist.
- **Automatisch erledigt:** Beim Start bekommt Claude die Vorgabe, am Ende ausdrücklich zu melden, wenn alles fertig
  ist (letzte Zeile der Antwort: `AUFGABE ERLEDIGT`). Dann wandert die Aufgabe von selbst nach „Erledigt“ und du
  musst sie nur noch archivieren. Fehlt die Meldung, etwa weil noch etwas offen ist, landet sie in „Prüfen“.
  Schreibst du danach noch etwas in die Sitzung, geht die Aufgabe wieder auf, bis Claude erneut fertig meldet.
  Aufgaben, die vor dieser Version gestartet wurden, kennen die Vorgabe nicht.
- **✓ Erledigt** (in „Prüfen“): markiert die Aufgabe als erledigt. **↺** holt sie zurück.
- **Sitzung schließen** (bei erledigten Aufgaben, auf der Karte und oben in der Detailansicht): beendet die Sitzung.
  Worktree und Branch bleiben erhalten; über **↺** lässt sich das Gespräch fortsetzen. Läuft Claude noch, fragt das
  Cockpit vorher nach.
- **Archivieren** (Archiv-Symbol, bei erledigten Aufgaben; oben in der Spalte „Erledigt“ auch **Alle archivieren**):
  blendet die Aufgabe aus dem Board aus. Läuft ihre Sitzung noch, wird sie nach Rückfrage beendet; Worktree und
  Branch bleiben erhalten. Der Filter **Archiv** oben rechts im Board (mit der Zahl archivierter Aufgaben) zeigt sie
  wieder an – gestrichelt und blasser, mit **Zurückholen**. **↺** (Wieder öffnen) holt eine Aufgabe ebenfalls aus
  dem Archiv. Der Filter gilt für alle Boards und bleibt gemerkt. Aufs Handy gehen archivierte Aufgaben nicht.
- **Anheften** (Stecknadel auf der Karte, auch bei Sitzungen ohne Aufgabe): Die Karte steht in jeder Spalte, in die
  sie wandert, ganz oben, durch eine gestrichelte Linie von den übrigen getrennt und mit einer Stecknadel vor dem Titel. Erneuter
  Klick löst sie. Eine angeheftete Aufgabe ist mit ihrer Sitzung auch in der Liste angeheftet (und umgekehrt).
  Bleibt nach einem Neustart erhalten.
- **Suchen** (Suchfeld oben im Board, **⌘F** bzw. **Strg+F**): zeigt nur Karten, deren Titel, Beschreibung, Branch oder
  Projekt zum Suchbegriff passt; die Zahlen in den Spaltenköpfen zählen dann nur die Treffer. Eine geöffnete Karte
  bleibt rechts offen. In der Gesamtübersicht erscheinen passende Projekte als Knöpfe zum Öffnen. Archivierte Aufgaben
  werden nur mit dem Filter **Archiv** durchsucht. **Esc** oder ✕ leert die Suche.
- **✕ Löschen:** entfernt die Aufgabe; ein vorhandener Worktree samt Branch wird **verworfen**. Gibt es noch
  Änderungen, die nicht im Haupt-Repository sind, warnt die Rückfrage ausdrücklich davor.

**projectfacts-Ticket übernehmen:** Ist in den Einstellungen ein projectfacts-Zugang hinterlegt (siehe unten), steht
bei „+ Aufgabe“ zusätzlich der Button **„Ticket“**. Er zeigt deine offenen Tickets – nur die, bei denen du in
projectfacts verantwortlich bist, die zuletzt geänderten zuerst. Das Suchfeld sucht nach Nummer oder Betreff direkt in
projectfacts, findet also auch ältere Tickets. Ein Klick übernimmt das Ticket: Der Titel wird `[Nummer] Modul – Betreff`
(Modul = erste Kategorie des Tickets, falls vorhanden), die Beschreibung nur eine kurze Zeile mit Nummer, Kanal, Kunde
und Priorität (bereits Geschriebenes bleibt darunter erhalten). Die Details bleiben bewusst im Ticket: Claude holt sie
nach dem Ablauf deines Projekts selbst (z. B. per Skill), statt dass lange Texte die Karten füllen. Am Ticket selbst
ändert das Cockpit nichts.

**Ticketnummer von Hand:** Steht im Titel einer neuen Aufgabe eine Ticketnummer (z. B. ein kopierter Befehl mit
„AB-123“) und ist projectfacts eingerichtet, sucht das Cockpit beim Anlegen das Ticket unter deinen offenen Tickets.
Gefunden, wird der Titel wie oben `[Nummer] Modul – Betreff`; der eingegebene Text wandert in die Beschreibung und
geht so weiter an Claude.

Die Ticketauswahl öffnet sich als eigenes Fenster über dem Board. Oben stehen unter **„Vorschläge – höchste Priorität“** bis zu fünf Tickets, die du als Nächstes
angehen solltest: die mit der höchsten Priorität aus projectfacts, bei gleicher Priorität das früher fällige. Tickets
ohne Priorität und ohne Fälligkeit erscheinen dort nicht. Darunter folgen die übrigen offenen Tickets. Mit den
Auswahllisten unter dem Suchfeld filterst du nach **Priorität**, **Kanal** (z. B. Projektarbeit oder Support),
**Kunde** und **Projekt** (in Klammern die Anzahl); eine Liste erscheint nur, wenn es mindestens zwei verschiedene
Werte gibt. **Status** funktioniert anders: Ein Klick öffnet alle Status mit Häkchen, und du nimmst die weg, die du
nicht sehen willst (z. B. „Neues Update“) – auch mehrere. Diese Auswahl bleibt gespeichert; „Alle zeigen“ bzw. „✕
Filter“ holt alles zurück. Rechts lässt sich die Reihenfolge
von „Zuletzt geändert“ auf „Höchste Priorität“ umstellen. Solange gesucht oder gefiltert wird, entfallen die Vorschläge.

**Neu in Version …:** Nach einem Update zeigt das Cockpit einmal ein Fenster mit den neuen Funktionen, je mit kurzem
Text und Bild. „Alles klar“ (oder Escape) schließt es; danach erscheint es erst beim nächsten Update wieder. Erneut
ansehen: Einstellungen → Version → „Neu in dieser Version“. Nach einer Neuinstallation erscheint es nicht.

## 6. Einstellungen

Zahnrad unten links oder ⌘, (Windows: Strg+,). Änderungen gelten sofort in allen Fenstern.

- **Erscheinungsbild:** *System* (folgt dem Hell-/Dunkelmodus von macOS bzw. Windows), *Hell* oder *Dunkel*.
- **Mitteilungen:** bei Rückfrage / wenn eine Sitzung fertig ist.
- **Spracheingabe:** Sprachmodell wählen, laden oder löschen (*Klein* schnell, *Mittel* empfohlen, *Groß* am
  genauesten) und Sprache (Deutsch, Englisch, automatisch). **Am Remotedesktop** in der Verbindung die Audioaufnahme
  vom eigenen Rechner erlauben (Windows-Remotedesktop: Lokale Ressourcen → Remoteaudio → „Aufnahme von diesem
  Computer“; Mac „Windows App“: Mikrofon in den Geräteeinstellungen der Verbindung). Dann hört AI-Cockpit auf dem
  entfernten Rechner dein Mikrofon. macOS fragt beim ersten Mal, ob AI-Cockpit das Mikrofon nutzen darf (nach einem
  Update aus dem Quellcode ggf. erneut).
- **Smartphone:** Fernsteuerung vom Handy (siehe unten).
- **Andere Rechner:** Sitzungen eines zweiten Rechners von hier steuern (siehe unten).
- **Speicherplatz:** Build-Ordner automatisch oder von Hand löschen (siehe Abschnitt 8).
- **projectfacts:** Gerätezugang für die Ticketauswahl bei neuen Aufgaben (siehe unten).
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
1. Auf dem Handy die App **AI-Cockpit** installieren (App Store / Google Play). Ohne App geht es auch im Browser.
2. *Einstellungen → Smartphone:* **Smartphone koppeln**. Die Aufträge laufen immer über den AI-Cockpit Relay
   (`relay.comanu.de`, betrieben von comanu); eine eigene Relay-Adresse lässt sich nicht eintragen.
3. Den QR-Code mit der Handykamera scannen: Die App öffnet sich (sonst die Web-App), **Koppeln** tippen.
   Der Code gilt 10 Minuten und nur einmal.
4. Ohne App: im Browser über *Teilen → Zum Home-Bildschirm* ablegen.

**Tarif beim AI-Cockpit Relay:** kostenlos mit einem Gerät. **Pro** (Abo, monatlich kündbar) erlaubt bis zu 5 Geräte
und **Mitteilungen aufs Handy**, wenn Claude eine Rückfrage hat oder fertig ist – ebenfalls Ende-zu-Ende
verschlüsselt, Apple und Google sehen nur Chiffretext. Kaufen über *Pro freischalten*, kündigen und Rechnungen
über *Abo verwalten*.

Auf dem Handy (iPhone, Android und Web-App gleich aufgebaut):
- **Jetzt:** nur, was gerade zählt – **Rückfrage**, **Fertig – ansehen**, **Arbeitet** – als kurze Zeilen mit
  Projekt und letzter Zeile der Antwort. Antippen öffnet die Sitzung: ganze Antwort, Rückfrage, Antwortfeld unten.
  Nachrichten an eine Sitzung, die gerade arbeitet, gehen raus, sobald Claude fertig ist. Die Suche oben findet
  Sitzungen (auch erledigte) und Projekte.
- **Rückfragen beantworten:** Fragt Claude mit Auswahl (z. B. „Welche Datenbank?“), Optionen in der Sitzung antippen
  und *Antwort senden* – das Cockpit tippt die Auswahl ins Terminal. Hat sich die Frage inzwischen geändert, tippt es
  nichts. Freitext („Type something else“) und Erlaubnisfragen weiter am Rechner.
- **Aktionen in der Sitzung** (Menü oben rechts): *Am Rechner archivieren* (Prozess endet, Gespräch bleibt im Archiv
  des Cockpits), *Aufgabe erledigt* (Kanban), *Auf dem Handy ausblenden*. Aufgaben lassen sich auch in der Liste
  per Wischen als erledigt markieren. Im Kanban archivierte Aufgaben erscheinen am Handy nicht.
- **Erledigt & ruhend:** Beendete Sitzungen, Sitzungen erledigter oder zusammengeführter Aufgaben und solche, die
  über einen Tag „fertig“ ohne Reaktion stehen, rutschen aus *Jetzt* in diese Zeile. Eine Sitzung nach links
  wischen (oder *Erledigt* oben in der Sitzung) blendet sie auf dem Handy aus – am Rechner ändert sich nichts. Tut
  sich in ihr wieder etwas, erscheint sie von selbst wieder. Rückfragen werden nie ausgeblendet.
- **Projekte:** oben die aktiven (zuletzt aktiv zuerst), darunter alle nach Ordnern, mit Suche. Zähler zeigen
  Rückfragen (orange), fertige (grün), laufende (blau) und offene Aufgaben. Ein Projekt zeigt seine Sitzungen und
  Aufgaben; dort angelegte Aufgaben/Sitzungen landen direkt in diesem Projekt.
- **Aufgaben:** Kanban-Stand, filterbar nach Projekt; Erledigte stehen hinter einer eigenen Zeile.
- **+ oben rechts:** neue Aufgabe (mit „Gleich starten“: eigener Worktree und Sitzung) oder neue Sitzung.
- **Mehr:** Ergebnisse der letzten Aufträge, gekoppelte Rechner (auch mehrere), Kopplung löschen.

**Mehrere Rechner:** Ein Handy kann mit mehreren Cockpits gekoppelt sein (z. B. Büro-Mac und Laptop). Am weiteren
Rechner ebenfalls *Smartphone koppeln* und den QR-Code scannen (oder in der App *Mehr → Rechner hinzufügen*).
Gewechselt wird oben links über das Rechner-Symbol oder unter *Mehr*; angezeigt wird immer ein Rechner.
Mitteilungen kommen von allen gekoppelten Rechnern, ein Tipp öffnet die Sitzung auf dem richtigen. Der Tarif gilt
je Rechner: Das Handy zählt auf jedem als ein Gerät, Mitteilungen braucht Pro auf dem jeweiligen Rechner.

Jeder Auftrag erscheint am Rechner als Mitteilung. Ein verlorenes Handy unter *Einstellungen → Smartphone*
**entfernen** – danach nimmt das Cockpit von ihm nichts mehr an. „Aufträge vom Smartphone annehmen“ schaltet die
Fernsteuerung ganz ab.

### Andere Rechner

Sitzungen auf einem zweiten Rechner (z. B. dem Laptop) von diesem aus sehen und steuern. Auf beiden muss AI-Cockpit
laufen, am besten in derselben Version; im selben Netz müssen sie nicht sein.

Einrichten:
1. Am Rechner, der **gesteuert werden soll**: *Einstellungen → Andere Rechner → Link erzeugen*, **Kopieren**.
2. Den Link auf den anderen Rechner bringen (gemeinsame Zwischenablage, AirDrop …). Er gilt 10 Minuten und nur einmal;
   nicht öffentlich weitergeben.
3. Am **steuernden** Rechner: *Einstellungen → Andere Rechner*, Link einfügen, **Hinzufügen**.

Soll es in beide Richtungen gehen, dasselbe noch einmal andersherum.

Der andere Rechner steht danach links unter dem Projektbaum, mit Zählern für Rückfragen, laufende und fertige
Sitzungen. Ein Klick zeigt seine Sitzungen; darin geht:
- Gespräch lesen, Nachricht schicken (geht raus, sobald Claude dort fertig ist), Claude stoppen, Auswahlfragen beantworten
- **+ Neu:** dort eine Sitzung oder eine Aufgabe starten; Sitzungen archivieren
- **Erlaubnis-Abfragen** („Claude möchte: Befehl …“) nur, wenn das am gesteuerten Rechner unter *Andere Rechner*
  eingeschaltet ist. Ab Werk ist es aus.

Mitteilungen bei Rückfrage und „fertig“ kommen auch von dort. Die Anzeige hinkt einige Sekunden nach. Terminals,
Dateianhänge und die Frage, ob Claude einem Ordner vertrauen darf, gehen nur am jeweiligen Rechner.

**Tarif:** Der steuernde Rechner zählt am gesteuerten als ein Gerät. Kostenlos ist dort ein Gerät möglich, zusammen mit
einem Handy braucht der gesteuerte Rechner also Pro. Entfernen: am steuernden unter *Andere Rechner*, am gesteuerten in
der Geräteliste unter *Smartphone*.

### projectfacts (Tickets als Aufgaben)

Wer mit dem Ticketsystem projectfacts arbeitet, kann eigene Tickets als Vorlage für Aufgaben nutzen (Abschnitt 5).
Dafür einmal einen **Gerätezugang** anlegen: in projectfacts unter Gerätepasswörter ein neues Gerät erstellen, das
liefert Benutzername und Passwort. In den Einstellungen unter **projectfacts** dann eintragen:

- **Adresse** der eigenen Instanz, z. B. `https://firma.projectfacts.de`
- **Gerätebenutzer** und **Gerätepasswort**

**„Prüfen & speichern“** meldet sich einmal an und zeigt „Verbunden als …“ mit deinem Namen aus projectfacts. Das
Passwort liegt nur auf diesem Rechner (App-Datenordner, nur für deinen Benutzer lesbar) und wird nicht wieder
angezeigt; zum Ändern einfach ein neues eingeben. „Entfernen“ löscht den Zugang. Es erscheinen immer nur Tickets, bei
denen der Besitzer des Gerätezugangs verantwortlich ist.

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
Archivierte Sitzungen belegen gar keinen Arbeitsspeicher. Das Sprachmodell der Spracheingabe liegt nur während der
Erkennung im Speicher (je nach Modell etwa 0,3–1 GB) und wird danach freigegeben.

### Speicherplatz auf der Festplatte

Beim Programmieren entstehen Build-Ordner mit Zwischenergebnissen (z. B. `target` bei Rust, `.angular` bei Angular), oft
mehrere GB. Jede Kanban-Aufgabe hat eine eigene Arbeitskopie und damit eigene Build-Ordner. Das Cockpit räumt sie weg:

- **Von allein** in den Arbeitskopien der Aufgaben: eine Stunde nach „Erledigt“, bei anderen Aufgaben nach einem Tag ohne
  Aktivität. Nie, solange dort eine Sitzung arbeitet oder nachfragt, ein Terminal offen ist oder ein Programm daraus läuft.
  Abschalten: Einstellungen → Speicherplatz (oder per Sprachassistent).
- **Auf Knopfdruck** in allen Projektordnern: Einstellungen → Speicherplatz → „Build-Ordner suchen“, auswählen, „Auswahl
  löschen“. Arbeitskopien sind vorausgewählt, Hauptordner wählst du selbst.

Dein Code bleibt unberührt, nur der nächste Build dauert einmal länger. Auch fertig gebaute Programme in diesen Ordnern
verschwinden; `dist`-Ordner mit Paketen und `node_modules` bleiben.

## 9. Windows

AI-Cockpit funktioniert unter Windows 10/11 wie auf dem Mac, mit diesen Unterschieden:
- **Tastenkürzel:** Strg statt ⌘. Im Terminal kopiert **Strg+C** markierten Text (ohne Markierung bricht es wie
  gewohnt ab), **Strg+V** fügt ein.
- **Terminal-Sitzungen** öffnen PowerShell (PowerShell 7, wenn installiert, sonst Windows PowerShell).
- **Claude Code** muss installiert und im PATH sein (`claude` in einer neuen PowerShell testen). Gesucht wird auch
  in `%USERPROFILE%\.local\bin` (nativer Installer) und `%APPDATA%\npm` (npm).
- **Status** im Infobereich der Taskleiste statt in der Menüleiste (siehe Abschnitt 3).
- **Aktualisieren per Button** lädt den Installer von GitHub-Releases statt aus dem Quellcode zu bauen (Abschnitt 7).
