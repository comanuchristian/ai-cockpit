/**
 * Hintergrundprozesse von Sitzungen (Dev-Server mit Port, Browser wie Chrome per MCP) auf den
 * Kanban-Karten und in der Detailansicht einer Aufgabe. Erkennung im Kern: src-tauri/src/processes.rs.
 */
import { useCallback, useEffect, useState } from "react";
import { ask, message } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, SessionProcess } from "./api";
import { Icon } from "./Icons";

/** Wie oft nachgesehen wird (ps/lsof dauern zusammen etwa 0,1–0,4 s und laufen im Hintergrund). */
const POLL_MS = 5000;

export type ProcessMap = Record<string, SessionProcess[]>;

/** Prozesse je Sitzung, regelmäßig aktualisiert. `reload` nach dem Beenden eines Prozesses. */
export function useSessionProcesses(sessionIds: string[]): { procs: ProcessMap; reload: () => void } {
  const [procs, setProcs] = useState<ProcessMap>({});
  const key = [...sessionIds].sort().join(",");
  const reload = useCallback(() => {
    const ids = key ? key.split(",") : [];
    if (!ids.length) {
      setProcs({});
      return;
    }
    api.sessionProcesses(ids).then(setProcs).catch(() => {});
  }, [key]);
  useEffect(() => {
    reload();
    const t = setInterval(reload, POLL_MS);
    return () => clearInterval(t);
  }, [reload]);
  return { procs, reload };
}

/** Kurzbeschreibung, z. B. „node vite :5173“. */
export function processLabel(p: SessionProcess): string {
  return p.name + (p.ports.length ? " " + p.ports.map((x) => ":" + x).join(" ") : "");
}

function tooltip(p: SessionProcess): string {
  return (
    (p.kind === "browser" ? "Browser" : "Server") +
    ` (PID ${p.pid})` +
    (p.ports.length ? `, Port ${p.ports.join(", ")}` : "") +
    `\n${p.command}`
  );
}

/** Kompakte Anzeige auf der Karte. */
export function ProcessChips({ list }: { list: SessionProcess[] | undefined }) {
  if (!list?.length) return null;
  return (
    <div className="proc-chips">
      {list.map((p) => (
        <span key={p.pid} className={`proc-chip ${p.kind}`} title={tooltip(p)}>
          <Icon name={p.kind === "browser" ? "globe" : "server"} /> {processLabel(p)}
        </span>
      ))}
    </div>
  );
}

/** Beendet einen Prozess nach Rückfrage. */
export async function stopProcess(sessionId: string, p: SessionProcess): Promise<boolean> {
  const ok = await ask(
    `„${processLabel(p)}“ beenden?\n\n${p.command}` +
      (p.kind === "browser" ? "\n\nDer Browser wird samt allen Fenstern geschlossen." : ""),
    { title: "Prozess beenden", kind: "warning", okLabel: "Beenden", cancelLabel: "Abbrechen" }
  );
  if (!ok) return false;
  try {
    await api.stopSessionProcess(sessionId, p.pid);
    return true;
  } catch (e) {
    await message(String(e), { title: "Hinweis", kind: "warning" });
    return false;
  }
}

/** Ausführliche Liste in der Detailansicht: Ports öffnen den Browser, ✕ beendet. */
export function ProcessBar({ sessionId, list, onChanged }: { sessionId: string; list: SessionProcess[] | undefined; onChanged: () => void }) {
  if (!list?.length) return null;
  return (
    <div className="proc-bar">
      <span className="muted small">Läuft nebenher:</span>
      {list.map((p) => (
        <span key={p.pid} className={`proc-item ${p.kind}`} title={tooltip(p)}>
          <Icon name={p.kind === "browser" ? "globe" : "server"} />
          <span>{p.name}</span>
          {p.ports.map((port) => (
            <button
              key={port}
              className="link-button"
              title={`http://localhost:${port} im Browser öffnen`}
              onClick={() => openUrl(`http://localhost:${port}`)}
            >
              :{port}
            </button>
          ))}
          <button
            className="proc-stop"
            title="Beenden"
            onClick={async () => {
              if (await stopProcess(sessionId, p)) setTimeout(onChanged, 600);
            }}
          >
            <Icon name="x" />
          </button>
        </span>
      ))}
    </div>
  );
}
