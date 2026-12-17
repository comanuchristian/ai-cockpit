/**
 * Chatfenster einer Claude-Sitzung: Gespräch als Nachrichten statt Terminal.
 * Liest Claudes Gesprächsdatei über den Kern (`session_chat`, nur Neues seit dem letzten Stand) und schreibt
 * in dieselbe Sitzung wie das Terminal (`chat_send`). Rückfragen und Erlaubnisse lassen sich per Knopf
 * beantworten; alles andere geht weiter im Terminal (Umschalter oben).
 */
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, bytesToB64, ChatItem, ChatView as ChatData, SessionInfo } from "./api";
import { Icon } from "./Icons";
import { Markdown } from "./Markdown";
import { copySelectionIn, copyText, resetCopied } from "./copy";
import { MODELS, modeLabel, modelLabel } from "./StartOptions";
import { shortcut } from "./platform";

interface Props {
  session: SessionInfo;
  /** Zum Terminal wechseln (für alles, was das Chatfenster nicht kann) */
  onShowTerminal: () => void;
}

/** Werkzeugnamen verständlich */
const TOOL_LABEL: Record<string, string> = {
  Bash: "Befehl",
  Read: "Liest",
  Edit: "Ändert",
  MultiEdit: "Ändert",
  Write: "Schreibt",
  Grep: "Sucht",
  Glob: "Sucht Dateien",
  WebFetch: "Lädt Seite",
  WebSearch: "Sucht im Web",
  Task: "Unteragent",
  Agent: "Unteragent",
  TodoWrite: "Aufgabenliste",
  Skill: "Skill",
};

function toolLabel(name: string): string {
  if (TOOL_LABEL[name]) return TOOL_LABEL[name];
  if (name.startsWith("mcp__")) return name.split("__").slice(1).join(" · ");
  return name;
}

type Row = { kind: "item"; item: ChatItem } | { kind: "tools"; items: { name: string; detail: string }[] };

/** Aufeinanderfolgende Arbeitsschritte zu einer Gruppe zusammenfassen. */
function rows(items: ChatItem[]): Row[] {
  const out: Row[] = [];
  for (const it of items) {
    const last = out[out.length - 1];
    if (it.kind === "tool") {
      if (last?.kind === "tools") last.items.push(it);
      else out.push({ kind: "tools", items: [it] });
    } else out.push({ kind: "item", item: it });
  }
  return out;
}

function ToolGroup({ items }: { items: { name: string; detail: string }[] }) {
  const [open, setOpen] = useState(false);
  const shown = open ? items : items.slice(-3);
  return (
    <div className="chat-tools">
      {items.length > 3 && (
        <button className="chat-tools-more" onClick={() => setOpen((o) => !o)}>
          {open ? "Weniger zeigen" : items.length === 4 ? "+ 1 weiterer Schritt" : `+ ${items.length - 3} weitere Schritte`}
        </button>
      )}
      {shown.map((t, i) => (
        <div key={i} className="chat-tool" title={t.detail}>
          <span className="chat-tool-name">{toolLabel(t.name)}</span>
          {t.detail && <span className="chat-tool-detail">{t.detail}</span>}
        </div>
      ))}
    </div>
  );
}

