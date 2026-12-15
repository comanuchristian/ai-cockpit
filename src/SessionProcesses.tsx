/**
 * Hintergrundprozesse von Sitzungen (Dev-Server mit Port, Browser wie Chrome per MCP) auf den
 * Kanban-Karten und in der Detailansicht einer Aufgabe. Erkennung im Kern: src-tauri/src/processes.rs.
 * Dazu der Cockpit-Browser: ein Fenster je Sitzung mit eigenem Profil (Kern: src-tauri/src/browser.rs).
 */
import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ask, message } from "@tauri-apps/plugin-dialog";
import { openUrl } from "@tauri-apps/plugin-opener";
import { api, SessionBrowser, SessionProcess } from "./api";
import { Icon } from "./Icons";

/** Wie oft nachgesehen wird (ps/lsof dauern zusammen etwa 0,1–0,4 s und laufen im Hintergrund). */
const POLL_MS = 5000;

export type ProcessMap = Record<string, SessionProcess[]>;

/** Prozesse je Sitzung, regelmäßig aktualisiert. `reload` nach dem Beenden eines Prozesses. */
export function useSessionProcesses(sessionIds: string[]): { procs: ProcessMap; reload: () => void } {
  const [procs, setProcs] = useState<ProcessMap>({});
  const key = [...sessionIds].sort().join(",");
  const reload = useCallback(() => {
    const ids = key ? key.split(",") : [];
    if (!ids.length) {
      setProcs({});
      return;
    }
    api.sessionProcesses(ids).then(setProcs).catch(() => {});
  }, [key]);
  useEffect(() => {
    reload();
    const t = setInterval(reload, POLL_MS);
    return () => clearInterval(t);
  }, [reload]);
  return { procs, reload };
}

export type BrowserMap = Record<string, SessionBrowser>;

/** Offene Cockpit-Browserfenster je Sitzung, aktualisiert über das Ereignis `browsers-changed`. */
export function useSessionBrowsers(): BrowserMap {
  const [browsers, setBrowsers] = useState<BrowserMap>({});
  useEffect(() => {
    const load = () => api.sessionBrowsers().then(setBrowsers).catch(() => {});
    load();
    const un = listen("browsers-changed", load);
    return () => {
      un.then((f) => f());
    };
  }, []);
  return browsers;
}

/** Öffnet eine Adresse im Cockpit-Browser der Sitzung (eigenes Fenster, eigenes Profil je Sitzung). */
export async function openInCockpit(sessionId: string, title: string, url: string) {
  try {
    await api.openSessionBrowser(sessionId, title, url);
  } catch (e) {
    await message(String(e), { title: "Hinweis", kind: "warning" });
  }
}

