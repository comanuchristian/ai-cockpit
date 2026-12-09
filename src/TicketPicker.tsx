import { useEffect, useRef, useState } from "react";
import { api, PfTicket, PfTicketDetail } from "./api";
import { Icon } from "./Icons";

/**
 * Auswahl eines eigenen offenen projectfacts-Tickets für „Neue Aufgabe“.
 * Die Liste kommt vom Kern (nur Tickets, bei denen der Benutzer des Gerätezugangs verantwortlich ist).
 */
export function TicketPicker({ onPick, onClose }: { onPick: (t: PfTicketDetail) => void; onClose: () => void }) {
  const [tickets, setTickets] = useState<PfTicket[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState<number | null>(null);

  // Neueste Anfrage gewinnt: Antworten überholter Suchen werden verworfen
  const seq = useRef(0);
  const load = (q: string, force: boolean) => {
    const n = ++seq.current;
    setError(null);
    setTickets(null);
    api
      .pfMyTickets(q, force)
      .then((l) => n === seq.current && setTickets(l))
      .catch((e) => n === seq.current && setError(String(e)));
  };
  // Suche in projectfacts erst nach kurzer Tipp-Pause
  useEffect(() => {
    const t = setTimeout(() => load(query.trim(), false), query.trim() ? 400 : 0);
    return () => clearTimeout(t);
  }, [query]);

  const shown = tickets ?? [];

  const pick = async (t: PfTicket) => {
    setLoading(t.id);
    setError(null);
    try {
      onPick(await api.pfTicket(t.id));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoading(null);
    }
  };

  return (
    <div className="pf-picker">
      <div className="pf-picker-head">
        <input
          autoFocus
          placeholder="Ticket suchen (Nummer, Betreff, Kunde)"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Escape") {
              e.stopPropagation();
              onClose();
            }
            if (e.key === "Enter" && shown.length === 1) pick(shown[0]);
          }}
        />
        <button title="Neu laden" onClick={() => load(query.trim(), true)} disabled={!tickets && !error}>
          <Icon name="restart" />
        </button>
        <button title="Schließen" onClick={onClose}>
          <Icon name="x" />
        </button>
      </div>
      {error && <p className="small" style={{ color: "var(--red)", margin: 0 }}>{error}</p>}
      {!tickets && !error && <p className="muted small" style={{ margin: 0 }}>{query.trim() ? "Suche in projectfacts …" : "Lade deine offenen Tickets …"}</p>}
      {tickets && (
        <div className="pf-picker-list">
          {shown.length === 0 && (
            <p className="muted small" style={{ margin: 4 }}>
              {query.trim() ? "Kein offenes Ticket von dir passt dazu." : "Keine offenen Tickets, bei denen du verantwortlich bist."}
            </p>
          )}
          {shown.map((t) => (
            <button key={t.id} className="pf-ticket" disabled={loading !== null} onClick={() => pick(t)}>
              <span className="pf-ticket-no">{t.number}</span>
              <span className="pf-ticket-subject">{loading === t.id ? "Lade …" : t.subject}</span>
              <span className="pf-ticket-meta muted">
                {[t.organization, t.state].filter(Boolean).join(" · ")}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

/** Titel der Aufgabe aus dem Ticket */
export function ticketTitle(t: PfTicketDetail): string {
  return `[${t.number}] ${t.subject}`.trim();
}

/** Beschreibung der Aufgabe aus dem Ticket; vorhandener Text bleibt darunter erhalten. */
export function ticketDescription(t: PfTicketDetail, existing: string): string {
  const lines = [
    `projectfacts-Ticket ${t.number}: ${t.subject}`,
    [t.organization && `Kunde: ${t.organization}`, t.contact && `Kontakt: ${t.contact}`, t.project && `Projekt: ${t.project}`, `Status: ${t.state}`]
      .filter(Boolean)
      .join(" · "),
  ];
  if (t.content) lines.push("", "Anfrage:", t.content);
  const rest = existing.trim();
  return rest ? `${lines.join("\n")}\n\n${rest}` : lines.join("\n");
}
