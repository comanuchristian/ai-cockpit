import { useState } from "react";
import { ArchiveEntry, daysFromNow, fmtDate, nodePath, nowSec, TreeNode, DAY } from "./api";
import { effectiveColor } from "./colors";
import { Icon } from "./Icons";

interface Props {
  entries: ArchiveEntry[];
  nodes: TreeNode[];
  showProject: boolean;
  onRestore: (e: ArchiveEntry) => void;
  onEdit: (e: ArchiveEntry) => void;
  onDismiss: (e: ArchiveEntry, remindAt: number | null) => void;
  onDelete: (e: ArchiveEntry) => void;
  onCheckNow: (e: ArchiveEntry) => void;
  /** Nur fällige („meldet sich“) oder nur das übrige Archiv anzeigen */
  only: "due" | "rest";
}

function ago(ts: number): string {
  const d = Math.floor((nowSec() - ts) / DAY);
  return d <= 0 ? "heute" : d === 1 ? "gestern" : `vor ${d} Tagen`;
}

/** Ein archivierter Eintrag mit Wiedervorlage-Infos und Aktionen. */
function Entry({ e, p }: { e: ArchiveEntry; p: Props }) {
  const color = effectiveColor(p.nodes, e.projectId);
  return (
    <div
      className={"archive-entry" + (e.due ? " due" : "") + (color ? " colored" : "")}
      style={color ? ({ "--pc": color } as React.CSSProperties) : undefined}
    >
      <div className="session-main">
        <div className="session-title">
          <Icon name={e.due ? "alarm" : "archive"} />
          {e.title}
        </div>
        <div className="session-sub">
          {p.showProject && <>{nodePath(p.nodes, e.projectId) || "(Projekt gelöscht)"} · </>}
          archiviert {ago(e.archivedAt)}
          {e.remindAt && !e.due && <> · Wiedervorlage {fmtDate(e.remindAt)}</>}
          {e.checkPrompt && <> · prüft {e.checkEveryHours === 24 ? "täglich" : `alle ${e.checkEveryHours} Std.`}</>}
        </div>
        {e.due && e.dueReason && <div className="due-reason">{e.dueReason}</div>}
        {e.note && <div className="archive-note">{e.note}</div>}
        {e.checking ? (
          <div className="session-sub with-icon"><Icon name="search" /> prüft gerade …</div>
        ) : (
          e.lastCheckAt &&
          e.lastCheckResult &&
          !e.due && (
            <div className="session-sub" title={e.checkPrompt ?? ""}>
              <Icon name="search" /> {fmtDate(e.lastCheckAt)}: {e.lastCheckResult}
            </div>
          )
        )}
        <div className="archive-actions">
          <button className="primary" onClick={() => p.onRestore(e)}>
            <Icon name="play" /> Fortsetzen
          </button>
          {e.due && (
            <>
              <button onClick={() => p.onDismiss(e, daysFromNow(3))}>In 3 Tagen wieder</button>
              <button onClick={() => p.onDismiss(e, null)}>Gesehen</button>
            </>
          )}
          <button onClick={() => p.onEdit(e)}><Icon name="pencil" /> Wiedervorlage</button>
          {e.checkPrompt && !e.checking && <button onClick={() => p.onCheckNow(e)}><Icon name="search" /> Jetzt prüfen</button>}
          <button className="danger" title="Endgültig löschen" onClick={() => p.onDelete(e)}>
            <Icon name="x" />
          </button>
        </div>
      </div>
    </div>
  );
}

/**
 * Fällige Wiedervorlagen (immer sichtbar) und das einklappbare Archiv.
 */
export function ArchivePanel(p: Props) {
  const [open, setOpen] = useState(false);
  const due = p.only === "due" ? p.entries.filter((e) => e.due) : [];
  const rest = p.entries
    .filter((e) => !e.due && p.only === "rest")
    .sort((a, b) => (a.remindAt ?? Infinity) - (b.remindAt ?? Infinity) || b.archivedAt - a.archivedAt);
  if (p.entries.length === 0) return null;
  return (
    <>
      {due.length > 0 && (
        <>
          <h3 className="with-icon"><Icon name="alarm" /> Meldet sich ({due.length})</h3>
          {due.map((e) => (
            <Entry key={e.id} e={e} p={p} />
          ))}
        </>
      )}
      {rest.length > 0 && (
        <>
          <h3 className="clickable with-icon" onClick={() => setOpen(!open)}>
            <Icon name={open ? "chevronDown" : "chevronRight"} /> Archiv ({rest.length})
          </h3>
          {open && rest.map((e) => <Entry key={e.id} e={e} p={p} />)}
        </>
      )}
    </>
  );
}
