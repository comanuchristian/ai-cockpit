import { ReactNode, useState } from "react";
import { UsagePanel } from "./UsagePanel";
import { TreeNode, SessionInfo, isDescendant } from "./api";
import { shortcut } from "./platform";
import { Icon } from "./Icons";
import { effectiveColor } from "./colors";
import { ColorPopover } from "./ColorPicker";

interface Props {
  nodes: TreeNode[];
  sessions: SessionInfo[];
  selectedId: string | null;
  onSelect: (id: string | null) => void;
  onAdd: (kind: "group" | "project", parentId: string | null) => void;
  onRename: (id: string, name: string) => void;
  onColor: (id: string, color: string | null) => void;
  onMove: (id: string, parentId: string | null) => void;
  onDelete: (id: string) => void;
  onSettings: () => void;
  /** Hinweis auf ein Update (null = keins) */
  updateLabel: ReactNode | null;
  onUpdate: () => void;
}

/**
 * Kleine Anzeigen hinter einem Eintrag: Rückfragen (orange), arbeitet (blau, pulsiert),
 * fertig (grün). Steht nichts davon an, nichts anzeigen.
 */
function StatusBadges({ count }: { count: (st: SessionInfo["status"]) => number }) {
  const q = count("needs_input");
  const w = count("working") + count("starting");
  const d = count("waiting");
  return (
    <>
      {q > 0 && <span className="badge attention" title={`${q} Rückfrage(n)`}>?{q}</span>}
      {w > 0 && <span className="badge working" title={`${w} arbeitet`}>{w}</span>}
      {d > 0 && <span className="badge done" title={`${d} fertig, wartet auf dich`}>{d}</span>}
    </>
  );
}

