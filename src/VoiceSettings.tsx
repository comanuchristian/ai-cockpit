import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, VoiceState } from "./api";
import { isMac } from "./platform";
import { DICTATE_SHORTCUT, LANGUAGES, setVoiceLanguage, setVoiceModel, voiceLanguage, voiceModel } from "./voice";

/**
 * Abschnitt „Spracheingabe“ im Einstellungsdialog: Sprachmodell wählen, laden, löschen; Sprache.
 * Technik: `voice.rs` (Kern), `voice.tsx` (Knopf und Ablauf).
 */
export function VoiceSettings() {
  const [state, setState] = useState<VoiceState | null>(null);
  const [model, setModel] = useState(voiceModel);
  const [lang, setLang] = useState(voiceLanguage);
  const [loading, setLoading] = useState<{ id: string; p: number } | null>(null);
  const [error, setError] = useState<string | null>(null);

  const refresh = () => api.voiceState().then(setState).catch(() => {});
  useEffect(() => {
    refresh();
    const un = listen<{ model: string; done: number; total: number }>("voice-download", (e) =>
      setLoading((l) => (l && l.id === e.payload.model ? { id: l.id, p: e.payload.done / (e.payload.total || 1) } : l)),
    );
    return () => {
      un.then((f) => f());
    };
  }, []);

  if (!state) return null;
  if (!state.available) {
    return (
      <>
        <h3>Spracheingabe</h3>
        <p className="muted small">
          In diese Version ist die Spracheingabe nicht eingebaut – beim Bauen fehlte <code>cmake</code>
          {isMac ? (
            <>
              {" "}
              (installieren mit <code>brew install cmake</code>, danach aktualisieren)
            </>
          ) : null}
          .
        </p>
      </>
    );
  }

  const download = async (id: string) => {
    setError(null);
    setLoading({ id, p: 0 });
    try {
      await api.voiceDownload(id);
      choose(id);
    } catch (e) {
      setError(String(e));
    }
    setLoading(null);
    refresh();
  };
  const choose = (id: string) => {
    setModel(id);
    setVoiceModel(id);
  };

  return (
    <>
      <h3>Spracheingabe</h3>
      <p className="muted small">
        Mikrofon-Knopf im Chat ({DICTATE_SHORTCUT}) und bei Aufgaben: sprechen, nochmal klicken – der Text erscheint im
        Feld. Die Erkennung (Whisper) läuft offline auf diesem Rechner; das Sprachmodell wird einmalig geladen.
      </p>
      {state.models.map((m) => (
        <div key={m.id} className="voice-model">
          <label className="check">
            <input type="radio" name="voice-model" checked={model === m.id} onChange={() => choose(m.id)} />
            <span>
              <b>{m.label}</b> <span className="muted">· {m.sizeMb} MB</span>
              <br />
              <span className="muted small">{m.hint}</span>
            </span>
          </label>
          <span className="spacer" />
          {loading?.id === m.id ? (
            <>
              <span className="muted small">{Math.round(loading.p * 100)} %</span>
              <button onClick={() => api.voiceCancelDownload()}>Abbrechen</button>
            </>
          ) : m.installed ? (
            <button
              title="Modell löschen (Speicherplatz freigeben)"
              onClick={() => api.voiceDelete(m.id).then(refresh).catch((e) => setError(String(e)))}
            >
              Löschen
            </button>
          ) : (
            <button disabled={!!loading} onClick={() => download(m.id)}>
              Herunterladen
            </button>
          )}
        </div>
      ))}
      <div className="actions" style={{ alignItems: "center" }}>
        <span>Sprache:</span>
        <select
          value={lang}
          onChange={(e) => {
            setLang(e.target.value);
            setVoiceLanguage(e.target.value);
          }}
        >
          {LANGUAGES.map((l) => (
            <option key={l.id} value={l.id}>
              {l.label}
            </option>
          ))}
        </select>
      </div>
      {error && <p className="chat-send-error">{error}</p>}
      <p className="muted small">
        <b>Am Remotedesktop:</b> In der Verbindung die Audioaufnahme vom eigenen Rechner erlauben (Windows-Remotedesktop:
        „Lokale Ressourcen → Remoteaudio → Aufnahme von diesem Computer“; Mac „Windows App“: Mikrofon in den
        Geräteeinstellungen der Verbindung). Dann nutzt AI-Cockpit auf dem entfernten Rechner dein Mikrofon.
        {isMac && " Beim ersten Mal fragt macOS, ob AI-Cockpit das Mikrofon benutzen darf."}
      </p>
    </>
  );
}
