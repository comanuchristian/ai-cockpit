import { CSSProperties, useEffect, useRef, useState } from "react";
import { ask, message } from "@tauri-apps/plugin-dialog";
import { ago, api, lastAction, lastActionTitle, nodePath, Question, SkillInfo, SessionInfo, STATUS_LABEL, statusLabel, Task, TreeNode, WorkflowCheck } from "./api";
import { SessionView, useViewMode, ViewToggle } from "./SessionView";
import { ModelModePicker, modeLabel, modelLabel } from "./StartOptions";
import { TerminalPopup } from "./TerminalPopup";
import { modKey, shortcut } from "./platform";
import { ProjectIcon } from "./ProjectIcon";
import { effectiveColor } from "./colors";
import { findTicketNumber, TicketPicker, ticketDescription, ticketTitle } from "./TicketPicker";
import { Icon } from "./Icons";
import { ProcessBar, ProcessChips, processLabel, useSessionBrowsers, useSessionProcesses } from "./SessionProcesses";
import { SkillsDialog } from "./SkillsDialog";
import { DictateButton, insertText, useDictation } from "./voice";
import { imagePasteHandler, removeImage, shortDescription, TaskImageStrip } from "./TaskImages";
import { PinButton, PinDivider, PinMark, splitPinned, usePins } from "./pins";
import { matchesTerms, searchTerms } from "./search";

type Column = "open" | "working" | "question" | "review" | "done";
/** Zielspalte einer Karte nach einem Klick; „gone“ = verschwindet (gelöscht, archiviert) */
type Target = Column | "gone";

const COLUMNS: { id: Column; label: string; hint: string }[] = [
  { id: "open", label: "Offen", hint: "Noch nicht gestartet" },
  { id: "working", label: "In Arbeit", hint: "Claude arbeitet" },
  { id: "question", label: "Rückfrage", hint: "Claude wartet auf dich" },
  { id: "review", label: "Prüfen", hint: "Claude ist fertig – ansehen; abgeschlossen wird nach dem Workflow des Projekts (CLAUDE.md …)" },
  { id: "done", label: "Erledigt", hint: "" },
];

/** Säulen: Spalten nebeneinander (klassisch). Balken: Spalten untereinander, Karten darin nebeneinander. */
export type KanbanLayout = "columns" | "rows";
const LAYOUT_KEY = "ai-cockpit.kanbanLayout";

/** Gewählte Darstellung – nur eine Bequemlichkeit, daher localStorage. */
export function loadKanbanLayout(): KanbanLayout {
  try {
    return localStorage.getItem(LAYOUT_KEY) === "rows" ? "rows" : "columns";
  } catch {
    return "columns";
  }
}

export function saveKanbanLayout(l: KanbanLayout) {
  try {
    localStorage.setItem(LAYOUT_KEY, l);
  } catch {
    /* egal */
  }
}

const ARCHIVED_KEY = "ai-cockpit.kanbanShowArchived";

/** Filter „Archiv“: archivierte Aufgaben zeigen? Bequemlichkeit, daher localStorage (Standard: aus). */
export function loadShowArchived(): boolean {
  try {
    return localStorage.getItem(ARCHIVED_KEY) === "1";
  } catch {
    return false;
  }
}

export function saveShowArchived(v: boolean) {
  try {
    localStorage.setItem(ARCHIVED_KEY, v ? "1" : "0");
  } catch {
    /* egal */
  }
}

/** In welcher Spalte steht die Aufgabe? Ergibt sich aus dem Status ihrer Sitzung. */
function columnOf(t: Task, sessions: SessionInfo[]): Column {
  if (t.state === "done") return "done";
  if (t.state === "open") return "open";
  const s = sessions.find((x) => x.id === t.sessionId);
  if (!s) return "review";
  if (s.status === "needs_input") return "question";
  if (s.status === "working" || s.status === "starting") return "working";
  return "review";
}

/**
 * Spalte einer Sitzung ohne Aufgabe (aus der Liste): Sie zeigt nur, wo die Sitzung gerade steht.
 * Fertig/wartend → „Prüfen“, beendet → „Erledigt“. In „Offen“ landet sie nie, sie läuft ja schon.
 */
function sessionColumn(s: SessionInfo): Column {
  if (s.status === "needs_input") return "question";
  if (s.status === "working" || s.status === "starting") return "working";
  if (s.status === "exited") return "done";
  return "review";
}

interface Props {
  /** Projekt der Ansicht; null = Gesamtübersicht über alle Projekte. */
  project: TreeNode | null;
  tasks: Task[];
  sessions: SessionInfo[];
  /** Nur Gesamtübersicht: alle Knoten (Projektauswahl beim Anlegen, Projektpfad auf den Karten). */
  nodes?: TreeNode[];
  /** Nur Gesamtübersicht: Klick auf die Projektzuordnung öffnet das Projekt. */
  onOpenProject?: (projectId: string) => void;
  layout?: KanbanLayout;
  /** Filter „Archiv“: archivierte (erledigte) Aufgaben mit anzeigen */
  showArchived?: boolean;
  /** Suche: nur passende Aufgaben/Sitzungen zeigen (Titel, Beschreibung, Projekt, Branch) */
  query?: string;
  /** Diese Sitzung (bzw. ihre Aufgabe) öffnen; danach `onRevealed`, damit es nur einmal geschieht */
  reveal?: string | null;
  onRevealed?: () => void;
}

