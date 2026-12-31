/**
 * Inhalte des Popups „Neu in Version X“ (Pflicht bei jedem Release, siehe CLAUDE.md).
 * Je Version die neuen Funktionen: kurzer Text + Screenshot (neutrale Beispieldaten, keine echten Projekte/Kunden).
 * Screenshots liegen in `src/assets/whatsnew/` und werden mitgebaut. Neueste Version oben.
 */
import schneller0116 from "./assets/whatsnew/0.1.16-schneller.png";
import gehoert0115 from "./assets/whatsnew/0.1.15-gehoert.png";
import buero0115 from "./assets/whatsnew/0.1.15-buero.png";
import einstellungen0115 from "./assets/whatsnew/0.1.15-einstellungen.png";
import suche0114 from "./assets/whatsnew/0.1.14-suche.png";
import assistent0113 from "./assets/whatsnew/0.1.13-assistent.png";
import spracheingabe0113 from "./assets/whatsnew/0.1.13-spracheingabe.png";
import skill0113 from "./assets/whatsnew/0.1.13-skill.png";
import anheften0113 from "./assets/whatsnew/0.1.13-anheften.png";
import skillsTippen0112 from "./assets/whatsnew/0.1.12-skills-tippen.png";
import skillsUebersicht0112 from "./assets/whatsnew/0.1.12-skills-uebersicht.png";
import bewegung0111 from "./assets/whatsnew/0.1.11-bewegung.png";
import kopieren0110 from "./assets/whatsnew/0.1.10-kopieren.png";
import diff0110 from "./assets/whatsnew/0.1.10-diff.png";
import dateisuche0110 from "./assets/whatsnew/0.1.10-dateisuche.png";
import chat019 from "./assets/whatsnew/0.1.9-chat.png";
import tickets019 from "./assets/whatsnew/0.1.9-tickets.png";
import start019 from "./assets/whatsnew/0.1.9-start.png";
import tickets018 from "./assets/whatsnew/0.1.8-tickets.png";
import browser018 from "./assets/whatsnew/0.1.8-browser.png";
import mobile018 from "./assets/whatsnew/0.1.8-mobile.png";

export interface WhatsNewItem {
  title: string;
  text: string;
  image?: string;
}

export interface WhatsNewRelease {
  version: string;
  items: WhatsNewItem[];
  /** Kleinere Verbesserungen ohne eigenen Screenshot */
  also?: string[];
}

