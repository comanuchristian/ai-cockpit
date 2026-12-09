import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, SessionInfo } from "./api";
import { TerminalView } from "./TerminalView";
import { Icon } from "./Icons";

interface Props {
  /** Projekt der Sitzung (für den Kern, falls die Sitzung keine Ordner kennt) */
  projectId: string;
  /** Sitzung, in deren Ordner (bei Aufgaben: Worktree) die Shell startet */
  sessionId: string;
  /** Anzeige in der Kopfzeile, z. B. Titel der Aufgabe */
  where: string;
  onClose: () => void;
}

/**
 * Temporäres Terminal als Popup (Kanban): Öffnen startet eine Shell im Ordner der Sitzung,
 * Schließen beendet sie wieder. Nichts davon erscheint in der Sitzungsliste.
 * Escape schließt bewusst nicht – im Terminal wird die Taste gebraucht (vim, less …).
 */
export function TerminalPopup({ projectId, sessionId, where, onClose }: Props) {
  const [id, setId] = useState<string | null>(null);
  const idRef = useRef<string | null>(null);
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  // Shell starten; beim Schließen des Popups (Unmount) wieder beenden.
  useEffect(() => {
    let cancelled = false;
    api
      .startTempTerminal(projectId, sessionId, 120, 30)
      .then((s) => {
        if (cancelled) {
          api.closeSession(s.id).catch(() => {});
          return;
        }
        idRef.current = s.id;
        setId(s.id);
      })
      .catch((e) => {
        if (cancelled) return;
        alert("Terminal konnte nicht geöffnet werden: " + e);
        closeRef.current();
      });
    return () => {
      cancelled = true;
      if (idRef.current) api.closeSession(idRef.current).catch(() => {});
      idRef.current = null;
    };
  }, [projectId, sessionId]);

  // Shell selbst beendet (z. B. mit `exit`): Popup schließen.
  useEffect(() => {
    if (!id) return;
    const un = listen<SessionInfo>("session-status", (e) => {
      if (e.payload.id === id && e.payload.status === "exited") closeRef.current();
    });
    return () => {
      un.then((u) => u());
    };
  }, [id]);

  return (
    <div className="modal-backdrop" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="modal terminal-popup">
        <div className="temp-term-bar">
          <span className="with-icon">
            <Icon name="terminal" /> Terminal (temporär)
          </span>
          <span className="muted">· {where}</span>
          <span className="spacer" />
          <button className="danger" title="Schließen (beendet die Shell)" onClick={onClose}>
            <Icon name="x" />
          </button>
        </div>
        <div className="terminal-popup-body">
          {id ? <TerminalView key={id} sessionId={id} visible /> : <div className="muted small">Startet …</div>}
        </div>
      </div>
    </div>
  );
}
