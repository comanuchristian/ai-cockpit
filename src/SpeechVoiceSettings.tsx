import { useEffect, useState } from "react";
import { api, SpeechVoice } from "./api";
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

/**
 * Stimme fürs Vorlesen (nur macOS): Auswahl aus den installierten Systemstimmen, Probe hören,
 * weitere Stimmen in den Systemeinstellungen laden. Kern: `assistant_voices`, `assistant_speak` (assistant.rs).
 */
export function SpeechVoiceSettings({ voice }: { voice: string }) {
  const [voices, setVoices] = useState<SpeechVoice[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = (refresh: boolean) =>
    api
      .assistantVoices(refresh)
      .then(setVoices)
      .catch(() => setVoices([]));
  useEffect(() => {
    load(false);
    // Zurück aus den Systemeinstellungen (Stimme geladen?): Liste neu lesen
    const onFocus = () => load(true);
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  }, []);

  if (!voices) return null;
  const lang = voiceLanguage();
  const fits = (v: SpeechVoice) => lang === "auto" || v.locale.startsWith(lang + "_");
  const shown = voices.filter((v) => fits(v) || v.name === voice);
  const chosen = voices.find((v) => v.name === voice);
  const missing = voice !== "" && !chosen;
  const hasGood = voices.some((v) => fits(v) && v.quality !== "standard");

  const probe = async () => {
    setError(null);
    try {
      await api.assistantSpeak(sample(chosen), chosen ? chosen.locale.slice(0, 2) : lang, voice);
    } catch (e) {
      setError(String(e));
    }
  };
  const openSystem = () => api.openVoiceSettings().catch((e) => setError(String(e)));

  return (
    <>
      <label className="check">
        Stimme
        <select value={voice} onChange={(e) => updateSettings({ assistantVoice: e.target.value })}>
          <option value="">Automatisch (beste installierte)</option>
          {missing && <option value={voice}>{voice} (nicht installiert)</option>}
          {shown.map((v) => (
            <option key={v.name} value={v.name}>
              {v.name}
              {QUALITY[v.quality] && !v.name.includes(QUALITY[v.quality]) ? ` · ${QUALITY[v.quality]}` : ""}
              {lang === "auto" ? ` · ${v.locale}` : ""}
            </option>
          ))}
        </select>
        <button onClick={probe}>Probe hören</button>
      </label>
      <p className="hint">
        {missing && <b>Die gewählte Stimme ist nicht installiert – vorgelesen wird automatisch. </b>}
        {hasGood
          ? "Premium- und erweiterte Stimmen klingen am natürlichsten. "
          : "Natürlicher klingt eine Premium-Stimme, z. B. „Anna (Premium)“ für Deutsch – kostenlos von Apple. "}
        Laden: Systemeinstellungen › Bedienungshilfen › Gesprochene Inhalte (bzw. „Lesen & Sprechen“) › Systemstimme ›
        „Stimmen verwalten …“ › Sprache aufklappen › Stimme laden. Danach erscheint sie hier.{" "}
        <button onClick={openSystem}>Systemeinstellungen öffnen</button>{" "}
        <button onClick={() => load(true)}>Liste neu lesen</button>
      </p>
      {error && <p className="hint">{error}</p>}
    </>
  );
}
