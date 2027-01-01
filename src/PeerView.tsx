/**
 * Ansicht eines anderen Rechners: links seine Sitzungen, rechts das Gespräch der gewählten Sitzung mit
 * Eingabefeld, Rückfragen und Stopp. Alles geht als Auftrag über das Relay (peers.ts, Kern: peers.rs);
 * der Stand von dort ist deshalb einige Sekunden alt.
 */
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { ago, api, ChatItem, Peer, PeerOrder, PeerSession, statusLabel } from "./api";
import { ThinkingRow, ToolGroup } from "./ChatParts";
import { AskPanel, rows } from "./ChatView";
import { Icon } from "./Icons";
import { Markdown } from "./Markdown";
import { peerOnline, peerSessionKey, setViewedPeerSession, sortPeerSessions, usePeerOrders } from "./peers";

type Send = (order: PeerOrder) => Promise<string>;

/** „Sitzung geöffnet“ erneuern; der andere Rechner vergisst sie nach 6 min */
const VIEW_EVERY = 4 * 60_000;

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function Dot({ s }: { s: PeerSession }) {
  return <span className={`dot ${s.agent === "shell" && s.status !== "exited" ? "shell" : s.status}`} title={statusLabel(s)} />;
}

export function PeerView({ peer }: { peer: Peer }) {
  const [sel, setSel] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const send = usePeerOrders(peer);
  const st = peer.status;
  const online = peerOnline(peer);
  const session = st?.sessions.find((s) => s.id === sel) ?? null;
  const path = (projectId: string) => st?.projects.find((p) => p.id === projectId)?.path ?? "";

  useEffect(() => {
    api.peerWatch(peer.id).catch(() => {});
    return () => {
      api.peerWatch(null).catch(() => {});
    };
  }, [peer.id]);

  // Dem anderen Rechner sagen, welche Sitzung offen ist: Dann schickt er deren ganzes Gespräch mit
  useEffect(() => {
    if (!sel) return;
    const view = (sessionId: string | null) => api.peerSend(peer.id, { type: "view", sessionId }).catch(() => {});
    view(sel);
    setViewedPeerSession(peerSessionKey(peer.id, sel));
    const t = window.setInterval(() => view(sel), VIEW_EVERY);
    return () => {
      window.clearInterval(t);
      setViewedPeerSession(null);
    };
  }, [peer.id, sel]);
  useEffect(
    () => () => {
      api.peerSend(peer.id, { type: "view", sessionId: null }).catch(() => {});
    },
    [peer.id],
  );

  return (
    <section className="peer-view">
      <div className="peer-sessions">
        <div className="kanban-top">
          <h2 className="with-icon">
            <Icon name="monitor" size={18} /> <span className="h-text">{peer.name}</span>
          </h2>
          <button disabled={!st?.projects.length} onClick={() => setCreating(!creating)}>
            <Icon name="plus" /> Neu
          </button>
        </div>
        {!online && (
          <div className="drive-banner">
            <Icon name="warning" />
            <span>
              {peer.error ??
                (st
                  ? `Nicht erreichbar, Stand ${ago(st.ts)}. Ist AI-Cockpit dort offen und der Rechner wach?`
                  : peer.confirmed
                    ? "Warte auf den Stand des anderen Rechners …"
                    : "Warte, bis der andere Rechner die Kopplung bestätigt …")}
            </span>
          </div>
        )}
        {creating && st && <NewWork projects={st.projects} send={send} onDone={() => setCreating(false)} />}
        {st && st.sessions.length === 0 && <p className="muted">Dort läuft gerade keine Sitzung.</p>}
        {st &&
          sortPeerSessions(st.sessions).map((s) => (
            <div key={s.id} className={"session-row" + (s.id === sel ? " active" : "")} onClick={() => setSel(s.id)}>
              <Dot s={s} />
              <div className="session-main">
                <div className="session-line">
                  <div className="session-title">{s.title}</div>
                </div>
                <div className="session-sub">
                  {ago(s.lastActivity)} · {statusLabel(s)} · {path(s.projectId)}
                </div>
              </div>
            </div>
          ))}
      </div>
      <div className="peer-main">
        {session ? (
          <PeerChat
            key={session.id}
            peer={peer}
            session={session}
            path={path(session.projectId)}
            send={send}
            onClosed={() => setSel(null)}
          />
        ) : (
          <div className="workspace-header workspace-empty muted">
            {sel ? "Diese Sitzung gibt es dort nicht mehr." : "Wähle eine Sitzung aus."}
          </div>
        )}
      </div>
    </section>
  );
}

