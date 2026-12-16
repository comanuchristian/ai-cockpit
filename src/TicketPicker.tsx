import { useEffect, useMemo, useRef, useState } from "react";
import { api, PfTicket, PfTicketDetail } from "./api";
import { Icon } from "./Icons";

/**
 * Auswahl eines eigenen offenen projectfacts-Tickets für „Neue Aufgabe“.
 * Die Liste kommt vom Kern (nur Tickets, bei denen der Benutzer des Gerätezugangs verantwortlich ist).
 */
export function TicketPicker({
  onPick,
  onClose,
}: {
  onPick: (t: PfTicketDetail) => void;
  onClose: () => void;
}) {
  const [tickets, setTickets] = useState<PfTicket[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [loading, setLoading] = useState<number | null>(null);
  const [sortBy, setSortBy] = useState<"changed" | "priority">("changed");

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
    const t = setTimeout(
      () => load(query.trim(), false),
      query.trim() ? 400 : 0,
    );
    return () => clearTimeout(t);
  }, [query]);

  // Filter (Dropdowns) wirken auf die geladene Liste; „Alle“ = leerer Wert
  const [filter, setFilter] = useState<Filter>(NO_FILTER);
  const [hiddenStates, setHiddenStatesRaw] = useState<string[]>(loadHiddenStates);
  const setHiddenStates = (h: string[]) => {
    setHiddenStatesRaw(h);
    try {
      localStorage.setItem(HIDDEN_STATES_KEY, JSON.stringify(h));
    } catch {
      /* egal */
    }
  };
  const stateCounts = useMemo(() => {
    const m = new Map<string, number>();
    for (const t of tickets ?? []) m.set(t.state, (m.get(t.state) ?? 0) + 1);
    return [...m.entries()].sort((a, b) => a[0].localeCompare(b[0]));
  }, [tickets]);
  const options = useMemo(() => filterOptions(tickets ?? []), [tickets]);
  // Gewählte Werte, die es in der neuen Liste nicht mehr gibt, zurücksetzen (sonst leere Liste ohne sichtbaren Grund)
  useEffect(() => {
    if (!tickets) return;
    setFilter((f) => {
      const next = { ...f };
      for (const k of FILTER_KEYS)
        if (f[k] && !options[k].some((o) => o.value === f[k])) next[k] = "";
      return FILTER_KEYS.some((k) => next[k] !== f[k]) ? next : f;
    });
  }, [options]);
  const filtered = (tickets ?? []).filter((t) => matches(t, filter) && !hiddenStates.includes(t.state));
  const sorted =
    sortBy === "priority" ? [...filtered].sort(byPriority) : filtered;
  // Vorschläge: die wichtigsten offenen Tickets oben, solange nicht gesucht/gefiltert wird
  // Ausgeblendete Status zählen nicht als Filter (bleiben gespeichert), Vorschläge kommen aus dem Rest
  const plain = !query.trim() && FILTER_KEYS.every((k) => !filter[k]);
  const suggested = plain ? suggestions((tickets ?? []).filter((t) => !hiddenStates.includes(t.state))) : [];
  const shown = suggested.length
    ? [...suggested, ...sorted.filter((t) => !suggested.includes(t))]
    : sorted;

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

  // Eigenes Fenster über dem Board: In der schmalen Kanban-Spalte wäre für Filter und Betreffs kein Platz
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal pf-picker" onClick={(e) => e.stopPropagation()}>
        <h2 className="pf-picker-title">projectfacts-Ticket übernehmen</h2>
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
          <button
            title="Neu laden"
            onClick={() => load(query.trim(), true)}
            disabled={!tickets && !error}
          >
            <Icon name="restart" />
          </button>
          <button title="Schließen" onClick={onClose}>
            <Icon name="x" />
          </button>
        </div>
        {tickets && tickets.length > 0 && (
          <div className="pf-picker-filters">
            {FILTER_KEYS.map((k) =>
              options[k].length > 0 ? (
                <select
                  key={k}
                  value={filter[k]}
                  title={`Nach ${FILTER_LABELS[k]} filtern`}
                  className={filter[k] ? "active" : undefined}
                  onChange={(e) =>
                    setFilter((f) => ({ ...f, [k]: e.target.value }))
                  }
                >
                  <option value="">{FILTER_LABELS[k]}: alle</option>
                  {options[k].map((o) => (
                    <option key={o.value} value={o.value}>
                      {o.label} ({o.count})
                    </option>
                  ))}
                </select>
              ) : null,
            )}
            {stateCounts.length > 1 && (
              <StateFilter states={stateCounts} hidden={hiddenStates} onChange={setHiddenStates} />
            )}
            <select
              value={sortBy}
              title="Sortierung"
              onChange={(e) =>
                setSortBy(e.target.value as "changed" | "priority")
              }
            >
              <option value="changed">Zuletzt geändert</option>
              <option value="priority">Höchste Priorität</option>
            </select>
            {(FILTER_KEYS.some((k) => filter[k]) || hiddenStates.length > 0) && (
              <button
                title="Filter zurücksetzen (auch ausgeblendete Status wieder zeigen)"
                onClick={() => {
                  setFilter(NO_FILTER);
                  setHiddenStates([]);
                }}
              >
                <Icon name="x" /> Filter
              </button>
            )}
          </div>
        )}
        {error && (
          <p className="small" style={{ color: "var(--red)", margin: 0 }}>
            {error}
          </p>
        )}
        {!tickets && !error && (
          <p className="muted small" style={{ margin: 0 }}>
            {query.trim()
              ? "Suche in projectfacts …"
              : "Lade deine offenen Tickets …"}
          </p>
        )}
        {tickets && (
          <div className="pf-picker-list">
            {shown.length === 0 && (
              <p className="muted small" style={{ margin: 4 }}>
                {query.trim() || !plain
                  ? "Kein offenes Ticket von dir passt dazu."
                  : "Keine offenen Tickets, bei denen du verantwortlich bist."}
              </p>
            )}
            {shown.map((t, i) => (
              <div key={t.id} style={{ display: "contents" }}>
                {i === 0 && suggested.length > 0 && (
                  <div className="pf-picker-section">
                    Vorschläge – höchste Priorität
                  </div>
                )}
                {i === suggested.length && suggested.length > 0 && (
                  <div className="pf-picker-section">
                    Weitere offene Tickets
                  </div>
                )}
                <button
                  className={
                    i < suggested.length ? "pf-ticket suggested" : "pf-ticket"
                  }
                  disabled={loading !== null}
                  onClick={() => pick(t)}
                >
                  <span className="pf-ticket-no">{t.number}</span>
                  <span className="pf-ticket-subject">
                    {loading === t.id ? "Lade …" : t.subject}
                  </span>
                  <span className="pf-ticket-meta muted">
                    {t.priority != null && (
                      <span className="pf-prio">Prio {t.priority}</span>
                    )}
                    {t.due && (
                      <span className="pf-due">fällig {formatDate(t.due)}</span>
                    )}
                    {[t.channel, t.module, t.organization, t.project, t.state]
                      .filter(Boolean)
                      .join(" · ")}
                  </span>
                </button>
              </div>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

// ---------- Filter, Sortierung, Vorschläge ----------

/** Wie viele Tickets oben als Vorschlag erscheinen */
const SUGGESTIONS = 5;

// Status ist kein Dropdown, sondern eine Liste zum Ausblenden (mehrere Status wegklicken, siehe StateFilter)
type FilterKey = "priority" | "channel" | "organization" | "project";
type Filter = Record<FilterKey, string>;
const FILTER_KEYS: FilterKey[] = ["priority", "channel", "organization", "project"];
const FILTER_LABELS: Record<FilterKey, string> = {
  priority: "Priorität",
  channel: "Kanal",
  organization: "Kunde",
  project: "Projekt",
};
const NO_FILTER: Filter = {
  priority: "",
  channel: "",
  organization: "",
  project: "",
};
/** Ausgeblendete Status bleiben gespeichert (man blendet meist immer dieselben aus) */
const HIDDEN_STATES_KEY = "ai-cockpit.pf.hiddenStates";
function loadHiddenStates(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(HIDDEN_STATES_KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}
/** Platzhalter im Filter für „Feld nicht gesetzt“ (z. B. Ticket ohne Priorität) */
const NONE = "\u0000ohne";

function valueOf(t: PfTicket, k: FilterKey): string {
  const v = k === "priority" ? t.priority : t[k];
  return v == null || v === "" ? NONE : String(v);
}

function matches(t: PfTicket, f: Filter): boolean {
  return FILTER_KEYS.every((k) => !f[k] || valueOf(t, k) === f[k]);
}

/** Auswahlwerte je Filter aus der geladenen Liste, mit Anzahl. Priorität absteigend, sonst alphabetisch. */
function filterOptions(
  list: PfTicket[],
): Record<FilterKey, { value: string; label: string; count: number }[]> {
  const out = {} as Record<
    FilterKey,
    { value: string; label: string; count: number }[]
  >;
  for (const k of FILTER_KEYS) {
    const counts = new Map<string, number>();
    for (const t of list)
      counts.set(valueOf(t, k), (counts.get(valueOf(t, k)) ?? 0) + 1);
    // Nur ein Wert (z. B. alle ohne Priorität) = Filter nutzlos, dann kein Dropdown
    if (counts.size < 2) {
      out[k] = [];
      continue;
    }
    out[k] = [...counts.entries()]
      .map(([value, count]) => ({
        value,
        count,
        label:
          value === NONE
            ? `ohne ${FILTER_LABELS[k]}`
            : k === "priority"
              ? `Prio ${value}`
              : value,
      }))
      .sort((a, b) => {
        if (a.value === NONE || b.value === NONE)
          return a.value === NONE ? 1 : -1;
        return k === "priority"
          ? Number(b.value) - Number(a.value)
          : a.label.localeCompare(b.label);
      });
  }
  return out;
}

/** Wichtigste zuerst: höhere Priorität, dann frühere Fälligkeit, dann zuletzt geändert (Reihenfolge der Liste). */
function byPriority(a: PfTicket, b: PfTicket): number {
  const pa = a.priority ?? -Infinity;
  const pb = b.priority ?? -Infinity;
  if (pa !== pb) return pb - pa;
  if (a.due !== b.due)
    return !a.due ? 1 : !b.due ? -1 : a.due.localeCompare(b.due);
  return 0; // Array.sort ist stabil: sonst bleibt „zuletzt geändert“
}

/** Bis zu fünf Vorschläge: nur Tickets mit Priorität oder Fälligkeit (sonst wäre es nur die Liste noch einmal). */
export function suggestions(list: PfTicket[]): PfTicket[] {
  return list
    .filter((t) => t.priority != null || t.due)
    .sort(byPriority)
    .slice(0, SUGGESTIONS);
}

function formatDate(iso: string): string {
  const d = new Date(iso);
  return isNaN(d.getTime())
    ? iso.slice(0, 10)
    : d.toLocaleDateString("de-DE", {
        day: "2-digit",
        month: "2-digit",
        year: "numeric",
      });
}

/** Titel der Aufgabe aus dem Ticket: Nummer und Modul vorn, damit man die Karte sofort zuordnen kann. */
export function ticketTitle(t: PfTicket): string {
  const subject = t.subject.trim();
  const mod = t.module?.trim();
  // Modul nicht doppeln, wenn der Betreff schon damit beginnt
  const head = mod && !subject.toLowerCase().startsWith(mod.toLowerCase()) ? `${mod} – ` : "";
  return `[${t.number}] ${head}${subject}`.trim();
}

/**
 * Beschreibung der Aufgabe aus dem Ticket: nur eine kurze Zeile. Die Details (Anfrage, Verlauf) bleiben im
 * Ticket – Claude holt sie nach dem Ablauf des Projekts selbst (z. B. per Skill oder Skript), statt dass lange
 * Texte die Karten füllen. Vorhandener Text bleibt darunter erhalten.
 */
export function ticketDescription(t: PfTicketDetail, existing: string): string {
  const line = [
    `projectfacts-Ticket ${t.number}`,
    t.channel && `Kanal: ${t.channel}`,
    t.organization && `Kunde: ${t.organization}`,
    t.priority != null && `Priorität: ${t.priority}`,
  ]
    .filter(Boolean)
    .join(" · ");
  const rest = existing.trim();
  return rest ? `${line}\n\n${rest}` : line;
}

/** Ticketnummer im Text, z. B. „IN20-17249“ (auch in eckigen Klammern); null = keine. */
export function findTicketNumber(text: string): string | null {
  const m = text.match(/\b([A-Z][A-Z0-9]{1,9}-\d{1,7})\b/);
  return m ? m[1] : null;
}

/** Status ausblenden: Liste mit Häkchen, mehrere Status auf einmal wegklicken. */
function StateFilter({
  states,
  hidden,
  onChange,
}: {
  states: [string, number][];
  hidden: string[];
  onChange: (h: string[]) => void;
}) {
  const shown = states.filter(([s]) => !hidden.includes(s)).length;
  return (
    <details className={"pf-states" + (hidden.length ? " active" : "")}>
      <summary title="Status ein- und ausblenden">
        Status: {hidden.length ? `${shown} von ${states.length}` : "alle"}
      </summary>
      <div className="pf-states-list">
        {states.map(([s, n]) => (
          <label key={s}>
            <input
              type="checkbox"
              checked={!hidden.includes(s)}
              onChange={(e) =>
                onChange(e.target.checked ? hidden.filter((h) => h !== s) : [...hidden, s])
              }
            />
            {s || "ohne Status"} <span className="muted">({n})</span>
          </label>
        ))}
        {hidden.length > 0 && (
          <button onClick={() => onChange([])}>Alle zeigen</button>
        )}
      </div>
    </details>
  );
}
