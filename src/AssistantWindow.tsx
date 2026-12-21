/**
 * Sprachassistent, Stufen 1 und 2: schwebendes Fenster (Kern: assistant.rs, Konzept docs/KONZEPT-SPRACHASSISTENT.md).
 * Sprechen (Spracheingabe aus voice.tsx) oder tippen → Claude beantwortet Fragen zum Stand der Projekte und
 * Sitzungen → Antwort erscheint hier und wird vorgelesen. Sätze, die nicht ans Cockpit gingen, erscheinen blass
 * als „Überhört“. Will der Nutzer etwas tun lassen, erscheint ein Vorschlag (Beschreibung vom Kern); ausgeführt
 * wird erst nach „Ja“ (Knopf, gesprochen oder getippt). Nach einem gesprochenen Vorschlag hört das Fenster einmal
 * von selbst zu, damit man gleich „Ja“ oder „Nein“ sagen kann.
 */
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, AssistantOutcome } from "./api";
import { Icon } from "./Icons";
import { shortcut } from "./platform";
import { useSettings } from "./theme";
import { useDictation, voiceAvailable, voiceLanguage } from "./voice";
import "./App.css";

type Kind = "you" | "cockpit" | "overheard" | "error" | "proposal" | "outcome";
type ProposalState = "open" | "busy" | "done" | "no" | "stale";
interface Entry {
  id: number;
  kind: Kind;
  text: string;
  /** Vorschlag: Kennung beim Kern, Beschreibungen, Stand */
  pid?: number;
  items?: string[];
  state?: ProposalState;
  /** Ergebnis einer Aktion */
  ok?: boolean;
}

/** Klare Zu- und Absagen gehen ohne Umweg über Claude (schneller); alles andere entscheidet Claude. */
const YES = /^(ja|jo|jep|jawohl|genau|klar|ok(ay)?|passt|mach( das| es| mal)?|bitte|ja,? (bitte|gerne|genau|passt|mach( das| es)?))$/i;
const NO = /^(nein|nee|ne|nö|stopp?|abbrechen|lass( es| das)?( sein)?|doch nicht|nein,? danke)$/i;
const plain = (t: string) => t.trim().replace(/[.!?,;]+$/g, "").replace(/\s+/g, " ");
export const isYes = (t: string) => YES.test(plain(t));
export const isNo = (t: string) => NO.test(plain(t));

/** Höchstens so viele Einträge im Fenster (Speicher begrenzt) */
const MAX_ENTRIES = 40;
/** Pegel (RMS) ab dem Sprache bzw. bis zu dem Stille gilt; Pause, nach der die Aufnahme endet */
const SPEECH_LEVEL = 0.015;
const SILENCE_LEVEL = 0.006;
const SILENCE_MS = 1500;
/** Kommt so lange gar nichts, wird die Aufnahme verworfen */
const NOTHING_MS = 8000;

export const ASSISTANT_SHORTCUT = shortcut("⇧Leertaste");

const startListening = new URLSearchParams(window.location.search).get("listen") === "1";
/** Nur einmal je Fenster automatisch zuhören (React ruft Effekte im Entwicklungsmodus doppelt auf) */
let autoStarted = false;