export const RELEASES: WhatsNewRelease[] = [
  {
    version: "0.1.16",
    items: [
      {
        title: "Der Assistent antwortet deutlich schneller",
        text:
          "Fragst du zum Beispiel „Cockpit, wo wartet etwas auf mich?“, kommt die Antwort jetzt meist nach wenigen Sekunden. " +
          "Er bereitet sich schon vor, während du noch sprichst oder tippst.",
        image: schneller0116,
      },
    ],
    also: [
      "Der Assistent wartet nach deinem Satz etwas kürzer, bevor er antwortet.",
      "Fragen an den Assistenten lösen deine eigenen Claude-Hooks nicht mehr aus und laden keine MCP-Server.",
      "Spracheingabe: Das Sprachmodell lädt schon während der Aufnahme, der Text erscheint früher.",
    ],
  },
  {
    version: "0.1.15",
    items: [
      {
        title: "Der Assistent zeigt sofort, dass er dich gehört hat",
        text:
          "Freihändig (Einstellungen → Assistent) genügt der Rufname, z. B. „Cockpit, was ist gerade los?“. Der grüne Haken " +
          "erscheint jetzt schon, während du noch sprichst. Auf langsameren Rechnern kommt er wie bisher nach dem Satz.",
        image: gehoert0115,
      },
      {
        title: "Büro-Ansicht",
        text:
          "In der Übersicht gibt es neben Liste und Kanban ein Büro: Jeder Ordner ist ein Trakt, jedes Projekt ein Raum, jede " +
          "Sitzung eine Person am Schreibtisch. Wer die Hand hebt, hat eine Rückfrage, der grüne Haken heißt fertig. Ein " +
          "Klick öffnet die Sitzung oder das Projekt.",
        image: buero0115,
      },
      {
        title: "Einstellungen per Sprache ändern",
        text:
          "Sag oder tipp dem Assistenten zum Beispiel „Mach das Cockpit dunkel“, „Nimm das Farbschema Nord“ oder „Lies nicht " +
          "mehr vor“. Er stellt es sofort um.",
        image: einstellungen0115,
      },
    ],
    also: [
      "Freihändig sagt der Assistent von sich aus Bescheid, wenn eine Sitzung fertig ist oder eine Rückfrage hat. „Cockpit, sei still“ stoppt das.",
      "Freihändig reagiert er nur noch auf Sätze, die mit dem Rufnamen beginnen, und versteht ihn zuverlässiger.",
      "Behoben: Die Frage „Andere reden nur“ kam beim Assistenten an, obwohl sie niemand gestellt hatte.",
      "Sprache wird genauer erkannt, auch die Namen deiner Projekte. Auf Macs mit Apple-Chip geht es deutlich schneller.",
      "Der Assistent kennt auch Aufgaben, die noch nicht gestartet sind, und kann sie nach deinem „Ja“ löschen.",
      "Karten und Liste zeigen, wann zuletzt etwas passiert ist.",
    ],
  },
  {
    version: "0.1.14",
    items: [
      {
        title: "Suchen in Liste und Kanban",
        text:
          "Das Suchfeld oben (⌘F, Windows: Strg+F) zeigt beim Tippen nur noch passende Aufgaben und Sitzungen – gesucht wird " +
          "in Titel, Beschreibung und Projekt. In der Übersicht erscheinen passende Projekte als Knöpfe, ein Klick öffnet " +
          "sie. Esc leert die Suche.",
        image: suche0114,
      },
    ],
  },
  {
    version: "0.1.13",
    items: [
      {
        title: "Mit dem Cockpit sprechen",
        text:
          "⌘⇧Leertaste (Windows: Strg+⇧Leertaste, in jedem Programm) oder das Mikrofon unten links öffnet den Assistenten. Frag nach dem Stand " +
          "(„Wartet irgendwo jemand auf mich?“) – die Antwort wird vorgelesen. Er kann auch Aufgaben anlegen, Sitzungen " +
          "starten oder Rückfragen beantworten, aber erst nach deinem „Ja“. Sätze, die nicht ihm gelten, überhört er.",
        image: assistent0113,
      },
      {
        title: "Spracheingabe",
        text:
          "Sprechen statt tippen: Mikrofon-Knopf im Chat (⌘⇧M, Windows: Strg+⇧M) und bei Aufgaben. Die Erkennung läuft offline auf deinem " +
          "Rechner, das Sprachmodell wird beim ersten Mal geladen. Am Remotedesktop klappt es, wenn die Verbindung das " +
          "Mikrofon durchreicht (Einstellungen → Spracheingabe).",
        image: spracheingabe0113,
      },
      {
        title: "Aufgabe mit einem Skill starten",
        text:
          "„Skill“ bei „+ Aufgabe“ wählt einen Skill des Projekts, z. B. einen festen Ablauf fürs Release. Claude ruft ihn " +
          "als Erstes auf, Titel und Beschreibung sind sein Auftrag.",
        image: skill0113,
      },
      {
        title: "Anheften und Projektfarben",
        text:
          "Mit der Stecknadel bleiben wichtige Aufgaben und Sitzungen oben in ihrer Spalte und in der Liste. Die Karten " +
          "zeigen außerdem dezent die Farbe ihres Projekts.",
        image: anheften0113,
      },
    ],
    also: [
      "Vorlesen mit natürlicheren Offline-Stimmen (Einstellungen → Assistent → Stimme).",
      "MCP-Server aus der .mcp.json eines Projekts laufen in Cockpit-Sitzungen ohne Rückfrage.",
      "Die Knöpfe unten in der Seitenleiste brechen um, statt abgeschnitten zu werden.",
    ],
  },
  {
    version: "0.1.12",
    items: [
      {
        title: "Skills direkt im Chat",
        text:
          "Tipp „/“ im Chat: Neben den Befehlen von Claude Code erscheinen jetzt alle deine Skills – aus dem Projekt, aus " +
          "deinem Benutzerordner und von installierten Plugins –, jeweils mit kurzer Beschreibung und Herkunft. Hinter den " +
          "Namen schreibst du, worum es gehen soll.",
        image: skillsTippen0112,
      },
      {
        title: "Übersicht aller Skills",
        text:
          "„Skills“ unten rechts im Chat zeigt alle Skills mit Erklärung, nach Herkunft sortiert und durchsuchbar. " +
          "„Verwenden“ übernimmt einen Skill ins Nachrichtenfeld.",
        image: skillsUebersicht0112,
      },
    ],
    also: [
      "Windows: Ist Claude Code über npm installiert, starten Sitzungen jetzt auch, wenn der Pfad Leerzeichen enthält " +
        "(vorher: „Der Befehl \"C:\\Program\" ist entweder falsch geschrieben …“).",
    ],
  },
  {
    version: "0.1.11",
    items: [
      {
        title: "Mehr Bewegung in der Oberfläche",
        text:
          "Knöpfe heben sich beim Überfahren leicht an, Symbole wachsen mit, Einträge in Listen rücken ein Stück nach rechts. " +
          "Antwortmöglichkeiten bei Rückfragen leuchten auf, Dialoge und neue Nachrichten gleiten weich herein. Wer in den " +
          "Bedienungshilfen „Bewegung reduzieren“ eingestellt hat, bekommt keine Animationen.",
        image: bewegung0111,
      },
    ],
    also: ["Vollbild auf dem Mac: Das Fenster holt sich beim Wechsel den Tastaturfokus zurück (für Schreibmarke und Hover-Effekte)."],
  },
  {
    version: "0.1.10",
    items: [
      {
        title: "Chat wie in VS Code, Code mit einem Klick kopieren",
        text:
          "Claudes Antworten stehen als Text, deine Nachrichten als Kasten. Codeblöcke haben oben „Kopieren“, ein Klick auf " +
          "`Code` im Text kopiert genau dieses Wort oder diesen Befehl, Befehle in den Arbeitsschritten haben ein Kopier-Symbol.",
        image: kopieren0110,
      },
      {
        title: "Änderungen, Dateien und Gedanken",
        text:
          "„Änderung“ zeigt, was Claude an einer Datei geändert hat – rot entfernt, grün neu. Dateipfade öffnen per Klick im " +
          "Editor (VS Code an der richtigen Zeile). „Gedanken“ klappt Claudes Überlegungen auf.",
        image: diff0110,
      },
      {
        title: "Dateien mit @ finden, Kürzel wie in VS Code",
        text:
          "Tipp @ und ein paar Buchstaben – das Cockpit sucht passende Dateien im Projekt. Außerdem: ↑/↓ holt frühere " +
          "Nachrichten, / schlägt Befehle vor, Esc stoppt Claude, Umschalt+Tab wechselt den Modus. Das Tastatur-Symbol " +
          "unten rechts zeigt alle Kürzel.",
        image: dateisuche0110,
      },
    ],
    also: [
      "Über einer Sitzung stehen alle Sitzungen desselben Projekts als Reiter; „+“ startet eine weitere.",
      "Zurückspulen: Das Pfeil-Symbol an deinen Nachrichten (oder /rewind) setzt Gespräch und auf Wunsch den Code zurück.",
      "Die Büroklammer neben „Senden“ hängt Dateien an – Claude bekommt sie als @Pfad.",
    ],
  },
  {
    version: "0.1.9",
    items: [
      {
        title: "Chat statt Terminal",
        text:
          "Claude-Sitzungen erscheinen jetzt als Chat: deine Nachrichten rechts, Claudes Antworten links, Arbeitsschritte als " +
          "kleine Zeilen dazwischen. Rückfragen und Erlaubnisse beantwortest du per Knopf. Oben rechts schaltest du jederzeit " +
          "ins Terminal. Markierter Text wird sofort kopiert – im Chat und im Terminal.",
        image: chat019,
      },
      {
        title: "Modell und Modus wählen",
        text:
          "Neben „Sitzung starten“ und bei „+ Aufgabe“ wählst du auf Wunsch das Modell (Fable, Opus, Sonnet, Haiku) und den " +
          "Modus, z. B. den Planmodus. „Standard“ lässt alles wie in Claude Code eingestellt.",
        image: start019,
      },
      {
        title: "Tickets: Kanal, Status ausblenden, kurze Titel",
        text:
          "In der Ticketauswahl filterst du nach Kanal (z. B. Projektarbeit oder Support) und blendest mehrere Status auf " +
          "einmal aus. Übernommene Tickets heißen „[Nummer] Modul – Betreff“; die Details bleiben im Ticket.",
        image: tickets019,
      },
    ],
    also: [
      "Kanban-Karten zeigen die Beschreibung nur noch in „Offen“ – die anderen Spalten bleiben übersichtlich.",
      "Eine Ticketnummer im Titel einer neuen Aufgabe wird erkannt und der Titel entsprechend gesetzt.",
      "Der Cockpit-Browser hat unten links eine kleine Leiste: zurück, vor, neu laden, Adresse kopieren.",
    ],
  },
  {
    version: "0.1.8",
    items: [
      {
        title: "Ticket-Vorschläge und Filter",
        text:
          "Bei „+ Aufgabe“ → „Ticket“ stehen oben die fünf wichtigsten offenen projectfacts-Tickets (höchste Priorität, " +
          "dann früheste Fälligkeit). Darunter filterst du nach Priorität, Kunde, Projekt und Status und sortierst nach Priorität.",
        image: tickets018,
      },
      {
        title: "Cockpit-Browser jetzt auch unter Windows",
        text:
          "Startet eine Sitzung einen Dev-Server, erscheint er auch unter Windows auf der Kanban-Karte – mit Knopf für den " +
          "eigenen Browser der Sitzung und ✕ zum Beenden.",
        image: browser018,
      },
      {
        title: "Mehr vom Handy aus",
        text:
          "Auf dem Handy beantwortest du Rückfragen von Claude per Antippen, archivierst Sitzungen und hakst Aufgaben als " +
          "erledigt ab. Die Android-App und die Web-App sind wie die iPhone-App aufgebaut (Jetzt, Projekte, Aufgaben).",
        image: mobile018,
      },
    ],
    also: ["Kanban-Karten springen nach einem Klick nicht mehr zwischen den Spalten hin und her."],
  },
];

function parse(v: string): number[] {
  return v.replace(/^v/, "").split(".").map((p) => parseInt(p, 10) || 0);
}

/** a > b als Versionsnummer */
export function newer(a: string, b: string): boolean {
  const x = parse(a);
  const y = parse(b);
  for (let i = 0; i < Math.max(x.length, y.length); i++) {
    if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  }
  return false;
}

/** Neuerungen nach `since` bis einschließlich `current` */
export function releasesBetween(since: string, current: string): WhatsNewRelease[] {
  return RELEASES.filter((r) => newer(r.version, since) && !newer(r.version, current));
}