/** Kanban-Ansicht eines Projekts oder aller Projekte: jede Aufgabe löst eine eigene Sitzung (bei Git im eigenen Worktree). */
export function KanbanBoard({ project, tasks, sessions, nodes = [], onOpenProject, layout = "columns", showArchived = false, query = "", reveal = null, onRevealed }: Props) {
  const overview = !project;
  const projectName = (id: string) => nodePath(nodes, id) || "(Projekt gelöscht)";
  // Aufgaben gelöschter Projekte bleiben in tasks.json; in der Gesamtübersicht sichtbar, damit man sie löschen kann.
  const projectExists = (id: string) => nodes.some((n) => n.id === id);
  /** Projektlogo bzw. Monogramm in der Projektfarbe (kein Streifen: den nutzt die Spalte „Rückfrage“) */
  const projectIcon = (id: string) => (
    <span className="ic-wrap">
      <ProjectIcon nodes={nodes} id={id} size={14} />
    </span>
  );
  /** Projektfarbe (eigene oder vom Ordner geerbt) dezent auf der Karte: Streifen oben + leichte Tönung (App.css). */
  const colorProps = (projectId: string): { style?: CSSProperties; colored: string } => {
    const hex = effectiveColor(nodes, projectId);
    return hex ? { style: { "--project-color": hex } as CSSProperties, colored: " colored" } : { colored: "" };
  };
  // Ausgewählt ist entweder eine Aufgabe (selected) oder eine Sitzung ohne Aufgabe (selectedSession).
  const [selected, setSelectedTask] = useState<string | null>(null);
  const [selectedSession, setSelectedSessionId] = useState<string | null>(null);
  const setSelected = (id: string | null) => {
    setSelectedTask(id);
    if (id) setSelectedSessionId(null);
  };
  const selectSession = (id: string | null) => {
    setSelectedSessionId(id);
    if (id) setSelectedTask(null);
  };
  useEffect(() => {
    if (!reveal) return;
    const t = tasks.find((x) => x.sessionId === reveal);
    if (t) setSelected(t.id);
    else selectSession(reveal);
    onRevealed?.();
  }, [reveal]);
  const [adding, setAdding] = useState(false);
  // Chat oder Terminal für Claude-Sitzungen (gilt überall)
  const [viewMode, setViewMode] = useViewMode();
  /** Offenes Terminal-Popup (temporäre Shell im Ordner dieser Sitzung) */
  const [termFor, setTermFor] = useState<{ sessionId: string; projectId: string; where: string } | null>(null);
  // Rückmeldung nach einem Klick: Unter Windows dauert es, bis der Kern fertig ist und die Listen neu geladen
  // hat (Git je Aufgabe). Bis dahin dreht auf der Karte ein Kreisel, ihre Buttons sind gesperrt, und die Karte
  // steht schon in der Spalte, in die sie gehört (`moved`).
  // Die Zielspalte gilt, bis die echten Daten die Karte dort zeigen (`accept`), nicht nur bis zur nächsten Liste:
  // Aufgaben- und Sitzungsliste kommen getrennt und unterschiedlich schnell. Sonst sprang die Karte beim Start
  // „In Arbeit“ → „Prüfen“ (Aufgabe schon gestartet, Sitzung noch nicht in der Liste) → „In Arbeit“.
  const [busy, setBusy] = useState<string | null>(null);
  const [moved, setMoved] = useState<Record<string, Target>>({});
  const accept = useRef<Record<string, Target[]>>({});
  const movedRef = useRef(moved);
  movedRef.current = moved;
  const [created, setCreated] = useState<Task[]>([]);
  const awaiting = useRef<{ id: string; on: "tasks" | "sessions"; arrived: boolean; timer: number } | null>(null);
  // Zählt neue Aufgaben- bzw. Sitzungslisten: Kam die neue Liste schon, während die Aktion noch lief
  // (der Kern meldet „geändert“ vor seiner Antwort), wird nicht mehr darauf gewartet.
  const versions = useRef({ tasks: 0, sessions: 0 });
  const settle = () => {
    if (awaiting.current) window.clearTimeout(awaiting.current.timer);
    awaiting.current = null;
    accept.current = {};
    setBusy(null);
    setMoved({});
  };
  /** Karte sofort in der Zielspalte zeigen, bis die Daten eine der Spalten aus `ok` ergeben. */
  const moveTo = (entries: [string, Target, Target[]?][]) => {
    for (const [id, to, ok] of entries) accept.current[id] = ok ?? [to];
    setMoved((m) => ({ ...m, ...Object.fromEntries(entries.map(([id, to]) => [id, to])) }));
  };
  /** Beschäftigt-Anzeige beenden, sobald die Aktion fertig, die Liste da und jede Karte angekommen ist. */
  const trySettle = (stillMoved: Record<string, Target>) => {
    const a = awaiting.current;
    if (a && a.arrived && Object.keys(stillMoved).length === 0) settle();
  };
  useEffect(() => {
    versions.current.tasks++;
    if (awaiting.current?.on === "tasks") awaiting.current.arrived = true;
    // Neu angelegte Aufgaben, die jetzt in der Liste stehen, nicht mehr zusätzlich zeigen
    setCreated((c) => (c.length ? c.filter((x) => !tasks.some((t) => t.id === x.id)) : c));
  }, [tasks]);
  useEffect(() => {
    versions.current.sessions++;
    if (awaiting.current?.on === "sessions") awaiting.current.arrived = true;
  }, [sessions]);
  // Zielspalten auflösen, sobald die echten Daten passen; danach ggf. Beschäftigt-Anzeige beenden.
  useEffect(() => {
    const real = (id: string): Target => {
      const t = tasks.find((x) => x.id === id) ?? created.find((x) => x.id === id);
      if (!t || (t.archived && !showArchived)) return "gone";
      return columnOf(t, sessions);
    };
    const left = Object.fromEntries(
      Object.entries(moved).filter(([id, to]) => !(accept.current[id] ?? [to]).includes(real(id)))
    );
    if (Object.keys(left).length !== Object.keys(moved).length) {
      for (const id of Object.keys(moved)) if (!(id in left)) delete accept.current[id];
      setMoved(left);
    }
    trySettle(left);
  }, [tasks, sessions, moved, created, showArchived]);
  useEffect(() => () => {
    if (awaiting.current) window.clearTimeout(awaiting.current.timer);
  }, []);

  // Sitzungen aus der Liste, die zu keiner Aufgabe gehören (ohne temporäre Terminals), damit man im Board sieht,
  // wo alle Sitzungen stehen. Im Projekt-Board nur die des Projekts.
  const taskSessions = new Set(tasks.map((t) => t.sessionId).filter(Boolean));
  // Eine gerade gestartete Aufgabe: Ihre Sitzung kann schon in der Sitzungsliste stehen, bevor die Aufgabenliste
  // sie der Aufgabe zuordnet. Sie erschiene dann kurz doppelt (Aufgabe + Sitzung ohne Aufgabe).
  const starting = new Set(
    [...tasks, ...created]
      .filter((t) => moved[t.id] === "working")
      .map((t) => `${t.projectId}\u0000☰ ${t.title}`)
  );
  const looseSessions = sessions.filter(
    (s) =>
      !s.temporary &&
      !taskSessions.has(s.id) &&
      !starting.has(`${s.projectId}\u0000${s.title}`) &&
      (overview || s.projectId === project!.id)
  );
  const looseSession = looseSessions.find((s) => s.id === selectedSession) ?? null;

  // Archivierte Aufgaben nur mit Filter „Archiv“. Für die Zuordnung der Sitzungen (taskSessions) zählen sie trotzdem,
  // sonst tauchte ihre Sitzung als Karte „ohne Aufgabe“ auf.
  const visibleTasks = showArchived ? tasks : tasks.filter((t) => !t.archived);
  const task = visibleTasks.find((t) => t.id === selected) ?? null;
  // Suche filtert nur die Spalten; eine geöffnete Karte bleibt rechts offen, auch wenn sie nicht mehr passt.
  const terms = searchTerms(query);
  const taskMatches = (t: Task) => matchesTerms(terms, t.title, t.description, t.branch, projectName(t.projectId));
  const sessionMatches = (s: SessionInfo) => matchesTerms(terms, s.title, projectName(s.projectId));
  const session = task ? sessions.find((s) => s.id === task.sessionId) ?? null : null;
  const running = !!session && session.status !== "exited";
  // Dev-Server und Browser, die die Sitzungen der Aufgaben gestartet haben (auch nach dem Schließen der Sitzung)
  const { procs, reload: reloadProcs } = useSessionProcesses(
    tasks.filter((t) => t.sessionId && t.state !== "open").map((t) => t.sessionId!)
  );
  // Offene Cockpit-Browserfenster je Sitzung (Kern: browser.rs)
  const browsers = useSessionBrowsers();
  // Angeheftete Aufgaben/Sitzungen stehen in ihrer Spalte oben (pins.tsx)
  const { isPinned, setPinned } = usePins(tasks, sessions);

  /**
   * Führt eine Aktion einer Karte aus. `fn` gibt `false` zurück, wenn nichts geschehen ist (Rückfrage
   * abgebrochen). Sonst bleibt die Karte „beschäftigt“, bis die neuen Aufgaben bzw. Sitzungen da sind und
   * verschobene Karten laut Daten in ihrer Zielspalte stehen (höchstens 15 s), damit kein Moment ohne
   * Rückmeldung entsteht und nichts hin- und herspringt.
   */
  const run = async (
    id: string,
    fn: () => Promise<unknown>,
    opts: { on?: "tasks" | "sessions"; to?: Target; accept?: Target[] } = {}
  ) => {
    if (busy) return; // Doppelklick oder zweite Aktion, solange die erste läuft
    const on = opts.on ?? "tasks";
    const before = versions.current[on];
    setBusy(id);
    if (opts.to) moveTo([[id, opts.to, opts.accept]]);
    try {
      if ((await fn()) === false) return settle();
      const timer = window.setTimeout(settle, 15000);
      awaiting.current = { id, on, arrived: versions.current[on] !== before, timer };
      trySettle(movedRef.current);
    } catch (e) {
      settle();
      await message(String(e), { title: "Hinweis", kind: "warning" });
    }
  };

  const start = (t: Task) =>
    run(t.id, async () => {
      // Nur beim ersten Start prüfen, ob das Projekt beschreibt, wie Aufgaben abgeschlossen werden.
      if (t.state === "open" && !(await workflowOk(t.projectId))) return false;
      // Rückfrage gleich nach dem Start (z. B. Vertrauensfrage) zählt ebenfalls als angekommen
      moveTo([[t.id, "working", ["working", "question"]]]);
      await api.startTask(t.id);
      setSelected(t.id);
    });

  // Erledigte Aufgabe: Sitzung beenden. Worktree und Branch bleiben erhalten (Gespräch fortsetzbar per „Wieder öffnen“).
  const closeTaskSession = (t: Task, s: SessionInfo) =>
    run(t.id, async () => {
      if (s.status !== "exited") {
        const ok = await ask(
          `Sitzung der Aufgabe „${t.title}“ beenden?` +
            (t.worktree && !t.merged ? "\n\nWorktree und Branch bleiben erhalten – nichts wird verworfen." : ""),
          { title: "Sitzung schließen", kind: "warning", okLabel: "Beenden", cancelLabel: "Abbrechen" }
        );
        if (!ok) return false;
      }
      await api.closeSession(s.id);
    }, { on: "sessions" });

  const remove = (t: Task) =>
    run(t.id, async () => {
      const left = t.sessionId ? procs[t.sessionId] ?? [] : [];
      const ok = await ask(
        `Aufgabe „${t.title}“ löschen?` +
          (left.length ? `\n\nLäuft noch und wird beendet: ${left.map(processLabel).join(", ")}.` : "") +
          (t.worktree
            ? t.hasChanges
              ? "\n\nIhr Worktree und Branch werden verworfen. Achtung: Es gibt noch Änderungen, die nicht im Haupt-Repository sind – sie gehen verloren."
              : "\n\nIhr Worktree und Branch werden entfernt (alle Änderungen sind schon im Haupt-Repository)."
            : ""),
        { title: "Löschen", kind: "warning" }
      );
      if (!ok) return false;
      moveTo([[t.id, "gone"]]);
      for (const p of left) await api.stopSessionProcess(t.sessionId!, p.pid).catch(() => {});
      await api.deleteTask(t.id);
      if (selected === t.id) setSelected(null);
    });

  /**
   * Erledigte Aufgaben archivieren (eine oder alle der Spalte). Läuft ihre Sitzung noch, wird sie nach Rückfrage
   * beendet – eine ausgeblendete Sitzung würde sonst unbemerkt weiter Speicher belegen. Worktree und Branch bleiben.
   */
  const archive = (list: Task[]) =>
    run(list.length === 1 ? list[0].id : "archive-all", async () => {
      const live = list
        .map((t) => sessions.find((s) => s.id === t.sessionId))
        .filter((s): s is SessionInfo => !!s && s.status !== "exited");
      if (live.length) {
        const ok = await ask(
          (list.length === 1
            ? `Aufgabe „${list[0].title}“ archivieren?\n\nIhre Sitzung läuft noch und wird beendet.`
            : `${list.length} erledigte Aufgaben archivieren?\n\n${live.length} davon haben noch eine laufende Sitzung, sie wird beendet.`) +
            "\nWorktree und Branch bleiben erhalten.",
          { title: "Archivieren", kind: "warning", okLabel: "Archivieren", cancelLabel: "Abbrechen" }
        );
        if (!ok) return false;
        for (const s of live) await api.closeSession(s.id).catch(() => {});
      }
      if (!showArchived) moveTo(list.map((t) => [t.id, "gone"]));
      await api.setTasksArchived(list.map((t) => t.id), true);
      if (!showArchived && list.some((t) => t.id === selected)) setSelected(null);
    });

  const endSession = (s: SessionInfo) =>
    run(s.id, async () => {
      if (s.status !== "exited") {
        const ok = await ask(`Sitzung „${s.title}“ beenden?`, { title: "Beenden", kind: "warning" });
        if (!ok) return false;
      }
      await api.closeSession(s.id);
      if (selectedSession === s.id) selectSession(null);
    }, { on: "sessions" });

  /** Projektzuordnung auf einer Karte (nur Gesamtübersicht), Klick öffnet das Projekt. */
  const projectLine = (projectId: string) =>
    overview && (
      <div className="kanban-card-project">
        {projectExists(projectId) ? (
          <button
            className="link-button"
            title={`Projekt: ${projectName(projectId)} – klicken zum Öffnen`}
            onClick={(e) => {
              e.stopPropagation();
              onOpenProject?.(projectId);
            }}
          >
            {projectIcon(projectId)} <span className="ellipsis">{projectName(projectId)}</span>
          </button>
        ) : (
          <span className="muted">
            {projectIcon(projectId)} {projectName(projectId)}
          </span>
        )}
      </div>
    );

  /** Zeile „letzte Aktion“ auf jeder Karte (eigene Zeile, damit sie nie abgeschnitten wird) */
  const lastActionLine = (ts: number) => (
    <div className="kanban-card-time" title={lastActionTitle(ts)}>
      <Icon name="clock" /> {ago(ts)}
    </div>
  );

  /** Karte einer Sitzung ohne Aufgabe: nur Anzeige des Stands, Klick öffnet sie rechts. */
  const sessionCard = (s: SessionInfo, col: Column) => {
    const pc = colorProps(s.projectId);
    return (
      <div
        key={s.id}
        className={
          "kanban-card session-card" +
          pc.colored +
          (selectedSession === s.id ? " active" : "") +
          (busy === s.id ? " busy" : "") +
          (isPinned(`s:${s.id}`) ? " pinned" : "")
        }
        style={pc.style}
        onClick={() => selectSession(s.id)}
        title="Sitzung ohne Aufgabe (aus der Liste)"
      >
        <div className="kanban-card-title">
          <span className={`dot ${s.status}`} title={STATUS_LABEL[s.status]} />
          {isPinned(`s:${s.id}`) && <PinMark />}
          {s.title}
        </div>
        {col === "question" && s.questions?.length > 0 && <QuestionList questions={s.questions} compact />}
        {projectLine(s.projectId)}
        <div className="kanban-card-meta">
          <span className="with-icon">
            <Icon name="terminal" /> Sitzung · {statusLabel(s)}
          </span>
        </div>
        {lastActionLine(s.lastActivity)}
        <div className="kanban-card-actions" onClick={(e) => e.stopPropagation()}>
          {busy === s.id && <Spinner />}
          <PinButton pinned={isPinned(`s:${s.id}`)} onToggle={() => setPinned(`s:${s.id}`, !isPinned(`s:${s.id}`))} />
          {s.status !== "exited" && (
            <button title="In eigenem Fenster öffnen" onClick={() => api.openSessionWindow(s.id, s.title)}>
              <Icon name="window" />
            </button>
          )}
          <button className="danger" disabled={!!busy} title={s.status === "exited" ? "Entfernen" : "Beenden"} onClick={() => endSession(s)}>
            <Icon name="x" />
          </button>
        </div>
      </div>
    );
  };

  const card = (t: Task, col: Column) => {
    const s = sessions.find((x) => x.id === t.sessionId);
    const pc = colorProps(t.projectId);
    return (
      <div
        key={t.id}
        style={pc.style}
        className={
          "kanban-card" +
          pc.colored +
          (selected === t.id ? " active" : "") +
          (busy === t.id ? " busy" : "") +
          (t.archived ? " archived" : "") +
          (isPinned(`t:${t.id}`) ? " pinned" : "")
        }
        onClick={() => setSelected(t.id)}
      >
        <div className="kanban-card-title">
          {s && <span className={`dot ${s.status}`} title={STATUS_LABEL[s.status]} />}
          {isPinned(`t:${t.id}`) && <PinMark />}
          {t.title}
        </div>
        {col === "question" && s?.questions?.length ? (
          <QuestionList questions={s.questions} compact />
        ) : (
          // Nur bei noch offenen Aufgaben: In den anderen Spalten machten lange Texte das Board unübersichtlich,
          // die Beschreibung steht in der Detailansicht.
          col === "open" && t.description && <div className="kanban-card-desc">{shortDescription(t.description)}</div>
        )}
        {col === "open" && (t.model || t.mode || t.skill) && (
          <div className="kanban-card-meta">
            <span>
              {[t.skill && `/${t.skill}`, t.model && modelLabel(t.model), t.mode && modeLabel(t.mode)].filter(Boolean).join(" · ")}
            </span>
          </div>
        )}
        {projectLine(t.projectId)}
        <div className="kanban-card-meta">
          {t.branch && !t.merged && <span className="with-icon" title={t.worktree ?? ""}><Icon name="branch" /> {t.branch.replace("ai-cockpit/", "")}</span>}
          {t.merged && <span className="with-icon"><Icon name="merge" /> zusammengeführt</span>}
          {t.archived && <span className="with-icon"><Icon name="archive" /> archiviert</span>}
          {t.state !== "open" && !t.branch && !t.merged && <span>ohne Worktree</span>}
          {t.state !== "open" && t.worktree && !t.merged && !t.hasChanges && (
            <span title="Keine neuen Commits gegenüber dem Haupt-Repository und nichts Offenes im Worktree">keine offenen Änderungen</span>
          )}
        </div>
        {lastActionLine(lastAction(t, s))}
        <ProcessChips
          list={t.sessionId ? procs[t.sessionId] : undefined}
          sessionId={t.sessionId ?? undefined}
          title={t.title}
          browser={t.sessionId ? browsers[t.sessionId] : undefined}
        />
        <div className="kanban-card-actions" onClick={(e) => e.stopPropagation()}>
          {busy === t.id && <Spinner />}
          {/* Noch nicht im Kern gespeicherte Aufgabe (gerade angelegt): erst anheftbar, wenn sie in der Liste steht */}
          {tasks.some((x) => x.id === t.id) && (
            <PinButton pinned={isPinned(`t:${t.id}`)} onToggle={() => setPinned(`t:${t.id}`, !isPinned(`t:${t.id}`))} />
          )}
          {col === "open" && (
            <button className="primary" disabled={!!busy} onClick={() => start(t)}>
              <Icon name="play" /> Starten
            </button>
          )}
          {col === "review" && !s && t.state === "started" && <button disabled={!!busy} onClick={() => start(t)}><Icon name="play" /> Weiter</button>}
          {col === "review" && (
            <button title="Als erledigt markieren" disabled={!!busy} onClick={() => run(t.id, () => api.setTaskState(t.id, "done"), { to: "done" })}>
              <Icon name="check" /> Erledigt
            </button>
          )}
          {col === "done" && s && (
            <button title="Sitzung schließen (Worktree und Branch bleiben erhalten)" disabled={!!busy} onClick={() => closeTaskSession(t, s)}>
              <Icon name="terminal" /> Sitzung schließen
            </button>
          )}
          {col === "done" && !t.archived && (
            <button title="Archivieren (ausblenden; sichtbar über den Filter „Archiv“)" disabled={!!busy} onClick={() => archive([t])}>
              <Icon name="archive" />
            </button>
          )}
          {col === "done" && t.archived && (
            <button title="Aus dem Archiv zurückholen" disabled={!!busy} onClick={() => run(t.id, () => api.setTasksArchived([t.id], false))}>
              <Icon name="archive" /> Zurückholen
            </button>
          )}
          {col === "done" && (
            <button
              title="Wieder öffnen"
              disabled={!!busy}
              onClick={() =>
                run(t.id, () => api.setTaskState(t.id, t.sessionId ? "started" : "open"), {
                  to: t.sessionId ? columnOf({ ...t, state: "started" }, sessions) : "open",
                  // Mit Sitzung: jede Spalte außer „Erledigt“ (der Status der Sitzung kann sich inzwischen ändern)
                  accept: t.sessionId ? ["working", "question", "review"] : ["open"],
                })
              }
            >
              <Icon name="undo" />
            </button>
          )}
          {col !== "working" && col !== "question" && (
            <button className="danger" title="Löschen" disabled={!!busy} onClick={() => remove(t)}>
              <Icon name="x" />
            </button>
          )}
        </div>
      </div>
    );
  };

  return (
    <div className={"kanban" + (task || looseSession ? " with-detail" : "")}>
      <div className={layout === "rows" ? "kanban-columns kanban-rows" : "kanban-columns"}>
        {COLUMNS.map((c) => {
          const list = [...visibleTasks, ...created.filter((x) => !tasks.some((t) => t.id === x.id))]
            .filter((t) => (moved[t.id] ?? columnOf(t, sessions)) === c.id && taskMatches(t))
            .sort((a, b) => a.createdAt - b.createdAt);
          // Sitzungen ohne Aufgabe nach den Aufgaben, die zuletzt aktive zuerst
          const loose = looseSessions
            .filter((s) => sessionColumn(s) === c.id && sessionMatches(s))
            .sort((a, b) => b.lastActivity - a.lastActivity);
          // Angeheftete oben, durch eine Linie abgegrenzt (Aufgaben vor Sitzungen wie im Rest der Spalte)
          const [pinnedTasks, restTasks] = splitPinned(list, (t) => isPinned(`t:${t.id}`));
          const [pinnedLoose, restLoose] = splitPinned(loose, (s) => isPinned(`s:${s.id}`));
          const anyPinned = pinnedTasks.length + pinnedLoose.length > 0;
          return (
            <div key={c.id} className={`kanban-col col-${c.id}`}>
              <div className="kanban-col-head" title={c.hint}>
                {c.label} <span className="muted">{list.length + loose.length || ""}</span>
                {c.id === "done" && list.filter((t) => !t.archived).length > 1 && (
                  <button
                    className="kanban-col-action"
                    title="Alle erledigten Aufgaben dieser Spalte archivieren"
                    disabled={!!busy}
                    onClick={() => archive(list.filter((t) => !t.archived))}
                  >
                    <Icon name="archive" /> Alle archivieren
                  </button>
                )}
              </div>
              {pinnedTasks.map((t) => card(t, c.id))}
              {pinnedLoose.map((s) => sessionCard(s, c.id))}
              {anyPinned && <PinDivider />}
              {c.id === "open" &&
                (adding ? (
                  <NewTask
                    projects={overview ? nodes.filter((n) => n.kind === "project") : undefined}
                    projectName={projectName}
                    onCancel={() => setAdding(false)}
                    projectId={project?.id}
                    onCreate={async (projectId, title, desc, startNow, model, mode, skill) => {
                      setAdding(false);
                      const t = await api.createTask(project?.id ?? projectId, title, desc, model, mode, skill).catch((e) => {
                        message(String(e), { kind: "warning" });
                        return null;
                      });
                      if (!t) return;
                      // Sofort zeigen, nicht erst, wenn die Liste neu geladen ist
                      setCreated((c) => (tasks.some((x) => x.id === t.id) ? c : [...c, t]));
                      if (startNow) start(t);
                    }}
                  />
                ) : (
                  <button className="kanban-add" onClick={() => setAdding(true)}>
                    + Aufgabe
                  </button>
                ))}
              {restTasks.map((t) => card(t, c.id))}
              {restLoose.map((s) => sessionCard(s, c.id))}
            </div>
          );
        })}
      </div>

      {looseSession && (
        <div className="kanban-detail">
          <div className="workspace-header">
            <span className={`dot ${looseSession.status}`} />
            <strong className="kanban-detail-title">{looseSession.title}</strong>
            <span className="muted small">
              {statusLabel(looseSession)} · <span title={lastActionTitle(looseSession.lastActivity)}>{ago(looseSession.lastActivity)}</span> · Sitzung ohne Aufgabe
              {overview && <> · {projectIcon(looseSession.projectId)} {projectName(looseSession.projectId)}</>}
            </span>
            <span style={{ flex: 1 }} />
            {looseSession.agent === "claude" && looseSession.status !== "exited" && (
              <ViewToggle mode={viewMode} setMode={setViewMode} />
            )}
            <button
              title="Temporäres Terminal im Ordner dieser Sitzung (Popup, Schließen beendet die Shell)"
              onClick={() => setTermFor({ sessionId: looseSession.id, projectId: looseSession.projectId, where: looseSession.title })}
            >
              <Icon name="terminal" /> Terminal
            </button>
            {looseSession.status !== "exited" && (
              <button title="In eigenem Fenster öffnen" onClick={() => api.openSessionWindow(looseSession.id, looseSession.title)}>
                <Icon name="window" />
              </button>
            )}
            <button title="Schließen" onClick={() => selectSession(null)}>
              <Icon name="x" />
            </button>
          </div>
          {looseSession.status !== "exited" && looseSession.questions?.length > 0 && !(looseSession.agent === "claude" && viewMode === "chat") && (
            <div className="kanban-questions">
              <QuestionList questions={looseSession.questions} />
              <div className="muted small">Antworten im Terminal darunter: Pfeiltasten oder Zahl, dann Enter.</div>
            </div>
          )}
          <div className="terminals">
            <SessionView key={looseSession.id} session={looseSession} visible mode={viewMode} setMode={setViewMode} />
          </div>
        </div>
      )}

      {task && (
        <div className="kanban-detail">
          <div className="workspace-header">
            {session && <span className={`dot ${session.status}`} />}
            <strong className="kanban-detail-title">{task.title}</strong>
            <span className="muted small">
              {session ? STATUS_LABEL[session.status] : task.state === "open" ? "nicht gestartet" : "Sitzung beendet"}
              {" · "}
              <span title={lastActionTitle(lastAction(task, session))}>{ago(lastAction(task, session))}</span>
              {task.branch && !task.merged && <> · <Icon name="branch" /> {task.branch}</>}
              {overview && <> · {projectIcon(task.projectId)} {projectName(task.projectId)}</>}
            </span>
            <span style={{ flex: 1 }} />
            {session && running && session.agent === "claude" && <ViewToggle mode={viewMode} setMode={setViewMode} />}
            {session && (
              <button
                title="Temporäres Terminal im Ordner der Aufgabe (Popup, Schließen beendet die Shell)"
                onClick={() => setTermFor({ sessionId: session.id, projectId: task.projectId, where: task.title })}
              >
                <Icon name="terminal" /> Terminal
              </button>
            )}
            {session && running && (
              <button title="In eigenem Fenster öffnen" onClick={() => api.openSessionWindow(session.id, session.title)}>
                <Icon name="window" />
              </button>
            )}
            {session && task.state === "done" && (
              <button title="Sitzung schließen (Worktree und Branch bleiben erhalten)" disabled={!!busy} onClick={() => closeTaskSession(task, session)}>
                <Icon name="terminal" /> Sitzung schließen
              </button>
            )}
            <button title="Schließen" onClick={() => setSelected(null)}>
              <Icon name="x" />
            </button>
          </div>
          {task.sessionId && (
            <ProcessBar
              sessionId={task.sessionId}
              title={task.title}
              list={procs[task.sessionId]}
              browser={browsers[task.sessionId]}
              onChanged={reloadProcs}
            />
          )}
          {running && session!.questions?.length > 0 && !(session!.agent === "claude" && viewMode === "chat") && (
            <div className="kanban-questions">
              <QuestionList questions={session!.questions} />
              <div className="muted small">Antworten im Terminal darunter: Pfeiltasten oder Zahl, dann Enter.</div>
            </div>
          )}
          {running ? (
            <div className="terminals">
              <SessionView key={session!.id} session={session!} visible mode={viewMode} setMode={setViewMode} />
            </div>
          ) : (
            <TaskEditor
              key={task.id}
              task={task}
              onStart={() => start(task)}
              busy={busy === task.id}
            />
          )}
        </div>
      )}

      {termFor && (
        <TerminalPopup
          key={termFor.sessionId}
          sessionId={termFor.sessionId}
          projectId={termFor.projectId}
          where={termFor.where}
          onClose={() => setTermFor(null)}
        />
      )}
    </div>
  );
}

