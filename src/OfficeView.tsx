import { CSSProperties, useEffect, useMemo, useRef, useState } from "react";
import { ago, lastAction, nodePath, ProjectDrive, SessionInfo, statusLabel, Task, TreeNode } from "./api";
import { effectiveColor } from "./colors";
import { Icon } from "./Icons";
import { ProjectIcon } from "./ProjectIcon";
import { matchesTerms, searchTerms } from "./search";

/**
 * Büro-Ansicht der Gesamtübersicht: Jeder Ordner ist ein Trakt mit Flur, jedes Projekt darin ein Büro, jede Sitzung
 * eine Person am Schreibtisch. Bewusst schlicht: Alles Gezeichnete sagt etwas aus (Licht an = es läuft etwas,
 * Hand oben = Rückfrage, Papierstapel = nicht gestartete Aufgaben), nichts läuft herum, keine 3D-Bibliothek.
 *
 * Gezeichnet wird in Schrägprojektion als SVG: x nach rechts, y in die Tiefe, z nach oben (siehe `pt`). Bedient wird
 * über unsichtbare HTML-Knöpfe darüber (Tastatur und Bildschirmleser funktionieren damit wie sonst).
 */

/** Verschiebung je Tiefe: nach rechts und nach oben */
const KX = 0.32;
const KY = 0.55;
/** Tiefe eines Büros und des Flurs */
const ROOM = 100;
const HALL = 58;
/** Tiefe eines Trakts: ohne Büros vor dem Flur entfällt diese Hälfte (`front` = 0) */
const depthOf = (front: number) => front + HALL + ROOM;
/** Höhen: Rückwand, Trennwände, Brüstung mit Türschild, Schreibtisch */
const WALL = 46;
const PARTITION = 26;
const SIGN = 19;
const DESK = 15;
const DOOR = 24;
/** Breite je Schreibtisch und kleinstes Büro */
const SEAT = 44;
const ROOM_MIN = 150;
const MAX_SEATS = 6;
/** Platz für den Papierstapel rechts */
const PILE = 34;
const PAD = 6;
const heightOf = (front: number) => Math.ceil(depthOf(front) * KY + WALL + 2 * PAD);

type P3 = [x: number, y: number, z: number];
/** Bildpunkt; die Bodenlinie (y = 0, z = 0) liegt bei 0, Höheres ist negativ. Das SVG verschiebt per viewBox. */
const px = ([x, y]: P3) => PAD + x + y * KX;
const py = ([, y, z]: P3) => -y * KY - z;
const poly = (...ps: P3[]) => ps.map((p) => `${px(p).toFixed(1)},${py(p).toFixed(1)}`).join(" ");

interface Room {
  id: string;
  name: string;
  /** Projekt gelöscht: nur noch Sitzungen da, nichts zu öffnen */
  gone: boolean;
  seats: SessionInfo[];
  /** Sitzungen, die nicht mehr an die Schreibtische passen */
  more: number;
  openTasks: number;
  lit: boolean;
  offline: boolean;
  width: number;
}
interface Placed extends Room {
  x: number;
  /** Reihe: hinter oder vor dem Flur */
  back: boolean;
}
interface Part {
  rooms: Placed[];
  width: number;
  /** Tiefe der Büros vor dem Flur (0 = keine) */
  front: number;
}
/** Vordere Kante eines Büros */
const frontEdge = (r: Placed, front: number) => (r.back ? front + HALL : 0);
interface Wing {
  id: string | null;
  name: string;
  rooms: Room[];
}

/** Dringendes zuerst – entscheidet nur, wer bei Platzmangel sichtbar bleibt. */
const URGENCY: SessionInfo["status"][] = ["needs_input", "waiting", "working", "starting", "exited"];

/** Projekte eines Trakts auf beide Seiten des Flurs verteilen; wird er zu lang, folgt ein weiterer Abschnitt. */
export function layoutRooms(rooms: Room[], maxWidth: number): Part[] {
  const parts: Part[] = [];
  let cur: Placed[] = [];
  let len = [0, 0]; // [hinten, vorn]
  const flush = () => {
    if (cur.length) parts.push({ rooms: cur, width: Math.max(...len), front: len[1] ? ROOM : 0 });
    cur = [];
    len = [0, 0];
  };
  for (const r of rooms) {
    let row = len[0] <= len[1] ? 0 : 1;
    if (len[row] > 0 && len[row] + r.width > maxWidth) {
      flush();
      row = 0;
    }
    cur.push({ ...r, x: len[row], back: row === 0 });
    len[row] += r.width;
  }
  flush();
  return parts;
}

