/**
 * Anzeige einer Sitzung als Chat oder Terminal, mit Umschalter. Die Wahl gilt für alle Claude-Sitzungen und
 * bleibt gespeichert (localStorage); Shell-Sitzungen sind immer Terminals.
 * Das Terminal bleibt auch in der Chatansicht verbunden (Claude läuft dort), es ist nur ausgeblendet.
 */
import { useEffect, useState } from "react";
import { SessionInfo } from "./api";
import { ChatView } from "./ChatView";
import { Icon } from "./Icons";
import { TerminalView } from "./TerminalView";

export type ViewMode = "chat" | "terminal";

const KEY = "aiCockpit.sessionView";
const EVENT = "ai-cockpit-session-view";

function load(): ViewMode {
  try {
    return localStorage.getItem(KEY) === "terminal" ? "terminal" : "chat";
  } catch {
    return "chat";
  }
}

/** Gewählte Ansicht, in allen Teilen der Oberfläche gleich (Ereignis im Fenster bei Änderungen). */
export function useViewMode(): [ViewMode, (m: ViewMode) => void] {
  const [mode, setMode] = useState<ViewMode>(load);
  useEffect(() => {
    const on = () => setMode(load());
    window.addEventListener(EVENT, on);
    window.addEventListener("storage", on);
    return () => {
      window.removeEventListener(EVENT, on);
      window.removeEventListener("storage", on);
    };
  }, []);
  const set = (m: ViewMode) => {
    try {
      localStorage.setItem(KEY, m);
    } catch {
      /* egal */
    }
    setMode(m);
    window.dispatchEvent(new Event(EVENT));
  };
  return [mode, set];
}

/** Umschalter Chat | Terminal (nur für Claude-Sitzungen sinnvoll). */
export function ViewToggle({ mode, setMode }: { mode: ViewMode; setMode: (m: ViewMode) => void }) {
  return (
    <span className="view-toggle" role="group" aria-label="Ansicht">
      <button
        className={mode === "chat" ? "active" : undefined}
        title="Als Chat anzeigen"
        onClick={() => setMode("chat")}
      >
        <Icon name="chat" /> Chat
      </button>
      <button
        className={mode === "terminal" ? "active" : undefined}
        title="Als Terminal anzeigen (alles, was Claude Code zeigt)"
        onClick={() => setMode("terminal")}
      >
        <Icon name="terminal" /> Terminal
      </button>
    </span>
  );
}

/** Eine Sitzung in der gewählten Ansicht. `visible`: angezeigt (sonst nur verbunden). */
export function SessionView({
  session,
  visible,
  mode,
  setMode,
}: {
  session: SessionInfo;
  visible: boolean;
  mode: ViewMode;
  setMode: (m: ViewMode) => void;
}) {
  const chat = session.agent === "claude" && mode === "chat";
  return (
    <>
      <TerminalView sessionId={session.id} visible={visible && !chat} />
      {visible && chat && <ChatView key={session.id} session={session} onShowTerminal={() => setMode("terminal")} />}
    </>
  );
}
