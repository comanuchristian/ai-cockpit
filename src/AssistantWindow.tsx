/**
 * Sprachassistent, Stufe 1: schwebendes Fenster (Kern: assistant.rs, Konzept docs/KONZEPT-SPRACHASSISTENT.md).
 * Sprechen (Spracheingabe aus voice.tsx) oder tippen → Claude beantwortet Fragen zum Stand der Projekte und
 * Sitzungen → Antwort erscheint hier und wird vorgelesen. Sätze, die nicht ans Cockpit gingen, erscheinen blass
 * als „Überhört“. Ausgeführt wird in Stufe 1 noch nichts.
 */
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "./api";
import { Icon } from "./Icons";
import { shortcut } from "./platform";
import { useSettings } from "./theme";
import { useDictation, voiceAvailable, voiceLanguage } from "./voice";
import "./App.css";

type Kind = "you" | "cockpit" | "overheard" | "error";
interface Entry {
  id: number;
  kind: Kind;
  text: string;
}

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

  const add = (kind: Kind, text: string) => {
    const id = nextId.current++;
    setEntries((e) => [...e, { id, kind, text }].slice(-MAX_ENTRIES));
    return id;
  };

  const askCockpit = async (raw: string) => {
    const text = raw.trim();
    if (!text || thinkingRef.current) return;
    const youId = add("you", text);
    thinkingRef.current = true;
    setThinking(true);
    try {
      const r = await api.assistantAsk(text, settingsRef.current.assistantModel);
      if (!r.addressed) {
        // Nicht ans Cockpit gerichtet: Satz blass als „überhört“ zeigen
        setEntries((e) => e.map((x) => (x.id === youId ? { ...x, kind: "overheard" } : x)));
      } else if (r.answer) {
        add("cockpit", r.answer);
        if (settingsRef.current.assistantSpeak) {
          await api.assistantSpeak(r.answer, voiceLanguage()).catch((e) => add("error", String(e)));
          setSpeaking(true);
        }
      }
    } catch (e) {
      add("error", String(e));
    } finally {
      thinkingRef.current = false;
      setThinking(false);
    }
  };

  const d = useDictation(askCockpit);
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

  // Ende des Vorlesens erkennen
  useEffect(() => {
    if (!speaking) return;
    const t = setInterval(() => {
      api.assistantSpeaking().then((s) => !s && setSpeaking(false)).catch(() => setSpeaking(false));
    }, 300);
    return () => clearInterval(t);
  }, [speaking]);

  // Esc: Vorlesen beenden (Aufnahme bricht voice.tsx selbst ab)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && speaking) {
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
          <button className="icon-btn" onClick={() => { api.assistantStopSpeaking(); setSpeaking(false); }} title="Vorlesen beenden (Esc)">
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
            In dieser Version beantwortet der Assistent Fragen. Aufgaben anlegen oder Sitzungen antworten kommt als
            Nächstes.
          </div>
        )}
        {entries.map((e) =>
          e.kind === "overheard" ? (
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