interface Props {
  nodes: TreeNode[];
  sessions: SessionInfo[];
  tasks: Task[];
  drives: Record<string, ProjectDrive>;
  query: string;
  /** Auch Büros ohne laufende Sitzung zeigen */
  showEmpty: boolean;
  activeSession: string | null;
  onOpenNode: (id: string) => void;
  onOpenSession: (id: string) => void;
}

export function OfficeView({ nodes, sessions, tasks, drives, query, showEmpty, activeSession, onOpenNode, onOpenSession }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [avail, setAvail] = useState(900);
  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setAvail(el.clientWidth));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  const [hover, setHover] = useState<{ id: string; left: number; top: number } | null>(null);

  const people = useMemo(() => sessions.filter((s) => !s.temporary), [sessions]);
  const taskOf = useMemo(() => new Map(tasks.filter((t) => t.sessionId).map((t) => [t.sessionId!, t])), [tasks]);
  const terms = searchTerms(query);
  const personHit = (s: SessionInfo) => {
    const t = taskOf.get(s.id);
    return matchesTerms(terms, s.title, nodePath(nodes, s.projectId), t?.title, t?.description);
  };

  const room = (id: string, node: TreeNode | undefined): Room => {
    const all = people.filter((s) => s.projectId === id);
    const seats = [...all]
      .sort((a, b) => URGENCY.indexOf(a.status) - URGENCY.indexOf(b.status))
      .slice(0, MAX_SEATS)
      // Feste Plätze: Wer zuerst da war, sitzt links – unabhängig vom Status
      .sort((a, b) => a.startedAt - b.startedAt || a.id.localeCompare(b.id));
    const openTasks = tasks.filter((t) => t.projectId === id && t.state === "open").length;
    return {
      id,
      name: node?.name ?? "(Projekt gelöscht)",
      gone: !node,
      seats,
      more: all.length - seats.length,
      openTasks,
      lit: all.some((s) => s.status !== "exited"),
      offline: !!drives[id]?.offline,
      width: Math.max(ROOM_MIN, 20 + seats.length * SEAT + PILE),
    };
  };

  // Trakte in der Reihenfolge des Projektbaums; Unterordner sind eigene Trakte („Kunde A / Intern“).
  const wings: Wing[] = [];
  const seen = new Set<string>(); // Schutz bei fehlerhaftem Baum (Zyklus)
  const keep = (r: Room) => {
    if (terms.length)
      return (
        matchesTerms(terms, nodePath(nodes, r.id)) ||
        people.some((s) => s.projectId === r.id && personHit(s)) ||
        tasks.some((t) => t.projectId === r.id && t.state === "open" && matchesTerms(terms, t.title, t.description))
      );
    return showEmpty || r.seats.length > 0;
  };
  const visit = (parent: string | null) => {
    const children = nodes
      .filter((n) => (n.parentId ?? null) === parent)
      .sort((a, b) => a.name.localeCompare(b.name, "de")); // wie im Projektbaum
    const rooms = children.filter((n) => n.kind === "project").map((n) => room(n.id, n));
    if (!parent) {
      const known = new Set(nodes.map((n) => n.id));
      const lost = new Set(people.map((s) => s.projectId).filter((id) => !known.has(id)));
      for (const id of lost) rooms.push(room(id, undefined));
    }
    const shown = rooms.filter(keep);
    if (shown.length) wings.push({ id: parent, name: parent ? nodePath(nodes, parent) : "Ohne Ordner", rooms: shown });
    for (const g of children)
      if (g.kind === "group" && !seen.has(g.id)) {
        seen.add(g.id);
        visit(g.id);
      }
  };
  visit(null);
  // „Ohne Ordner“ ans Ende: Die Ordner geben die Ordnung vor
  wings.sort((a, b) => Number(a.id === null) - Number(b.id === null));

  const count = (...st: SessionInfo["status"][]) => people.filter((s) => st.includes(s.status) && s.agent !== "shell").length;
  const maxWidth = Math.max(ROOM_MIN, avail - depthOf(ROOM) * KX - 2 * PAD - 2);
  const hovered = hover && people.find((s) => s.id === hover.id);

  return (
    <div className="office">
      <div className="office-legend">
        <span><i className="office-key needs_input">?</i> {count("needs_input")} {count("needs_input") === 1 ? "Rückfrage" : "Rückfragen"}</span>
        <span><i className="office-key waiting"><Icon name="check" /></i> {count("waiting")} fertig</span>
        <span><i className="office-key working" /> {count("working", "starting")} in Arbeit</span>
        <span className="muted">Papierstapel = offene Aufgaben</span>
      </div>
      <div className="office-floor" ref={box} onScroll={() => setHover(null)}>
        {wings.length === 0 && (
          <p className="muted">{terms.length ? `Nichts passt zu „${query.trim()}“.` : "Gerade ist niemand im Büro. „Leere Büros“ zeigt alle Projekte."}</p>
        )}
        {wings.map((w) => (
          <section key={w.id ?? "-"} className="office-wing">
            {w.id ? (
              <button className="office-wing-name" title={`Ordner „${w.name}“ öffnen`} onClick={() => onOpenNode(w.id!)}>
                <Icon name="folder" /> {w.name}
              </button>
            ) : (
              <span className="office-wing-name">{w.name}</span>
            )}
            <div className="office-parts">
              {layoutRooms(w.rooms, maxWidth).map((part, i) => {
                const width = Math.ceil(part.width + depthOf(part.front) * KX + 2 * PAD);
                const height = heightOf(part.front);
                const top = (p: P3) => height - PAD + py(p);
                return (
                  <div key={i} className="office-part" style={{ width, height }}>
                    <WingDrawing part={part} width={width} nodes={nodes} activeSession={activeSession} dim={(s) => !personHit(s)} />
                    {part.rooms.map((r) => {
                      const y0 = frontEdge(r, part.front);
                      const sign: CSSProperties = {
                        left: px([r.x, y0, 0]) + 3,
                        top: top([0, y0, SIGN]),
                        width: r.width - (r.back ? DOOR : 0) - 6,
                        height: SIGN,
                      };
                      const label = (
                        <>
                          {!r.gone && <ProjectIcon nodes={nodes} id={r.id} size={13} />}
                          <span className="ellipsis">{r.name}</span>
                          {r.more > 0 && <span className="muted office-more">+{r.more} weitere</span>}
                        </>
                      );
                      return (
                        <div key={r.id} className={r.lit ? undefined : "unlit"}>
                          {!r.gone && (
                            <button
                              className="office-room"
                              tabIndex={-1}
                              aria-hidden
                              title={roomTitle(r, nodes)}
                              onClick={() => onOpenNode(r.id)}
                              style={{
                                left: px([r.x, y0, 0]),
                                top: top([0, y0 + ROOM, 0]),
                                width: r.width + ROOM * KX,
                                height: ROOM * KY,
                                clipPath: `polygon(${ROOM * KX}px 0, 100% 0, ${r.width}px 100%, 0 100%)`,
                              }}
                            />
                          )}
                          {r.gone ? (
                            <span className="office-sign" style={sign}>{label}</span>
                          ) : (
                            <button className="office-sign" style={sign} title={roomTitle(r, nodes)} onClick={() => onOpenNode(r.id)}>
                              {label}
                            </button>
                          )}
                          {r.seats.map((s, k) => {
                            const [cx, cy] = seatAt(r, k, part.front);
                            const show = (el: HTMLElement) => {
                              const b = el.getBoundingClientRect();
                              setHover({ id: s.id, left: b.left + b.width / 2, top: b.top });
                            };
                            return (
                              <button
                                key={s.id}
                                className={"office-person" + (activeSession === s.id ? " active" : "")}
                                aria-label={`${s.title}: ${statusLabel(s)}`}
                                style={{ left: px([cx - 19, cy, 0]), top: top([0, cy, 50]), width: 38, height: 56 }}
                                onClick={() => {
                                  setHover(null);
                                  onOpenSession(s.id);
                                }}
                                onMouseEnter={(e) => show(e.currentTarget)}
                                onMouseLeave={() => setHover(null)}
                                onFocus={(e) => e.currentTarget.matches(":focus-visible") && show(e.currentTarget)}
                                onBlur={() => setHover(null)}
                              />
                            );
                          })}
                        </div>
                      );
                    })}
                  </div>
                );
              })}
            </div>
          </section>
        ))}
      </div>
      {hover && hovered && (
        <div
          className={"office-card" + (hover.top < 130 ? " below" : "")}
          style={{ left: Math.min(Math.max(hover.left, 150), window.innerWidth - 150), top: hover.top < 130 ? hover.top + 62 : hover.top - 6 }}
        >
          <strong>{hovered.title}</strong>
          <span className="with-icon">
            <span className={`dot ${hovered.status}`} /> {statusLabel(hovered)} · {ago(lastAction(taskOf.get(hovered.id), hovered))}
          </span>
          {hovered.status === "needs_input" && hovered.questions[0] && <span>„{hovered.questions[0].question}“</span>}
        </div>
      )}
    </div>
  );
}

