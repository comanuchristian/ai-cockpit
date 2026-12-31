# Konzept: Mit dem Cockpit sprechen (Sprachassistent)

Stand: 21.12.2026 · Status: **Stufen 1 bis 4 umgesetzt** (Variante B, Technik in ARCHITEKTUR.md „Sprachassistent“)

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
bestätigt man kurz („Soll ich …?“ → „Ja“); harmlose Einstellungen gelten sofort. Reine Fragen („Was läuft gerade?“) beantwortet das Cockpit sofort.

## Grenzen und Kosten
- **Speicher** (Projektgrundsatz): Whisper braucht beim Erkennen 0,3–1 GB. Dauerhaft geladen bleibt nur die kleine
  VAD; Whisper wird erst bei Sprache geladen und nach einer Pause von etwa einer Minute wieder freigegeben.
  Tonpuffer höchstens 30 s als Ringpuffer.
- **Wartezeit** (Stand 31.12.: Claude ~1–2 s, siehe ARCHITEKTUR.md „Tempo“; ursprüngliche Schätzung:) Erkennung ~0,5–2 s plus Claude-Antwort ~3–8 s. Für ein Gespräch spürbar, aber brauchbar. Ein kleines,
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

## Entscheidungen (21.12.)
- **Stimme: offline** mit den Systemstimmen (macOS `AVSpeechSynthesizer`, Windows SAPI). Nichts verlässt den Rechner.
- **Modell:** per Test ausgewählt (siehe unten). Vorschlag: Haiku als Standard, in den Einstellungen änderbar.
- **Platz in der Oberfläche:** zwei Entwürfe zum Vergleich: (A) Assistent als Spalte rechts in der Übersicht,
  (B) schwebendes Fenster über allen Programmen, aufrufbar mit einem Tastenkürzel. **Entschieden: B.**

## Modelltest (21.12.)
Aufbau: `claude -p --model <m> --tools "" --no-session-persistence --output-format json`, Lagebild mit drei
Beispielsitzungen (Rückfrage, fertig, arbeitet), sechs gesprochene Sätze, je einmal.

| Satz | erwartet | Haiku | Sonnet | Opus |
|---|---|---|---|---|
| „Was ist gerade los bei mir?“ | gemeint, Überblick | ✓ | ✓ | ✓ |
| „Ja ich ruf dich gleich zurück, bin grad noch im Termin.“ | **nicht** gemeint | ✓ | ✓ | ✓ |
| „Nimm beim Webshop die 9,90.“ | Rückfrage beantworten | ✓ | ✓ (als `send` mit Rückfrage) | ✓ |
| „Mach mal im Verein eine Aufgabe …“ | Aufgabe, bestätigen | ✓ | ✓ | ✓ |
| „Mist, wo ist denn jetzt mein Kaffee hin.“ | **nicht** gemeint | ✓ | ✓ | ✓ |
| „Was hat der Login-Fehler eigentlich gemacht?“ | erklären | ✓ | ✓ | ✓ |
| Antwortzeit je Satz | | 4,8–6,7 s | 3,7–6,7 s | 4,8–7,7 s |

Ergebnis:
- Alle drei erkennen in diesem Test zuverlässig, ob sie gemeint sind, und antworten in kurzem, gesprochenem Deutsch.
- Die Zeit hängt kaum am Modell: Den größten Teil kostet der Start von `claude` je Aufruf (einige Sekunden).
  Schneller wird es mit einem dauerhaft laufenden Assistenzprozess (`--input-format stream-json`), der nur nach
  längerer Pause beendet wird.
- Die Feldnamen der Aktionen schwanken (`sitzung`/`sitzungId`, `titel`/`text`). Für die Umsetzung braucht es ein
  festes JSON-Schema und eine Prüfung im Kern, die unbekannte Aktionen verwirft.
- Fallstrick beim Testaufbau: `claude -p` liest zusätzlich die Standardeingabe. In einer Schleife unbedingt
  `< /dev/null` anhängen, sonst landen fremde Texte im Auftrag (im Kern: `stdin` auf `null` setzen).
- Grenze: sechs Sätze mit einem kleinen Lagebild. Ein echtes Lagebild mit vielen Sitzungen und Missverständnissen
  der Spracherkennung muss in Stufe 1 noch geprüft werden.
