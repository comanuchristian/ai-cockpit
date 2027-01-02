import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { ask } from "@tauri-apps/plugin-dialog";
import { ago, api, BuildDir, shortPath } from "./api";
import { updateSettings } from "./theme";

function size(bytes: number): string {
  const gb = bytes / 1e9;
  return gb >= 1
    ? `${gb.toLocaleString("de-DE", { maximumFractionDigits: 1 })} GB`
    : `${Math.round(bytes / 1e6).toLocaleString("de-DE")} MB`;
}

const sum = (list: BuildDir[]) => list.reduce((n, d) => n + d.size, 0);

/**
 * Abschnitt „Speicherplatz“ im Einstellungsdialog: automatisches Aufräumen der Arbeitskopien an/aus und
 * Build-Ordner aller Projekte suchen und löschen (Kern: `cleanup.rs`).
 */
export function CleanupSettings({ enabled }: { enabled: boolean }) {
  const [last, setLast] = useState<{ at: number; freed: number; total: number } | null>(null);
  const [dirs, setDirs] = useState<BuildDir[] | null>(null);
  const [chosen, setChosen] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<"scan" | "delete" | null>(null);
  const [message, setMessage] = useState("");

  useEffect(() => {
    const load = () => api.cleanupLast().then(setLast).catch(() => {});
    load();
    const un = listen("cleanup-changed", load);
    return () => {
      un.then((f) => f());
    };
  }, []);

  const load = async () => {
    const list = await api.cleanupScan();
    setDirs(list);
    // Vorausgewählt nur Arbeitskopien; die Hauptordner nutzt man eher selbst
    setChosen(new Set(list.filter((d) => d.worktree && !d.busy).map((d) => d.path)));
  };

  const scan = async () => {
    setBusy("scan");
    setMessage("");
    try {
      await load();
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(null);
    }
  };

  const selected = (dirs ?? []).filter((d) => chosen.has(d.path));

  const remove = async () => {
    const ok = await ask(
      `${selected.length} Build-Ordner löschen (${size(sum(selected))})?\n\nDein Code bleibt unberührt. Der nächste Build ` +
        "dauert einmal länger. Auch fertig gebaute Programme in diesen Ordnern verschwinden.",
      { title: "Speicherplatz", kind: "warning", okLabel: "Löschen", cancelLabel: "Abbrechen" },
    );
    if (!ok) return;
    setBusy("delete");
    setMessage("");
    try {
      const r = await api.cleanupDelete(selected.map((d) => d.path));
      setMessage([`${size(r.freed)} freigegeben.`, ...r.errors.map((e) => `Nicht gelöscht – ${shortPath(e)}`)].join("\n"));
      await load();
    } catch (e) {
      setMessage(String(e));
    } finally {
      setBusy(null);
    }
  };

  const toggle = (path: string) =>
    setChosen((c) => {
      const n = new Set(c);
      if (!n.delete(path)) n.add(path);
      return n;
    });

  return (
    <>
      <h3>Speicherplatz</h3>
      <label className="check">
        <input type="checkbox" checked={enabled} onChange={(e) => updateSettings({ autoCleanup: e.target.checked })} />
        Build-Ordner nicht mehr gebrauchter Aufgaben automatisch löschen
      </label>
      <p className="muted small">
        Build-Ordner sind Zwischenergebnisse beim Programmieren (z. B. „target“), oft mehrere GB je Aufgabe. Gelöscht wird
        nur in den Arbeitskopien der Aufgaben: eine Stunde nach „Erledigt“, sonst nach einem Tag ohne Aktivität. Der Code
        bleibt, der nächste Build dauert nur länger.
        {last && last.at > 0 && ` Zuletzt ${ago(last.at)}: ${size(last.freed)} freigegeben, insgesamt ${size(last.total)}.`}
      </p>
      <div className="actions" style={{ alignItems: "center" }}>
        <span className="muted small" style={{ flex: 1 }}>
          {dirs
            ? dirs.length
              ? `${dirs.length} Build-Ordner, zusammen ${size(sum(dirs))}`
              : "Keine größeren Build-Ordner gefunden."
            : "Build-Ordner in allen Projektordnern, auch außerhalb der Aufgaben."}
        </span>
        <button onClick={scan} disabled={!!busy}>
          {busy === "scan" ? "Sucht …" : dirs ? "Neu suchen" : "Build-Ordner suchen"}
        </button>
        {!!dirs?.length && (
          <button onClick={remove} disabled={!!busy || !selected.length}>
            {busy === "delete" ? "Löscht …" : `Auswahl löschen (${size(sum(selected))})`}
          </button>
        )}
      </div>
      {message && <p className="small cleanup-message">{message}</p>}
      {!!dirs?.length && (
        <div className="cleanup-list">
          {dirs.map((d) => (
            <label key={d.path} className="check" title={d.path}>
              <input
                type="checkbox"
                checked={chosen.has(d.path)}
                disabled={!!d.busy || !!busy}
                onChange={() => toggle(d.path)}
              />
              <span className="cleanup-path">{shortPath(d.path)}</span>
              <span className="muted small">
                {d.kind} · {d.busy ?? ago(d.lastUsed)}
              </span>
              <b>{size(d.size)}</b>
            </label>
          ))}
        </div>
      )}
    </>
  );
}