/** Projektbaum: Gruppen funktionieren wie Ordner, Projekte liegen darin. */
export function Sidebar(p: Props) {
  const [collapsed, setCollapsed] = useState<Record<string, boolean>>({});
  const [editing, setEditing] = useState<string | null>(null);
  const [dragOver, setDragOver] = useState<string | null>(null);
  const [colorMenu, setColorMenu] = useState<{ id: string; x: number; y: number } | null>(null);

  const children = (parentId: string | null) =>
    p.nodes
      .filter((n) => n.parentId === parentId)
      .sort((a, b) =>
        a.kind !== b.kind ? (a.kind === "group" ? -1 : 1) : a.name.localeCompare(b.name, "de")
      );

  // Sitzungen je Status, inkl. Unterordnern. Terminals melden keinen Status und zählen nicht.
  const count = (id: string, st: SessionInfo["status"]): number =>
    p.sessions.filter((s) => s.projectId === id && s.status === st && s.agent !== "shell").length +
    children(id).reduce((sum, c) => sum + count(c.id, st), 0);

  /**
   * Ziel eines Ablegens: Ordner → hinein; Projekt → in denselben Ordner wie das Projekt
   * (liegt es oben, also auf die oberste Ebene); freie Fläche oder „Übersicht“ → oberste Ebene.
   */
  const dropTarget = (n: TreeNode | null): string | null =>
    n === null ? null : n.kind === "group" ? n.id : n.parentId;

  const dragKey = (target: string | null) => target ?? "__root";

  const over = (target: string | null, e: React.DragEvent) => {
    // preventDefault erlaubt das Ablegen; stopPropagation verhindert, dass der Baum darunter
    // (oberste Ebene) das Ereignis zusätzlich bekommt.
    e.preventDefault();
    e.stopPropagation();
    e.dataTransfer.dropEffect = "move";
    if (dragOver !== dragKey(target)) setDragOver(dragKey(target));
  };

  const drop = (target: string | null, e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setDragOver(null);
    const id = e.dataTransfer.getData("text/plain");
    if (!id || id === target) return;
    const node = p.nodes.find((n) => n.id === id);
    if (!node || node.parentId === target) return; // liegt schon dort
    if (target && isDescendant(p.nodes, target, id)) return; // Ordner nicht in sich selbst
    p.onMove(id, target);
  };

  const renderNode = (n: TreeNode, depth: number) => {
    const isGroup = n.kind === "group";
    const open = !collapsed[n.id];
    const color = effectiveColor(p.nodes, n.id);
    return (
      <div key={n.id}>
        <div
          className={
            "tree-row" +
            (p.selectedId === n.id ? " selected" : "") +
            (isGroup && dragOver === n.id ? " drop-target" : "")
          }
          style={{ paddingLeft: 8 + depth * 14 }}
          draggable={editing !== n.id}
          onDragStart={(e) => {
            e.dataTransfer.setData("text/plain", n.id);
            e.dataTransfer.effectAllowed = "move";
          }}
          onDragEnd={() => setDragOver(null)}
          onDragOver={(e) => over(dropTarget(n), e)}
          onDrop={(e) => drop(dropTarget(n), e)}
          onClick={() => p.onSelect(n.id)}
          onDoubleClick={() => setEditing(n.id)}
          onContextMenu={(e) => {
            e.preventDefault();
            setColorMenu({ id: n.id, x: e.clientX, y: e.clientY });
          }}
        >
          <span
            className="twisty"
            onClick={(e) => {
              e.stopPropagation();
              if (isGroup) setCollapsed({ ...collapsed, [n.id]: open });
            }}
          >
            {isGroup && <Icon name={open ? "chevronDown" : "chevronRight"} size={12} />}
          </span>
          <span className="icon" style={color ? { color } : undefined}>
            <Icon name={isGroup ? "folder" : "project"} />
          </span>
          {editing === n.id ? (
            <input
              autoFocus
              defaultValue={n.name}
              onClick={(e) => e.stopPropagation()}
              onBlur={(e) => {
                p.onRename(n.id, e.target.value.trim() || n.name);
                setEditing(null);
              }}
              onKeyDown={(e) => {
                if (e.key === "Enter") (e.target as HTMLInputElement).blur();
                if (e.key === "Escape") setEditing(null);
              }}
            />
          ) : (
            <span className="name">{n.name}</span>
          )}
          <StatusBadges count={(st) => count(n.id, st)} />
        </div>
        {isGroup && open && children(n.id).map((c) => renderNode(c, depth + 1))}
      </div>
    );
  };

  const selected = p.nodes.find((n) => n.id === p.selectedId);
  const menuNode = colorMenu && p.nodes.find((n) => n.id === colorMenu.id);
  const parentForNew = selected ? (selected.kind === "group" ? selected.id : selected.parentId) : null;

  return (
    <aside className="sidebar">
      {colorMenu && menuNode && (
        <ColorPopover
          x={colorMenu.x}
          y={colorMenu.y}
          title={menuNode.name}
          value={menuNode.color}
          inherited={effectiveColor(p.nodes, menuNode.parentId)}
          onChange={(c) => p.onColor(menuNode.id, c)}
          onClose={() => setColorMenu(null)}
        />
      )}
      <div
        className={
          "tree-row overview-row" +
          (p.selectedId === null ? " selected" : "") +
          (dragOver === "__root" ? " drop-target" : "")
        }
        onClick={() => p.onSelect(null)}
        title="Hierher ziehen = auf die oberste Ebene verschieben"
        onDragOver={(e) => over(null, e)}
        onDragLeave={() => setDragOver(null)}
        onDrop={(e) => drop(null, e)}
      >
        <span className="icon"><Icon name="dashboard" /></span>
        <span className="name">Übersicht</span>
        <StatusBadges
          count={(st) => p.sessions.filter((s) => s.status === st && s.agent !== "shell").length}
        />
      </div>
      <div
        className={"tree" + (dragOver === "__root" ? " drop-target" : "")}
        onDragOver={(e) => over(null, e)}
        onDragLeave={(e) => {
          // Nur zurücksetzen, wenn der Zeiger den Baum wirklich verlässt (nicht beim Wechsel auf eine Zeile)
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragOver(null);
        }}
        onDrop={(e) => drop(null, e)}
      >
        {children(null).map((n) => renderNode(n, 0))}
      </div>
      <UsagePanel />
      {p.updateLabel && (
        <button className="update-banner" onClick={p.onUpdate}>
          {p.updateLabel}
        </button>
      )}
      <div className="sidebar-actions">
        <button onClick={() => p.onAdd("group", parentForNew)}><Icon name="plus" /> Ordner</button>
        <button onClick={() => p.onAdd("project", parentForNew)}><Icon name="plus" /> Projekt</button>
        {selected && (
          <button className="danger" onClick={() => p.onDelete(selected.id)} title="Löschen">
            <Icon name="trash" />
          </button>
        )}
        <button className="icon-btn" onClick={p.onSettings} title={`Einstellungen (${shortcut(",")})`}>
          <Icon name="settings" />
        </button>
      </div>
      <div className="hint">Doppelklick = umbenennen · Rechtsklick = Farbe · Ziehen = verschieben (auf „Übersicht“ = oberste Ebene)</div>
    </aside>
  );
}
