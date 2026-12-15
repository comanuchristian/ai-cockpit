/**
 * Inhalte des Popups „Neu in Version X“ (Pflicht bei jedem Release, siehe CLAUDE.md).
 * Je Version die neuen Funktionen: kurzer Text + Screenshot (neutrale Beispieldaten, keine echten Projekte/Kunden).
 * Screenshots liegen in `src/assets/whatsnew/` und werden mitgebaut. Neueste Version oben.
 */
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