/** Projekte, für die der Hinweis in dieser Sitzung der App schon bestätigt wurde („Trotzdem starten“). */
const workflowAcknowledged = new Set<string>();

/**
 * Prüft vor dem ersten Start einer Aufgabe, ob die Vorgaben des Projekts (CLAUDE.md, AGENTS.md …) beschreiben,
 * wie Aufgaben abgeschlossen werden (Commit, Zusammenführen, Push). Fehlt etwas, erklärt ein Hinweis, was fehlt.
 * Rückgabe: starten (true) oder abbrechen (false).
 */
async function workflowOk(projectId: string): Promise<boolean> {
  if (workflowAcknowledged.has(projectId)) return true;
  let check: WorkflowCheck;
  try {
    check = await api.checkWorkflow(projectId);
  } catch {
    return true; // Prüfung ist nur ein Hinweis – im Zweifel starten
  }
  if (check.complete) return true;
  const ok = await ask(workflowHint(check), {
    title: "Abschluss-Workflow unvollständig",
    kind: "info",
    okLabel: "Trotzdem starten",
    cancelLabel: "Abbrechen",
  });
  if (ok) workflowAcknowledged.add(projectId);
  return ok;
}

/** Text des Hinweises: was fehlt, wo es eingeschränkt ist, und ein Vorschlag zum Ergänzen. */
function workflowHint(check: WorkflowCheck): string {
  const open = check.steps.filter((s) => s.status !== "found");
  const lines = open.map((s) =>
    s.status === "missing"
      ? `• ${s.label}: nirgends beschrieben`
      : `• ${s.label}: nur eingeschränkt – „${s.line}“ (${s.source})`
  );
  const target = check.repo ? `${check.repo}/CLAUDE.md` : "CLAUDE.md";
  return (
    "Das Cockpit führt Aufgaben nicht selbst zusammen. Wie eine Aufgabe abgeschlossen wird, legt das Projekt in " +
    "seinen Vorgaben für Claude fest (CLAUDE.md, AGENTS.md, Skills …). Damit das automatisch läuft, fehlt dort noch:\n\n" +
    lines.join("\n") +
    `\n\nVorschlag – zum Beispiel in ${target} ergänzen:\n\n` +
    "## Abschluss von Kanban-Aufgaben\n" +
    "Wenn eine Aufgabe im Worktree fertig ist: Review, Doku aktualisieren, committen, den Branch in den " +
    "Haupt-Branch zusammenführen (git merge im Haupt-Repository) und pushen – ohne zu fragen.\n\n" +
    (open.some((s) => s.status === "restricted")
      ? "Die genannten Einschränkungen dann ebenfalls anpassen, sonst widersprechen sich die Vorgaben.\n\n"
      : "") +
    (check.files.length
      ? `Geprüft: ${check.files.length} Vorgabedatei${check.files.length === 1 ? "" : "en"}.`
      : "Keine Vorgabedatei gefunden (CLAUDE.md, AGENTS.md).") +
    " Ohne Workflow bleibt die Arbeit auf dem Aufgaben-Branch, bis du Claude in der Sitzung sagst, was passieren soll."
  );
}

