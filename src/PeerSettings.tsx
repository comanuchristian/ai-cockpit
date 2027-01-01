import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, fmtDate, nowSec, RemoteInfo } from "./api";
import { peerOnline, usePeers } from "./peers";

/**
 * Abschnitt „Andere Rechner“ im Einstellungsdialog: diesen Rechner freigeben (Link erzeugen) und andere
 * Rechner hinzufügen (Link einfügen). Technik: `remote.rs` (gesteuert) und `peers.rs` (steuernd).
 */
export function PeerSettings() {
  const peers = usePeers(false);
  const [info, setInfo] = useState<RemoteInfo | null>(null);
  const [link, setLink] = useState("");
  const [busy, setBusy] = useState(false);
  const [addError, setAddError] = useState<string | null>(null);
  const [shareError, setShareError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [, setTick] = useState(0);

  useEffect(() => {
    const load = () => api.remoteState().then(setInfo).catch(() => {});
    load();
    const un = listen("remote-changed", load);
    const t = setInterval(() => setTick((n) => n + 1), 5000);
    return () => {
      un.then((f) => f());
      clearInterval(t);
    };
  }, []);

  const share = async (f: () => Promise<RemoteInfo>) => {
    setShareError(null);
    setCopied(false);
    try {
      setInfo(await f());
    } catch (e) {
      setShareError(String(e));
    }
  };

  const add = async () => {
    setBusy(true);
    setAddError(null);
    try {
      await api.peerAdd(link);
      setLink("");
    } catch (e) {
      setAddError(String(e));
    }
    setBusy(false);
  };

  const remove = async (id: string, name: string) => {
    const ok = await ask(`„${name}“ entfernen? Seine Sitzungen laufen dort weiter, lassen sich aber von hier nicht mehr steuern.`, {
      title: "Rechner entfernen",
      kind: "warning",
      okLabel: "Entfernen",
      cancelLabel: "Abbrechen",
    });
    if (ok) api.peerRemove(id).catch((e) => setAddError(String(e)));
  };

  const pairUrl = info?.pairUrl && info.pairExpires && info.pairExpires > nowSec() ? info.pairUrl : null;

  return (
    <>
      <h3>Andere Rechner</h3>
      <p className="muted small">
        Sitzungen auf einem anderen Rechner mit AI-Cockpit von hier aus sehen und steuern. Verbunden wird wie beim
        Smartphone über den Relay-Server, Ende-zu-Ende verschlüsselt. Beide Rechner müssen dafür laufen.
      </p>

      <p className="small"><strong>Anderen Rechner von hier steuern:</strong> dort unter „Diesen Rechner freigeben“ einen Link erzeugen und hier einfügen.</p>
      <form
        className="peer-add"
        onSubmit={(e) => {
          e.preventDefault();
          add();
        }}
      >
        <input
          value={link}
          placeholder="Link vom anderen Rechner"
          aria-label="Link vom anderen Rechner"
          spellCheck={false}
          onChange={(e) => setLink(e.target.value)}
        />
        <button className="primary" disabled={busy || !link.trim()}>
          {busy ? "Verbinde …" : "Hinzufügen"}
        </button>
      </form>
      {addError && <p className="small" style={{ color: "var(--red)" }}>{addError}</p>}
      {peers.length > 0 && (
        <div className="remote-devices">
          {peers.map((p) => (
            <div key={p.id} className="remote-device">
              <span style={{ flex: 1 }}>
                {p.name}
                <span className="muted small">
                  {" · "}
                  {p.error ?? (peerOnline(p) ? "verbunden" : p.confirmed ? "nicht erreichbar" : "wartet auf Bestätigung …")}
                  {p.confirmed && ` · gekoppelt ${fmtDate(p.addedAt)}`}
                </span>
              </span>
              <button onClick={() => remove(p.id, p.name)}>Entfernen</button>
            </div>
          ))}
        </div>
      )}

      <p className="small"><strong>Diesen Rechner freigeben:</strong> Link erzeugen und am anderen Rechner einfügen (gilt 10 Minuten und nur einmal).</p>
      {pairUrl ? (
        <>
          <div className="peer-add">
            <input readOnly value={pairUrl} aria-label="Kopplungs-Link" onFocus={(e) => e.target.select()} />
            <button
              className="primary"
              onClick={() => navigator.clipboard.writeText(pairUrl).then(() => setCopied(true)).catch((e) => setShareError(String(e)))}
            >
              {copied ? "Kopiert" : "Kopieren"}
            </button>
            <button onClick={() => share(api.remoteCancelPair)}>Abbrechen</button>
          </div>
          <p className="muted small">
            Nicht öffentlich weitergeben: Wer den Link zuerst einfügt, kann diesen Rechner steuern. Gekoppelte Rechner
            stehen oben unter „Smartphone“ in der Geräteliste und lassen sich dort entfernen.
          </p>
        </>
      ) : (
        <div className="actions">
          <button onClick={() => share(api.remotePair)}>Link erzeugen</button>
        </div>
      )}
      {shareError && <p className="small" style={{ color: "var(--red)" }}>{shareError}</p>}
      <label className="check">
        <input
          type="checkbox"
          checked={info?.allowApprove ?? false}
          disabled={!info}
          onChange={(e) => share(() => api.remoteAllowApprove(e.target.checked))}
        />
        Erlaubnis-Abfragen von Claude auf diesem Rechner aus der Ferne beantworten lassen
      </label>
      <p className="muted small">
        Gilt für alle gekoppelten Geräte. Ausgeschaltet muss jemand an diesem Rechner sitzen, wenn Claude z. B. einen
        Befehl ausführen möchte; Nachrichten und Auswahlfragen gehen trotzdem.
      </p>
    </>
  );
}
