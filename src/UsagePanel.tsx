import { useCallback, useEffect, useState } from "react";
import { subscriptionUsage, UsageReport, UsageWindow } from "./api";

/** Alle 5 Minuten neu abfragen (der Kern speichert zusätzlich 60 s zwischen). */
const POLL_MS = 5 * 60 * 1000;
const OPEN_KEY = "ai-cockpit.usage-open";

/** Zeitpunkt des Zurücksetzens: „in 2 Std. 5 Min.“ oder „Fr., 6.12., 09:00“ */
function fmtReset(iso: string | null): string {
  if (!iso) return "";
  // Der Dienst liefert teils Mikrosekunden („…00.375925+00:00“). Safari/WebKit (WebView
  // unter macOS) lehnt mehr als 3 Nachkommastellen ab, deshalb auf Millisekunden kürzen.
  const t = new Date(iso.replace(/(\.\d{3})\d+/, "$1")).getTime();
  if (isNaN(t)) return "";
  const mins = Math.round((t - Date.now()) / 60000);
  if (mins <= 0) return "gleich";
  if (mins < 60) return `in ${mins} Min.`;
  if (mins < 24 * 60) return `in ${Math.floor(mins / 60)} Std. ${mins % 60} Min.`;
  return new Date(t).toLocaleString("de-DE", {
    weekday: "short",
    day: "numeric",
    month: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function level(p: number): string {
  return p >= 90 ? "high" : p >= 70 ? "mid" : "low";
}

function Row({ w, detail }: { w: UsageWindow; detail: boolean }) {
  const p = Math.max(0, w.percent);
  const reset = fmtReset(w.resetsAt);
  return (
    <div className="usage-row" title={`${w.label}: ${Math.round(p)} % genutzt${reset ? ` · zurückgesetzt ${reset}` : ""}`}>
      <div className="usage-line">
        <span className="usage-label">{w.label}</span>
        <span className={"usage-pct " + level(p)}>{Math.round(p)} %</span>
      </div>
      <div className="usage-bar">
        <i className={level(p)} style={{ width: `${Math.min(100, p)}%` }} />
      </div>
      {detail && reset && <div className="usage-reset">noch {Math.max(0, 100 - Math.round(p))} % frei · zurückgesetzt {reset}</div>}
    </div>
  );
}

/**
 * Nutzung des Claude-Abos unten in der Seitenleiste: wie viel Prozent der Grenzen
 * (5-Stunden-Fenster, Woche …) verbraucht sind. Klick klappt Details auf.
 */
export function UsagePanel() {
  const [report, setReport] = useState<UsageReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [open, setOpen] = useState(() => {
    try {
      return localStorage.getItem(OPEN_KEY) === "1";
    } catch {
      return false;
    }
  });

  const load = useCallback((force: boolean) => {
    setLoading(true);
    subscriptionUsage(force)
      .then((r) => {
        setReport(r);
        setError(null);
      })
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }, []);

  useEffect(() => {
    load(false);
    const timer = setInterval(() => load(false), POLL_MS);
    const onFocus = () => load(false);
    window.addEventListener("focus", onFocus);
    return () => {
      clearInterval(timer);
      window.removeEventListener("focus", onFocus);
    };
  }, [load]);

  const toggle = () => {
    const next = !open;
    setOpen(next);
    try {
      localStorage.setItem(OPEN_KEY, next ? "1" : "0");
    } catch {
      /* ohne Speicher eben nicht merken */
    }
  };

  const windows = report?.windows ?? [];
  // Eingeklappt nur die beiden Hauptgrenzen, aufgeklappt alle.
  const shown = open ? windows : windows.filter((w) => w.key === "five_hour" || w.key === "seven_day");
  const list = shown.length ? shown : windows.slice(0, 2);

  return (
    <div className="usage-panel">
      <button className="usage-head" onClick={toggle} title={open ? "Details zuklappen" : "Details aufklappen"}>
        <span>Claude-Nutzung{report?.plan ? ` · ${report.plan}` : ""}</span>
        <span className="usage-twisty">{open ? "▾" : "▸"}</span>
      </button>
      {error && !report && <div className="usage-error">{error}</div>}
      {report && windows.length === 0 && <div className="usage-error">Keine Grenzen gemeldet.</div>}
      {list.map((w) => (
        <Row key={w.key} w={w} detail={open} />
      ))}
      {open && (
        <div className="usage-foot">
          {error && report && <span className="usage-error">{error}</span>}
          {report && (
            <span>
              Stand {new Date(report.fetchedAt * 1000).toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" })}
            </span>
          )}
          <button className="link" onClick={() => load(true)} disabled={loading}>
            {loading ? "lädt …" : "Aktualisieren"}
          </button>
        </div>
      )}
    </div>
  );
}
