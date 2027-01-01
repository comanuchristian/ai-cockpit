import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open, ask } from "@tauri-apps/plugin-dialog";
import {
  api,
  Agent,
  ArchiveEntry,
  ArchivePlan,
  ago,
  DAY,
  lastAction,
  lastActionTitle,
  newId,
  nowSec,
  nodePath,
  SessionInfo,
  shortPath,
  Task,
  statusLabel,
  TreeNode,
  ProjectDrive,
} from "./api";
import { Sidebar } from "./Sidebar";
import { usePeers } from "./peers";
import { PeerView } from "./PeerView";
import { TerminalView } from "./TerminalView";
import { SessionView, useViewMode, ViewToggle } from "./SessionView";
import { ModelModePicker } from "./StartOptions";
import { ProjectWizard, WizardResult } from "./ProjectWizard";
import { SettingsDialog } from "./SettingsDialog";
import { onStatusChange, rememberStatuses } from "./notify";
import { ArchiveDialog } from "./ArchiveDialog";
import { ArchivePanel } from "./ArchivePanel";
import { KanbanBoard, KanbanLayout, loadKanbanLayout, loadShowArchived, saveKanbanLayout, saveShowArchived } from "./KanbanBoard";
import { SessionTitle } from "./SessionTitle";
import { UpdateDialog } from "./UpdateDialog";
import { useUpdate } from "./update";
import { useSettings } from "./theme";
import { voiceLanguage, voiceModel } from "./voice";
import { WhatsNewDialog } from "./WhatsNewDialog";
import { RELEASES, releasesBetween, WhatsNewRelease } from "./whatsnew";

/** „office“ (Büro) gibt es nur in der Gesamtübersicht */
type ViewMode = "list" | "kanban" | "office";
const VIEW_KEY = "ai-cockpit.views";
/** Schlüssel der Gesamtübersicht in `views` (statt einer Projekt-ID). */
const OVERVIEW = "__overview__";

/** Ansicht je Projekt (Liste/Kanban) merken – nur eine Bequemlichkeit, daher localStorage. */
function loadViews(): Record<string, ViewMode> {
  try {
    return JSON.parse(localStorage.getItem(VIEW_KEY) ?? "{}");
  } catch {
    return {};
  }
}
/** Büro-Ansicht: auch Projekte ohne Sitzung zeigen? Bequemlichkeit, daher localStorage (Standard: an). */
const EMPTY_ROOMS_KEY = "ai-cockpit.officeEmptyRooms";
function loadEmptyRooms(): boolean {
  try {
    return localStorage.getItem(EMPTY_ROOMS_KEY) !== "0";
  } catch {
    return true;
  }
}
/** Zuletzt gewählte Sitzung je Projekt, damit ein Klick aufs Projekt sie gleich wieder zeigt. */
const LAST_SESSION_KEY = "ai-cockpit.lastSession";
function loadLastSessions(): Record<string, string> {
  try {
    return JSON.parse(localStorage.getItem(LAST_SESSION_KEY) ?? "{}");
  } catch {
    return {};
  }
}
import "./App.css";
import { modKey, shortcut } from "./platform";
import { Icon } from "./Icons";
import { PinButton, PinDivider, PinMark, sessionPinKey, splitPinned, usePins } from "./pins";
import { matchesTerms, ProjectHits, projectHits, SearchBox, searchTerms } from "./search";
import { ProjectIcon, refreshProjectLogos } from "./ProjectIcon";
import { effectiveColor } from "./colors";
import { OfficeView } from "./OfficeView";
import { ColorSwatches } from "./ColorPicker";

const params = new URLSearchParams(window.location.search);
const windowSessionId = params.get("session");
/** Rufname wurde in dieser Sitzung schon einmal geschaltet (dann auch „aus“ an den Kern melden) */
let wakeTouched = false;

function StatusDot({ s }: { s: SessionInfo }) {
  // Terminals melden keinen Status: eigenes Zeichen statt „startet“.
  const cls = s.agent === "shell" && s.status !== "exited" ? "shell" : s.status;
  return <span className={`dot ${cls}`} title={statusLabel(s)} />;
}

/** Temporäres Terminal: per Button (oder ⌘J / Strg+J) ein- und ausklappbar, nicht in der Übersicht. */
interface TempTerminal {
  id: string;
  projectId: string;
  /** Wo es geöffnet wurde (Sitzung oder Projekt), nur zur Anzeige */
  where: string;
}

