import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Appearance, updateSettings, useScheme, useSettings } from "./theme";
import { THEMES, ThemeVariant } from "./themes";
import { api, UpdateInfo, WakeState } from "./api";
import { isMac, systemName, trayName } from "./platform";
import { Icon, IconName } from "./Icons";
import { RemoteSettings } from "./RemoteSettings";
import { PeerSettings } from "./PeerSettings";
import { VoiceSettings } from "./VoiceSettings";
import { SpeechVoiceSettings } from "./SpeechVoiceSettings";
import { ASSISTANT_SHORTCUT } from "./AssistantWindow";
import { ProjectfactsSettings } from "./ProjectfactsSettings";
import { CleanupSettings } from "./CleanupSettings";

/** Download-Seite der fertigen Pakete (vom Workflow `.github/workflows/release.yml` erzeugt). */
const RELEASES_URL = "https://github.com/comanuchristian/ai-cockpit/releases/latest";

const APPEARANCES: { id: Appearance; icon: IconName; label: string; hint: string }[] = [
  { id: "system", icon: "monitor", label: "System", hint: `folgt ${systemName} (hell am Tag, dunkel bei Nacht)` },
  { id: "light", icon: "sun", label: "Hell", hint: "immer die helle Variante" },
  { id: "dark", icon: "moon", label: "Dunkel", hint: "immer die dunkle Variante" },
];

/** Kleine Vorschau einer Variante: Baum, Liste, Terminal. */
function Preview({ v }: { v: ThemeVariant }) {
  return (
    <div className="theme-preview" style={{ background: v.bg, borderColor: v.line }}>
      <div className="tp-side" style={{ background: v.side, borderColor: v.line }}>
        <span style={{ background: v.accent }} />
        <span style={{ background: v.muted }} />
        <span style={{ background: v.muted }} />
      </div>
      <div className="tp-panel" style={{ background: v.panel, borderColor: v.line }}>
        <i style={{ background: v.orange }} />
        <i style={{ background: v.green }} />
        <i style={{ background: v.accent }} />
      </div>
      <div className="tp-term">
        <b style={{ color: v.text }}>$</b>
        {v.ansi.slice(1, 7).map((c) => (
          <em key={c} style={{ background: c }} />
        ))}
      </div>
    </div>
  );
}

