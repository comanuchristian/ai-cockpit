import { ReactNode, useEffect, useRef, useState } from "react";
import { UsagePanel } from "./UsagePanel";
import { api, TreeNode, SessionInfo, Peer, ProjectDrive, isDescendant } from "./api";
import { peerOnline } from "./peers";
import { useSettings } from "./theme";
import { shortcut } from "./platform";
import { Icon } from "./Icons";
import { effectiveColor } from "./colors";
import { ColorPopover } from "./ColorPicker";
import { ProjectIcon } from "./ProjectIcon";

interface Props {
  nodes: TreeNode[];
  sessions: SessionInfo[];
  /** Projekte mit Ordnern auf externen Laufwerken (Id → Stand) */
  drives: Record<string, ProjectDrive>;
  selectedId: string | null;
  /** `showSession = false`: nur auswählen, ohne die angezeigte Sitzung zu wechseln (Rechtsklick-Menü). */
  onSelect: (id: string | null, showSession?: boolean) => void;
  /** Neuer Ordner/neues Projekt; bei einem Ordner kommt dessen Id zurück (zum direkten Umbenennen). */
  onAdd: (kind: "group" | "project", parentId: string | null) => string | void;
  onRename: (id: string, name: string) => void;
  onColor: (id: string, color: string | null) => void;
  /** Logo eines Projekts selbst wählen (`choose` = Dateiauswahl) bzw. wieder automatisch suchen (`false`) */
  onLogo: (id: string, choose: boolean) => void;
  onMove: (id: string, parentId: string | null) => void;
  onDelete: (id: string) => void;
  onSettings: () => void;
  /** Gekoppelte andere Rechner (peers.ts) und der gerade angezeigte */
  peers: Peer[];
  peerId: string | null;
  onPeer: (id: string) => void;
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
  /** Id des gerade gezogenen Eintrags (für Ablagezone und Zielprüfung) */
  const [dragging, setDragging] = useState<string | null>(null);
  /** Rechtsklick-Menü: Eintrag und Position */
  const [menu, setMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  /** Farbauswahl (aus dem Rechtsklick-Menü „Farbe …“) */
  const [colorMenu, setColorMenu] = useState<{ id: string; x: number; y: number } | null>(null);
  /** Ausgeblendete Projekte (Laufwerk getrennt) vorübergehend doch zeigen */
  const [showOffline, setShowOffline] = useState(false);
  const { hideOffline } = useSettings();
  // Klick auf den Namen eines schon ausgewählten Eintrags startet verzögert das Umbenennen
  // (wie im Finder); ein Doppelklick in dieser Zeit bricht den Zeitgeber ab.
  const renameTimer = useRef<number | null>(null);
  // Zugeklappten Ordner aufklappen, wenn man beim Ziehen kurz darüber verweilt.
  const expandTimer = useRef<{ id: string; t: number } | null>(null);

  const cancelRenameTimer = () => {
    if (renameTimer.current !== null) window.clearTimeout(renameTimer.current);
    renameTimer.current = null;
  };
  const cancelExpandTimer = () => {
    if (expandTimer.current) window.clearTimeout(expandTimer.current.t);
    expandTimer.current = null;
  };
  useEffect(() => () => { cancelRenameTimer(); cancelExpandTimer(); }, []);

  // Menü schließen bei Klick daneben, Escape oder Scrollen.
  useEffect(() => {
    if (!menu) return;
    const close = () => setMenu(null);
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && close();
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", onKey);
    window.addEventListener("blur", close);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("blur", close);
    };
  }, [menu]);

  const children = (parentId: string | null) =>
    p.nodes
      .filter((n) => n.parentId === parentId)
      .sort((a, b) =>
        a.kind !== b.kind ? (a.kind === "group" ? -1 : 1) : a.name.localeCompare(b.name, "de")
      );