/** Kurzform einer Adresse für die Anzeige: „localhost:5173/admin“. */
export function shortUrl(url: string): string {
  return url.replace(/^https?:\/\//, "").replace(/\/$/, "");
}

function browserTooltip(b: SessionBrowser): string {
  return `Cockpit-Browser dieser Sitzung – klicken holt das Fenster nach vorn\n${b.pageTitle ? b.pageTitle + "\n" : ""}${b.url}`;
}

/** Kurzbeschreibung, z. B. „node vite :5173“. */
export function processLabel(p: SessionProcess): string {
  return p.name + (p.ports.length ? " " + p.ports.map((x) => ":" + x).join(" ") : "");
}

function tooltip(p: SessionProcess): string {
  return (
    (p.kind === "browser" ? "Browser" : "Server") +
    ` (PID ${p.pid})` +
    (p.ports.length ? `, Port ${p.ports.join(", ")}` : "") +
    `\n${p.command}`
  );
}

/**
 * Kompakte Anzeige auf der Karte. Server mit Port öffnen per Klick den Cockpit-Browser der Sitzung,
 * ein offenes Browserfenster erscheint als eigene Marke (Klick holt es nach vorn).
 */
export function ProcessChips({
  list,
  sessionId,
  title,
  browser,
}: {
  list: SessionProcess[] | undefined;
  sessionId?: string;
  title?: string;
  browser?: SessionBrowser;
}) {
  if (!list?.length && !browser) return null;
  return (
    <div className="proc-chips" onClick={(e) => e.stopPropagation()}>
      {browser && sessionId && (
        <button className="proc-chip cockpit" title={browserTooltip(browser)} onClick={() => openInCockpit(sessionId, title ?? "", browser.url)}>
          <Icon name="globe" /> {browser.pageTitle || shortUrl(browser.url)}
        </button>
      )}
      {list?.map((p) =>
        sessionId && p.kind === "server" && p.ports.length ? (
          <button
            key={p.pid}
            className={`proc-chip ${p.kind}`}
            title={`${tooltip(p)}\n\nKlick: http://localhost:${p.ports[0]} im Cockpit-Browser öffnen`}
            onClick={() => openInCockpit(sessionId, title ?? "", `http://localhost:${p.ports[0]}`)}
          >
            <Icon name="server" /> {processLabel(p)}
          </button>
        ) : (
          <span key={p.pid} className={`proc-chip ${p.kind}`} title={tooltip(p)}>
            <Icon name={p.kind === "browser" ? "globe" : "server"} /> {processLabel(p)}
          </span>
        )
      )}
    </div>
  );
}

/** Beendet einen Prozess nach Rückfrage. */
export async function stopProcess(sessionId: string, p: SessionProcess): Promise<boolean> {
  const ok = await ask(
    `„${processLabel(p)}“ beenden?\n\n${p.command}` +
      (p.kind === "browser" ? "\n\nDer Browser wird samt allen Fenstern geschlossen." : ""),
    { title: "Prozess beenden", kind: "warning", okLabel: "Beenden", cancelLabel: "Abbrechen" }
  );
  if (!ok) return false;
  try {
    await api.stopSessionProcess(sessionId, p.pid);
    return true;
  } catch (e) {
    await message(String(e), { title: "Hinweis", kind: "warning" });
    return false;
  }
}

/**
 * Ausführliche Liste in der Detailansicht: Ports öffnen den Cockpit-Browser der Sitzung (Pfeil daneben: Standardbrowser),
 * ✕ beendet. Ein offenes Browserfenster steht vorn, ✕ dort schließt es und löscht Cookies/Cache der Sitzung.
 */
export function ProcessBar({
  sessionId,
  title,
  list,
  browser,
  onChanged,
}: {
  sessionId: string;
  title: string;
  list: SessionProcess[] | undefined;
  browser?: SessionBrowser;
  onChanged: () => void;
}) {
  if (!list?.length && !browser) return null;
  return (
    <div className="proc-bar">
      <span className="muted small">Läuft nebenher:</span>
      {browser && (
        <span className="proc-item cockpit" title={browserTooltip(browser)}>
          <Icon name="globe" />
          <button className="link-button" onClick={() => openInCockpit(sessionId, title, browser.url)}>
            {browser.pageTitle ? `${browser.pageTitle} (${shortUrl(browser.url)})` : shortUrl(browser.url)}
          </button>
          <button
            className="proc-stop"
            title="Browser schließen und Cookies, Anmeldungen und Cache dieser Sitzung löschen"
            onClick={async () => {
              const ok = await ask("Browser dieser Sitzung schließen und seine Cookies, Anmeldungen und den Cache löschen?\n\nNur schließen: Fenster einfach zumachen – dann bleibt alles erhalten.", {
                title: "Browserdaten löschen",
                kind: "warning",
                okLabel: "Löschen",
                cancelLabel: "Abbrechen",
              });
              if (ok) await api.forgetSessionBrowser(sessionId).catch(() => {});
            }}
          >
            <Icon name="trash" />
          </button>
        </span>
      )}
      {list?.map((p) => (
        <span key={p.pid} className={`proc-item ${p.kind}`} title={tooltip(p)}>
          <Icon name={p.kind === "browser" ? "globe" : "server"} />
          <span>{p.name}</span>
          {p.ports.map((port) => (
            <span key={port} className="proc-port">
              <button
                className="link-button"
                title={`http://localhost:${port} im Cockpit-Browser öffnen (eigene Cookies und Cache je Sitzung)`}
                onClick={() => openInCockpit(sessionId, title, `http://localhost:${port}`)}
              >
                :{port}
              </button>
              <button
                className="proc-external"
                title={`http://localhost:${port} im Standardbrowser öffnen`}
                onClick={() => openUrl(`http://localhost:${port}`)}
              >
                <Icon name="window" />
              </button>
            </span>
          ))}
          <button
            className="proc-stop"
            title="Beenden"
            onClick={async () => {
              if (await stopProcess(sessionId, p)) setTimeout(onChanged, 600);
            }}
          >
            <Icon name="x" />
          </button>
        </span>
      ))}
    </div>
  );
}