export function ChatView({ session, onShowTerminal }: Props) {
  const id = session.id;
  const [data, setData] = useState<ChatData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [sendError, setSendError] = useState<string | null>(null);
  const rev = useRef<number | null>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const stick = useRef(true);
  const loading = useRef(false);

  // Gespräch laden: beim Öffnen, bei Statuswechseln und regelmäßig (der Kern liest nur, was neu ist)
  useEffect(() => {
    let alive = true;
    rev.current = null;
    stick.current = true;
    setData(null);
    const load = () => {
      if (loading.current) return;
      loading.current = true;
      api
        .sessionChat(id, rev.current)
        .then((v) => {
          if (!alive || !v) return;
          rev.current = v.rev;
          setData(v);
          setError(null);
        })
        .catch((e) => alive && setError(String(e)))
        .finally(() => {
          loading.current = false;
        });
    };
    load();
    const timer = window.setInterval(load, 1200);
    const un = listen<SessionInfo>("session-status", (e) => {
      if (e.payload.id === id) load();
    });
    return () => {
      alive = false;
      window.clearInterval(timer);
      un.then((u) => u());
    };
  }, [id]);

  // Gesendete Nachricht ist im Gespräch angekommen: Platzhalter weg
  const items = data?.items ?? [];
  useEffect(() => {
    if (!pending) return;
    const last = [...items].reverse().find((i) => i.kind === "user");
    if (last && last.kind === "user" && last.text.trim() === pending.trim()) setPending(null);
  }, [items, pending]);
  useEffect(() => {
    if (!pending) return;
    const t = window.setTimeout(() => setPending(null), 20000);
    return () => window.clearTimeout(t);
  }, [pending]);

  // Unten bleiben, solange man unten ist
  const onScroll = () => {
    const el = listRef.current;
    if (el) stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
  };
  useLayoutEffect(() => {
    const el = listRef.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [data, pending, session.status, session.questions]);

  const running = session.status !== "exited";
  const asking = session.status === "needs_input";
  const canSend = running && !asking;

  const send = async () => {
    const t = text.trim();
    if (!t || !canSend) return;
    setSendError(null);
    try {
      await api.chatSend(id, t);
      setText("");
      setPending(t);
      stick.current = true;
    } catch (e) {
      setSendError(String(e));
    }
  };

  const key = (k: string) => api.writeSession(id, k).catch(() => {});

  // Bild aus der Zwischenablage: als Datei ablegen, Pfad einfügen (wie im Terminal)
  const onPaste = (e: React.ClipboardEvent<HTMLTextAreaElement>) => {
    const cd = e.clipboardData;
    if (cd.getData("text/plain")) return;
    const item = Array.from(cd.items).find((i) => i.kind === "file" && i.type.startsWith("image/"));
    const file = item?.getAsFile();
    if (!file) return;
    e.preventDefault();
    file
      .arrayBuffer()
      .then((buf) => api.savePastedImage(bytesToB64(new Uint8Array(buf)), file.type))
      .then((path) => setText((t) => (t && !t.endsWith(" ") ? t + " " : t) + path + " "))
      .catch((err) => setSendError("Bild nicht eingefügt: " + err));
  };

  const model = data?.model ?? session.model ?? null;
  const mode = data?.mode ?? session.mode ?? null;

  return (
    <div
      className="chat"
      ref={rootRef}
      onMouseDown={() => resetCopied()}
      onMouseUp={(e) => rootRef.current && copySelectionIn(rootRef.current, e.nativeEvent)}
    >
      <div className="chat-list" ref={listRef} onScroll={onScroll}>
        {data?.truncated && <div className="chat-note">Ältere Nachrichten stehen im Terminal.</div>}
        {error && <div className="chat-note error">Gespräch nicht lesbar: {error}</div>}
        {data && items.length === 0 && !pending && (
          <div className="chat-empty muted">
            {session.status === "starting"
              ? "Claude startet …"
              : "Noch keine Nachrichten. Schreib unten, was Claude tun soll."}
          </div>
        )}
        {rows(items).map((r, i) =>
          r.kind === "tools" ? (
            <ToolGroup key={i} items={r.items} />
          ) : r.item.kind === "user" ? (
            <div key={i} className="chat-msg user">
              <div className="chat-bubble">{r.item.text}</div>
            </div>
          ) : r.item.kind === "assistant" ? (
            <div key={i} className="chat-msg assistant">
              <div className="chat-bubble">
                <Markdown text={r.item.text} />
                <button
                  className="chat-copy"
                  title="Antwort kopieren"
                  onClick={(e) => copyText((r.item as { text: string }).text, e.clientX, e.clientY)}
                >
                  <Icon name="copy" size={12} />
                </button>
              </div>
            </div>
          ) : r.item.kind === "plan" ? (
            <div key={i} className="chat-msg assistant">
              <div className="chat-bubble chat-plan">
                <div className="chat-plan-head">Plan zur Freigabe</div>
                <Markdown text={r.item.text} />
              </div>
            </div>
          ) : (
            <div key={i} className="chat-command">{r.item.kind === "command" ? r.item.text : ""}</div>
          ),
        )}
        {pending && (
          <div className="chat-msg user pending">
            <div className="chat-bubble">{pending}</div>
          </div>
        )}
        {session.status === "working" && (
          <div className="chat-working">
            <span className="spinner" /> Claude arbeitet …
            <button title="Abbrechen (wie Esc im Terminal)" onClick={() => key("\x1b")}>
              <Icon name="stop" size={11} /> Stopp
            </button>
          </div>
        )}
      </div>

      {asking && (
        <AskPanel session={session} onShowTerminal={onShowTerminal} onKey={key} />
      )}

      <div className="chat-input">
        <textarea
          ref={inputRef}
          rows={Math.min(8, Math.max(2, text.split("\n").length))}
          value={text}
          disabled={!running}
          placeholder={
            !running
              ? "Die Sitzung ist beendet."
              : asking
                ? "Claude wartet auf deine Antwort (oben)."
                : session.status === "working"
                  ? "Nachricht – kommt dran, sobald Claude fertig ist (Enter sendet, Umschalt+Enter neue Zeile)"
                  : `Nachricht an Claude (Enter sendet, Umschalt+Enter neue Zeile, Bilder mit ${shortcut("V")})`
          }
          onChange={(e) => setText(e.target.value)}
          onPaste={onPaste}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
              e.preventDefault();
              send();
            }
          }}
        />
        <button className="primary chat-send" title="Senden (Enter)" disabled={!canSend || !text.trim()} onClick={send}>
          <Icon name="send" />
        </button>
      </div>
      <div className="chat-footer muted small">
        <span title="Modell laut Gespräch">Modell: {modelLabel(model)}</span>
        {running && session.status === "waiting" && (
          <select
            value=""
            title="Modell für die nächsten Antworten wechseln (/model)"
            onChange={(e) => {
              if (e.target.value) api.chatSend(id, `/model ${e.target.value}`).catch((err) => setSendError(String(err)));
            }}
          >
            <option value="">wechseln …</option>
            {MODELS.filter((m) => m.value).map((m) => (
              <option key={m.value} value={m.value}>
                {m.label}
              </option>
            ))}
          </select>
        )}
        <span>·</span>
        <span title="Modus laut Gespräch">Modus: {modeLabel(mode)}</span>
        {running && !asking && (
          <button
            className="link-button"
            title="Nächster Modus (wie Umschalt+Tab im Terminal: Standard → Änderungen annehmen → Planmodus …). Die Anzeige folgt mit der nächsten Antwort."
            onClick={() => key("\x1b[Z")}
          >
            wechseln
          </button>
        )}
        <span className="spacer" />
        {sendError && <span className="chat-send-error">{sendError}</span>}
      </div>
    </div>
  );
}

