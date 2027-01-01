/**
 * Chatfenster einer Claude-Sitzung: Gespräch als Nachrichten statt Terminal.
 * Liest Claudes Gesprächsdatei über den Kern (`session_chat`, nur Neues seit dem letzten Stand) und schreibt
 * in dieselbe Sitzung wie das Terminal (`chat_send`). Rückfragen und Erlaubnisse lassen sich per Knopf
 * beantworten; alles andere geht weiter im Terminal (Umschalter oben).
 * Bedienung angelehnt an Claude in VS Code: Kopieren an Code und Befehlen, ↑/↓ frühere Nachrichten,
 * „/“ schlägt Befehle vor, „@“ sucht Dateien, Esc stoppt, Umschalt+Tab wechselt den Modus, Büroklammer hängt
 * Dateien an (@Pfad), Dateipfade öffnen im Editor, Änderungen als Diff, Denkschritte aufklappbar, Zurückspulen.
 */
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { api, bytesToB64, ChatItem, ChatView as ChatData, Question, SessionInfo, SkillInfo } from "./api";
import { Icon } from "./Icons";
import { FileLinkContext, FileLinks, Markdown, pathCandidates } from "./Markdown";
import { FILE_TOOLS, ThinkingRow, ToolGroup, ToolStep, toolLabel } from "./ChatParts";
import { copySelectionIn, copyText, resetCopied } from "./copy";
import { MODELS, modeLabel, modelLabel } from "./StartOptions";
import { BUILTIN, matchSlash, skillEntries, SkillsDialog } from "./SkillsDialog";
import { modKey, shortcut } from "./platform";
import { DICTATE_SHORTCUT, DictateButton, insertText, isDictateKey, useDictation } from "./voice";

interface Props {
  session: SessionInfo;
  /** Zum Terminal wechseln (für alles, was das Chatfenster nicht kann) */
  onShowTerminal: () => void;
}

/** Tastenkürzel (Hilfe-Knopf unten rechts) */
const SHORTCUTS: [string, string][] = [
  ["Enter", "Senden"],
  ["Umschalt+Enter", "Neue Zeile"],
  ["↑ / ↓", "Frühere Nachrichten zurückholen (im leeren Feld bzw. am Anfang/Ende)"],
  ["/", "Befehle und Skills vorschlagen (Tab oder Enter übernimmt)"],
  ["@", "Datei im Projekt suchen und als @Pfad einfügen"],
  ["Esc", "Claude stoppen (wie im Terminal)"],
  ["Umschalt+Tab", "Modus wechseln (Standard → Änderungen annehmen → Planmodus …)"],
  [shortcut("V"), "Bild aus der Zwischenablage einfügen"],
  ["Büroklammer", "Datei anhängen – Claude bekommt sie als @Pfad"],
  [`Mikrofon / ${DICTATE_SHORTCUT}`, "Spracheingabe: sprechen, nochmal drücken – der Text landet im Feld (Esc verwirft)"],
  ["Klick auf `Code`", "Kopiert das Wort/den Befehl; Codeblöcke haben „Kopieren“"],
  ["Klick auf Dateipfad", "Öffnet die Datei im Editor (VS Code, sonst Texteditor); ⌥-Klick kopiert"],
  ["Markieren", "Kopiert sofort"],
  ["Skills (unten)", "Übersicht aller Skills mit Erklärung"],
];

/** Befehle, die in Claude Code ein Auswahlmenü öffnen: nach dem Senden ins Terminal wechseln */
const INTERACTIVE = new Set(["/rewind", "/model", "/config", "/resume", "/memory", "/agents", "/mcp", "/permissions", "/hooks"]);