export default function App() {
  const [nodes, setNodes] = useState<TreeNode[]>([]);
  const [sessions, setSessions] = useState<SessionInfo[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [activeSession, setActiveSession] = useState<string | null>(windowSessionId);
  /** Sitzung, deren Titel gerade bearbeitet wird; „row:“/„head:“ unterscheidet Liste und Kopfzeile. */
  const [renaming, setRenaming] = useState<string | null>(null);
  const [, setTick] = useState(0);
  // undefined = Assistent zu; sonst vorausgewählter Bereich
  const [wizardParent, setWizardParent] = useState<string | null | undefined>(undefined);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [updateOpen, setUpdateOpen] = useState(false);
  // Chat oder Terminal für Claude-Sitzungen (gilt überall, gespeichert)
  const [viewMode, setViewMode] = useViewMode();
  // Modell/Modus für „Sitzung starten“ (freiwillig, leer = Standard von Claude Code)
  const [startModel, setStartModel] = useState("");
  const [startMode, setStartMode] = useState("");
  // Update-Prüfung nur im Hauptfenster
  const update = useUpdate(!windowSessionId);
  // Sprachassistent freihändig: Zuhörer im Kern passend zur Einstellung ein-/ausschalten (nur Hauptfenster)
  const settings = useSettings();
  useEffect(() => {
    if (windowSessionId) return;
    if (!settings.assistantWake && !wakeTouched) return; // beim Start nichts tun, wenn aus
    wakeTouched = true;
    // Klappt das Einschalten nicht (offline, Sprachmodell noch nicht geladen), jede Minute wieder versuchen
    let timer: ReturnType<typeof setTimeout> | undefined;
    let gone = false;
    const start = () =>
      api
        .assistantWake(settings.assistantWake, settings.assistantWakeName, voiceModel(), voiceLanguage())
        .then((r) => {
          if (!gone && settings.assistantWake && r.error) timer = setTimeout(start, 60_000);
        })
        .catch(() => {});
    start();
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  }, [settings.assistantWake, settings.assistantWakeName]);
  // Popup „Neu in Version X“: einmalig nach einem Update, nur im Hauptfenster
  const [whatsNew, setWhatsNew] = useState<WhatsNewRelease[] | null>(null);
  useEffect(() => {
    if (windowSessionId) return;
    api
      .whatsNew()
      .then(({ current, since }) => {
        const list = since ? releasesBetween(since, current) : [];
        if (list.length) setWhatsNew(list);
        // Nichts zu zeigen (z. B. Version ohne Einträge): trotzdem merken, sonst fragt jeder Start erneut
        else if (since) api.whatsNewSeen().catch(() => {});
      })
      .catch(() => {});
  }, []);
  const closeWhatsNew = () => {
    setWhatsNew(null);
    api.whatsNewSeen().catch(() => {});
  };
  // Andere Rechner (peers.rs): ausgewählter Rechner statt Übersicht/Projekt, null = dieser hier
  const peers = usePeers(!windowSessionId);
  const [peerId, setPeerId] = useState<string | null>(null);
  const peer = peers.find((p) => p.id === peerId) ?? null;
  const [archive, setArchive] = useState<ArchiveEntry[]>([]);
  const [tasks, setTasks] = useState<Task[]>([]);
  /** Projekte mit Ordnern auf externen Laufwerken (siehe drives.rs) */
  const [drives, setDrives] = useState<Record<string, ProjectDrive>>({});
  const [views, setViews] = useState<Record<string, ViewMode>>(loadViews);
  /** Kanban als Säulen (nebeneinander) oder Balken (untereinander) – gilt für alle Boards */
  const [kanbanLayout, setKanbanLayoutState] = useState<KanbanLayout>(loadKanbanLayout);
  /** Filter „Archiv“: archivierte Aufgaben in den Boards zeigen – gilt für alle Boards */
  const [showArchived, setShowArchivedState] = useState(loadShowArchived);
  const toggleShowArchived = () =>
    setShowArchivedState((v) => {
      saveShowArchived(!v);
      return !v;
    });
  const [emptyRooms, setEmptyRooms] = useState(loadEmptyRooms);
  const toggleEmptyRooms = () => {
    setEmptyRooms(!emptyRooms);
    try {
      localStorage.setItem(EMPTY_ROOMS_KEY, emptyRooms ? "0" : "1");
    } catch {
      /* egal */
    }
  };
  const setKanbanLayout = (l: KanbanLayout) => {
    setKanbanLayoutState(l);
    saveKanbanLayout(l);
  };
  const setView = (projectId: string, v: ViewMode) => {
    const next = { ...views, [projectId]: v };
    setViews(next);
    try {
      localStorage.setItem(VIEW_KEY, JSON.stringify(next));
    } catch {
      /* egal */
    }
  };
  // Offener Archiv-Dialog: neue Archivierung einer Sitzung oder Bearbeiten eines Eintrags
  const [archiveTarget, setArchiveTarget] = useState<
    { session: SessionInfo } | { entry: ArchiveEntry } | null
  >(null);

  const [temp, setTemp] = useState<TempTerminal | null>(null);
  const [tempOpen, setTempOpen] = useState(false);
  const toggleTempRef = useRef<() => void>(() => {});
  /** Suche in Liste und Kanban (gilt für alle Ansichten, nur im Speicher) */
  const [search, setSearch] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);

  // ⌘, (Windows: Strg+,) öffnet die Einstellungen, ⌘J (Strg+J) das temporäre Terminal.
  // In der Capture-Phase, damit das Terminal die Taste nicht vorher schluckt.
  useEffect(() => {
    if (windowSessionId) return;
    const onKey = (e: KeyboardEvent) => {
      if (modKey(e) && e.key === ",") {
        e.preventDefault();
        setSettingsOpen(true);
      } else if (modKey(e) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "j") {
        e.preventDefault();
        e.stopPropagation();
        toggleTempRef.current();
      } else if (modKey(e) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "f" && searchRef.current) {
        // ⌘F (Strg+F): Suchfeld der Liste bzw. des Kanbans
        e.preventDefault();
        e.stopPropagation();
        searchRef.current.focus();
        searchRef.current.select();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  // Shell im temporären Terminal beendet (z. B. mit `exit`): Bereich schließen.
  useEffect(() => {
    if (!temp) return;
    const id = temp.id;
    const un = listen<SessionInfo>("session-status", (e) => {
      if (e.payload.id !== id || e.payload.status !== "exited") return;
      setTemp(null);
      setTempOpen(false);
      api.closeSession(id).catch(() => {});
    });
    return () => {
      un.then((u) => u());
    };
  }, [temp?.id]);

  // Gewählte Sitzung je Projekt merken (Projekt-ID → Sitzungs-ID).
  const lastSessionRef = useRef<Record<string, string>>(loadLastSessions());
  useEffect(() => {
    const s = sessions.find((x) => x.id === activeSession);
    if (!s || lastSessionRef.current[s.projectId] === s.id) return;
    // Einträge gelöschter Projekte fallen beim Schreiben weg, damit die Liste nicht wächst.
    const next: Record<string, string> = { [s.projectId]: s.id };
    for (const [pid, sid] of Object.entries(lastSessionRef.current))
      if (pid !== s.projectId && nodes.some((n) => n.id === pid)) next[pid] = sid;
    lastSessionRef.current = next;
    try {
      localStorage.setItem(LAST_SESSION_KEY, JSON.stringify(lastSessionRef.current));
    } catch {
      /* egal */
    }
  }, [activeSession, sessions, nodes]);

  /** Sitzung, die das sichtbare Kanban-Board öffnen soll (Menüleiste, Sprachassistent); das Board nimmt sie ab */
  const [reveal, setReveal] = useState<string | null>(null);
  /** Sitzung von außen zeigen, egal welche Ansicht gerade offen ist: Steht ein anderes Projekt da, dorthin wechseln. */
  const revealSession = (id: string) => {
    setPeerId(null);
    const s = sessions.find((x) => x.id === id);
    const sel = nodes.find((n) => n.id === selectedId);
    const elsewhere = !!s && sel?.kind === "project" && sel.id !== s.projectId;
    if (elsewhere) setSelectedId(s.projectId);
    const view = sel?.kind === "group" ? "list" : views[sel ? (elsewhere ? s.projectId : sel.id) : OVERVIEW];
    setReveal(view === "kanban" ? id : null);
    setActiveSession(id);
  };
  const revealRef = useRef(revealSession);
  revealRef.current = revealSession;

  // Für Ereignis-Handler, die nur einmal angemeldet werden
  const activeRef = useRef(activeSession);
  activeRef.current = activeSession;

  // Nur die Antwort der jüngsten Anfrage übernehmen (wie bei den Aufgaben): Eine überholte Liste würde eine
  // gerade gestartete Sitzung wieder entfernen, und ihre Kanban-Karte spränge zwischen den Spalten.
  const sessionsSeq = useRef(0);
  const refreshSessions = useCallback(() => {
    const seq = ++sessionsSeq.current;
    return api.listSessions().then((list) => {
      if (seq !== sessionsSeq.current) return;
      rememberStatuses(list);
      setSessions(list);
    });
  }, []);

  useEffect(() => {
    api.getNodes().then((list) => {
      setNodes(list);
      // Noch nichts angelegt: direkt mit dem Assistenten beginnen.
      if (list.length === 0) setWizardParent(null);
    });
    refreshSessions();
    const refreshArchive = () => api.listArchive().then(setArchive).catch(() => {});
    refreshArchive();
    const u4 = listen("archive-changed", refreshArchive);
    // Antworten können sich überholen (mehrere „tasks-changed“ kurz hintereinander, Git braucht
    // unterschiedlich lange): nur die Antwort der jüngsten Anfrage übernehmen, sonst springt eine
    // Karte nach einem Klick zurück.
    let tasksSeq = 0;
    const refreshTasks = () => {
      const seq = ++tasksSeq;
      api.listTasks().then((t) => seq === tasksSeq && setTasks(t)).catch(() => {});
    };
    refreshTasks();
    const u6 = listen("tasks-changed", refreshTasks);
    // Ändert sich, welche Laufwerke fehlen, Logos neu suchen: Bei getrenntem Laufwerk war keins zu finden.
    let lastMissing: string | null = null;
    const refreshDrives = () =>
      api
        .driveStatus()
        .then((d) => {
          const missing = JSON.stringify(Object.values(d).flatMap((x) => x.missing).sort());
          if (lastMissing !== null && missing !== lastMissing) refreshProjectLogos();
          lastMissing = missing;
          setDrives(d);
        })
        .catch(() => {});
    refreshDrives();
    const u7 = listen("drives-changed", refreshDrives);
    // Klick auf eine Wiedervorlage im Menüleisten-Menü
    const u5 = listen("show-overview", () => {
      setPeerId(null);
      setSelectedId(null);
    });
    const u1 = listen("sessions-changed", refreshSessions);
    const u2 = listen<SessionInfo>("session-status", (e) => {
      // Mitteilungen nur aus dem Hauptfenster, sonst kämen sie doppelt.
      if (!windowSessionId) onStatusChange(e.payload, activeRef.current);
      setSessions((prev) => prev.map((s) => (s.id === e.payload.id ? e.payload : s)));
    });
    // Klick auf eine Sitzung im Menüleisten-Menü oder „Zeig mir …“ an den Sprachassistenten
    const u3 = listen<string>("focus-session", (e) => {
      if (!windowSessionId) revealRef.current(e.payload);
    });
    const t = setInterval(() => setTick((x) => x + 1), 30000);
    return () => {
      u1.then((u) => u());
      u2.then((u) => u());
      u3.then((u) => u());
      u4.then((u) => u());
      u5.then((u) => u());
      u6.then((u) => u());
      u7.then((u) => u());
      clearInterval(t);
    };
  }, [refreshSessions]);

  // Etwas auf diesem Rechner gewählt oder gestartet: Ansicht des anderen Rechners verlassen
  useEffect(() => setPeerId(null), [selectedId, activeSession]);

  // Fenstertitel zeigt, wie viele Sitzungen auf dich warten.
  useEffect(() => {
    if (windowSessionId) return;
    const count = (st: SessionInfo["status"]) => sessions.filter((s) => s.status === st).length;
    const parts = [
      [count("needs_input"), "Rückfrage", "Rückfragen"],
      [archive.filter((e) => e.due).length, "Wiedervorlage", "Wiedervorlagen"],
      [count("working"), "arbeitet", "arbeiten"],
      [count("waiting"), "fertig", "fertig"],
    ]
      .filter(([n]) => (n as number) > 0)
      .map(([n, one, many]) => `${n} ${n === 1 ? one : many}`);
    // Im Entwicklungsmodus „(dev)“ anzeigen, damit man die Fenster nicht verwechselt.
    const name = import.meta.env.DEV ? "AI-Cockpit (dev)" : "AI-Cockpit";
    document.title = parts.length ? `${name} – ${parts.join(" · ")}` : name;
  }, [sessions, archive]);

  const persist = (next: TreeNode[]) => {
    setNodes(next);
    return api.saveNodes(next).catch((e) => alert("Speichern fehlgeschlagen: " + e));
  };

  const selected = nodes.find((n) => n.id === selectedId) ?? null;

  /** Projekt/Ordner wählen. Bei einem Projekt gleich dessen zuletzt gewählte Sitzung zeigen,
   *  sonst die erste. Ohne Sitzungen bleibt die bisherige Ansicht stehen.
   *  `showSession = false` (Rechtsklick-Menü): nur auswählen, Sitzung nicht wechseln. */
  const selectNode = (id: string | null, showSession = true) => {
    setPeerId(null);
    setSelectedId(id);
    if (!showSession) return;
    // Büro: Klick auf „Übersicht“ zeigt wieder das ganze Büro ohne geöffnete Sitzung
    if (!id && views[OVERVIEW] === "office") setActiveSession(null);
    const node = nodes.find((n) => n.id === id);
    if (node?.kind !== "project") return;
    const own = sessions.filter((s) => s.projectId === node.id);
    const last = own.find((s) => s.id === lastSessionRef.current[node.id]);
    const pick = last ?? own[0];
    if (pick) setActiveSession(pick.id);
  };

  const addNode = (kind: "group" | "project", parentId: string | null): string | void => {
    if (kind === "project") {
      setWizardParent(parentId);
      return;
    }
    const n: TreeNode = {
      id: newId(),
      parentId,
      kind,
      name: kind === "group" ? "Neuer Ordner" : "Neues Projekt",
      folders: [],
      order: Date.now(),
    };
    persist([...nodes, n]);
    setSelectedId(n.id);
    return n.id;
  };

  const deleteNode = async (id: string) => {
    const ids = new Set<string>([id]);
    let grew = true;
    while (grew) {
      grew = false;
      for (const n of nodes)
        if (n.parentId && ids.has(n.parentId) && !ids.has(n.id)) {
          ids.add(n.id);
          grew = true;
        }
    }
    const runningHere = sessions.filter((s) => ids.has(s.projectId) && s.status !== "exited");
    const node = nodes.find((n) => n.id === id)!;
    const ok = await ask(
      `„${node.name}“${ids.size > 1 ? ` mit ${ids.size - 1} Unterelement(en)` : ""} entfernen?` +
        (runningHere.length ? `\n\n${runningHere.length} laufende Sitzung(en) werden beendet.` : "") +
        "\n\nDie Ordner auf der Festplatte bleiben unangetastet.",
      { title: "Entfernen", kind: "warning" }
    );
    if (!ok) return;
    for (const s of runningHere) await api.closeSession(s.id);
    persist(nodes.filter((n) => !ids.has(n.id)));
    setSelectedId(null);
  };

  const addFolders = async (project: TreeNode) => {
    const picked = await open({ directory: true, multiple: true, title: "Ordner verknüpfen" });
    if (!picked) return;
    const list = Array.isArray(picked) ? picked : [picked];
    const folders = [...project.folders, ...list.filter((f) => !project.folders.includes(f))];
    persist(nodes.map((n) => (n.id === project.id ? { ...n, folders } : n)));
  };

  const updateFolders = (project: TreeNode, folders: string[]) =>
    persist(nodes.map((n) => (n.id === project.id ? { ...n, folders } : n)));

  // Verknüpfung lösen nur nach Rückfrage – ein Fehlklick soll keinen Ordner verlieren.
  const unlinkFolder = async (project: TreeNode, folder: string) => {
    const isWorkdir = project.folders[0] === folder;
    const ok = await ask(
      `Verknüpfung zu „${shortPath(folder)}“ wirklich lösen?` +
        (isWorkdir
          ? project.folders.length > 1
            ? "\n\nDas ist das Arbeitsverzeichnis – der nächste Ordner wird dann zum Arbeitsverzeichnis."
            : "\n\nDas ist das einzige Verzeichnis – ohne Ordner lässt sich keine Sitzung starten."
          : "") +
        "\n\nDer Ordner auf der Festplatte bleibt unangetastet.",
      { title: "Verknüpfung lösen", kind: "warning", okLabel: "Lösen", cancelLabel: "Abbrechen" }
    );
    if (!ok) return;
    updateFolders(project, project.folders.filter((x) => x !== folder));
  };

  const startSession = async (project: TreeNode, agent: Agent) => {
    if (agent === "claude" && project.folders.length === 0) {
      alert("Bitte zuerst mindestens einen Ordner mit dem Projekt verknüpfen.");
      return;
    }
    const count = sessions.filter((s) => s.projectId === project.id).length + 1;
    const title = `${project.name} ${agent === "claude" ? "Sitzung" : "Terminal"} ${count}`;
    try {
      const s = await api.startSession(project.id, agent, title, 120, 36, startModel, startMode);
      setSessions((prev) => [...prev, s]);
      setActiveSession(s.id);
    } catch (e) {
      alert("Start fehlgeschlagen: " + e);
    }
  };

  const finishWizard = async (r: WizardResult) => {
    setWizardParent(undefined);
    const next = [...nodes];
    let parentId = r.parentId;
    if (r.newGroupName) {
      const g: TreeNode = {
        id: newId(),
        parentId: null,
        kind: "group",
        name: r.newGroupName,
        folders: [],
        order: Date.now(),
      };
      next.push(g);
      parentId = g.id;
    }
    const project: TreeNode = {
      id: newId(),
      parentId,
      kind: "project",
      name: r.name,
      folders: r.folders,
      order: Date.now(),
    };
    next.push(project);
    await persist(next);
    setSelectedId(project.id);
    if (r.startClaude) await startSession(project, "claude");
  };

  // ---------- Archiv ----------
  const finishArchive = async (plan: ArchivePlan) => {
    const t = archiveTarget;
    setArchiveTarget(null);
    if (!t) return;
    try {
      if ("session" in t) {
        await api.archiveSession(t.session.id, plan);
        if (activeSession === t.session.id) setActiveSession(null);
      } else {
        await api.updateArchive(t.entry.id, plan);
      }
    } catch (e) {
      alert("Archivieren fehlgeschlagen: " + e);
    }
  };

  const restoreArchived = async (e: ArchiveEntry) => {
    try {
      const s = await api.restoreArchive(e.id);
      setSessions((prev) => [...prev.filter((x) => x.id !== s.id), s]);
      setActiveSession(s.id);
    } catch (err) {
      alert("Fortsetzen fehlgeschlagen: " + err);
    }
  };

  const deleteArchived = async (e: ArchiveEntry) => {
    const ok = await ask(
      `„${e.title}“ endgültig aus dem Archiv löschen?\n\nDas Claude-Gespräch selbst bleibt in Claude Code erhalten (claude --resume).`,
      { title: "Löschen", kind: "warning" }
    );
    if (ok) api.deleteArchive(e.id).catch((err) => alert(String(err)));
  };

  // Seit über einem Tag nicht angefasst und nicht zurückgestellt → Archivieren vorschlagen.
  const idle = sessions.filter(
    (s) =>
      s.status !== "exited" &&
      s.status !== "working" &&
      nowSec() - s.lastActivity > DAY &&
      nowSec() > s.snoozedUntil
  );

  const archivePanel = (
    filter: (e: ArchiveEntry) => boolean,
    showProject: boolean,
    only: "due" | "rest"
  ) => (
    <ArchivePanel
      only={only}
      entries={archive.filter(filter)}
      nodes={nodes}
      showProject={showProject}
      onRestore={restoreArchived}
      onEdit={(entry) => setArchiveTarget({ entry })}
      onDismiss={(e, at) => api.dismissArchive(e.id, at).catch((err) => alert(String(err)))}
      onDelete={deleteArchived}
      onCheckNow={(e) => api.checkArchiveNow(e.id)}
    />
  );

  const idleHint = (list: SessionInfo[]) =>
    list.length > 0 && (
      <div className="idle-hint">
        <div className="idle-title"><Icon name="sleep" /> Seit über einem Tag nicht angefasst – archivieren?</div>
        {list.map((s) => (
          <div key={s.id} className={"idle-row" + (activeSession === s.id ? " active" : "")}>
            {/* Klick zeigt die Sitzung rechts im Terminalbereich – kurz ansehen, bevor man entscheidet. */}
            <span
              className="idle-name"
              role="button"
              title={`${nodePath(nodes, s.projectId)} – zum Ansehen klicken`}
              onClick={() => setActiveSession(s.id)}
            >
              {s.title} <span className="muted">· {ago(s.lastActivity)}</span>
            </span>
            <button onClick={() => setArchiveTarget({ session: s })}><Icon name="archive" /> Archivieren …</button>
            <button title="Morgen wieder fragen" onClick={() => api.snoozeSession(s.id, nowSec() + DAY)}>
              Später
            </button>
            <button
              title="Für diese Sitzung nicht mehr vorschlagen"
              onClick={() => api.snoozeSession(s.id, nowSec() + 3650 * DAY)}
            >
              Nie
            </button>
          </div>
        ))}
      </div>
    );

  const renameSession = async (s: SessionInfo, title: string) => {
    try {
      const n = await api.renameSession(s.id, title);
      setSessions((prev) => prev.map((x) => (x.id === n.id ? { ...x, title: n.title } : x)));
    } catch (e) {
      alert("Umbenennen fehlgeschlagen: " + e);
    }
  };

  /** Titel mit Umbenennen per Doppelklick; `where` trennt Liste und Kopfzeile. */
  const titleOf = (s: SessionInfo, where: "row" | "head", className?: string) => (
    <SessionTitle
      title={s.title}
      className={className}
      as={where === "head" ? "strong" : "div"}
      editing={renaming === `${where}:${s.id}`}
      onEdit={(on) => setRenaming(on ? `${where}:${s.id}` : null)}
      onRename={(t) => renameSession(s, t)}
    />
  );

  const closeSession = async (s: SessionInfo) => {
    if (s.status !== "exited") {
      const ok = await ask(`Sitzung „${s.title}“ beenden?`, { title: "Beenden", kind: "warning" });
      if (!ok) return;
    }
    await api.closeSession(s.id);
    if (activeSession === s.id) setActiveSession(null);
  };

  const byProject = useMemo(() => {
    const m = new Map<string, SessionInfo[]>();
    for (const s of sessions) m.set(s.projectId, [...(m.get(s.projectId) ?? []), s]);
    return m;
  }, [sessions]);
  // Angeheftete Sitzungen stehen in der Liste oben; die Sitzung einer Aufgabe folgt deren Anheften (pins.tsx)
  const { isPinned, setPinned } = usePins(tasks, sessions);

  // Eigenes Fenster für genau eine Sitzung
  if (windowSessionId) {
    const ws = sessions.find((s) => s.id === windowSessionId);
    return (
      <div className="session-window">
        {ws?.agent === "claude" && (
          <div className="session-window-bar">
            <ViewToggle mode={viewMode} setMode={setViewMode} />
          </div>
        )}
        <div className="terminals">
          {ws ? (
            <SessionView session={ws} visible mode={viewMode} setMode={setViewMode} />
          ) : (
            <TerminalView sessionId={windowSessionId} visible />
          )}
        </div>
      </div>
    );
  }

  const active = sessions.find((s) => s.id === activeSession) ?? null;
  // Kanban je Projekt oder in der Gesamtübersicht (alle Aufgaben mit Projektzuordnung)
  const overviewKanban = !peer && !selected && nodes.length > 0 && views[OVERVIEW] === "kanban";
  const kanban = (!peer && selected?.kind === "project" && views[selected.id] === "kanban") || overviewKanban;
  const office = !peer && !selected && nodes.length > 0 && views[OVERVIEW] === "office";

  // ---------- Temporäres Terminal ----------
  // Öffnet sich im Ordner der angezeigten Sitzung (bei Aufgaben deren Worktree),
  // sonst im Projekt. Es gibt höchstens eines; der Button klappt es ein und aus.
  const toggleTemp = async () => {
    if (temp) {
      setTempOpen((o) => !o);
      return;
    }
    const project = selected?.kind === "project" ? selected : null;
    const projectId = active?.projectId ?? project?.id ?? null;
    try {
      const s = await api.startTempTerminal(projectId, active?.id ?? null, 120, 14);
      setTemp({
        id: s.id,
        projectId: s.projectId,
        where: active?.title ?? project?.name ?? "Benutzerordner",
      });
      setTempOpen(true);
    } catch (e) {
      alert("Terminal konnte nicht geöffnet werden: " + e);
    }
  };
  toggleTempRef.current = toggleTemp;

  const closeTemp = () => {
    if (!temp) return;
    api.closeSession(temp.id).catch(() => {});
    setTemp(null);
    setTempOpen(false);
  };

  // Temporäres Terminal als dauerhafte Sitzung behalten (wie „▶ Terminal“).
  const keepTemp = async () => {
    if (!temp) return;
    const project = nodes.find((n) => n.id === temp.projectId);
    if (!project) return;
    const count = sessions.filter((s) => s.projectId === project.id).length + 1;
    try {
      const s = await api.keepSession(temp.id, `${project.name} Terminal ${count}`);
      setTemp(null);
      setTempOpen(false);
      setSessions((prev) => [...prev.filter((x) => x.id !== s.id), s]);
      setActiveSession(s.id);
    } catch (e) {
      alert("Behalten fehlgeschlagen: " + e);
    }
  };

  const tempButton = (
    <button
      className={"temp-toggle" + (temp && tempOpen ? " on" : "")}
      title={
        temp
          ? tempOpen
            ? `Temporäres Terminal minimieren (${shortcut("J")})`
            : `Temporäres Terminal wieder öffnen (${shortcut("J")})`
          : `Temporäres Terminal öffnen (${shortcut("J")}) – im Ordner dieser Sitzung, verschwindet beim Schließen`
      }
      onClick={toggleTemp}
    >
      <Icon name="terminal" /> Terminal
    </button>
  );

  // project = null: Gesamtübersicht
  const viewToggle = (project: TreeNode | null) => {
    const key = project?.id ?? OVERVIEW;
    const v = views[key] ?? "list";
    const open = tasks.filter((t) => (!project || t.projectId === project.id) && t.state !== "done").length;
    return (
      <div className="segmented small-seg">
        <button className={v === "list" ? "on" : ""} title="Liste" aria-label="Liste" onClick={() => setView(key, "list")}>
          <Icon name="list" />
        </button>
        <button
          className={v === "kanban" ? "on" : ""}
          title={open ? `Kanban (${open} offene Aufgaben)` : "Kanban"}
          aria-label="Kanban"
          onClick={() => setView(key, "kanban")}
        >
          <Icon name="kanban" />
          {open ? ` ${open}` : ""}
        </button>
        {!project && (
          <button
            className={v === "office" ? "on" : ""}
            title="Büro (Ordner als Trakte, Projekte als Büros, Sitzungen als Personen)"
            aria-label="Büro"
            onClick={() => {
              if (v !== "office") setActiveSession(null); // erst der ganze Überblick, eine Sitzung öffnet der Klick
              setView(key, "office");
            }}
          >
            <Icon name="office" />
          </button>
        )}
      </div>
    );
  };

  /** Umschalter Säulen/Balken, nur in der Kanban-Ansicht */
  const layoutToggle = (
    <div className="segmented small-seg">
      <button
        className={kanbanLayout === "columns" ? "on" : ""}
        title="Säulen (Spalten nebeneinander)"
        aria-label="Säulen"
        onClick={() => setKanbanLayout("columns")}
      >
        <Icon name="kanban" />
      </button>
      <button
        className={kanbanLayout === "rows" ? "on" : ""}
        title="Balken (Spalten untereinander, Karten nebeneinander)"
        aria-label="Balken"
        onClick={() => setKanbanLayout("rows")}
      >
        <Icon name="kanbanRows" />
      </button>
    </div>
  );

  /** Filter „Archiv“ im Kanban: archivierte Aufgaben ein-/ausblenden (Zahl = archivierte im Board) */
  const archiveToggle = (project: TreeNode | null) => {
    const n = tasks.filter((t) => t.archived && (!project || t.projectId === project.id)).length;
    if (!n && !showArchived) return null;
    return (
      <button
        className={"small-toggle" + (showArchived ? " on" : "")}
        aria-pressed={showArchived}
        title={showArchived ? "Archivierte Aufgaben ausblenden" : "Archivierte Aufgaben anzeigen"}
        onClick={toggleShowArchived}
      >
        <Icon name="archive" /> Archiv{n ? ` ${n}` : ""}
      </button>
    );
  };

  /** Farbstreifen links an Sitzungs-/Archivzeilen, wenn das Projekt eine Farbe hat. */
  const colorStyle = (projectId: string) => {
    const c = effectiveColor(nodes, projectId);
    return c ? ({ "--pc": c } as React.CSSProperties) : undefined;
  };

  const setColor = (id: string, color: string | null) =>
    persist(nodes.map((n) => (n.id === id ? { ...n, color } : n)));

  /** Logo selbst wählen (Dateiauswahl) oder zurück zur automatischen Suche in den Ordnern. */
  const setLogo = async (id: string, choose: boolean) => {
    let logo: string | null = null;
    if (choose) {
      const node = nodes.find((n) => n.id === id);
      const picked = await open({
        title: "Logo für das Projekt wählen",
        defaultPath: node?.folders[0],
        filters: [{ name: "Bild", extensions: ["svg", "png", "webp", "jpg", "jpeg", "ico"] }],
      });
      if (typeof picked !== "string") return;
      if (!(await api.projectLogo([], picked))) {
        alert("Das Bild lässt sich nicht als Logo verwenden (zu groß, über 512 KB, oder kein unterstütztes Format).");
        return;
      }
      logo = picked;
    }
    persist(nodes.map((n) => (n.id === id ? { ...n, logo } : n)));
  };

  /** Farbauswahl in der Projekt-/Ordneransicht */
  const colorRow = (n: TreeNode) => (
    <div className="color-row">
      <span className="muted">Farbe</span>
      <ColorSwatches
        value={n.color}
        inherited={effectiveColor(nodes, n.parentId)}
        onChange={(c) => setColor(n.id, c)}
      />
    </div>
  );

  const sessionRow = (s: SessionInfo, showProject: boolean) => {
    const key = sessionPinKey(s, tasks);
    const last = lastAction(tasks.find((t) => t.sessionId === s.id), s);
    const projectPath = nodePath(nodes, s.projectId) || "(Projekt gelöscht)";
    return (
      <div
        key={s.id}
        className={
          "session-row" +
          (activeSession === s.id ? " active" : "") +
          (effectiveColor(nodes, s.projectId) ? " colored" : "")
        }
        style={colorStyle(s.projectId)}
        onClick={() => setActiveSession(s.id)}
      >
        <StatusDot s={s} />
        <div className="session-main">
          <div className="session-line">
            {isPinned(key) && <PinMark />}
            {titleOf(s, "row", "session-title")}
          </div>
          {/* Zeit und Status zuerst: Beim Darüberfahren liegen die Knöpfe rechts über dem Projekt */}
          <div className="session-sub">
            <span title={lastActionTitle(last)}>{ago(last)}</span> · {statusLabel(s)}
            {showProject && <span title={projectPath}> · {projectPath}</span>}
          </div>
        </div>
        <div className="session-actions">
          <PinButton pinned={isPinned(key)} onToggle={() => setPinned(key, !isPinned(key))} />
          <button
            title="Umbenennen"
            onClick={(e) => {
              e.stopPropagation();
              setRenaming(`row:${s.id}`);
            }}
          >
            <Icon name="pencil" />
          </button>
          <button
            title="In eigenem Fenster öffnen"
            onClick={(e) => {
              e.stopPropagation();
              api.openSessionWindow(s.id, s.title);
            }}
          >
            <Icon name="window" />
          </button>
          {s.status !== "exited" && (
            <button
              title="Archivieren (mit Wiedervorlage)"
              onClick={(e) => {
                e.stopPropagation();
                setArchiveTarget({ session: s });
              }}
            >
              <Icon name="archive" />
            </button>
          )}
          <button
            title="Beenden"
            className="danger"
            onClick={(e) => {
              e.stopPropagation();
              closeSession(s);
            }}
          >
            <Icon name="x" />
          </button>
        </div>
      </div>
    );
  };

  /** Zeilen einer Sitzungsliste: angeheftete oben, durch eine Linie abgegrenzt, sonst in der gegebenen Reihenfolge. */
  const sessionRows = (list: SessionInfo[], showProject: boolean) => {
    const [pinned, rest] = splitPinned(list, (s) => isPinned(sessionPinKey(s, tasks)));
    return (
      <>
        {pinned.map((s) => sessionRow(s, showProject))}
        {pinned.length > 0 && <PinDivider />}
        {rest.map((s) => sessionRow(s, showProject))}
      </>
    );
  };

  // ---------- Suche (Liste und Kanban) ----------
  const terms = searchTerms(search);
  /** Sitzung passt: Titel, Projekt oder Titel/Beschreibung ihrer Aufgabe */
  const sessionHit = (s: SessionInfo) => {
    if (!terms.length) return true;
    const t = tasks.find((x) => x.sessionId === s.id);
    return matchesTerms(terms, s.title, nodePath(nodes, s.projectId), t?.title, t?.description);
  };
  const archiveHit = (e: ArchiveEntry) => matchesTerms(terms, e.title, e.note, nodePath(nodes, e.projectId));
  /** Suchfeld im Kopf; `withRef` nur am sichtbaren Feld (die Liste bleibt im Kanban ausgeblendet im DOM) */
  const searchBox = (withRef: boolean, placeholder?: string) => (
    <SearchBox ref={withRef ? searchRef : undefined} value={search} onChange={setSearch} placeholder={placeholder} />
  );
  const hits = projectHits(nodes, terms);
  const projectHitRow = <ProjectHits nodes={nodes} hits={hits} onOpen={(id) => selectNode(id)} />;
  const noHits = (n: number) =>
    terms.length > 0 && n === 0 && <p className="muted">Keine Sitzung passt zu „{search.trim()}“.</p>;

  const order: SessionInfo["status"][] = ["needs_input", "waiting", "working", "starting", "exited"];
  const sortedSessions = [...sessions].sort(
    (a, b) => order.indexOf(a.status) - order.indexOf(b.status) || b.lastActivity - a.lastActivity
  );

  return (
    <div className={"app" + (kanban || peer ? " kanban-mode" : "") + (office ? " office-mode" + (active ? " with-session" : "") : "")}>
      {wizardParent !== undefined && (
        <ProjectWizard
          nodes={nodes}
          defaultParentId={wizardParent}
          onCancel={() => setWizardParent(undefined)}
          onFinish={finishWizard}
        />
      )}
      {settingsOpen && (
        <SettingsDialog
          onClose={() => setSettingsOpen(false)}
          update={update.info}
          onOpenUpdate={() => {
            setSettingsOpen(false);
            update.recheck().finally(() => setUpdateOpen(true));
          }}
          onShowWhatsNew={() => {
            setSettingsOpen(false);
            setWhatsNew(RELEASES.slice(0, 1));
          }}
        />
      )}
      {whatsNew && <WhatsNewDialog releases={whatsNew} onClose={closeWhatsNew} />}
      {updateOpen && update.info && (
        <UpdateDialog
          info={update.info}
          log={update.log}
          sessions={sessions}
          onClose={() => setUpdateOpen(false)}
        />
      )}
      {archiveTarget && (
        <ArchiveDialog
          title={"session" in archiveTarget ? archiveTarget.session.title : archiveTarget.entry.title}
          sessionId={"session" in archiveTarget ? archiveTarget.session.id : undefined}
          entry={"entry" in archiveTarget ? archiveTarget.entry : undefined}
          isClaude={
            "session" in archiveTarget
              ? archiveTarget.session.agent === "claude"
              : !!archiveTarget.entry.claudeId
          }
          onCancel={() => setArchiveTarget(null)}
          onDone={finishArchive}
        />
      )}
      <Sidebar
        onSettings={() => setSettingsOpen(true)}
        peers={peers}
        peerId={peer?.id ?? null}
        onPeer={setPeerId}
        updateLabel={
          update.info?.ready
            ? <><Icon name="restart" /> Update bereit – neu starten</>
            : update.info?.building
              ? <><Icon name="hourglass" /> Update wird {update.info.mode === "release" ? "geladen" : "gebaut"} …</>
              : update.info?.available
                ? <><Icon name="update" /> Update verfügbar</>
                : null
        }
        onUpdate={() => setUpdateOpen(true)}
        nodes={nodes}
        sessions={sessions}
        drives={drives}
        selectedId={selectedId}
        onSelect={selectNode}
        onAdd={addNode}
        onRename={(id, name) => persist(nodes.map((n) => (n.id === id ? { ...n, name } : n)))}
        onColor={setColor}
        onLogo={setLogo}
        onMove={(id, parentId) => persist(nodes.map((n) => (n.id === id ? { ...n, parentId } : n)))}
        onDelete={deleteNode}
      />

      {peer && <PeerView key={peer.id} peer={peer} />}
      {overviewKanban && (
        <section className="kanban-area">
          <div className="kanban-top">
            <h2>Alle Aufgaben und Sitzungen</h2>
            {viewToggle(null)}
            {searchBox(true, "Projekte, Aufgaben suchen …")}
            {layoutToggle}
            {archiveToggle(null)}
          </div>
          {projectHitRow}
          <KanbanBoard
            query={search}
            layout={kanbanLayout}
            showArchived={showArchived}
            project={null}
            tasks={tasks}
            sessions={sessions}
            nodes={nodes}
            onOpenProject={selectNode}
            reveal={reveal}
            onRevealed={() => setReveal(null)}
          />
        </section>
      )}
      {kanban && selected && (
        <section className="kanban-area">
          <div className="kanban-top">
            <h2 className="with-icon" style={{ color: effectiveColor(nodes, selected.id) ?? undefined }}>
              <ProjectIcon nodes={nodes} id={selected.id} size={20} />{" "}
              <span className="h-text">{nodePath(nodes, selected.id)}</span>
            </h2>
            {viewToggle(selected)}
            {searchBox(true, "Aufgaben suchen …")}
            {layoutToggle}
            {archiveToggle(selected)}
          </div>
          <KanbanBoard
            query={search}
            layout={kanbanLayout}
            showArchived={showArchived}
            project={selected}
            tasks={tasks.filter((t) => t.projectId === selected.id)}
            sessions={sessions}
            nodes={nodes}
            reveal={reveal}
            onRevealed={() => setReveal(null)}
          />
        </section>
      )}
      {office && (
        <section className="kanban-area">
          <div className="kanban-top">
            <h2>Büro</h2>
            {viewToggle(null)}
            {searchBox(true, "Projekte, Sitzungen suchen …")}
            <button
              className={"small-toggle" + (emptyRooms ? " on" : "")}
              aria-pressed={emptyRooms}
              title={emptyRooms ? "Projekte ohne Sitzung ausblenden" : "Projekte ohne Sitzung anzeigen"}
              onClick={toggleEmptyRooms}
            >
              Leere Büros
            </button>
          </div>
          <OfficeView
            nodes={nodes}
            sessions={sessions}
            tasks={tasks}
            drives={drives}
            query={search}
            showEmpty={emptyRooms}
            activeSession={activeSession}
            onOpenNode={selectNode}
            onOpenSession={setActiveSession}
          />
        </section>
      )}
      <section className="panel" style={kanban || office || peer ? { display: "none" } : undefined}>
        {nodes.length === 0 && (
          <div className="empty">
            <h2>Willkommen im AI-Cockpit</h2>
            <p>Lege Ordner für deine Bereiche an und darin Projekte mit ihren Verzeichnissen.</p>
            <div className="actions">
              <button className="primary" onClick={() => setWizardParent(null)}>
                <Icon name="project" /> Erstes Projekt anlegen
              </button>
            </div>
          </div>
        )}

        {nodes.length > 0 && !selected && (
          <>
            <div className="kanban-top">
              <h2>Alle Sitzungen</h2>
              {viewToggle(null)}
              {searchBox(!kanban && !office, "Projekte, Sitzungen suchen …")}
            </div>
            {projectHitRow}
            {archivePanel(archiveHit, true, "due")}
            {idleHint(idle.filter(sessionHit))}
            {sessions.length === 0 && <p className="muted">Keine laufende Sitzung. Wähle links ein Projekt und starte einen Agenten.</p>}
            {sessions.length > 0 && noHits(sortedSessions.filter(sessionHit).length)}
            {sessionRows(sortedSessions.filter(sessionHit), true)}
            {archivePanel(archiveHit, true, "rest")}
          </>
        )}

        {selected?.kind === "group" && (
          <>
            <h2 className="with-icon" style={{ color: effectiveColor(nodes, selected.id) ?? undefined }}>
              <Icon name="folder" /> <span className="h-text">{nodePath(nodes, selected.id)}</span>
            </h2>
            {colorRow(selected)}
            <p className="muted">
              Ordner zum Sortieren. Lege darin Projekte an (Button „+ Projekt“ unten links).
            </p>
            {sessionRows(
              sortedSessions.filter((s) => nodePath(nodes, s.projectId).startsWith(nodePath(nodes, selected.id))),
              true
            )}
            {(["due", "rest"] as const).map((part) => (
              <div key={part}>
                {archivePanel(
                  (e) => nodePath(nodes, e.projectId).startsWith(nodePath(nodes, selected.id)),
                  true,
                  part
                )}
              </div>
            ))}
          </>
        )}

        {selected?.kind === "project" && (
          <>
            <div className="kanban-top">
              <h2 className="with-icon" style={{ color: effectiveColor(nodes, selected.id) ?? undefined }}>
                <ProjectIcon nodes={nodes} id={selected.id} size={20} />{" "}
                <span className="h-text">{nodePath(nodes, selected.id)}</span>
              </h2>
              {viewToggle(selected)}
              {searchBox(!kanban, "Sitzungen suchen …")}
            </div>
            {colorRow(selected)}
            <div className="color-row">
              <span className="muted">Logo</span>
              <span className="muted logo-hint">
                {selected.logo ? shortPath(selected.logo) : "automatisch aus den Ordnern, sonst Anfangsbuchstaben"}
              </span>
              <button onClick={() => setLogo(selected.id, true)}><Icon name="image" /> Wählen …</button>
              {selected.logo && (
                <button title="Logo wieder automatisch in den Ordnern suchen" onClick={() => setLogo(selected.id, false)}>
                  <Icon name="undo" /> Automatisch
                </button>
              )}
            </div>
            {drives[selected.id]?.offline && (
              <div className="drive-banner">
                <Icon name="drive" />
                <span>
                  Laufwerk „{drives[selected.id].missing.join("“, „")}“ ist nicht verbunden. Schließ es an, dann
                  geht es hier weiter
                  {drives[selected.id].waitingSessions > 0 &&
                    ` – ${drives[selected.id].waitingSessions} Sitzung(en) werden dann fortgesetzt`}
                  .
                </span>
              </div>
            )}
            <div className="actions">
              <button
                className="primary"
                title="Neue KI-Sitzung im Arbeitsverzeichnis des Projekts (derzeit mit Claude Code)"
                disabled={drives[selected.id]?.offline}
                onClick={() => startSession(selected, "claude")}
              >
                <Icon name="play" /> Sitzung starten
              </button>
              <button
                title="Dauerhaftes Terminal: eigene Sitzung wie ein Chat, bleibt in der Liste und wird nach einem Neustart wieder geöffnet"
                disabled={drives[selected.id]?.offline}
                onClick={() => startSession(selected, "shell")}
              >
                <Icon name="terminal" /> Terminal
              </button>
              <ModelModePicker
                model={startModel}
                mode={startMode}
                onChange={(m, md) => {
                  setStartModel(m);
                  setStartMode(md);
                }}
              />
            </div>
            <h3>Verknüpfte Ordner</h3>
            {selected.folders.length === 0 && (
              <p className="muted">Noch keine. Der erste Ordner ist das Arbeitsverzeichnis.</p>
            )}
            {selected.folders.map((f, i) => (
              <div className="folder-row" key={f}>
                <span className="with-icon" title={f}>
                  <Icon name={i === 0 ? "home" : "folderOpen"} />
                  {shortPath(f)}
                </span>
                {i > 0 && (
                  <button
                    title="Als Arbeitsverzeichnis"
                    onClick={() =>
                      updateFolders(selected, [f, ...selected.folders.filter((x) => x !== f)])
                    }
                  >
                    <Icon name="home" />
                  </button>
                )}
                <button
                  className="danger"
                  title="Verknüpfung lösen"
                  onClick={() => unlinkFolder(selected, f)}
                >
                  <Icon name="x" />
                </button>
              </div>
            ))}
            <button onClick={() => addFolders(selected)}><Icon name="link" /> Ordner verknüpfen</button>
            <h3>Sitzungen</h3>
            {(byProject.get(selected.id) ?? []).length === 0 && <p className="muted">Keine.</p>}
            {(byProject.get(selected.id) ?? []).length > 0 &&
              noHits((byProject.get(selected.id) ?? []).filter(sessionHit).length)}
            {archivePanel((e) => e.projectId === selected.id && archiveHit(e), false, "due")}
            {idleHint(idle.filter((s) => s.projectId === selected.id && sessionHit(s)))}
            {sessionRows((byProject.get(selected.id) ?? []).filter(sessionHit), false)}
            {archivePanel((e) => e.projectId === selected.id && archiveHit(e), false, "rest")}
          </>
        )}
      </section>

      <main className="workspace" style={kanban || peer || (office && !active) ? { display: "none" } : undefined}>
        {active ? (
          <div className="workspace-header">
            <StatusDot s={active} />
            {titleOf(active, "head")}
            <button className="rename-button" title="Sitzung umbenennen" onClick={() => setRenaming(`head:${active.id}`)}>
              <Icon name="pencil" size={13} />
            </button>
            <span className="muted">
              {effectiveColor(nodes, active.projectId) && (
                <span className="project-dot" style={colorStyle(active.projectId)} />
              )}
              {nodePath(nodes, active.projectId)} · {statusLabel(active)}
            </span>
            <span className="spacer" />
            {active.agent === "claude" && <ViewToggle mode={viewMode} setMode={setViewMode} />}
            {tempButton}
            {office && (
              <button title="Schließen (Sitzung läuft weiter)" aria-label="Schließen" onClick={() => setActiveSession(null)}>
                <Icon name="x" />
              </button>
            )}
          </div>
        ) : nodes.length === 0 ? (
          <div className="workspace-start">
            <p className="muted">Noch nichts angelegt. Womit möchtest du beginnen?</p>
            <div className="actions">
              <button className="primary" onClick={() => addNode("group", null)}>
                <Icon name="folderPlus" /> Ordner erstellen
              </button>
              <button className="primary" onClick={() => addNode("project", null)}>
                <Icon name="project" /> Projekt erstellen
              </button>
            </div>
          </div>
        ) : (
          <div className="workspace-header workspace-empty muted">
            <span>Wähle eine Sitzung aus.</span>
            <span className="spacer" />
            {tempButton}
          </div>
        )}
        {active && !active.temporary && (() => {
          // Reiter: alle Sitzungen des Projekts (wie mehrere Gespräche in VS Code), „+“ startet eine neue
          const tabs = sessions.filter((s) => s.projectId === active.projectId && !s.temporary);
          const project = nodes.find((n) => n.id === active.projectId);
          return (
            <div className="session-tabs" role="tablist">
              {tabs.map((s) => (
                <button
                  key={s.id}
                  role="tab"
                  aria-selected={s.id === active.id}
                  className={s.id === active.id ? "active" : undefined}
                  title={`${s.title} · ${statusLabel(s)}`}
                  onClick={() => setActiveSession(s.id)}
                >
                  <StatusDot s={s} />
                  <span className="session-tab-title">{s.title}</span>
                </button>
              ))}
              {project && (
                <button
                  className="session-tab-new"
                  title="Neue Sitzung in diesem Projekt"
                  disabled={drives[project.id]?.offline}
                  onClick={() => startSession(project, "claude")}
                >
                  <Icon name="plus" size={12} />
                </button>
              )}
            </div>
          );
        })()}
        <div className="terminals">
          {sessions.map((s) => (
            <SessionView key={s.id} session={s} visible={s.id === activeSession} mode={viewMode} setMode={setViewMode} />
          ))}
        </div>
        {temp && (
          <div className={"temp-term" + (tempOpen ? " open" : "")}>
            <div
              className="temp-term-bar"
              onClick={() => !tempOpen && setTempOpen(true)}
              title={tempOpen ? undefined : `Klicken zum Öffnen (${shortcut("J")})`}
            >
              <span className="with-icon">
                <Icon name="terminal" /> Terminal (temporär)
              </span>
              <span className="muted">· {temp.where}</span>
              <span className="spacer" />
              {nodes.some((n) => n.id === temp.projectId) && (
                <button
                  title="Als dauerhaftes Terminal behalten (erscheint dann in der Sitzungsliste)"
                  onClick={(e) => {
                    e.stopPropagation();
                    keepTemp();
                  }}
                >
                  <Icon name="pin" /> Behalten
                </button>
              )}
              <button
                title={tempOpen ? `Minimieren (${shortcut("J")})` : `Öffnen (${shortcut("J")})`}
                onClick={(e) => {
                  e.stopPropagation();
                  setTempOpen((o) => !o);
                }}
              >
                <Icon name={tempOpen ? "chevronDown" : "chevronUp"} />
              </button>
              <button
                className="danger"
                title="Schließen (beendet die Shell)"
                onClick={(e) => {
                  e.stopPropagation();
                  closeTemp();
                }}
              >
                <Icon name="x" />
              </button>
            </div>
            <div className="temp-term-body" style={tempOpen ? undefined : { display: "none" }}>
              <TerminalView key={temp.id} sessionId={temp.id} visible={tempOpen} />
            </div>
          </div>
        )}
      </main>
    </div>
  );
}