function roomTitle(r: Room, nodes: TreeNode[]): string {
  const n = r.seats.length + r.more;
  return [
    `Projekt öffnen: ${nodePath(nodes, r.id)}`,
    r.offline ? "Laufwerk getrennt" : n ? `${n} Sitzung${n === 1 ? "" : "en"}` : "keine Sitzung",
    r.openTasks ? `${r.openTasks} offene Aufgabe${r.openTasks === 1 ? "" : "n"}` : "",
  ]
    .filter(Boolean)
    .join("\n");
}

/** Platz k eines Büros: Mitte des Schreibtischs und Tiefe der Person */
function seatAt(r: Placed, k: number, front: number): [number, number] {
  return [r.x + 14 + SEAT / 2 + k * SEAT, frontEdge(r, front) + 46];
}

/** Zeichnung eines Trakt-Abschnitts, von hinten nach vorn (was später kommt, verdeckt das Frühere). */
function WingDrawing({ part, width, nodes, activeSession, dim }: {
  part: Part;
  width: number;
  nodes: TreeNode[];
  activeSession: string | null;
  dim: (s: SessionInfo) => boolean;
}) {
  const W = part.width;
  const F = part.front;
  const D = depthOf(F);
  const height = heightOf(F);
  const drawRoom = (r: Placed) => {
    const y0 = frontEdge(r, F);
    const y1 = y0 + ROOM;
    const x1 = r.x + r.width;
    const color = effectiveColor(nodes, r.id) ?? "var(--accent)";
    // Hinten Rückwand; vorn zum Flur hin nur niedriges Glas, sonst verdeckte es den Flur
    const h = r.back ? WALL : 12;
    return (
      <g key={r.id} className={"o-room" + (r.lit ? " lit" : "") + (r.offline ? " offline" : "")} style={{ "--pc": color } as CSSProperties}>
        <polygon className="o-floor" points={poly([r.x, y0, 0], [x1, y0, 0], [x1, y1, 0], [r.x, y1, 0])} />
        <polygon
          className={r.back ? "o-wall" : "o-glass"}
          points={poly([r.x, y1, 0], [x1 - (r.back ? 0 : DOOR), y1, 0], [x1 - (r.back ? 0 : DOOR), y1, h], [r.x, y1, h])}
        />
        {r.openTasks > 0 && <Pile x={x1 - PILE + 6} y={y0 + 58} n={r.openTasks} />}
        {r.seats.map((s, k) => {
          const [cx, cy] = seatAt(r, k, part.front);
          return <Person key={s.id} s={s} cx={cx} cy={cy} active={s.id === activeSession} dim={dim(s)} />;
        })}
        <polygon className="o-glass" points={poly([x1, y0, 0], [x1, y1, 0], [x1, y1, PARTITION], [x1, y0, PARTITION])} />
        <polygon
          className="o-front"
          points={poly([r.x, y0, 0], [x1 - (r.back ? DOOR : 0), y0, 0], [x1 - (r.back ? DOOR : 0), y0, SIGN], [r.x, y0, SIGN])}
        />
      </g>
    );
  };
  return (
    <svg width={width} height={height} viewBox={`0 ${PAD - height} ${width} ${height}`} aria-hidden>
      <polygon className="o-ground" points={poly([0, 0, 0], [W, 0, 0], [W, D, 0], [0, D, 0])} />
      <polygon className="o-hall" points={poly([0, F, 0], [W, F, 0], [W, F + HALL, 0], [0, F + HALL, 0])} />
      <polygon className="o-runner" points={poly([10, F + 20, 0], [W - 10, F + 20, 0], [W - 10, F + 38, 0], [10, F + 38, 0])} />
      {part.rooms.filter((r) => r.back).map(drawRoom)}
      {part.rooms.filter((r) => !r.back).map(drawRoom)}
    </svg>
  );
}

