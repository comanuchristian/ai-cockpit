# Konzept: Mit dem Cockpit sprechen (Sprachassistent)

Stand: 21.12.2026 · Status: **Konzept, noch nicht umgesetzt** (Machbarkeitsprüfung aus einer Kanban-Aufgabe)

## Der Wunsch
Mit AI-Cockpit über Projekte und Sitzungen **sprechen**: Das Cockpit soll Dinge eintragen (Aufgaben anlegen, einer
Sitzung antworten …), danach **erklären, was passiert ist**, und mit **Nebengeräuschen** umgehen. Wenn man gerade
etwas anderes macht oder mit jemand anderem redet, soll es das merken und nicht reagieren.

## Kurzantwort: machbar, in Stufen
Ja. Das meiste ist schon vorhanden und muss nur zusammengesteckt werden. Schwierig ist allein der letzte Teil
(„merkt, ob ich mit ihm rede“): Der geht gut genug, aber nie perfekt. Deshalb fängt man mit einem Knopf an und
macht das Zuhören erst danach freihändig.

| Teil | Vorhanden? | Aufwand |
|---|---|---|
| Mikrofon + Spracherkennung offline | ja, Spracheingabe (`voice.rs`, Whisper) | gering |
| Aktionen im Cockpit (Aufgabe anlegen/starten, Sitzung starten, antworten, Rückfrage beantworten, archivieren, erledigt) | ja, als Aufträge der Smartphone-Fernsteuerung (`remote.rs`, `Order::…`) | gering bis mittel |
| Wissen, was in Sitzungen passiert ist | ja, Gesprächsdateien lesen (`chat.rs`), Status (`sessions.rs`) | gering |
| „Denken“: Gesagtes verstehen, Aktion wählen, Ergebnis erklären | Vorbild: Claude im Hintergrund fragen (`archive.rs`, `claude -p`) | mittel |
| Antwort vorlesen | nein (macOS/Windows haben eingebaute Stimmen) | gering |
| Sprache von Geräuschen trennen (VAD) | nein, aber in whisper-rs 0.16 schon enthalten (`whisper_vad.rs`, Silero-Modell ~2 MB) | mittel |
| Erkennen, ob man das Cockpit **meint** | nein | hoch, nie ganz sicher |

## Wie es funktionieren würde

```
Mikrofon ──► VAD (Sprache oder Geräusch?) ──► Whisper (Text) ──► Assistent (Claude)
                                                                    │  bekommt: Gesagtes + Lagebild
                                                                    │  (Projekte, Sitzungen, Status,
                                                                    │   letzte Nachrichten, Aufgaben)
                                                                    ▼
                                         { gemeint: ja/nein, antwort: "…", aktionen: [...] }
                                                                    │
                       Aktionen ausführen (wie Handy-Aufträge) ◄────┤
                       Antwort vorlesen + im Fenster zeigen   ◄────┘
```

- **VAD** (Voice Activity Detection, „Sprache erkannt?“): ein kleines Modell, das nur unterscheidet, ob gerade
  jemand spricht. Tastaturklappern, Musik, Lüfter fallen hier raus, bevor die teure Erkennung startet.
- **Whisper** wandelt nur die Sprachstücke in Text. Die vorhandenen Filter (`no_speech_probability`,
  Halluzinationsfilter) bleiben.
- **Assistent:** ein Claude-Aufruf im Hintergrund wie beim Prüfauftrag, aber mit einem Lagebild statt einem
  Gespräch. Claude antwortet mit festem JSON: ob er gemeint war, was er sagt und welche Aktionen er ausführen will.
  Er darf **nur** die Cockpit-Aktionen nutzen (keine Dateien, keine Shell). Die Arbeit selbst machen weiterhin die
  Sitzungen.
- **Aktionen:** dieselben wie bei der Fernsteuerung (`remote.rs`): `Task`, `Session`, `Send`, `Answer`, `Archive`,
  `TaskDone`. Die Logik dort wird dafür in gemeinsame Funktionen gezogen, damit Handy und Sprache gleich handeln.
- **Erklären, was passiert ist:** Für „Was hat die Webshop-Sitzung gemacht?“ bekommt der Assistent die letzten
  Nachrichten dieser Sitzung (aus `chat.rs`, gekürzt) und fasst sie zusammen. Nach einer eigenen Aktion sagt er,
  was er getan hat („Aufgabe ‚Login-Fehler‘ im Webshop angelegt und gestartet“).
