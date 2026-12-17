/**
 * Inhalte des Popups „Neu in Version X“ (Pflicht bei jedem Release, siehe CLAUDE.md).
 * Je Version die neuen Funktionen: kurzer Text + Screenshot (neutrale Beispieldaten, keine echten Projekte/Kunden).
 * Screenshots liegen in `src/assets/whatsnew/` und werden mitgebaut. Neueste Version oben.
 */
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