  // Projekte auf getrennten Laufwerken ausblenden (das ausgewählte bleibt sichtbar), ebenso
  // Ordner, in denen nur noch solche Projekte liegen. Leere Ordner bleiben stehen.
  const offline = (id: string) => !!p.drives[id]?.offline;
  const hiding = hideOffline && !showOffline;
  const hidden = (n: TreeNode): boolean => {
    if (!hiding || n.id === p.selectedId) return false;
    if (n.kind === "project") return offline(n.id);
    const kids = children(n.id);
    return kids.length > 0 && kids.every(hidden);
  };
  const hiddenCount = hideOffline
    ? p.nodes.filter((n) => n.kind === "project" && offline(n.id) && n.id !== p.selectedId).length
    : 0;

  // Sitzungen je Status, inkl. Unterordnern. Terminals melden keinen Status und zählen nicht.
  const count = (id: string, st: SessionInfo["status"]): number =>
    p.sessions.filter((s) => s.projectId === id && s.status === st && s.agent !== "shell").length +
    children(id).reduce((sum, c) => sum + count(c.id, st), 0);

  /** Darf `id` in den Ordner `target` (null = oberste Ebene)? Nicht in sich selbst oder eigene Unterordner. */
  const canMoveTo = (id: string, target: string | null) => {
    const node = p.nodes.find((n) => n.id === id);
    if (!node || id === target || node.parentId === target) return false;
    return !(target && isDescendant(p.nodes, target, id));
  };

  const move = (id: string, target: string | null) => {
    if (!canMoveTo(id, target)) return;
    p.onMove(id, target);
    // Zielordner aufklappen, damit man den verschobenen Eintrag sieht.
    if (target) setCollapsed((c) => ({ ...c, [target]: false }));
  };

  const endDrag = () => {
    setDragging(null);
    setDragOver(null);
    cancelExpandTimer();
  };

  const drop = (targetGroupId: string | null, e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const id = e.dataTransfer.getData("text/plain") || dragging;
    endDrag();
    if (id) move(id, targetGroupId);
  };

  /** Liste aller Ordner mit Tiefe (für „Verschieben nach“), in Baumreihenfolge. */
  const folderList = (parentId: string | null = null, depth = 0): { node: TreeNode; depth: number }[] =>
    children(parentId)
      .filter((n) => n.kind === "group")
      .flatMap((n) => [{ node: n, depth }, ...folderList(n.id, depth + 1)]);