- **Vorlesen:** offline mit den Stimmen des Systems (macOS `AVSpeechSynthesizer` bzw. `say`, Windows SAPI). Während
  das Cockpit spricht, hört es nicht zu. Sonst würde es sich selbst erkennen (Echo).

## Nebengeräusche und „meint er mich?“
Das sind drei verschiedene Probleme:

1. **Geräusche** (Tippen, Musik, Straße): löst die VAD zuverlässig.
2. **Sprache, die nicht ans Cockpit geht** (Telefonat, Gespräch im Raum, Selbstgespräch): Dafür gibt es drei
   Wege, die man kombinieren kann:
   - **Knopf / Tastenkürzel** (sicher): Man drückt, bevor man spricht. Dann ist klar, dass das Cockpit gemeint ist.
   - **Rufname** („Cockpit, …“): Nur Sätze mit dem Rufnamen zählen. Recht sicher, braucht aber das Dauerzuhören.
   - **Gesprächsmodus mit Einschätzung** (bequem, nicht ganz sicher): Nach einer Antwort hört das Cockpit noch
     einige Sekunden weiter. Claude entscheidet bei jedem Satz mit Blick auf den Gesprächsverlauf, ob er gemeint ist
     („gemeint: nein“ → still ignorieren). Ein „Moment, ich telefoniere“ oder „Pause“ schaltet stumm.
3. **Andere Stimmen** (wer spricht?): Ein Abgleich der eigenen Stimme wäre möglich, ist aber aufwendig und für den
   Anfang nicht nötig.

Fehler bleiben möglich. Deshalb: **Aktionen mit Folgen** (Aufgabe starten, in eine Sitzung schreiben, archivieren)
bestätigt man kurz („Soll ich …?“ → „Ja“). Reine Fragen („Was läuft gerade?“) beantwortet das Cockpit sofort.

## Grenzen und Kosten
- **Speicher** (Projektgrundsatz): Whisper braucht beim Erkennen 0,3–1 GB. Dauerhaft geladen bleibt nur die kleine
  VAD; Whisper wird erst bei Sprache geladen und nach einer Pause von etwa einer Minute wieder freigegeben.
  Tonpuffer höchstens 30 s als Ringpuffer.
- **Wartezeit:** Erkennung ~0,5–2 s plus Claude-Antwort ~3–8 s. Für ein Gespräch spürbar, aber brauchbar. Ein kleines,
  schnelles Modell für den Assistenten (z. B. Haiku) verkürzt das.
- **Kosten:** Jeder Satz an den Assistenten ist ein Claude-Aufruf über das Abo des Nutzers. Ignorierte Sätze nach der
  VAD kosten nichts. Beim Gesprächsmodus kostet aber jeder Satz eine Einschätzung.
- **Datenschutz:** Ton verlässt den Rechner nie (Erkennung offline). An Claude geht nur der erkannte Text, und nur,
  wenn er durch Knopf, Rufname oder Gesprächsmodus freigegeben ist. Ein deutlich sichtbares Zeichen zeigt, wann das
  Cockpit zuhört.
- **Windows/Remotedesktop:** Aufnahme läuft dort schon. Vorlesen über SAPI muss noch getestet werden.

## Umsetzung in Stufen
1. **Fragen per Knopf** (zuerst): Tastenkürzel / Mikrofon-Knopf in der Übersicht → sprechen → Cockpit antwortet in
   einem Assistent-Feld und liest vor. Anfangs nur lesend: Stand, „Was ist passiert?“, „Wo wartet etwas auf mich?“.
2. **Aktionen:** Aufgaben anlegen/starten, Sitzung antworten, Rückfrage beantworten, archivieren, jeweils mit
   Bestätigung. Danach erklärt das Cockpit, was es getan hat. Aktionen gemeinsam mit `remote.rs` nutzen.
3. **Gesprächsmodus:** VAD, Nachfragen ohne Knopf, „gemeint?“-Einschätzung, „Pause“/„Stopp“.
4. **Freihändig (optional):** Rufname, Dauerzuhören mit Anzeige, später Stimmabgleich.

## Offene Entscheidungen (für den Start von Stufe 1)
- Stimme: offline mit den Systemstimmen (kostenlos, etwas mechanisch) oder eine bessere Online-Stimme (kostet,
  Text verlässt den Rechner)?
- Welches Claude-Modell für den Assistenten (schnell und günstig vs. genauer)?
- Wo erscheint der Assistent: eigenes Feld in der Übersicht, schwebendes Fenster oder Menüleiste?
