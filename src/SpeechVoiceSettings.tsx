import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, PiperState, SpeechVoice } from "./api";
import { updateSettings } from "./theme";
import { voiceLanguage } from "./voice";

const QUALITY: Record<SpeechVoice["quality"], string> = {
  premium: "Premium",
  enhanced: "Erweitert",
  standard: "",
};

/** Probesatz in der Sprache der Stimme */
const sample = (v: SpeechVoice | undefined) =>
  v?.locale.startsWith("en_")
    ? "Hello! This is how I sound when I read out the cockpit's answers."
    : "Hallo! So klinge ich, wenn ich dir die Antworten des Cockpits vorlese.";

/** Einstellungswert einer Piper-Stimme (Kern: `piper::PREFIX`) */
const PIPER = "piper:";

/**
 * Stimme fürs Vorlesen (nur macOS): Auswahl aus Piper-Stimmen (laden/löschen) und installierten Systemstimmen,
 * Probe hören, weitere Systemstimmen in den Systemeinstellungen laden.
 * Kern: `assistant_voices`, `assistant_speak` (assistant.rs), `piper_*` (piper.rs).
 */
export function SpeechVoiceSettings({ voice }: { voice: string }) {
  const [voices, setVoices] = useState<SpeechVoice[] | null>(null);
  const [piper, setPiper] = useState<PiperState | null>(null);
  /** Laufender Download: Stimme, Teil (Programm oder Stimme), Anteil 0–1 */
  const [loading, setLoading] = useState<{ id: string; part: "engine" | "voice"; p: number } | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = (refresh: boolean) =>
    api
      .assistantVoices(refresh)
      .then(setVoices)
      .catch(() => setVoices([]));
  const loadPiper = () => api.piperState().then(setPiper).catch(() => {});
  useEffect(() => {
    load(false);
    loadPiper();
    // Zurück aus den Systemeinstellungen (Stimme geladen?): Liste neu lesen
    const onFocus = () => load(true);
    window.addEventListener("focus", onFocus);
    const un = listen<{ model: string; done: number; total: number }>("piper-download", (e) =>
      setLoading((l) =>
        l ? { ...l, part: e.payload.model === "engine" ? "engine" : "voice", p: e.payload.done / (e.payload.total || 1) } : l,
      ),
    );
    return () => {
      window.removeEventListener("focus", onFocus);
      un.then((f) => f());
    };
  }, []);

  if (!voices || !piper) return null;
  const lang = voiceLanguage();
  const fits = (v: SpeechVoice) => lang === "auto" || v.locale.startsWith(lang + "_");
  const shown = voices.filter((v) => fits(v) || v.name === voice);
  const chosen = voices.find((v) => v.name === voice);
  const piperChosen = voice.startsWith(PIPER) ? piper.voices.find((v) => PIPER + v.id === voice) : undefined;
  const piperInstalled = piper.available ? piper.voices.filter((v) => v.installed) : [];
  const missing = voice !== "" && !chosen && !piperChosen?.installed;
  const hasGood = voices.some((v) => fits(v) && v.quality !== "standard");

  const probe = async (v = voice) => {
    setError(null);
    const sys = voices.find((x) => x.name === v);
    const language = v.startsWith(PIPER) ? "de" : sys ? sys.locale.slice(0, 2) : lang;
    try {
      await api.assistantSpeak(sample(sys), language, v);
    } catch (e) {
      setError(String(e));
    }
  };
  const download = async (id: string) => {
    setError(null);
    setLoading({ id, part: piper.engineInstalled ? "voice" : "engine", p: 0 });
    try {
      await api.piperDownload(id);
      updateSettings({ assistantVoice: PIPER + id });
      probe(PIPER + id);
    } catch (e) {
      setError(String(e));
    }
    setLoading(null);
    loadPiper();
  };
  const remove = async (id: string) => {
    setError(null);
    try {
      await api.piperDelete(id);
      if (voice === PIPER + id) updateSettings({ assistantVoice: "" });
    } catch (e) {
      setError(String(e));
    }
    loadPiper();
  };
  const openSystem = () => api.openVoiceSettings().catch((e) => setError(String(e)));

  return (
    <>
      <label className="check">
        Stimme
        <select value={voice} onChange={(e) => updateSettings({ assistantVoice: e.target.value })}>
          <option value="">Automatisch (beste Systemstimme)</option>
          {missing && (
            <option value={voice}>{piperChosen ? `Piper: ${piperChosen.label}` : voice} (nicht installiert)</option>
          )}
          {piperInstalled.length > 0 && (
            <optgroup label="Piper (natürlich, offline, Deutsch)">
              {piperInstalled.map((v) => (
                <option key={v.id} value={PIPER + v.id}>
                  {v.label}
                </option>
              ))}
            </optgroup>
          )}
          <optgroup label="Systemstimmen">
            {shown.map((v) => (
              <option key={v.name} value={v.name}>
                {v.name}
                {QUALITY[v.quality] && !v.name.includes(QUALITY[v.quality]) ? ` · ${QUALITY[v.quality]}` : ""}
                {lang === "auto" ? ` · ${v.locale}` : ""}
              </option>
            ))}
          </optgroup>
        </select>
        <button onClick={() => probe()}>Probe hören</button>
      </label>
      {piper.available && (
        <>
          <p className="hint">
            <b>Piper-Stimmen</b> klingen deutlich natürlicher als die Systemstimmen und laufen ebenfalls offline auf
            diesem Rechner (freie Lizenz, nur Deutsch – englische Antworten klingen damit seltsam). Beim ersten Laden
            kommt das Wiedergabeprogramm dazu ({piper.engineInstalled ? "schon geladen" : `${piper.engineMb} MB`}).
          </p>
          {piper.voices.map((v) => (
            <div key={v.id} className="voice-model">
              <span>
                <b>{v.label}</b> <span className="muted">· {v.sizeMb} MB</span>
                <br />
                <span className="muted small">{v.hint}</span>
              </span>
              <span className="spacer" />
              {loading?.id === v.id ? (
                <>
                  <span className="muted small">
                    {loading.part === "engine" ? "Programm " : ""}
                    {Math.round(loading.p * 100)} %
                  </span>
                  <button onClick={() => api.voiceCancelDownload()}>Abbrechen</button>
                </>
              ) : v.installed ? (
                <>
                  <button onClick={() => probe(PIPER + v.id)}>Probe</button>
                  <button title="Stimme löschen (Speicherplatz freigeben)" onClick={() => remove(v.id)}>
                    Löschen
                  </button>
                </>
              ) : (
                <button disabled={!!loading} onClick={() => download(v.id)}>
                  Herunterladen
                </button>
              )}
            </div>
          ))}
        </>
      )}
      <p className="hint">
        {missing && <b>Die gewählte Stimme ist nicht installiert – vorgelesen wird automatisch. </b>}
        {hasGood
          ? "Bei den Systemstimmen klingen Premium- und erweiterte Stimmen am natürlichsten. "
          : "Bessere Systemstimmen gibt es kostenlos von Apple, z. B. „Anna (Premium)“. "}
        Laden: Systemeinstellungen › Bedienungshilfen › Gesprochene Inhalte (bzw. „Lesen & Sprechen“) › Systemstimme ›
        „Stimmen verwalten …“ › Sprache aufklappen › Stimme laden. Danach erscheint sie hier.{" "}
        <button onClick={openSystem}>Systemeinstellungen öffnen</button>{" "}
        <button onClick={() => load(true)}>Liste neu lesen</button>
      </p>
      {error && <p className="hint">{error}</p>}
    </>
  );
}