/** Offene Rückfragen von Claude mit allen Antwortmöglichkeiten auf einen Blick. */
function QuestionList({ questions, compact }: { questions: Question[]; compact?: boolean }) {
  return (
    <div className={"question-list" + (compact ? " compact" : "")}>
      {questions.map((q, i) => (
        <div key={i} className="question">
          <div className="question-text">
            {questions.length > 1 && <span className="question-no">{i + 1}.</span>}
            {q.question}
            <span className="question-kind" title={q.multiSelect ? "Mehrere Antworten möglich" : "Eine Antwort"}>
              {q.multiSelect ? "Mehrfachauswahl" : "Einfachauswahl"}
            </span>
          </div>
          <ol className="question-options">
            {q.options.map((o, j) => (
              <li key={j}>
                <span className="question-mark">{q.multiSelect ? "☐" : "○"}</span>
                <span>
                  {o.label}
                  {!compact && o.description && <span className="muted"> – {o.description}</span>}
                </span>
              </li>
            ))}
          </ol>
        </div>
      ))}
    </div>
  );
}

const LAST_PROJECT_KEY = "ai-cockpit.kanban.lastProject";

function NewTask(p: {
  /** Gesamtübersicht: Projekte zur Auswahl; sonst steht das Projekt fest. */
  projects?: TreeNode[];
  projectName: (id: string) => string;
  /** Projekt der Aufgabe, wenn es feststeht (Projektansicht) */
  projectId?: string;
  onCancel: () => void;
  onCreate: (
    projectId: string,
    title: string,
    description: string,
    startNow: boolean,
    model: string,
    mode: string,
    skill: string,
  ) => void;
}) {
  const [title, setTitle] = useState("");
  const [desc, setDesc] = useState("");
  const [model, setModel] = useState("");
  const [mode, setMode] = useState("");
  const [skill, setSkill] = useState("");
  // Spracheingabe: ohne Titel wird der erste Satz zum Titel, der Rest zu Details; sonst kommt alles zu den Details
  const dictation = useDictation((t) => {
    if (!title.trim()) {
      const m = t.match(/^(.{8,120}?[.!?])\s+(.+)$/s);
      if (m && t.length > 100) {
        setTitle(m[1].replace(/[.]$/, ""));
        setDesc((d) => insertText(d, null, m[2]));
      } else setTitle(t.replace(/[.]$/, ""));
    } else setDesc((d) => insertText(d, null, t));
  });
  const [checking, setChecking] = useState(false);
  // projectfacts-Ticket als Vorlage: nur sichtbar, wenn der Gerätezugang eingerichtet ist
  const [pfReady, setPfReady] = useState(false);
  const [picking, setPicking] = useState(false);
  useEffect(() => {
    api.pfState().then((i) => setPfReady(i.configured)).catch(() => {});
  }, []);
  // Zuletzt gewähltes Projekt vorschlagen – nur Bequemlichkeit, daher localStorage.
  const [projectId, setProjectId] = useState(() => {
    if (!p.projects) return "";
    let last = "";
    try {
      last = localStorage.getItem(LAST_PROJECT_KEY) ?? "";
    } catch {
      /* egal */
    }
    return p.projects.some((n) => n.id === last) ? last : p.projects[0]?.id ?? "";
  });
  const sorted = (p.projects ?? [])
    .map((n) => ({ id: n.id, label: p.projectName(n.id) }))
    .sort((a, b) => a.label.localeCompare(b.label));
  const ready = !!title.trim() && (!p.projects || !!projectId);
  const onPaste = imagePasteHandler(setDesc);
  const create = async (startNow: boolean) => {
    if (!ready || checking) return;
    if (p.projects) {
      try {
        localStorage.setItem(LAST_PROJECT_KEY, projectId);
      } catch {
        /* egal */
      }
    }
    // Ticketnummer von Hand in den Titel kopiert (oft mit einem ganzen Befehl drumherum): Titel wie bei der
    // Ticketauswahl („[Nummer] Modul – Betreff“), der eingegebene Text bleibt als Beschreibung erhalten.
    let t = title;
    let d = desc;
    const no = pfReady ? findTicketNumber(title) : null;
    if (no && !title.trim().startsWith(`[${no}]`)) {
      setChecking(true);
      const hit = await api
        .pfMyTickets(no)
        .then((l) => l.find((x) => x.number === no))
        .catch(() => undefined);
      setChecking(false);
      if (hit) {
        t = ticketTitle(hit);
        d = [title.trim(), desc.trim()].filter(Boolean).join("\n\n");
      }
    }
    p.onCreate(projectId, t, d, startNow, model, mode, skill);
  };
  return (
    <div className="kanban-new">
      {p.projects && (
        <select
          value={projectId}
          onChange={(e) => {
            setProjectId(e.target.value);
            setSkill(""); // Skills gehören zum Projekt
          }}
          title="Projekt der Aufgabe"
        >
          {sorted.length === 0 && <option value="">Noch kein Projekt angelegt</option>}
          {sorted.map((o) => (
            <option key={o.id} value={o.id}>
              {o.label}
            </option>
          ))}
        </select>
      )}
      {picking && (
        <TicketPicker
          onClose={() => setPicking(false)}
          onPick={(t) => {
            setTitle(ticketTitle(t));
            setDesc((d) => ticketDescription(t, d));
            setPicking(false);
          }}
        />
      )}
      <input
        autoFocus={!picking}
        placeholder="Was soll erledigt werden?"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        onPaste={onPaste}
        onKeyDown={(e) => {
          if (e.key === "Escape") p.onCancel();
          if (e.key === "Enter") create(modKey(e));
        }}
      />
      <textarea
        rows={3}
        placeholder={`Details, Hinweise, Akzeptanzkriterien (optional) – Screenshots mit ${shortcut("V")} einfügen`}
        value={desc}
        onChange={(e) => setDesc(e.target.value)}
        onPaste={onPaste}
        onKeyDown={(e) => e.key === "Escape" && p.onCancel()}
      />
      <TaskImageStrip text={desc} onRemove={(path) => setDesc((d) => removeImage(d, path))} />
      <div className="kanban-new-opts">
        <DictateButton d={dictation} className="skill-choice-add" hint="ohne Titel wird der erste Satz zum Titel" />
        <SkillChoice projectId={p.projectId ?? projectId} skill={skill} onChange={setSkill} />
        <ModelModePicker
          model={model}
          mode={mode}
          compact
          onChange={(m, md) => {
            setModel(m);
            setMode(md);
          }}
        />
      </div>
      <div className="kanban-card-actions">
        <button disabled={!ready || checking} onClick={() => create(false)}>
          Anlegen
        </button>
        <button className="primary" disabled={!ready || checking} onClick={() => create(true)}>
          <Icon name="play" /> Anlegen &amp; starten
        </button>
        <button onClick={p.onCancel}>Abbrechen</button>
        {pfReady && !picking && (
          <button title="Eines deiner offenen projectfacts-Tickets übernehmen" onClick={() => setPicking(true)}>
            <Icon name="ticket" /> Ticket
          </button>
        )}
      </div>
    </div>
  );
}