  const renderNode = (n: TreeNode, depth: number) => {
    const isGroup = n.kind === "group";
    const open = !collapsed[n.id];
    const color = effectiveColor(p.nodes, n.id);
    const drive = isGroup ? undefined : p.drives[n.id];
    return (
      <div key={n.id}>
        <div
          className={
            "tree-row" +
            (!p.peerId && p.selectedId === n.id ? " selected" : "") +
            (dragOver === n.id ? " drop-target" : "") +
            (dragging === n.id ? " dragging" : "") +
            (drive?.offline ? " offline" : "")
          }
          style={{ paddingLeft: 8 + depth * 14 }}
          draggable={editing !== n.id}
          onDragStart={(e) => {
            cancelRenameTimer();
            e.dataTransfer.setData("text/plain", n.id);
            e.dataTransfer.effectAllowed = "move";
            // DOM erst nach dem Start ändern (Ablagezone einblenden), sonst bricht WebKit das Ziehen ab.
            window.setTimeout(() => setDragging(n.id), 0);
          }}
          onDragEnd={endDrag}
          onDragOver={(e) => {
            // Ordner nehmen den Eintrag auf; auf einem Projekt landet er in dessen Ordner.
            const target = isGroup ? n.id : n.parentId;
            e.stopPropagation();
            if (dragging && !canMoveTo(dragging, target)) {
              setDragOver(null);
              return;
            }
            e.preventDefault();
            e.dataTransfer.dropEffect = "move";
            setDragOver(target ?? "__root");
            if (isGroup && !open && expandTimer.current?.id !== n.id) {
              cancelExpandTimer();
              expandTimer.current = {
                id: n.id,
                t: window.setTimeout(() => setCollapsed((c) => ({ ...c, [n.id]: false })), 600),
              };
            }
          }}
          onDragLeave={() => {
            if (expandTimer.current?.id === n.id) cancelExpandTimer();
          }}
          onDrop={(e) => drop(isGroup ? n.id : n.parentId, e)}
          onClick={(e) => {
            const wasSelected = !p.peerId && p.selectedId === n.id;
            p.onSelect(n.id);
            // Zweiter Klick auf den Namen = umbenennen (nicht auf Pfeil/Symbol/Anzeigen).
            if (wasSelected && editing !== n.id && (e.target as HTMLElement).classList.contains("name")) {
              cancelRenameTimer();
              renameTimer.current = window.setTimeout(() => {
                renameTimer.current = null;
                setEditing(n.id);
              }, 450);
            }
          }}
          onDoubleClick={() => {
            cancelRenameTimer();
            setEditing(n.id);
          }}
          onContextMenu={(e) => {
            e.preventDefault();
            cancelRenameTimer();
            p.onSelect(n.id, false);
            setMenu({ id: n.id, x: e.clientX, y: e.clientY });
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
            {isGroup ? <Icon name="folder" /> : <ProjectIcon nodes={p.nodes} id={n.id} />}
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
          {drive && (
            <span
              className={"drive-mark" + (drive.missing.length ? " missing" : "")}
              title={
                drive.offline
                  ? `Laufwerk „${drive.missing.join("“, „")}“ nicht verbunden`
                  : drive.missing.length
                    ? `Externes Laufwerk: ${drive.volumes.join(", ")} – „${drive.missing.join("“, „")}“ nicht verbunden`
                    : `Externes Laufwerk: ${drive.volumes.join(", ")}`
              }
            >
              <Icon name="drive" size={12} />
            </span>
          )}
          <StatusBadges count={(st) => count(n.id, st)} />
        </div>
        {isGroup && open && children(n.id).filter((c) => !hidden(c)).map((c) => renderNode(c, depth + 1))}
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
          (!p.peerId && p.selectedId === null ? " selected" : "") +
          (dragOver === "__root" ? " drop-target" : "")
        }
        onClick={() => p.onSelect(null)}
        title="Hierher ziehen = auf die oberste Ebene verschieben"
        onDragOver={(e) => {
          if (dragging && !canMoveTo(dragging, null)) return;
          e.preventDefault();
          e.dataTransfer.dropEffect = "move";
          setDragOver("__root");
        }}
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
        onDragOver={(e) => {
          // Freie Fläche im Baum = oberste Ebene
          if (dragging && !canMoveTo(dragging, null)) return;
          e.preventDefault();
          setDragOver("__root");
        }}
        onDragLeave={(e) => {
          // Nur zurücksetzen, wenn der Zeiger den Baum wirklich verlässt (nicht beim Wechsel auf eine Zeile)
          if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setDragOver(null);
        }}
        onDrop={(e) => drop(null, e)}
      >
        {dragging && p.nodes.find((n) => n.id === dragging)?.parentId && (
          <div className={"root-drop" + (dragOver === "__root" ? " active" : "")}>
            <Icon name="home" size={13} /> Hier ablegen: oberste Ebene
          </div>
        )}
        {children(null).filter((n) => !hidden(n)).map((n) => renderNode(n, 0))}
      </div>
      {hiddenCount > 0 && (
        <button
          className="offline-toggle"
          onClick={() => setShowOffline(!showOffline)}
          title="Projekte, deren externes Laufwerk gerade nicht angeschlossen ist. Sie erscheinen wieder, sobald es verbunden ist."
        >
          <Icon name="drive" size={12} />
          {showOffline
            ? `Nicht verbundene ausblenden`
            : `${hiddenCount} ${hiddenCount === 1 ? "Projekt" : "Projekte"} ausgeblendet (Laufwerk getrennt)`}
        </button>
      )}
      {p.peers.length > 0 && (
        <div className="peer-list">
          <div className="peer-list-title">Andere Rechner</div>
          {p.peers.map((x) => {
            const on = peerOnline(x);
            return (
              <div
                key={x.id}
                className={"tree-row" + (p.peerId === x.id ? " selected" : "") + (on ? "" : " offline")}
                title={on ? `Sitzungen auf „${x.name}“` : (x.error ?? (x.confirmed ? "Nicht erreichbar" : "Wartet auf Bestätigung"))}
                onClick={() => p.onPeer(x.id)}
              >
                <span className="icon"><Icon name="monitor" /></span>
                <span className="name">{x.name}</span>
                {on && (
                  <StatusBadges
                    count={(st) => x.status!.sessions.filter((s) => s.status === st && s.agent !== "shell").length}
                  />
                )}
              </div>
            );
          })}
        </div>
      )}
      {menu && (() => {
        const node = p.nodes.find((n) => n.id === menu.id);
        if (!node) return null;
        const targets = folderList().filter((f) => canMoveTo(node.id, f.node.id));
        const parent = p.nodes.find((n) => n.id === node.parentId);
        const pick = (fn: () => void) => () => { setMenu(null); fn(); };
        const isGroup = node.kind === "group";
        // Neuer Eintrag im Ordner: Ordner aufklappen, neuen Unterordner gleich umbenennen.
        const addInside = (kind: "group" | "project") => {
          setCollapsed((c) => ({ ...c, [node.id]: false }));
          const id = p.onAdd(kind, node.id);
          if (id) setEditing(id);
        };
        return (
          <div
            className="context-menu"
            style={{
              left: menu.x,
              // geschätzte Höhe, damit das Menü nicht unten aus dem Fenster ragt
              top: Math.max(4, Math.min(menu.y, window.innerHeight - 8 - ((isGroup ? 190 : node.logo ? 190 : 160) + Math.min(240, (targets.length + 1) * 27)))),
            }}
            onMouseDown={(e) => e.stopPropagation()}
          >
            {isGroup && (
              <>
                <button onClick={pick(() => addInside("group"))}>
                  <Icon name="folder" size={13} /> Neuer Unterordner
                </button>
                <button onClick={pick(() => addInside("project"))}>
                  <Icon name="project" size={13} /> Neues Projekt hier …
                </button>
                <div className="context-menu-sep" />
              </>
            )}
            <button onClick={pick(() => setEditing(node.id))}>
              <Icon name="pencil" size={13} /> Umbenennen
            </button>
            <button onClick={pick(() => setColorMenu({ id: node.id, x: menu.x, y: menu.y }))}>
              <span className="context-menu-color" style={{ background: effectiveColor(p.nodes, node.id) ?? "transparent" }} />
              Farbe …
            </button>
            {!isGroup && (
              <button onClick={pick(() => p.onLogo(node.id, true))}>
                <Icon name="image" size={13} /> Logo wählen …
              </button>
            )}
            {!isGroup && node.logo && (
              <button onClick={pick(() => p.onLogo(node.id, false))}>
                <Icon name="undo" size={13} /> Logo automatisch erkennen
              </button>
            )}
            {node.parentId && (
              <button onClick={pick(() => move(node.id, parent?.parentId ?? null))}>
                <Icon name="chevronUp" size={13} /> Eine Ebene höher
              </button>
            )}
            <div className="context-menu-label">Verschieben nach</div>
            <div className="context-menu-scroll">
              {node.parentId && (
                <button onClick={pick(() => move(node.id, null))}>
                  <Icon name="home" size={13} /> Oberste Ebene
                </button>
              )}
              {targets.map((f) => (
                <button
                  key={f.node.id}
                  style={{ paddingLeft: 10 + f.depth * 12 }}
                  onClick={pick(() => move(node.id, f.node.id))}
                >
                  <Icon name="folder" size={13} /> {f.node.name}
                </button>
              ))}
              {!node.parentId && targets.length === 0 && (
                <div className="context-menu-empty">kein anderer Ordner</div>
              )}
            </div>
            <div className="context-menu-sep" />
            <button className="danger" onClick={pick(() => p.onDelete(node.id))}>
              <Icon name="trash" size={13} /> Löschen
            </button>
          </div>
        );
      })()}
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
        <button
          className="icon-btn"
          onClick={() => api.openAssistant().catch((e) => alert(String(e)))}
          title={`Assistent – nach dem Stand fragen (${shortcut("⇧Leertaste")})`}
        >
          <Icon name="mic" />
        </button>
        <button className="icon-btn" onClick={p.onSettings} title={`Einstellungen (${shortcut(",")})`}>
          <Icon name="settings" />
        </button>
      </div>
      <div className="hint">Klick auf Namen = umbenennen · Rechtsklick = Menü (Neu, Farbe, verschieben) · Ziehen = verschieben</div>
    </aside>
  );
}
