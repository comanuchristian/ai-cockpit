import { useEffect, useState } from "react";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, PfInfo } from "./api";

/**
 * Abschnitt „projectfacts“ im Einstellungsdialog: Gerätezugang hinterlegen.
 * Erst danach lässt sich bei „Neue Aufgabe“ ein eigenes Ticket auswählen (Kern: `projectfacts.rs`).
 */
export function ProjectfactsSettings() {
  const [info, setInfo] = useState<PfInfo | null>(null);
  const [host, setHost] = useState("");
  const [user, setUser] = useState("");
  const [pw, setPw] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    api.pfState().then((i) => {
      setInfo(i);
      setHost(i.host);
      setUser(i.username);
    });
  }, []);

  if (!info) return null;

  const save = async () => {
    setBusy(true);
    setError(null);
    try {
      const i = await api.pfConfigure(host, user, pw);
      setInfo(i);
      setHost(i.host);
      setPw("");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const forget = async () => {
    const ok = await ask("Gerätezugang für projectfacts aus dem Cockpit entfernen?", {
      title: "projectfacts",
      kind: "warning",
      okLabel: "Entfernen",
      cancelLabel: "Abbrechen",
    });
    if (!ok) return;
    const i = await api.pfForget();
    setInfo(i);
    setHost("");
    setUser("");
    setPw("");
    setError(null);
  };

  const changed = host !== info.host || user !== info.username || pw !== "";
  // Gespeichertes Passwort gilt nur für dieselbe Adresse und denselben Benutzer (Kern prüft das ebenso)
  const keepPw = info.hasPassword && host.trim().replace(/\/+$/, "") === info.host && user.trim() === info.username;
  const ready = !!host.trim() && !!user.trim() && (!!pw || keepPw);

  return (
    <>
      <h3>projectfacts</h3>
      <p className="muted small">
        Damit kannst du bei „+ Aufgabe“ eines deiner offenen projectfacts-Tickets als Vorlage wählen. Es erscheinen
        nur Tickets, bei denen du verantwortlich bist. Den Gerätezugang (Benutzername und Passwort) legst du in
        projectfacts unter Gerätepasswörter an.
      </p>
      <div className="pf-form">
        <label>
          Adresse
          <input
            placeholder="https://firma.projectfacts.de"
            value={host}
            onChange={(e) => setHost(e.target.value)}
            spellCheck={false}
          />
        </label>
        <label>
          Gerätebenutzer
          <input value={user} onChange={(e) => setUser(e.target.value)} spellCheck={false} autoComplete="off" />
        </label>
        <label>
          Gerätepasswort
          <input
            type="password"
            placeholder={keepPw ? "gespeichert – nur zum Ändern eingeben" : ""}
            value={pw}
            onChange={(e) => setPw(e.target.value)}
            autoComplete="off"
            onKeyDown={(e) => e.key === "Enter" && ready && save()}
          />
        </label>
      </div>
      <div className="actions" style={{ alignItems: "center" }}>
        <span className="muted small" style={{ flex: 1 }}>
          {info.configured ? `Verbunden als ${info.userName || "unbekannt"}` : "Nicht eingerichtet"}
        </span>
        {info.hasPassword && (
          <button onClick={forget} disabled={busy}>
            Entfernen
          </button>
        )}
        <button className="primary" onClick={save} disabled={busy || !ready || (!changed && info.configured)}>
          {busy ? "Prüfe …" : "Prüfen & speichern"}
        </button>
      </div>
      {error && <p className="small" style={{ color: "var(--red)" }}>{error}</p>}
      <p className="muted small">
        Die Zugangsdaten liegen nur auf diesem Rechner (App-Datenordner, nur für deinen Benutzer lesbar).
      </p>
    </>
  );
}
