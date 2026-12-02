import { useEffect, useRef } from "react";
import { api, SessionInfo, UpdateInfo } from "./api";
import { Icon } from "./Icons";

interface Props {
  info: UpdateInfo;
  log: string[];
  sessions: SessionInfo[];
  onClose: () => void;
}

function fmt(ts: number): string {
  return new Date(ts * 1000).toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" });
}

/**
 * Aktualisieren: neue Version aus dem Quellcode bauen, dann neu starten.
 * Laufende Sitzungen werden beim Neustart gespeichert und fortgesetzt.
 */
export function UpdateDialog({ info, log, sessions, onClose }: Props) {
  const logRef = useRef<HTMLPreElement>(null);
  const running = sessions.filter((s) => s.status !== "exited");
  const working = running.filter((s) => s.status === "working" || s.status === "needs_input");

  useEffect(() => {
    logRef.current?.scrollTo(0, logRef.current.scrollHeight);
  }, [log]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="wizard-body">
          <h2>Aktualisieren</h2>

          {info.ready ? (
            <>
              <p className="with-icon"><Icon name="check" /> Die neue Version ist gebaut und bereit.</p>
              <p className="muted small">
                Beim Neustart wird die App kurz beendet und die neue Version gestartet.
                {running.length > 0 &&
                  ` ${running.length} laufende Sitzung(en) werden gespeichert und danach fortgesetzt.`}
              </p>
              {working.length > 0 && (
                <p className="error small">
                  <Icon name="warning" className="inline" /> {working.length} Sitzung(en) arbeiten gerade oder warten auf eine Antwort (
                  {working.map((s) => s.title).join(", ")}). Ein laufender Arbeitsschritt bricht ab.
                  Besser warten, bis sie fertig sind.
                </p>
              )}
            </>
          ) : info.building ? (
            <p className="with-icon"><Icon name="hourglass" /> Neue Version wird gebaut … Das dauert einige Minuten. Du kannst so lange weiterarbeiten.</p>
          ) : info.available ? (
            <>
              <p>
                Der Quellcode hat sich seit dieser Version (gebaut am {fmt(info.builtAt)}) geändert
                {info.changedFiles > 0 && ` – ${info.changedFiles} Datei(en)`}.
              </p>
              <p className="muted small">
                „Neue Version bauen“ baut die App im Hintergrund aus <code>{info.sourceDir}</code>. Danach
                kannst du entscheiden, wann neu gestartet wird.
              </p>
            </>
          ) : (
            <p>Diese Version ist aktuell (gebaut am {fmt(info.builtAt)}).</p>
          )}

          {info.error && <p className="error">{info.error}</p>}

          {(info.building || log.length > 0) && (
            <pre className="build-log" ref={logRef}>
              {log.join("\n")}
            </pre>
          )}
        </div>
        <div className="wizard-footer">
          <button onClick={onClose}>{info.ready ? "Später" : "Schließen"}</button>
          <span style={{ flex: 1 }} />
          {info.ready ? (
            <button className="primary" onClick={() => api.installUpdate().catch((e) => alert(String(e)))}>
              <Icon name="restart" /> Jetzt neu starten
            </button>
          ) : (
            (info.available || info.error) && (
              <button className="primary" disabled={info.building} onClick={() => api.startUpdate()}>
                {info.building ? "Baut …" : info.error ? "Erneut versuchen" : <><Icon name="update" /> Neue Version bauen</>}
              </button>
            )
          )}
        </div>
      </div>
    </div>
  );
}