/** Neue Sitzung oder Aufgabe auf dem anderen Rechner */
function NewWork({ projects, send, onDone }: { projects: { id: string; path: string }[]; send: Send; onDone: () => void }) {
  const [projectId, setProjectId] = useState(projects[0]?.id ?? "");
  const [kind, setKind] = useState<"session" | "task">("session");
  const [title, setTitle] = useState("");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const ready = !!projectId && (kind === "session" ? !!text.trim() : !!title.trim());

  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      await send(
        kind === "session"
          ? { type: "session", projectId, text }
          : { type: "task", projectId, title: title.trim(), description: text, start: true },
      );
      onDone();
    } catch (e) {
      setError(message(e));
      setBusy(false);
    }
  };

  return (
    <form
      className="peer-new"
      onSubmit={(e) => {
        e.preventDefault();
        submit();
      }}
    >
      <select value={projectId} aria-label="Projekt" onChange={(e) => setProjectId(e.target.value)}>
        {projects.map((p) => (
          <option key={p.id} value={p.id}>{p.path}</option>
        ))}
      </select>
      <div className="segmented small-seg">
        <button type="button" className={kind === "session" ? "on" : ""} onClick={() => setKind("session")}>Sitzung</button>
        <button type="button" className={kind === "task" ? "on" : ""} onClick={() => setKind("task")}>Aufgabe</button>
      </div>
      {kind === "task" && <input value={title} placeholder="Titel der Aufgabe" onChange={(e) => setTitle(e.target.value)} />}
      <textarea
        rows={4}
        value={text}
        placeholder={kind === "session" ? "Erste Nachricht an Claude" : "Beschreibung (freiwillig)"}
        onChange={(e) => setText(e.target.value)}
      />
      {error && <span className="chat-send-error">{error}</span>}
      <div className="actions">
        <button className="primary" disabled={busy || !ready}>{busy ? "Startet …" : "Dort starten"}</button>
        <button type="button" onClick={onDone}>Abbrechen</button>
      </div>
    </form>
  );
}