/** Angefangener Dateiverweis vor der Schreibmarke („… @src/Ap“) */
function atToken(text: string, caret: number): { start: number; query: string } | null {
  const m = text.slice(0, caret).match(/(^|\s)@([^\s@"]*)$/);
  return m ? { start: caret - m[2].length - 1, query: m[2] } : null;
}

/** Pfad als Dateiverweis für Claude (@Pfad; mit Leerzeichen in Anführungszeichen) */
function fileRef(path: string): string {
  return /\s/.test(path) ? `@"${path}"` : `@${path}`;
}

type Row = { kind: "item"; item: ChatItem } | { kind: "tools"; items: ToolStep[] };

/** Aufeinanderfolgende Arbeitsschritte zu einer Gruppe zusammenfassen. */
export function rows(items: ChatItem[]): Row[] {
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
  const [slashSel, setSlashSel] = useState(0);
  const [slashOff, setSlashOff] = useState(false);
  const [help, setHelp] = useState(false);
  /** Skills der Sitzung (Projekt, persönlich, Plugins) */
  const [skills, setSkills] = useState<SkillInfo[] | null>(null);
  const [skillsError, setSkillsError] = useState<string | null>(null);
  const [showSkills, setShowSkills] = useState(false);
  /** Blättern in früheren Nachrichten: Stelle (null = neue Nachricht) und der Entwurf davor */
  const histPos = useRef<number | null>(null);
  const draft = useRef("");
  const sent = useRef<string[]>([]);
  /** Dateipfade aus dem Gespräch: existiert die Datei? (zum Anklicken) */
  const known = useRef(new Map<string, boolean>());
  const [knownRev, setKnownRev] = useState(0);
  const lastCheck = useRef(0);
  /** @-Dateisuche */
  const [caret, setCaret] = useState(0);
  const [atHits, setAtHits] = useState<string[]>([]);
  const [atSel, setAtSel] = useState(0);
  const [atOff, setAtOff] = useState(false);

  useEffect(() => {
    inputRef.current?.focus();
  }, [id]);

  // Skills laden: beim Öffnen und wenn die Übersicht aufgeht (neu angelegte erscheinen dann)
  useEffect(() => {
    let alive = true;
    api
      .sessionSkills(id)
      .then((r) => {
        if (!alive) return;
        setSkills(r);
        setSkillsError(null);
      })
      .catch((e) => alive && setSkillsError(String(e)));
    return () => {
      alive = false;
    };
  }, [id, showSkills]);
  const slashAll = useMemo(() => [...BUILTIN, ...skillEntries(skills ?? [])], [skills]);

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

  // Dateipfade in Antworten und Arbeitsschritten prüfen (je Pfad einmal), damit sie anklickbar werden
  useEffect(() => {
    const want = new Set<string>();
    for (const it of items) {
      if (it.kind === "assistant" || it.kind === "plan") pathCandidates(it.text).forEach((p) => want.add(p));
      else if (it.kind === "tool" && FILE_TOOLS.has(it.name) && it.detail) want.add(it.detail);
    }
    // Neue Pfade sofort; nicht gefundene höchstens alle 10 s erneut (Claude nennt Dateien oft, bevor es sie anlegt)
    const recheck = Date.now() - lastCheck.current > 10_000;
    const todo = [...want].filter((p) => !known.current.has(p) || (recheck && !known.current.get(p))).slice(0, 200);
    if (recheck) lastCheck.current = Date.now();
    if (!todo.length) return;
    todo.forEach((p) => known.current.set(p, false)); // nicht doppelt fragen
    api
      .filesExist(id, todo)
      .then((r) => {
        todo.forEach((p, i) => known.current.set(p, !!r[i]));
        if (r.some(Boolean)) setKnownRev((v) => v + 1);
      })
      .catch(() => {});
    // Speicher begrenzen
    if (known.current.size > 2000) known.current.clear();
  }, [items, id]);

  const fileLinks = useMemo<FileLinks>(
    () => ({
      exists: (p) => known.current.get(p) === true,
      open: (p, line) => {
        api.openInEditor(id, p, line).catch((e) => setSendError(String(e)));
      },
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [id, knownRev],
  );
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

  // Frühere Nachrichten: aus dem Gespräch, dazu eben Gesendetes, das dort noch nicht steht (höchstens 100)
  const history = (() => {
    const h: string[] = [];
    for (const it of items) if (it.kind === "user" && it.text.trim() && h[h.length - 1] !== it.text) h.push(it.text);
    for (const t of sent.current) if (!h.includes(t)) h.push(t);
    return h.slice(-100);
  })();

  const slashOpen = !slashOff && /^\/[\w:.-]*( [\w.-]*)?$/.test(text) && !text.includes("\n");
  const slashList = slashOpen ? matchSlash(slashAll, text) : [];

  /** Feld setzen, Schreibmarke ans Ende; `fromHistory`: keine Befehlsvorschläge (↑/↓ blättert weiter) */
  // Spracheingabe: erkannten Text an der Schreibmarke einfügen (vor dem Senden noch änderbar)
  const dictation = useDictation((t) => {
    const el = inputRef.current;
    const v = el?.value ?? "";
    const at = el?.selectionStart ?? v.length;
    const next = insertText(v, at, t);
    const pos = next.length - (v.length - at);
    setText(next);
    requestAnimationFrame(() => {
      const e2 = inputRef.current;
      if (!e2) return;
      e2.focus();
      e2.selectionStart = e2.selectionEnd = pos;
      setCaret(pos);
    });
  });

  const setInput = (v: string, fromHistory = false) => {
    setText(v);
    setSlashOff(fromHistory);
    setSlashSel(0);
    requestAnimationFrame(() => {
      const el = inputRef.current;
      if (el) el.selectionStart = el.selectionEnd = v.length;
      setCaret(v.length);
    });
  };

  const attach = async () => {
    const picked = await openDialog({ multiple: true, title: "Dateien für Claude anhängen" }).catch(() => null);
    const paths = picked == null ? [] : Array.isArray(picked) ? picked : [picked];
    if (!paths.length) return;
    const refs = paths.map(fileRef).join(" ");
    setInput((text && !text.endsWith(" ") ? text + " " : text) + refs + " ");
    inputRef.current?.focus();
  };

  const send = async () => {
    const t = text.trim();
    if (!t || !canSend) return;
    setSendError(null);
    try {
      await api.chatSend(id, t);
      // Befehle mit Auswahlmenü (z. B. /rewind, /model ohne Namen) gehen im Terminal weiter
      if (INTERACTIVE.has(t)) onShowTerminal();
      setText("");
      setPending(t);
      histPos.current = null;
      sent.current = [...sent.current.filter((x) => x !== t), t].slice(-20);
      stick.current = true;
    } catch (e) {
      setSendError(String(e));
    }
  };

  const key = (k: string) => api.writeSession(id, k).catch(() => {});

  // Zurückspulen: Claude Code zeigt mit /rewind die Liste der Nachrichten (im Terminal) und fragt, ob auch
  // der Code zurückgesetzt werden soll
  const rewind = () => {
    api
      .chatSend(id, "/rewind")
      .then(onShowTerminal)
      .catch((e) => setSendError(String(e)));
  };
  const canRewind = running && session.status === "waiting";

  // @-Dateisuche: Treffer laden, solange ein angefangener Verweis vor der Schreibmarke steht
  const at = atOff ? null : atToken(text, caret);
  const atQuery = at?.query ?? null;
  useEffect(() => {
    if (atQuery === null) {
      setAtHits([]);
      return;
    }
    let alive = true;
    const t = window.setTimeout(() => {
      api
        .sessionFiles(id, atQuery)
        .then((r) => {
          if (alive) {
            setAtHits(r);
            setAtSel(0);
          }
        })
        .catch(() => alive && setAtHits([]));
    }, 120);
    return () => {
      alive = false;
      window.clearTimeout(t);
    };
  }, [atQuery, id]);
  const atList = at ? atHits : [];

  const pickFile = (path: string) => {
    if (!at) return;
    const ref = fileRef(path) + " ";
    const v = text.slice(0, at.start) + ref + text.slice(caret);
    const pos = at.start + ref.length;
    setText(v);
    setAtHits([]);
    requestAnimationFrame(() => {
      const el = inputRef.current;
      if (el) {
        el.selectionStart = el.selectionEnd = pos;
        setCaret(pos);
      }
    });
  };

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
      <FileLinkContext.Provider value={fileLinks}>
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
          ) : r.item.kind === "thinking" ? (
            <ThinkingRow key={i} text={r.item.text} />
          ) : r.item.kind === "user" ? (
            <div key={i} className="chat-msg user">
              <div className="chat-bubble">
                {r.item.text}
                <span className="chat-actions">
                  {canRewind && (
                    <button
                      title="Zurückspulen: Gespräch (und auf Wunsch den Code) auf den Stand vor einer Nachricht zurücksetzen. Die Auswahl erscheint im Terminal."
                      onClick={rewind}
                    >
                      <Icon name="undo" size={12} />
                    </button>
                  )}
                  <button
                    title="Nachricht kopieren"
                    onClick={(e) => {
                      resetCopied();
                      copyText((r.item as { text: string }).text, e.clientX, e.clientY);
                    }}
                  >
                    <Icon name="copy" size={12} />
                  </button>
                </span>
              </div>
            </div>
          ) : r.item.kind === "assistant" ? (
            <div key={i} className="chat-msg assistant">
              <div className="chat-bubble">
                <Markdown text={r.item.text} />
                <button
                  className="chat-copy"
                  title="Antwort kopieren"
                  onClick={(e) => {
                    resetCopied();
                    copyText((r.item as { text: string }).text, e.clientX, e.clientY);
                  }}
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
      </FileLinkContext.Provider>

      {asking && (
        <AskPanel
          questions={session.questions ?? []}
          tool={session.pendingTool ?? null}
          onAnswer={(questions, answers) => api.chatAnswer(id, questions, answers)}
          onAllow={async (yes) => {
            // Die erste Möglichkeit („Ja“) ist in Claude Code vorausgewählt: Enter bestätigt sie, Esc lehnt ab.
            await key(yes ? "\r" : "\x1b");
          }}
          onShowTerminal={onShowTerminal}
        />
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
          onSelect={(e) => setCaret(e.currentTarget.selectionStart)}
          onChange={(e) => {
            setText(e.target.value);
            setCaret(e.target.selectionStart);
            setAtOff(false);
            setSlashSel(0);
            if (!e.target.value.startsWith("/")) setSlashOff(false);
            histPos.current = null;
          }}
          onPaste={onPaste}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) return;
            if (isDictateKey(e, modKey(e))) {
              e.preventDefault();
              dictation.toggle();
              return;
            }
            const el = e.currentTarget;
            // Dateisuche (@)
            if (atList.length) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const n = atList.length;
                setAtSel((s) => (s + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
                return;
              }
              if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
                e.preventDefault();
                pickFile(atList[Math.min(atSel, atList.length - 1)]);
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                setAtOff(true);
                return;
              }
            }
            // Befehlsvorschläge
            if (slashList.length) {
              if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                e.preventDefault();
                const n = slashList.length;
                setSlashSel((s) => (s + (e.key === "ArrowDown" ? 1 : n - 1)) % n);
                return;
              }
              if (e.key === "Tab" || (e.key === "Enter" && !e.shiftKey)) {
                e.preventDefault();
                setInput(slashList[Math.min(slashSel, slashList.length - 1)].cmd + " ");
                return;
              }
              if (e.key === "Escape") {
                e.preventDefault();
                setSlashOff(true);
                return;
              }
            }
            if (e.key === "Enter" && !e.shiftKey) {
              e.preventDefault();
              send();
              return;
            }
            if (e.key === "Escape" && session.status === "working") {
              e.preventDefault();
              key("\x1b");
              return;
            }
            if (e.key === "Tab" && e.shiftKey && running && !asking) {
              e.preventDefault();
              key("\x1b[Z");
              return;
            }
            // ↑ am Anfang des Felds: frühere Nachricht; ↓ am Ende: wieder neuere
            const noSel = el.selectionStart === el.selectionEnd;
            if (e.key === "ArrowUp" && noSel && el.selectionStart === 0 && history.length) {
              const pos = histPos.current === null ? history.length : histPos.current;
              if (pos === 0) return;
              e.preventDefault();
              if (histPos.current === null) draft.current = text;
              histPos.current = pos - 1;
              setInput(history[pos - 1], true);
              requestAnimationFrame(() => el.setSelectionRange(0, 0));
              return;
            }
            if (e.key === "ArrowDown" && noSel && el.selectionEnd === text.length && histPos.current !== null) {
              e.preventDefault();
              const pos = histPos.current + 1;
              if (pos >= history.length) {
                histPos.current = null;
                setInput(draft.current, true);
              } else {
                histPos.current = pos;
                setInput(history[pos], true);
              }
            }
          }}
        />
        {atList.length > 0 && (
          <div className="chat-slash" role="listbox">
            {atList.map((f, i) => {
              const cut = f.lastIndexOf("/");
              return (
                <div
                  key={f}
                  role="option"
                  aria-selected={i === atSel}
                  className={i === atSel ? "active" : undefined}
                  onMouseDown={(e) => {
                    e.preventDefault();
                    pickFile(f);
                  }}
                >
                  <code>{f.slice(cut + 1)}</code>
                  <span className="muted">{cut > 0 ? f.slice(0, cut) : ""}</span>
                </div>
              );
            })}
          </div>
        )}
        {slashList.length > 0 && (
          <div className="chat-slash" role="listbox">
            {slashList.map((c, i) => (
              <div
                key={c.cmd}
                role="option"
                aria-selected={i === slashSel}
                className={i === slashSel ? "active" : undefined}
                onMouseDown={(e) => {
                  e.preventDefault();
                  setInput(c.cmd + " ");
                }}
              >
                <code>{c.cmd}</code>
                <span className="muted">{c.text}</span>
                {c.source !== "Claude Code" && <span className="chat-slash-source">{c.source}</span>}
              </div>
            ))}
          </div>
        )}
        {running && <DictateButton d={dictation} className="chat-attach" hint={DICTATE_SHORTCUT} />}
        <button className="chat-attach" title="Datei anhängen (Claude bekommt sie als @Pfad)" disabled={!running} onClick={attach}>
          <Icon name="paperclip" />
        </button>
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
        <button
          className="link-button chat-help-toggle"
          title="Übersicht aller Skills mit Erklärung"
          onClick={() => setShowSkills(true)}
        >
          <Icon name="sparkles" size={13} /> Skills
        </button>
        <button
          className={"link-button chat-help-toggle" + (help ? " active" : "")}
          title="Tastenkürzel"
          onClick={() => setHelp((h) => !h)}
        >
          <Icon name="keyboard" size={13} />
        </button>
      </div>
      {showSkills && (
        <SkillsDialog
          skills={skills}
          error={skillsError}
          onClose={() => setShowSkills(false)}
          onPick={(cmd) => {
            setShowSkills(false);
            setInput(cmd + " ");
            inputRef.current?.focus();
          }}
        />
      )}
      {help && (
        <div className="chat-help" onClick={() => setHelp(false)}>
          {SHORTCUTS.map(([k, t]) => (
            <div key={k}>
              <kbd>{k}</kbd>
              <span>{t}</span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

/** Rückfrage (Auswahl) oder Erlaubnis-Abfrage beantworten (auch für Sitzungen anderer Rechner). */
export function AskPanel({
  questions: qs,
  tool,
  onAnswer,
  onAllow,
  onShowTerminal,
  hint,
}: {
  questions: Question[];
  tool: { name: string; detail: string } | null;
  onAnswer: (questions: string[], answers: number[][]) => Promise<unknown>;
  /** Fehlt = Erlaubnis lässt sich hier nicht erteilen */
  onAllow?: (yes: boolean) => Promise<unknown>;
  /** Fehlt = kein Terminal (Sitzung auf einem anderen Rechner) */
  onShowTerminal?: () => void;
  /** Hinweis neben den Knöpfen der Erlaubnis-Abfrage */
  hint?: string;
}) {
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
      await onAnswer(
        qs.map((q) => q.question),
        answers,
      );
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  };
  const allow = async (yes: boolean) => {
    setBusy(true);
    setErr(null);
    try {
      await onAllow?.(yes);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
    setBusy(false);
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
          {onShowTerminal && (
            <button onClick={onShowTerminal} title="Eigene Antwort oder weitere Möglichkeiten im Terminal">
              <Icon name="terminal" /> Im Terminal antworten
            </button>
          )}
          {err && <span className="chat-send-error">{err}</span>}
        </div>
      </div>
    );
  }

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
          `Claude fragt etwas im Terminal${onShowTerminal ? "" : " des anderen Rechners"} (z. B. ob es dem Ordner vertrauen darf).`
        )}
      </div>
      <div className="chat-ask-actions">
        {tool && onAllow && (
          <>
            <button className="primary" disabled={busy} onClick={() => allow(true)} title="Erste Möglichkeit bestätigen (Enter)">
              <Icon name="check" /> {plan ? "Plan umsetzen" : "Erlauben"}
            </button>
            <button disabled={busy} onClick={() => allow(false)} title="Ablehnen (Esc) – danach Claude schreiben, was stattdessen">
              <Icon name="x" /> {plan ? "Weiter planen" : "Ablehnen"}
            </button>
          </>
        )}
        {onShowTerminal && (
          <button onClick={onShowTerminal} title="Alle Möglichkeiten im Terminal sehen">
            <Icon name="terminal" /> Im Terminal ansehen
          </button>
        )}
        {hint && <span className="muted small">{hint}</span>}
        {err && <span className="chat-send-error">{err}</span>}
      </div>
    </div>
  );
}