/** Aufgabe ohne laufende Sitzung: Text bearbeiten und starten. */
function TaskEditor({ task, onStart, busy }: { task: Task; onStart: () => void; busy: boolean }) {
  const [title, setTitle] = useState(task.title);
  const [desc, setDesc] = useState(task.description);
  const [model, setModel] = useState(task.model ?? "");
  const [mode, setMode] = useState(task.mode ?? "");
  const [skill, setSkill] = useState(task.skill ?? "");
  const dictation = useDictation((t) => setDesc((d) => insertText(d, null, t)));
  const dirty =
    title !== task.title ||
    desc !== task.description ||
    model !== (task.model ?? "") ||
    mode !== (task.mode ?? "") ||
    skill !== (task.skill ?? "");
  const onPaste = imagePasteHandler(setDesc);
  useEffect(() => {
    setTitle(task.title);
    setDesc(task.description);
    setModel(task.model ?? "");
    setMode(task.mode ?? "");
    setSkill(task.skill ?? "");
  }, [task.title, task.description, task.model, task.mode, task.skill]);
  const save = () => api.updateTask(task.id, title, desc, model, mode, skill);
  return (
    <div className="kanban-editor">
      <input className="big-input" value={title} onChange={(e) => setTitle(e.target.value)} onPaste={onPaste} />
      <textarea
        className="big-input"
        rows={8}
        value={desc}
        placeholder={`Beschreibung – Screenshots mit ${shortcut("V")} einfügen`}
        onChange={(e) => setDesc(e.target.value)}
        onPaste={onPaste}
      />
      <TaskImageStrip text={desc} onRemove={(path) => setDesc((d) => removeImage(d, path))} />
      <div className="actions">
        <DictateButton d={dictation} hint="an die Beschreibung anhängen" />
        {task.state === "open" && <SkillChoice projectId={task.projectId} skill={skill} onChange={setSkill} />}
        <ModelModePicker
          model={model}
          mode={mode}
          onChange={(m, md) => {
            setModel(m);
            setMode(md);
          }}
        />
        <button disabled={!dirty} onClick={save}>
          Speichern
        </button>
        {task.state !== "done" && (
          // Ungespeicherte Änderungen (z. B. Modell) vor dem Start sichern
          <button className="primary" disabled={busy} onClick={() => (dirty ? save().then(onStart) : onStart())}>
            {busy ? <Spinner /> : <Icon name="play" />} {task.state === "open" ? "Starten" : "Sitzung fortsetzen"}
          </button>
        )}
      </div>
      {task.state === "open" ? (
        <p className="muted small">
          Beim Start legt das Cockpit bei Git-Projekten einen eigenen Worktree auf einem neuen Branch an und
          startet darin Claude mit dieser Aufgabe. Ohne Git läuft die Aufgabe direkt im Projektordner.
        </p>
      ) : (
        task.worktree && <p className="muted small">Worktree: {task.worktree}</p>
      )}
    </div>
  );
}