/** Rückfrage (Auswahl) oder Erlaubnis-Abfrage beantworten. */
function AskPanel({
  session,
  onShowTerminal,
  onKey,
}: {
  session: SessionInfo;
  onShowTerminal: () => void;
  onKey: (k: string) => void;
}) {
  const qs = session.questions ?? [];
  const [picked, setPicked] = useState<number[][]>(() => qs.map(() => []));
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const qKey = qs.map((q) => q.question).join("\n");
  useEffect(() => {
    setPicked(qs.map(() => []));
    setBusy(false);
    setErr(null);
  }, [qKey]);

  const answer = async (answers: number[][]) => {
    setBusy(true);
    setErr(null);
    try {
      await api.chatAnswer(
        session.id,
        qs.map((q) => q.question),
        answers,
      );
    } catch (e) {
      setErr(String(e));
      setBusy(false);
    }
  };

  if (qs.length > 0) {
    const single = qs.length === 1 && !qs[0].multiSelect;
    const complete = picked.every((p) => p.length > 0);
    return (
      <div className="chat-ask">
        {qs.map((q, qi) => (
          <div key={qi} className="chat-ask-q">
            {q.header && <div className="chat-ask-head">{q.header}</div>}
            <div className="chat-ask-text">{q.question}</div>
            <div className="chat-ask-options">
              {q.options.map((o, oi) => {
                const on = picked[qi]?.includes(oi);
                return (
                  <button
                    key={oi}
                    className={on ? "primary" : undefined}
                    disabled={busy || oi > 8}
                    title={o.description || undefined}
                    onClick={() => {
                      if (single) return answer([[oi]]);
                      setPicked((p) =>
                        p.map((x, i) =>
                          i !== qi ? x : q.multiSelect ? (x.includes(oi) ? x.filter((v) => v !== oi) : [...x, oi]) : [oi],
                        ),
                      );
                    }}
                  >
                    {q.multiSelect && <input type="checkbox" readOnly checked={!!on} tabIndex={-1} />}
                    {o.label}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
        <div className="chat-ask-actions">
          {!single && (
            <button className="primary" disabled={busy || !complete} onClick={() => answer(picked)}>
              Antworten
            </button>
          )}
          <button onClick={onShowTerminal} title="Eigene Antwort oder weitere Möglichkeiten im Terminal">
            <Icon name="terminal" /> Im Terminal antworten
          </button>
          {err && <span className="chat-send-error">{err}</span>}
        </div>
      </div>
    );
  }

  const tool = session.pendingTool;
  const plan = tool?.name === "ExitPlanMode";
  return (
    <div className="chat-ask">
      <div className="chat-ask-text">
        {plan ? (
          "Claude hat einen Plan erstellt (oben) und wartet auf deine Freigabe."
        ) : tool ? (
          <>
            Claude möchte: <strong>{toolLabel(tool.name)}</strong>
            {tool.detail && <code className="chat-ask-detail">{tool.detail}</code>}
          </>
        ) : (
          "Claude fragt etwas im Terminal (z. B. ob es dem Ordner vertrauen darf)."
        )}
      </div>
      <div className="chat-ask-actions">
        {tool && (
          <>
            {/* Die erste Möglichkeit („Ja“) ist in Claude Code vorausgewählt: Enter bestätigt sie. */}
            <button className="primary" onClick={() => onKey("\r")} title="Erste Möglichkeit bestätigen (Enter)">
              <Icon name="check" /> {plan ? "Plan umsetzen" : "Erlauben"}
            </button>
            <button onClick={() => onKey("\x1b")} title="Ablehnen (Esc) – danach Claude schreiben, was stattdessen">
              <Icon name="x" /> {plan ? "Weiter planen" : "Ablehnen"}
            </button>
          </>
        )}
        <button onClick={onShowTerminal} title="Alle Möglichkeiten im Terminal sehen">
          <Icon name="terminal" /> Im Terminal ansehen
        </button>
      </div>
    </div>
  );
}
