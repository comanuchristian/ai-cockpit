/**
 * Spracheingabe: Mikrofon-Knopf, Aufnahme, Erkennung mit Whisper im Kern (voice.rs).
 * Einstellungen (Modell, Sprache) liegen im localStorage; Modelle lädt der Kern beim ersten Gebrauch.
 */
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, VoiceState } from "./api";
import { Icon } from "./Icons";
import { shortcut } from "./platform";

const MODEL_KEY = "ai-cockpit.voice.model";
const LANG_KEY = "ai-cockpit.voice.language";
export const DEFAULT_MODEL = "small";

export const LANGUAGES = [
  { id: "de", label: "Deutsch" },
  { id: "en", label: "Englisch" },
  { id: "auto", label: "Automatisch erkennen" },
];

function read(key: string, fallback: string): string {
  try {
    return localStorage.getItem(key) || fallback;
  } catch {
    return fallback;
  }
}
function write(key: string, value: string) {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* egal */
  }
}
export const voiceModel = () => read(MODEL_KEY, DEFAULT_MODEL);
export const setVoiceModel = (id: string) => write(MODEL_KEY, id);
export const voiceLanguage = () => read(LANG_KEY, "de");
export const setVoiceLanguage = (id: string) => write(LANG_KEY, id);

/** Kürzel zum Starten/Beenden im Chat */
export const DICTATE_SHORTCUT = shortcut("⇧M");
export const isDictateKey = (e: { key: string; shiftKey: boolean; metaKey: boolean; ctrlKey: boolean }, mod: boolean) =>
  mod && e.shiftKey && e.key.toLowerCase() === "m";

// Ob die Spracheingabe eingebaut ist, ändert sich zur Laufzeit nicht: einmal fragen.
let stateOnce: Promise<VoiceState | null> | null = null;
export function voiceAvailable(): Promise<boolean> {
  stateOnce ??= api.voiceState().catch(() => null);
  return stateOnce.then((s) => !!s?.available);
}

/** Erkannten Text an der Schreibmarke einfügen, mit passenden Leerzeichen. */
export function insertText(value: string, pos: number | null | undefined, text: string): string {
  const at = pos == null ? value.length : Math.min(pos, value.length);
  const before = value.slice(0, at);
  const after = value.slice(at);
  const pre = before && !/\s$/.test(before) ? " " : "";
  const post = after && !/^\s/.test(after) ? " " : "";
  return before + pre + text + post + after;
}

type Phase = "idle" | "download" | "recording" | "working";

export interface Dictation {
  available: boolean;
  phase: Phase;
  level: number;
  seconds: number;
  progress: number;
  error: string | null;
  toggle: () => void;
  cancel: () => void;
}