export function SettingsDialog({
  onClose,
  update,
  onOpenUpdate,
  onShowWhatsNew,
}: {
  onClose: () => void;
  update: UpdateInfo | null;
  onOpenUpdate: () => void;
  /** Popup „Neu in Version X“ erneut zeigen */
  onShowWhatsNew: () => void;
}) {
  const settings = useSettings();
  const scheme = useScheme();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal settings" onClick={(e) => e.stopPropagation()}>
        <div className="wizard-body">
          <h2>Einstellungen</h2>

          <h3>Erscheinungsbild</h3>
          <div className="segmented">
            {APPEARANCES.map((a) => (
              <button
                key={a.id}
                className={settings.appearance === a.id ? "on" : ""}
                onClick={() => updateSettings({ appearance: a.id })}
              >
                <Icon name={a.icon} /> {a.label}
              </button>
            ))}
          </div>
          <p className="muted small">
            {APPEARANCES.find((a) => a.id === settings.appearance)!.hint}. Gilt für jedes
            Farbschema. Gerade aktiv: {scheme === "dark" ? "dunkel" : "hell"}.
          </p>

          <h3>Mitteilungen</h3>
          <label className="check">
            <input
              type="checkbox"
              checked={settings.notifyQuestion}
              onChange={(e) => updateSettings({ notifyQuestion: e.target.checked })}
            />
            Bei einer Rückfrage (Claude fragt nach oder braucht eine Erlaubnis)
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={settings.notifyDone}
              onChange={(e) => updateSettings({ notifyDone: e.target.checked })}
            />
            Wenn eine Sitzung mit der Arbeit fertig ist
          </label>
          <p className="muted small">
            Nicht, wenn du die Sitzung gerade vor dir hast. Den Stand aller Sitzungen zeigt
            zusätzlich das ◆ {trayName} (? Rückfrage · ⟳ arbeitet · ✓ fertig).
          </p>

          <VoiceSettings />

          <h3>Assistent</h3>
          <p className="muted small">
            Frag das Cockpit nach dem Stand, gesprochen oder getippt: „Was ist gerade los?“, „Was hat die Aufgabe X
            gemacht?“. Es öffnet sich ein kleines Fenster über allen Programmen (Knopf mit dem Mikrofon unten links).
            Sätze, die nicht ans Cockpit gehen, überhört es. Die Frage geht mit dem Stand deiner Sitzungen an Claude
            (dein Abo); Ton verlässt den Rechner nicht. Auch die meisten Einstellungen hier ändert er auf Zuruf: „Mach das
            Cockpit dunkel“.
          </p>
          <label className="check">
            <input
              type="checkbox"
              checked={settings.assistantShortcut}
              onChange={(e) => updateSettings({ assistantShortcut: e.target.checked })}
            />
            Tastenkürzel {ASSISTANT_SHORTCUT} in jedem Programm (öffnet den Assistenten und hört zu)
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={settings.assistantSpeak}
              onChange={(e) => updateSettings({ assistantSpeak: e.target.checked })}
            />
            Antworten vorlesen (Stimme des Systems, offline)
          </label>
          {isMac && settings.assistantSpeak && <SpeechVoiceSettings voice={settings.assistantVoice} />}
          <label className="check">
            <input
              type="checkbox"
              checked={settings.assistantConversation && !settings.assistantWake}
              disabled={settings.assistantWake}
              onChange={(e) => updateSettings({ assistantConversation: e.target.checked })}
            />
            Gesprächsmodus: nach jeder gesprochenen Antwort noch kurz weiter zuhören („Pause“ schaltet stumm)
            {settings.assistantWake && " – aus, solange Freihändig an ist"}
          </label>
          <label className="check">
            <input
              type="checkbox"
              checked={settings.assistantWake}
              onChange={(e) => updateSettings({ assistantWake: e.target.checked })}
            />
            Freihändig: Solange das Cockpit offen ist, auf den Rufname hören – Mikrofon bleibt an, erkannt wird nur auf diesem Rechner
          </label>
          {settings.assistantWake && <WakeSettings name={settings.assistantWakeName} />}
          <label className="check">
            <input
              type="checkbox"
              checked={settings.assistantAnnounce}
              onChange={(e) => updateSettings({ assistantAnnounce: e.target.checked })}
            />
            Ansagen: sagt laut Bescheid, wenn eine Sitzung fertig ist oder eine Rückfrage hat („sei still“ stoppt sie)
          </label>
          <label className="check">
            Modell
            <select value={settings.assistantModel} onChange={(e) => updateSettings({ assistantModel: e.target.value })}>
              <option value="haiku">Haiku (schnell, empfohlen)</option>
              <option value="sonnet">Sonnet</option>
              <option value="opus">Opus (gründlich)</option>
            </select>
          </label>

          <RemoteSettings />

          <PeerSettings />

          <ProjectfactsSettings />

          <h3>Externe Laufwerke</h3>
          <label className="check">
            <input
              type="checkbox"
              checked={settings.hideOffline}
              onChange={(e) => updateSettings({ hideOffline: e.target.checked })}
            />
            Projekte ausblenden, solange ihr Laufwerk nicht angeschlossen ist
          </label>
          <p className="muted small">
            Projekte auf einer externen Festplatte, SD-Karte oder einem Netzlaufwerk erkennt das Cockpit
            selbst und markiert sie im Projektbaum. Wird das Laufwerk wieder angeschlossen, erscheinen sie
            von allein wieder, wartende Sitzungen laufen weiter.
          </p>

          <CleanupSettings enabled={settings.autoCleanup} />

          <h3>Version</h3>
          {update?.dev ? (
            <p className="muted small">
              Entwicklungsversion – sie aktualisiert sich über <code>npm run app:dev</code> selbst.
            </p>
          ) : update?.mode === "release" ? (
            <div className="actions" style={{ alignItems: "center" }}>
              <span className="muted small" style={{ flex: 1 }}>
                Version {update.version}
                {update.available ? ` · Version ${update.latest} verfügbar` : update.latest ? " · aktuell" : ""}
              </span>
              <button onClick={onOpenUpdate}>Nach Updates suchen</button>
            </div>
          ) : update && !update.sourceFound ? (
            <p className="muted small">
              {isMac ? (
                "Installierte Version ohne Quellcode. Neue Versionen: den Installationsbefehl erneut ausführen."
              ) : (
                <>
                  Installierte Version ohne Quellcode. Neue Versionen: den neuen Installer von{" "}
                  <a href="#" onClick={(e) => { e.preventDefault(); openUrl(RELEASES_URL); }}>
                    GitHub-Releases
                  </a>{" "}
                  ausführen.
                </>
              )}
            </p>
          ) : (
            <div className="actions" style={{ alignItems: "center" }}>
              <span className="muted small" style={{ flex: 1 }}>
                {update
                  ? `Gebaut am ${new Date(update.builtAt * 1000).toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" })}` +
                    (update.available ? " · Update verfügbar" : " · aktuell")
                  : "…"}
              </span>
              <button onClick={onOpenUpdate}>Nach Updates suchen</button>
            </div>
          )}
          <p className="small" style={{ margin: "6px 0 0" }}>
            <a href="#" onClick={(e) => { e.preventDefault(); onShowWhatsNew(); }}>
              Neu in dieser Version
            </a>
          </p>

          <h3>Farbschema</h3>
          <div className="theme-grid">
            {THEMES.map((t) => (
              <button
                key={t.id}
                className={"theme-card" + (settings.theme === t.id ? " on" : "")}
                onClick={() => updateSettings({ theme: t.id })}
              >
                <Preview v={t[scheme]} />
                <span>{t.name}</span>
              </button>
            ))}
          </div>
        </div>
        <div className="wizard-footer">
          <span className="muted small" style={{ flex: 1, alignSelf: "center" }}>
            Änderungen gelten sofort in allen Fenstern.
          </span>
          <button className="primary" onClick={onClose}>
            Fertig
          </button>
        </div>
      </div>
    </div>
  );
}