function PeerChat({
  peer,
  session,
  path,
  send,
  onClosed,
}: {
  peer: Peer;
  session: PeerSession;
  path: string;
  send: Send;
  onClosed: () => void;
}) {
  const [text, setText] = useState("");
  /** Unterwegs: geschickt, aber noch nicht im Gespräch angekommen */
  const [pending, setPending] = useState<string | null>(null);
  const [note, setNote] = useState<{ text: string; error: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  const listRef = useRef<HTMLDivElement>(null);
  const stick = useRef(true);

  const claude = session.agent === "claude";
  const chat = peer.status?.chat?.sessionId === session.id ? peer.status.chat : null;
  // Ohne Gespräch (gerade geöffnet oder ältere Version dort): wenigstens die letzte Antwort
  const items: ChatItem[] = chat?.items ?? (session.reply ? [{ kind: "assistant", text: session.reply }] : []);
  const asking = session.status === "needs_input";
  const running = session.status !== "exited";

  useEffect(() => {
    if (!pending) return;
    const last = [...items].reverse().find((i) => i.kind === "user");
    if (last?.kind === "user" && last.text.trim() === pending) setPending(null);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [peer.status, pending]);

  // Ältere Versionen schicken kein Gespräch: Vorschau nicht ewig stehen lassen (der Auftrag läuft weiter)
  useEffect(() => {
    if (!pending) return;
    const t = window.setTimeout(() => setPending(null), 60_000);
    return () => window.clearTimeout(t);
  }, [pending]);

  useLayoutEffect(() => {
    const el = listRef.current;
    if (el && stick.current) el.scrollTop = el.scrollHeight;
  }, [peer.status, pending]);

  const run = async (order: PeerOrder) => {
    setBusy(true);
    setNote(null);
    try {
      setNote({ text: await send(order), error: false });
      return true;
    } catch (e) {
      setNote({ text: message(e), error: true });
      return false;
    } finally {
      setBusy(false);
    }
  };

  const submit = async () => {
    const t = text.trim();
    if (!t || busy || asking || !running) return;
    setText("");
    setPending(t);
    stick.current = true;
    if (!(await run({ type: "send", sessionId: session.id, text: t }))) {
      setPending(null);
      setText((now) => now || t); // nicht verlieren, aber Neues nicht überschreiben
    }
  };

  const archive = async () => {
    const ok = await ask(`„${session.title}“ auf „${peer.name}“ archivieren? Der Prozess endet dort, das Gespräch bleibt im Archiv.`, {
      title: "Archivieren",
      kind: "warning",
      okLabel: "Archivieren",
      cancelLabel: "Abbrechen",
    });
    if (ok && (await run({ type: "archive", sessionId: session.id }))) onClosed();
  };

  return (
    <>
      <div className="workspace-header">
        <Dot s={session} />
        <strong>{session.title}</strong>
        <span className="muted">{path} · {statusLabel(session)}</span>
        <span className="spacer" />
        {running && (
          <button disabled={busy} title="Am anderen Rechner archivieren" onClick={archive}>
            <Icon name="archive" /> Archivieren
          </button>
        )}
      </div>
      <div className="peer-chat">
        <div className="chat">
          <div
            className="chat-list"
            ref={listRef}
            onScroll={(e) => {
              const el = e.currentTarget;
              stick.current = el.scrollHeight - el.scrollTop - el.clientHeight < 80;
            }}
          >
            {!claude && <div className="chat-empty muted">Terminals lassen sich nur am anderen Rechner bedienen.</div>}
            {claude && !chat && items.length > 0 && <div className="chat-note">Letzte Antwort – das Gespräch wird geladen …</div>}
            {chat?.truncated && <div className="chat-note">Ältere Nachrichten stehen am anderen Rechner.</div>}
            {claude && items.length === 0 && !pending && <div className="chat-empty muted">Noch keine Nachrichten.</div>}
            {rows(items).map((r, i) =>
              r.kind === "tools" ? (
                <ToolGroup key={i} items={r.items} />
              ) : r.item.kind === "thinking" ? (
                <ThinkingRow key={i} text={r.item.text} />
              ) : r.item.kind === "user" ? (
                <div key={i} className="chat-msg user"><div className="chat-bubble">{r.item.text}</div></div>
              ) : r.item.kind === "assistant" ? (
                <div key={i} className="chat-msg assistant"><div className="chat-bubble"><Markdown text={r.item.text} /></div></div>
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
            {pending && <div className="chat-msg user pending"><div className="chat-bubble">{pending}</div></div>}
            {claude && session.status === "working" && (
              <div className="chat-working">
                <span className="spinner" /> Claude arbeitet …
                <button disabled={busy} title="Claude dort anhalten" onClick={() => run({ type: "stop", sessionId: session.id })}>
                  <Icon name="stop" size={11} /> Stopp
                </button>
              </div>
            )}
          </div>
          {claude && asking && (
            <AskPanel
              questions={session.questions}
              tool={session.pendingTool ?? null}
              onAnswer={(questions, answers) => send({ type: "answer", sessionId: session.id, questions, answers })}
              onAllow={
                peer.status?.canApprove && session.pendingTool
                  ? (allow) => send({ type: "approve", sessionId: session.id, tool: session.pendingTool!, allow })
                  : undefined
              }
              hint={
                session.questions.length || (peer.status?.canApprove && session.pendingTool)
                  ? undefined
                  : session.pendingTool
                    ? "Bitte am anderen Rechner beantworten – oder dort unter Einstellungen → Andere Rechner die Fernfreigabe einschalten."
                    : "Bitte am anderen Rechner beantworten."
              }
            />
          )}
          {claude && (
            <div className="chat-input">
              <textarea
                rows={Math.min(8, Math.max(2, text.split("\n").length))}
                value={text}
                disabled={!running}
                placeholder={
                  !running
                    ? "Die Sitzung ist beendet."
                    : asking
                      ? "Claude wartet auf eine Antwort (oben)."
                      : `Nachricht an Claude auf „${peer.name}“ (Enter sendet, Umschalt+Enter neue Zeile)`
                }
                onChange={(e) => setText(e.target.value)}
                onKeyDown={(e) => {
                  if (e.nativeEvent.isComposing || e.key !== "Enter" || e.shiftKey) return;
                  e.preventDefault();
                  submit();
                }}
              />
              <button className="primary chat-send" title="Senden (Enter)" disabled={busy || asking || !running || !text.trim()} onClick={submit}>
                <Icon name="send" />
              </button>
            </div>
          )}
          <div className="chat-footer muted small">
            <span className={note?.error ? "chat-send-error" : undefined}>
              {note?.text || (peer.status ? `Stand ${ago(peer.status.ts)}` : "")}
            </span>
          </div>
        </div>
      </div>
    </>
  );
}
