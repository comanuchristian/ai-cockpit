import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ask } from "@tauri-apps/plugin-dialog";
import { api, fmtDate, nowSec, RemoteInfo } from "./api";

/**
 * Abschnitt „Smartphone“ im Einstellungsdialog: Relay-Adresse, Koppeln per QR-Code,
 * gekoppelte Geräte. Die Technik steckt im Kern (`remote.rs`).
 */
export function RemoteSettings() {
  const [info, setInfo] = useState<RemoteInfo | null>(null);
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [, setTick] = useState(0);

  useEffect(() => {
    const refresh = () =>
      api.remoteState().then((i) => {
        setInfo(i);
        setUrl((u) => u || i.relayUrl);
      });
    refresh();
    const un = listen("remote-changed", refresh);
    // Restlaufzeit des QR-Codes aktualisieren
    const t = setInterval(() => setTick((n) => n + 1), 5000);
    return () => {
      un.then((f) => f());
      clearInterval(t);
    };
  }, []);

  if (!info) return null;

  const run = async (f: () => Promise<RemoteInfo>) => {
    setError(null);
    try {
      setInfo(await f());
    } catch (e) {
      setError(String(e));
    }
  };

  const saveUrl = () => url.trim() !== info.relayUrl && run(() => api.remoteConfigure(info.enabled, url));
  const pairing = info.pairUrl && info.pairExpires && info.pairExpires > nowSec();
  const minutes = pairing ? Math.max(1, Math.ceil((info.pairExpires! - nowSec()) / 60)) : 0;

  const remove = async (id: string, name: string) => {
    const ok = await ask(`„${name}“ entfernen? Aufträge von diesem Gerät werden danach nicht mehr angenommen.`, {
      title: "Gerät entfernen",
      kind: "warning",
      okLabel: "Entfernen",
      cancelLabel: "Abbrechen",
    });
    if (ok) run(() => api.remoteRemoveDevice(id));
  };

  return (
    <>
      <h3>Smartphone</h3>
      <p className="muted small">
        Vom Handy aus Aufgaben anlegen, Sitzungen starten und Claude antworten. Die Aufträge laufen über einen
        Relay-Server und sind Ende-zu-Ende verschlüsselt: Nur dieses Cockpit kann sie öffnen.
      </p>
      <label className="check">
        <input
          type="checkbox"
          checked={info.enabled}
          onChange={(e) => run(() => api.remoteConfigure(e.target.checked, url))}
        />
        Aufträge vom Smartphone annehmen
      </label>
      <div className="actions" style={{ alignItems: "center" }}>
        <input
          className="big-input"
          style={{ flex: 1 }}
          placeholder="Relay-Adresse, z. B. https://relay.example.com"
          value={url}
          onChange={(e) => setUrl(e.target.value)}
          onBlur={saveUrl}
          onKeyDown={(e) => e.key === "Enter" && saveUrl()}
        />
        {pairing ? (
          <button onClick={() => run(api.remoteCancelPair)}>Abbrechen</button>
        ) : (
          <button
            onClick={() =>
              run(async () => {
                if (url.trim() !== info.relayUrl) await api.remoteConfigure(info.enabled, url);
                return api.remotePair();
              })
            }
            disabled={!url.trim()}
          >
            Smartphone koppeln
          </button>
        )}
      </div>
      {error && <p className="small" style={{ color: "var(--red)" }}>{error}</p>}

      {pairing && (
        <div className="remote-pair">
          <div className="remote-qr" dangerouslySetInnerHTML={{ __html: info.pairSvg ?? "" }} />
          <div className="small">
            <p>
              Mit der Kamera des Smartphones scannen und auf der Seite „Koppeln“ tippen. Der Code gilt noch{" "}
              {minutes} min und nur einmal.
            </p>
            <p className="muted">
              Er enthält den Schlüssel dieses Cockpits und einen Einmal-Code, nur im Teil nach „#“ – der geht nie an
              den Server. Nicht weitergeben.
            </p>
            <button onClick={() => navigator.clipboard.writeText(info.pairUrl!)}>Link kopieren</button>
          </div>
        </div>
      )}

      {info.devices.length > 0 && (
        <div className="remote-devices">
          {info.devices.map((d) => (
            <div key={d.id} className="remote-device">
              <span style={{ flex: 1 }}>
                {d.name}
                <span className="muted small">
                  {" "}
                  · gekoppelt {fmtDate(d.addedAt)}
                  {d.lastSeen > d.addedAt ? ` · zuletzt ${fmtDate(d.lastSeen)}` : ""}
                </span>
              </span>
              <button onClick={() => remove(d.id, d.name)}>Entfernen</button>
            </div>
          ))}
        </div>
      )}
      {info.enabled && info.relayUrl && (
        <p className="muted small">
          {info.lastError
            ? `Relay: ${info.lastError}`
            : info.lastContact
              ? `Verbunden mit dem Relay (zuletzt ${fmtDate(info.lastContact)}).`
              : info.devices.length || pairing
                ? "Verbinde mit dem Relay …"
                : "Noch kein Gerät gekoppelt."}
        </p>
      )}
    </>
  );
}
