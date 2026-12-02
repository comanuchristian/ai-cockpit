import { useEffect, useRef, useState } from "react";
import { api, ArchiveEntry, ArchivePlan, daysFromNow, fmtDate } from "./api";
import { Icon } from "./Icons";

interface Props {
  /** Titel der Sitzung */
  title: string;
  /** Neue Archivierung: ID der laufenden Sitzung (für Claudes Vorschlag) */
  sessionId?: string;
  /** Bearbeiten: vorhandener Eintrag */
  entry?: ArchiveEntry;
  /** Ist es ein Claude-Gespräch? Nur dann gehen Vorschlag und Prüfauftrag. */
  isClaude: boolean;
  onCancel: () => void;
  onDone: (plan: ArchivePlan) => void;
}

const CHIPS: [string, number | null][] = [
  ["Ohne Termin", null],
  ["Morgen", 1],
  ["In 3 Tagen", 3],
  ["In 5 Tagen", 5],
  ["In 1 Woche", 7],
  ["In 2 Wochen", 14],
];

const INTERVALS: [string, number][] = [
  ["alle 6 Stunden", 6],
  ["täglich", 24],
  ["alle 3 Tage", 72],
  ["wöchentlich", 168],
];

function toDateInput(ts: number | null): string {
  if (!ts) return "";
  const d = new Date(ts * 1000);
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/**
 * Archivieren bzw. Wiedervorlage bearbeiten.
 * Stufe 1: Termin · Stufe 2: Prüfauftrag · Stufe 3: Vorschlag von Claude
 */
export function ArchiveDialog(p: Props) {
  const [note, setNote] = useState(p.entry?.note ?? "");
  const [remindAt, setRemindAt] = useState<number | null>(p.entry?.remindAt ?? null);
  const [checkOn, setCheckOn] = useState(!!p.entry?.checkPrompt);
  const [checkPrompt, setCheckPrompt] = useState(p.entry?.checkPrompt ?? "");
  const [every, setEvery] = useState(p.entry?.checkEveryHours ?? 24);
  const [suggesting, setSuggesting] = useState(false);
  const [suggestError, setSuggestError] = useState<string | null>(null);
  // Was du selbst geändert hast, überschreibt Claudes Vorschlag nicht.
  const touched = useRef({ note: false, date: false, check: false });

  const suggest = async () => {
    if (!p.sessionId) return;
    setSuggesting(true);
    setSuggestError(null);
    try {
      const s = await api.suggestArchive(p.sessionId);
      if (!touched.current.note && s.notiz) setNote(s.notiz);
      if (!touched.current.date && s.tage !== undefined)
        setRemindAt(s.tage ? daysFromNow(Math.max(1, Math.round(s.tage))) : null);
      if (!touched.current.check) {
        setCheckOn(!!s.pruefung);
        setCheckPrompt(s.pruefung ?? "");
      }
    } catch (e) {
      setSuggestError(String(e));
    } finally {
      setSuggesting(false);
    }
  };

  // Neue Archivierung einer Claude-Sitzung: gleich nach einem Vorschlag fragen.
  useEffect(() => {
    if (p.sessionId && p.isClaude) suggest();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && p.onCancel();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [p]);

  const chipActive = (days: number | null) =>
    days === null ? remindAt === null : remindAt === daysFromNow(days);

  const submit = () =>
    p.onDone({
      note,
      remindAt,
      checkPrompt: checkOn && p.isClaude ? checkPrompt : null,
      checkEveryHours: every,
    });

  return (
    <div className="modal-backdrop" onClick={p.onCancel}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="wizard-body">
          <h2>{p.entry ? "Wiedervorlage bearbeiten" : "Sitzung archivieren"}</h2>
          <p className="muted">
            „{p.title}“
            {!p.entry &&
              " wird beendet und belegt keinen Speicher mehr. Das Gespräch bleibt erhalten und lässt sich jederzeit fortsetzen."}
          </p>

          {p.isClaude && p.sessionId && (
            <div className="suggest-row">
              {suggesting ? (
                <span className="muted"><Icon name="sparkles" /> Claude überlegt, wann sich die Sitzung melden sollte …</span>
              ) : (
                <button onClick={suggest}><Icon name="sparkles" /> Vorschlag von Claude</button>
              )}
              {suggestError && <span className="error small">{suggestError}</span>}
            </div>
          )}

          <h3>Woran stehen wir?</h3>
          <textarea
            className="big-input"
            rows={2}
            placeholder="z. B. Warte auf Freigabe vom Kunden"
            value={note}
            onChange={(e) => {
              touched.current.note = true;
              setNote(e.target.value);
            }}
          />

          <h3>Wiedervorlage</h3>
          <div className="chips">
            {CHIPS.map(([label, days]) => (
              <button
                key={label}
                className={chipActive(days) ? "on" : ""}
                onClick={() => {
                  touched.current.date = true;
                  setRemindAt(days === null ? null : daysFromNow(days));
                }}
              >
                {label}
              </button>
            ))}
            <input
              type="date"
              value={toDateInput(remindAt)}
              onChange={(e) => {
                touched.current.date = true;
                const v = e.target.value;
                setRemindAt(v ? Math.floor(new Date(v + "T09:00").getTime() / 1000) : null);
              }}
            />
          </div>
          <p className="muted small">
            {remindAt ? `Meldet sich am ${fmtDate(remindAt)} um 9 Uhr.` : "Kein fester Termin."}
          </p>

          <h3>Prüfauftrag</h3>
          {p.isClaude ? (
            <>
              <label className="check">
                <input
                  type="checkbox"
                  checked={checkOn}
                  onChange={(e) => {
                    touched.current.check = true;
                    setCheckOn(e.target.checked);
                  }}
                />
                Regelmäßig prüfen, ob es weitergehen kann
                <select value={every} onChange={(e) => setEvery(Number(e.target.value))} disabled={!checkOn}>
                  {INTERVALS.map(([l, h]) => (
                    <option key={h} value={h}>
                      {l}
                    </option>
                  ))}
                </select>
              </label>
              {checkOn && (
                <textarea
                  className="big-input"
                  rows={2}
                  placeholder="z. B. Ist eine Mail von Kunde X zur Logo-Freigabe eingegangen?"
                  value={checkPrompt}
                  onChange={(e) => {
                    touched.current.check = true;
                    setCheckPrompt(e.target.value);
                  }}
                />
              )}
              <p className="muted small">
                Claude prüft im Hintergrund auf einer Kopie des Gesprächs, ändert dabei nichts und meldet
                sich nur, wenn es Neues gibt. Jede Prüfung kostet etwas Nutzung. Was Claude prüfen kann,
                hängt von seinen Werkzeugen ab (z. B. Mail-Zugriff).
              </p>
            </>
          ) : (
            <p className="muted small">Nur für Claude-Sitzungen mit gespeichertem Gespräch.</p>
          )}
        </div>
        <div className="wizard-footer">
          <button onClick={p.onCancel}>Abbrechen</button>
          <span style={{ flex: 1 }} />
          <button
            className="primary"
            disabled={checkOn && p.isClaude && !checkPrompt.trim()}
            onClick={submit}
          >
            {p.entry ? "Speichern" : <><Icon name="archive" /> Archivieren</>}
          </button>
        </div>
      </div>
    </div>
  );
}