/** Rufname und Zustand des Zuhörers („lauscht“ bzw. warum nicht) */
function WakeSettings({ name }: { name: string }) {
  const [draft, setDraft] = useState(name);
  const [state, setState] = useState<WakeState | null>(null);
  useEffect(() => {
    const load = () => api.assistantWakeState().then(setState).catch(() => {});
    load();
    const un = listen("assistant-wake-changed", load);
    return () => {
      un.then((f) => f());
    };
  }, []);
  const save = () => {
    const n = draft.trim().slice(0, 30);
    if (n && n !== name) updateSettings({ assistantWakeName: n });
    else setDraft(name);
  };
  return (
    <>
      <label className="check">
        Rufname
        <input value={draft} onChange={(e) => setDraft(e.target.value)} onBlur={save} onKeyDown={(e) => e.key === "Enter" && save()} />
      </label>
      <p className="hint">
        „{name}, was ist gerade los?“ öffnet den Assistenten mit der Frage. Jeder Satz an ihn beginnt mit dem Rufnamen,
        auch Nachfragen und „{name}, ja“; alles andere wird sofort verworfen. Solange er lauscht, steht 🎙 in der Menüleiste.{" "}
        {state?.on ? <b>Lauscht gerade.</b> : state?.error ? <b>Hört gerade nicht: {state.error}</b> : "Startet …"}
      </p>
    </>
  );
}