/** Eine Sitzung: Person hinter dem Schreibtisch (Terminal: nur ein Bildschirm; beendet: leerer Stuhl). */
function Person({ s, cx, cy, active, dim }: { s: SessionInfo; cx: number; cy: number; active: boolean; dim: boolean }) {
  const x = px([cx, cy, 0]);
  const y = py([0, cy, 0]);
  const shell = s.agent === "shell";
  const here = !shell && s.status !== "exited";
  const asks = here && s.status === "needs_input";
  const done = here && s.status === "waiting";
  const a = cy - 24; // Schreibtisch: vorn und hinten
  const b = cy - 8;
  return (
    <g className={`o-person ${shell && s.status !== "exited" ? "shell" : s.status}` + (active ? " active" : "") + (dim ? " dim" : "")}>
      <rect className="o-chair" x={x - 8} y={y - 27} width={16} height={22} rx={4} />
      {here && (
        <>
          <path className="o-body" d={`M${x - 10} ${y - 4}v-10a7 7 0 0 1 7-7h6a7 7 0 0 1 7 7v10z`} />
          {asks && <path className="o-arm" d={`M${x + 8} ${y - 15}L${x + 13} ${y - 33}`} />}
          <circle className="o-head" cx={x} cy={y - 28} r={6.5} />
        </>
      )}
      {/* Schreibtisch: Platte, rechte Seite, Front */}
      <polygon className="o-desk-top" points={poly([cx - 16, a, DESK], [cx + 16, a, DESK], [cx + 16, b, DESK], [cx - 16, b, DESK])} />
      <polygon className="o-desk-side" points={poly([cx + 16, a, 0], [cx + 16, b, 0], [cx + 16, b, DESK], [cx + 16, a, DESK])} />
      <polygon className="o-desk-front" points={poly([cx - 16, a, 0], [cx + 16, a, 0], [cx + 16, a, DESK], [cx - 16, a, DESK])} />
      <polygon
        className="o-screen"
        points={poly([cx - 8, a + 6, DESK], [cx + 7, a + 6, DESK], [cx + 7, a + 6, DESK + (shell ? 14 : 9)], [cx - 8, a + 6, DESK + (shell ? 14 : 9)])}
      />
      {(asks || done) && (
        <g className="o-bubble">
          <circle cx={x - 9} cy={y - 42} r={8} />
          {asks ? (
            <text x={x - 9} y={y - 38}>?</text>
          ) : (
            <path d={`M${x - 12.5} ${y - 42}l2.5 2.7l4.7 -5`} />
          )}
        </g>
      )}
    </g>
  );
}

/** Papierstapel mit Zahl: Aufgaben, die noch niemand begonnen hat. Höhe wächst leicht mit der Anzahl. */
function Pile({ x, y, n }: { x: number; y: number; n: number }) {
  const h = 4 + Math.min(n, 6) * 2.5;
  return (
    <g className="o-pile">
      <polygon className="o-paper-front" points={poly([x, y, 0], [x + 16, y, 0], [x + 16, y, h], [x, y, h])} />
      <polygon className="o-paper-side" points={poly([x + 16, y, 0], [x + 16, y + 16, 0], [x + 16, y + 16, h], [x + 16, y, h])} />
      <polygon className="o-paper-top" points={poly([x, y, h], [x + 16, y, h], [x + 16, y + 16, h], [x, y + 16, h])} />
      <text className="o-count" x={px([x + 8, y + 16, 0]) - 1} y={py([0, y + 16, h]) - 4}>{n}</text>
    </g>
  );
}