export function AssistantWindow() {
  const settings = useSettings();
  const [entries, setEntries] = useState<Entry[]>([]);
  const [thinking, setThinking] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const [input, setInput] = useState("");
  const [voice, setVoice] = useState<boolean | null>(null);
  const nextId = useRef(1);
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const thinkingRef = useRef(false);

  const entriesRef = useRef(entries);
  entriesRef.current = entries;
  /** Nach dem Vorlesen einmal von selbst zuhören (Antwort auf „Soll ich …?“) */
  const listenAfter = useRef(false);

  const add = (kind: Kind, text: string, extra: Partial<Entry> = {}) => {
    const id = nextId.current++;
    setEntries((e) => [...e, { id, kind, text, ...extra }].slice(-MAX_ENTRIES));
    return id;
  };
  const setProposals = (pred: (x: Entry) => boolean, state: ProposalState) =>
    setEntries((e) => e.map((x) => (x.kind === "proposal" && pred(x) ? { ...x, state } : x)));
  const openProposal = () => entriesRef.current.find((x) => x.kind === "proposal" && x.state === "open");

  /** Antwort zeigen und (falls eingestellt) vorlesen; danach ggf. gleich wieder zuhören */
  const say = async (text: string, thenListen = false) => {
    add("cockpit", text);
    listenAfter.current = thenListen && !!dRef.current?.available;
    if (settingsRef.current.assistantSpeak) {
      try {
        await api.assistantSpeak(text, voiceLanguage());
        setSpeaking(true);
        return;
      } catch (e) {
        add("error", String(e));
      }
    }
    if (listenAfter.current) {
      listenAfter.current = false;
      setTimeout(() => toggleRef.current(), 300);
    }
  };

  const showOutcomes = (done: AssistantOutcome[]) => {
    for (const o of done) add("outcome", o.text, { ok: o.ok });
  };

  const confirm = async (pid: number) => {
    if (thinkingRef.current) return;
    setProposals((x) => x.pid === pid, "busy");
    thinkingRef.current = true;
    setThinking(true);
    try {
      const done = await api.assistantConfirm(pid);
      setProposals((x) => x.pid === pid, "done");
      showOutcomes(done);
      say(done.every((o) => o.ok) ? "Erledigt." : "Nicht alles hat geklappt, siehe oben.");
    } catch (e) {
      setProposals((x) => x.pid === pid, "stale");
      add("error", String(e));
    } finally {
      thinkingRef.current = false;
      setThinking(false);
    }
  };

  const dismiss = (pid: number) => {
    api.assistantDismiss().catch(() => {});
    setProposals((x) => x.pid === pid, "no");
    say("Okay, ich mache nichts.");
  };

  const askCockpit = async (raw: string, viaVoice = false) => {
    const text = raw.trim();
    if (!text || thinkingRef.current) return;
    const youId = add("you", text);
    // Klare Antwort auf einen offenen Vorschlag: direkt ausführen bzw. verwerfen
    const open = openProposal();
    if (open?.pid != null && isYes(text)) return confirm(open.pid);
    if (open?.pid != null && isNo(text)) return dismiss(open.pid);
    thinkingRef.current = true;
    setThinking(true);
    try {
      const r = await api.assistantAsk(text, settingsRef.current.assistantModel);
      if (!r.addressed) {
        // Nicht ans Cockpit gerichtet: Satz blass als „überhört“ zeigen; ein offener Vorschlag bleibt
        setEntries((e) => e.map((x) => (x.id === youId ? { ...x, kind: "overheard" } : x)));
        return;
      }
      if (r.done.length) {
        setProposals((x) => x.state === "open", "done");
        showOutcomes(r.done);
      } else {
        // Der Kern hat einen offenen Vorschlag mit dieser Äußerung verworfen oder ersetzt
        setProposals((x) => x.state === "open", "stale");
      }
      for (const why of r.rejected) add("error", `Nicht vorgeschlagen: ${why}`);
      // Erst die Frage („Soll ich …?“), darunter die Karte mit dem, was passieren würde
      if (r.answer) say(r.answer, !!r.proposal && viaVoice);
      if (r.proposal) add("proposal", "", { pid: r.proposal.id, items: r.proposal.items, state: "open" });
    } catch (e) {
      add("error", String(e));
    } finally {
      thinkingRef.current = false;
      setThinking(false);
    }
  };

  const d = useDictation((t) => askCockpit(t, true));
  const dRef = useRef(d);
  dRef.current = d;

  useEffect(() => {
    voiceAvailable().then((ok) => {
      setVoice(ok);
      if (startListening && ok && !autoStarted) {
        autoStarted = true;
        dRef.current.toggle();
      }
      else inputRef.current?.focus();
    });
  }, []);

  /** Tastenkürzel / Mikrofon-Knopf: zuhören, Aufnahme beenden oder Vorlesen unterbrechen und zuhören */
  const toggle = () => {
    const dict = dRef.current;
    if (!dict.available) {
      inputRef.current?.focus();
      return;
    }
    if (dict.phase === "recording") {
      dict.toggle();
      return;
    }
    if (dict.phase !== "idle" || thinkingRef.current) return;
    api.assistantStopSpeaking().catch(() => {});
    setSpeaking(false);
    dict.toggle();
  };
  const toggleRef = useRef(toggle);
  toggleRef.current = toggle;

  useEffect(() => {
    const un = listen("assistant-toggle", () => toggleRef.current());
    return () => {
      un.then((f) => f());
    };
  }, []);

  // Aufnahme endet von selbst nach einer Sprechpause (bzw. wird verworfen, wenn gar nichts kommt).
  // Eigener Takt statt Reaktion auf den Pegel: Ein stummes Mikrofon ändert den Pegel nie.
  useEffect(() => {
    if (d.phase !== "recording") return;
    const start = Date.now();
    let heard = false;
    let quietSince: number | null = null;
    const t = setInterval(() => {
      const dict = dRef.current;
      if (dict.phase !== "recording") return;
      const now = Date.now();
      if (dict.level >= SPEECH_LEVEL) {
        heard = true;
        quietSince = null;
      } else if (dict.level <= SILENCE_LEVEL) {
        quietSince ??= now;
        if (heard && now - quietSince >= SILENCE_MS) dict.toggle();
      }
      if (!heard && now - start >= NOTHING_MS) {
        dict.cancel();
        add("error", "Nichts gehört – noch einmal versuchen oder etwas näher ans Mikrofon.");
      }
    }, 150);
    return () => clearInterval(t);
  }, [d.phase]);

  // Ende des Vorlesens erkennen; nach einer Rückfrage („Soll ich …?“) gleich zuhören
  useEffect(() => {
    if (!speaking) return;
    const t = setInterval(() => {
      api
        .assistantSpeaking()
        .then((s) => {
          if (s) return;
          setSpeaking(false);
          if (listenAfter.current) {
            listenAfter.current = false;
            toggleRef.current();
          }
        })
        .catch(() => setSpeaking(false));
    }, 300);
    return () => clearInterval(t);
  }, [speaking]);

  // Esc: Vorlesen beenden (Aufnahme bricht voice.tsx selbst ab)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && speaking) {
        listenAfter.current = false;
        api.assistantStopSpeaking().catch(() => {});
        setSpeaking(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [speaking]);

  useEffect(() => {
    listRef.current?.scrollTo({ top: listRef.current.scrollHeight });
  }, [entries, thinking]);

  const close = async () => {
    await api.assistantStopSpeaking().catch(() => {});
    if (dRef.current.phase === "recording") await api.voiceCancel().catch(() => {});
    getCurrentWindow().close();
  };

  const reset = () => {
    listenAfter.current = false;
    api.assistantReset().catch(() => {});
    api.assistantStopSpeaking().catch(() => {});
    setSpeaking(false);
    setEntries([]);
  };

  const phase: { cls: string; label: string } =
    d.phase === "recording"
      ? { cls: "listening", label: "Hört zu …" }
      : d.phase === "working"
        ? { cls: "busy", label: "Erkenne Sprache …" }
        : d.phase === "download"
          ? { cls: "busy", label: `Lade Sprachmodell … ${Math.round(d.progress * 100)} %` }
          : thinking
            ? { cls: "busy", label: "Denkt nach …" }
            : speaking
              ? { cls: "speaking", label: "Spricht" }
              : { cls: "", label: voice === false ? "Bereit (tippen)" : "Bereit" };
  const lvl = Math.min(1, Math.sqrt(d.level) * 4);

  return (
    <div className="assistant">
      <header className="assistant-head">
        <button
          className={`assistant-orb ${phase.cls}`}
          onClick={toggle}
          disabled={voice === false || d.phase === "working" || d.phase === "download" || thinking}
          aria-label={d.phase === "recording" ? "Zuhören beenden" : "Sprechen"}
          title={d.phase === "recording" ? "Fertig gesprochen" : `Sprechen (${ASSISTANT_SHORTCUT})`}
          style={d.phase === "recording" ? { boxShadow: `0 0 0 ${3 + lvl * 9}px color-mix(in srgb, var(--accent) 35%, transparent)` } : undefined}
        >
          {phase.cls === "busy" ? <span className="spinner" /> : <Icon name="mic" size={18} />}
        </button>
        <div className="assistant-title">
          <b>Assistent</b>
          <span className="muted" role="status">
            {phase.label}
          </span>
        </div>
        {speaking && (
          <button className="icon-btn" onClick={() => { listenAfter.current = false; api.assistantStopSpeaking(); setSpeaking(false); }} title="Vorlesen beenden (Esc)">
            <Icon name="stop" />
          </button>
        )}
        <button className="icon-btn" onClick={reset} title="Neues Gespräch">
          <Icon name="restart" />
        </button>
        <button className="icon-btn" onClick={close} title="Schließen" aria-label="Schließen">
          <Icon name="x" />
        </button>
      </header>

      <div className="assistant-list" ref={listRef}>
        {entries.length === 0 && (
          <div className="assistant-empty muted">
            Frag zum Beispiel: „Was ist gerade los?“, „Wo wartet etwas auf mich?“ oder „Was hat die Aufgabe
            Login-Fehler gemacht?“
            <br />
            <br />
            Er kann auch etwas tun: „Leg im Webshop eine Aufgabe an …“, „Nimm bei der Rückfrage die erste Möglichkeit“,
            „Schreib der Sitzung X …“, „Archivier die Sitzung Y“. Vorher fragt er nach – „Ja“ führt aus.
          </div>
        )}
        {entries.map((e) =>
          e.kind === "proposal" ? (
            <div key={e.id} className={`assistant-proposal ${e.state}`}>
              <b>{e.state === "open" || e.state === "busy" ? "Soll ich das tun?" : "Vorschlag"}</b>
              <ul>
                {e.items?.map((it, i) => <li key={i}>{it}</li>)}
              </ul>
              {e.state === "open" && (
                <div className="assistant-proposal-buttons">
                  <button className="primary" onClick={() => confirm(e.pid!)} disabled={thinking}>
                    Ja, ausführen
                  </button>
                  <button onClick={() => dismiss(e.pid!)} disabled={thinking}>
                    Nein
                  </button>
                  <span className="muted small">oder „Ja“ sagen</span>
                </div>
              )}
              {e.state === "busy" && <span className="muted small"><span className="spinner" /> Führe aus …</span>}
              {e.state === "done" && <span className="muted small">Ausgeführt</span>}
              {e.state === "no" && <span className="muted small">Verworfen – nichts passiert</span>}
              {e.state === "stale" && <span className="muted small">Nicht mehr gültig – nichts passiert</span>}
            </div>
          ) : e.kind === "outcome" ? (
            <div key={e.id} className={`assistant-outcome${e.ok ? "" : " failed"}`}>
              <Icon name={e.ok ? "check" : "warning"} size={13} /> {e.text}
            </div>
          ) : e.kind === "overheard" ? (
            <div key={e.id} className="assistant-overheard" title="Nicht ans Cockpit gerichtet – keine Antwort">
              <Icon name="x" size={12} /> Überhört: „{e.text}“
            </div>
          ) : (
            <div key={e.id} className={`assistant-msg ${e.kind}`}>
              {e.text}
            </div>
          ),
        )}
        {thinking && (
          <div className="assistant-msg cockpit muted">
            <span className="spinner" /> …
          </div>
        )}
      </div>

      {d.error && d.phase === "idle" && <div className="assistant-msg error">{d.error}</div>}

      <form
        className="assistant-input"
        onSubmit={(e) => {
          e.preventDefault();
          const t = input;
          setInput("");
          askCockpit(t);
        }}
      >
        <input
          ref={inputRef}
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder={voice ? "Oder tippen …" : "Frage tippen …"}
          disabled={thinking}
        />
        <button className="icon-btn" type="submit" disabled={!input.trim() || thinking} aria-label="Senden">
          <Icon name="send" />
        </button>
      </form>
      <div className="assistant-foot muted">
        {settings.assistantShortcut ? `${ASSISTANT_SHORTCUT} in jedem Programm · ` : ""}Esc bricht ab
      </div>
    </div>
  );
}