/** Ablauf einer Spracheingabe: bei Bedarf Modell laden, aufnehmen, erkennen, Text an `onText` geben. */
export function useDictation(onText: (text: string) => void): Dictation {
  const [available, setAvailable] = useState(false);
  const [phase, setPhase] = useState<Phase>("idle");
  const [level, setLevel] = useState(0);
  const [seconds, setSeconds] = useState(0);
  const [progress, setProgress] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const phaseRef = useRef<Phase>("idle");
  const textRef = useRef(onText);
  textRef.current = onText;
  const set = (p: Phase) => {
    phaseRef.current = p;
    setPhase(p);
  };

  useEffect(() => {
    voiceAvailable().then(setAvailable);
    return () => {
      // Fenster/Ansicht weg: Aufnahme nicht weiterlaufen lassen
      if (phaseRef.current === "recording") api.voiceCancel().catch(() => {});
    };
  }, []);

  // Fehlermeldung nach einer Weile ausblenden
  useEffect(() => {
    if (!error) return;
    const t = setTimeout(() => setError(null), 8000);
    return () => clearTimeout(t);
  }, [error]);

  // Pegel und Dauer während der Aufnahme
  useEffect(() => {
    if (phase !== "recording") return;
    const t0 = Date.now();
    const t = setInterval(() => {
      setSeconds(Math.floor((Date.now() - t0) / 1000));
      api.voiceLevel().then(setLevel).catch(() => {});
    }, 120);
    return () => {
      clearInterval(t);
      setLevel(0);
      setSeconds(0);
    };
  }, [phase]);

  const begin = async () => {
    setError(null);
    const state = await api.voiceState().catch((e) => {
      setError(String(e));
      return null;
    });
    if (!state) return;
    const id = voiceModel();
    const m = state.models.find((x) => x.id === id) ?? state.models.find((x) => x.id === DEFAULT_MODEL);
    if (!m) return;
    if (!m.installed) {
      const ok = await ask(
        `Für die Spracheingabe lädt AI-Cockpit einmalig das Sprachmodell „${m.label}“ (${m.sizeMb} MB) herunter. ` +
          "Danach läuft die Erkennung offline auf diesem Rechner – es geht kein Ton ins Internet.",
        { title: "Spracheingabe einrichten", kind: "info", okLabel: "Herunterladen", cancelLabel: "Abbrechen" },
      );
      if (!ok) return;
      set("download");
      setProgress(0);
      const un = await listen<{ model: string; done: number; total: number }>("voice-download", (e) => {
        if (e.payload.model === m.id && e.payload.total) setProgress(e.payload.done / e.payload.total);
      });
      try {
        await api.voiceDownload(m.id);
        setVoiceModel(m.id);
      } catch (e) {
        if (phaseRef.current === "download") setError(String(e));
        set("idle");
        return;
      } finally {
        un();
      }
      if (phaseRef.current !== "download") return; // abgebrochen
    }
    try {
      await api.voiceStart(voiceModel());
      set("recording");
    } catch (e) {
      setError(String(e));
      set("idle");
    }
  };

  const finish = async () => {
    set("working");
    try {
      const text = (await api.voiceStop(voiceModel(), voiceLanguage())).trim();
      if (text) textRef.current(text);
      else setError("Nichts verstanden – bitte etwas lauter oder näher am Mikrofon sprechen.");
    } catch (e) {
      setError(String(e));
    }
    set("idle");
  };

  const toggle = () => {
    if (phaseRef.current === "idle") begin();
    else if (phaseRef.current === "recording") finish();
  };

  const cancel = () => {
    if (phaseRef.current === "recording") api.voiceCancel().catch(() => {});
    if (phaseRef.current === "download") api.voiceCancelDownload().catch(() => {});
    if (phaseRef.current !== "working") set("idle");
  };

  // Esc bricht Aufnahme bzw. Download ab (vor anderen Esc-Bedeutungen wie „Claude stoppen“)
  useEffect(() => {
    if (phase !== "recording" && phase !== "download") return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      cancel();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [phase]);

  return { available, phase, level, seconds, progress, error, toggle, cancel };
}

/** Mikrofon-Knopf mit Statusanzeige darüber (Aufnahme mit Pegel, Laden, Erkennen, Fehler). */
export function DictateButton({ d, className, hint }: { d: Dictation; className?: string; hint?: string }) {
  if (!d.available) return null;
  const rec = d.phase === "recording";
  const busy = d.phase === "working" || d.phase === "download";
  const mmss = `${Math.floor(d.seconds / 60)}:${String(d.seconds % 60).padStart(2, "0")}`;
  return (
    <span className="dictate">
      <button
        type="button"
        className={`dictate-btn${rec ? " recording" : ""} ${className ?? ""}`}
        disabled={busy}
        title={
          rec
            ? "Aufnahme beenden und Text einfügen (Esc verwirft)"
            : `Spracheingabe – sprechen statt tippen${hint ? ` (${hint})` : ""}`
        }
        onClick={d.toggle}
      >
        {busy ? <span className="spinner" /> : <Icon name="mic" />}
      </button>
      {(d.phase !== "idle" || d.error) && (
        <span className={`dictate-status${d.error && d.phase === "idle" ? " error" : ""}`} role="status">
          {rec && (
            <>
              <span className="dictate-dot" />
              {mmss}
              <span className="dictate-level">
                <span style={{ width: `${Math.min(100, Math.round(Math.sqrt(d.level) * 160))}%` }} />
              </span>
              <span className="muted">Klick: fertig · Esc: verwerfen</span>
            </>
          )}
          {d.phase === "working" && "Erkenne Sprache …"}
          {d.phase === "download" && (
            <>
              Lade Sprachmodell … {Math.round(d.progress * 100)} %
              <button className="link-button" onClick={d.cancel}>
                Abbrechen
              </button>
            </>
          )}
          {d.phase === "idle" && d.error}
        </span>
      )}
    </span>
  );
}