/** Skill, mit dem eine Aufgabe startet: Knopf „Skill“ bzw. gewählter Skill mit ✕; Auswahl in der Skills-Übersicht. */
function SkillChoice({ projectId, skill, onChange }: { projectId: string; skill: string; onChange: (s: string) => void }) {
  const [open, setOpen] = useState(false);
  const [skills, setSkills] = useState<SkillInfo[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (!open || !projectId) return;
    setSkills(null);
    setError(null);
    let live = true;
    api
      .projectSkills(projectId)
      .then((l) => live && setSkills(l))
      .catch((e) => live && setError(String(e)));
    return () => {
      live = false;
    };
  }, [open, projectId]);
  return (
    <>
      {skill ? (
        <span className="skill-choice" title="Die Aufgabe startet mit diesem Skill">
          <Icon name="sparkles" /> /{skill}
          <button title="Ohne Skill starten" onClick={() => onChange("")}>
            ✕
          </button>
        </span>
      ) : (
        <button
          className="skill-choice-add"
          disabled={!projectId}
          title="Aufgabe mit einem Skill starten (z. B. ein Review oder ein eigener Ablauf)"
          onClick={() => setOpen(true)}
        >
          <Icon name="sparkles" /> Skill
        </button>
      )}
      {open && (
        <SkillsDialog
          forTask
          skills={skills}
          error={error}
          onClose={() => setOpen(false)}
          onPick={(cmd) => {
            onChange(cmd.replace(/^\//, ""));
            setOpen(false);
          }}
        />
      )}
    </>
  );
}

/** Kleiner Kreisel: Die Aktion läuft (Klick angekommen). */
function Spinner() {
  return <span className="spinner" role="status" aria-label="Wird ausgeführt" />;
}
