import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ask } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, fmtDate, nowSec, RemoteInfo, RemotePlan } from "./api";

/**
 * Abschnitt „Smartphone“ im Einstellungsdialog: Relay (Standard oder eigener), Tarif,
 * Koppeln per QR-Code, gekoppelte Geräte. Die Technik steckt im Kern (`remote.rs`).
 */
export function RemoteSettings() {
  const [info, setInfo] = useState<RemoteInfo | null>(null);
  const [own, setOwn] = useState(false);
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [, setTick] = useState(0);

  useEffect(() => {
    const apply = (i: RemoteInfo) => {
      setInfo(i);
      setUrl((u) => u || i.relayUrl);
      setOwn((o) => o || !!i.relayUrl);
    };
    const refresh = () => api.remoteState().then(apply);
    refresh();
    // Tarif frisch holen (z. B. nach dem Kauf im Browser beim Zurückkommen)
    const plan = () => api.remoteRefreshPlan().then(apply).catch(() => {});
    plan();
    window.addEventListener("focus", plan);
    const un = listen("remote-changed", refresh);
    // Restlaufzeit des QR-Codes aktualisieren
    const t = setInterval(() => setTick((n) => n + 1), 5000);
    return () => {
      un.then((f) => f());
      window.removeEventListener("focus", plan);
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

  const wanted = own ? url.trim() : "";
  const saveUrl = () => wanted !== info.relayUrl && run(() => api.remoteConfigure(info.enabled, wanted));
  const pairing = info.pairUrl && info.pairExpires && info.pairExpires > nowSec();
  const minutes = pairing ? Math.max(1, Math.ceil((info.pairExpires! - nowSec()) / 60)) : 0;
  const relayHost = (info.relayUrl || info.defaultRelay).replace(/^https?:\/\//, "");

  const remove = async (id: string, name: string) => {
    const ok = await ask(`„${name}“ entfernen? Aufträge von diesem Gerät werden danach nicht mehr angenommen.`, {
      title: "Gerät entfernen",
      kind: "warning",
      okLabel: "Entfernen",
      cancelLabel: "Abbrechen",
    });
    if (ok) run(() => api.remoteRemoveDevice(id));
  };

  const portal = async () => {
    setError(null);
    try {
      await openUrl(await api.remotePortalUrl());
    } catch (e) {
      setError(String(e));
    }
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
          onChange={(e) => run(() => api.remoteConfigure(e.target.checked, wanted))}
        />
        Aufträge vom Smartphone annehmen
      </label>

      <div className="remote-relay">
        <label className="check">
          <input
            type="radio"
            checked={!own}
            onChange={() => {
              setOwn(false);
              if (info.relayUrl) run(() => api.remoteConfigure(info.enabled, ""));
            }}
          />
          AI-Cockpit Relay <span className="muted small">({info.defaultRelay.replace(/^https:\/\//, "")})</span>
        </label>
        <label className="check">
          <input type="radio" checked={own} onChange={() => setOwn(true)} />
          Eigener Relay-Server
        </label>
        {own && (
          <input
            className="big-input"
            placeholder="https://relay.example.com"
            value={url}
            onChange={(e) => setUrl(e.target.value)}
            onBlur={saveUrl}
            onKeyDown={(e) => e.key === "Enter" && saveUrl()}
          />
        )}
      </div>

      {info.plan?.plans && <PlanBox plan={info.plan} onPortal={portal} />}

      <div className="actions" style={{ alignItems: "center" }}>
        {pairing ? (
          <button onClick={() => run(api.remoteCancelPair)}>Abbrechen</button>
        ) : (
          <button
            onClick={() =>
              run(async () => {
                if (wanted !== info.relayUrl) await api.remoteConfigure(info.enabled, wanted);
                return api.remotePair();
              })
            }
            disabled={own && !url.trim()}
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
              Mit der Kamera des Smartphones scannen: Ist die App „AI-Cockpit“ installiert, öffnet sie sich, sonst
              die Web-App. Dort auf „Koppeln“ tippen. Der Code gilt noch {minutes} min und nur einmal.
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
                  {d.push ? " · Mitteilungen an" : ""}
                </span>
              </span>
              <button onClick={() => remove(d.id, d.name)}>Entfernen</button>
            </div>
          ))}
        </div>
      )}
      {info.enabled && (
        <p className="muted small">
          {info.lastError
            ? `Relay: ${info.lastError}`
            : info.lastContact
              ? `Verbunden mit ${relayHost} (zuletzt ${fmtDate(info.lastContact)}).`
              : info.devices.length || pairing
                ? `Verbinde mit ${relayHost} …`
                : "Noch kein Gerät gekoppelt."}
        </p>
      )}
    </>
  );
}

/** Tarif beim AI-Cockpit Relay: kostenlos (1 Gerät, ohne Mitteilungen) oder Pro. */
function PlanBox({ plan, onPortal }: { plan: RemotePlan; onPortal: () => void }) {
  const date = (iso: string | null) => (iso ? new Date(iso).toLocaleDateString("de-DE") : "");
  return (
    <div className="remote-plan">
      {plan.pro ? (
        <>
          <span style={{ flex: 1 }}>
            <strong>Pro</strong>
            <span className="muted small">
              {" "}
              · bis {plan.devices ?? "beliebig viele"} Geräte · Mitteilungen aufs Handy
              {plan.cancelAt ? ` · endet am ${date(plan.cancelAt)}` : plan.until ? ` · verlängert sich am ${date(plan.until)}` : ""}
            </span>
          </span>
          {plan.portal && <button onClick={onPortal}>Abo verwalten</button>}
        </>
      ) : (
        <>
          <span style={{ flex: 1 }}>
            <strong>Kostenlos</strong>
            <span className="muted small">
              {" "}
              · {plan.devices ?? 1} Gerät, ohne Mitteilungen. Pro: bis zu 5 Geräte und verschlüsselte Mitteilungen bei
              Rückfrage oder wenn Claude fertig ist.
            </span>
          </span>
          {plan.checkout?.startsWith("https://") && (
            <button className="primary" onClick={() => openUrl(plan.checkout!)}>
              Pro freischalten
            </button>
          )}
          {plan.portal && <button onClick={onPortal}>Abo verwalten</button>}
        </>
      )}
    </div>
  );
}
