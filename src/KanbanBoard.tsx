import { useEffect, useState } from "react";
import { ask, message } from "@tauri-apps/plugin-dialog";
import { api, nodePath, Question, SessionInfo, STATUS_LABEL, Task, TreeNode } from "./api";
import { TerminalView } from "./TerminalView";
import { modKey, shortcut } from "./platform";
import { Icon } from "./Icons";
import { effectiveColor } from "./colors";
import { imagePasteHandler, removeImage, shortDescription, TaskImageStrip } from "./TaskImages";

type Column = "open" | "working" | "question" | "review" | "done";

const COLUMNS: { id: Column; label: string; hint: string }[] = [
  { id: "open", label: "Offen", hint: "Noch nicht gestartet" },
  { id: "working", label: "In Arbeit", hint: "Claude arbeitet" },
  { id: "question", label: "Rückfrage", hint: "Claude wartet auf dich" },
  { id: "review", label: "Prüfen", hint: "Claude ist fertig – ansehen und abschließen (Review, Doku, Commit, Push)" },
  { id: "done", label: "Erledigt", hint: "" },
];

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

interface Props {
  /** Projekt der Ansicht; null = Gesamtübersicht über alle Projekte. */
  project: TreeNode | null;
  tasks: Task[];
  sessions: SessionInfo[];
  /** Nur Gesamtübersicht: alle Knoten (Projektauswahl beim Anlegen, Projektpfad auf den Karten). */
  nodes?: TreeNode[];
  /** Nur Gesamtübersicht: Klick auf die Projektzuordnung öffnet das Projekt. */
  onOpenProject?: (projectId: string) => void;
}

/** Kanban-Ansicht eines Projekts oder aller Projekte: jede Aufgabe löst eine eigene Sitzung (bei Git im eigenen Worktree). */
export function KanbanBoard({ project, tasks, sessions, nodes = [], onOpenProject }: Props) {
  const overview = !project;
  const projectName = (id: string) => nodePath(nodes, id) || "(Projekt gelöscht)";
  // Aufgaben gelöschter Projekte bleiben in tasks.json; in der Gesamtübersicht sichtbar, damit man sie löschen kann.
  const projectExists = (id: string) => nodes.some((n) => n.id === id);
  /** Projektsymbol in der Projektfarbe (kein Streifen: den nutzt die Spalte „Rückfrage“) */
  const projectIcon = (id: string) => (
    <span className="ic-wrap" style={{ color: effectiveColor(nodes, id) ?? undefined }}>
      <Icon name="project" />
    </span>
  );
  const [selected, setSelected] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);

  const task = tasks.find((t) => t.id === selected) ?? null;
  const session = task ? sessions.find((s) => s.id === task.sessionId) ?? null : null;
  const running = !!session && session.status !== "exited";

  const run = async (id: string, fn: () => Promise<unknown>) => {
    setBusy(id);
    try {
      return await fn();
    } catch (e) {
      await message(String(e), { title: "Hinweis", kind: "warning" });
    } finally {
      setBusy(null);
    }
  };

  const start = (t: Task) =>
    run(t.id, async () => {
      await api.startTask(t.id);
      setSelected(t.id);
    });

  const merge = (t: Task) =>
    run(t.id, async () => {
      const ok = await ask(
        `Änderungen von „${t.title}“ (Branch ${t.branch}) nur zusammenführen – ohne Review und ohne Push?\n\n` +
          "1. Claude dokumentiert in der Sitzung alles, was dabei entstanden ist (nach den Vorgaben des Projekts), " +
          "und committet.\n" +
          "2. Danach führt das Cockpit den Branch zusammen (ohne Push) und entfernt Sitzung, Worktree und Branch.",
        { title: "Nur zusammenführen", kind: "info", okLabel: "Zusammenführen", cancelLabel: "Abbrechen" }
      );
      if (!ok) return;
      await api.mergeTask(t.id);
      setSelected(t.id);
    });

  // Konflikt beim Zusammenführen: Claude in der Aufgabe den aktuellen Stand holen und die Konflikte lösen lassen.
  const resolve = (t: Task) =>
    run(t.id, async () => {
      const fix = await ask(
        "Die Aufgabe lässt sich nicht automatisch zusammenführen: Seit ihrem Start wurden dieselben Stellen auch im " +
          "Haupt-Repository geändert (Konflikt). Es wurde nichts verändert.\n\nBetroffen:\n" +
          t.conflicts.map((f) => `• ${f}`).join("\n") +
          "\n\nSoll Claude in der Aufgabe den aktuellen Stand holen und die Konflikte lösen? " +
          `Danach noch einmal „${t.finishMode === "merge" ? "Nur zusammenführen" : "Abschließen"}“.`,
        { title: "Konflikt beim Zusammenführen", kind: "warning", okLabel: "Claude lösen lassen", cancelLabel: "Abbrechen" }
      );
      if (!fix) return;
      await api.resolveConflicts(t.id, t.conflicts);
      setSelected(t.id);
    });

  const finish = (t: Task) =>
    run(t.id, async () => {
      const ok = await ask(
        `Aufgabe „${t.title}“ abschließen?\n\n` +
          (t.worktree
            ? "1. Claude macht in der Sitzung ein vollständiges Review, behebt Probleme, dokumentiert und committet.\n" +
              "2. Danach führt das Cockpit den Branch automatisch ins Haupt-Repository zusammen und pusht " +
              "(wenn ein Remote eingerichtet ist). Sitzung und Worktree werden entfernt."
            : "Claude macht in der Sitzung ein vollständiges Review, behebt Probleme und dokumentiert. Danach wird die Aufgabe als erledigt markiert."),
        { title: "Abschließen", kind: "info", okLabel: "Abschließen", cancelLabel: "Abbrechen" }
      );
      if (!ok) return;
      await api.finishTask(t.id);
      setSelected(t.id);
    });

  // Erledigte Aufgabe: Sitzung beenden, auch ohne Zusammenführen. Worktree und Branch bleiben erhalten,
  // damit „Nur zusammenführen“ oder „Wieder öffnen“ später noch möglich sind.
  const closeTaskSession = (t: Task, s: SessionInfo) =>
    run(t.id, async () => {
      if (s.status !== "exited") {
        const ok = await ask(
          `Sitzung der Aufgabe „${t.title}“ beenden?` +
            (t.worktree && !t.merged
              ? "\n\nWorktree und Branch bleiben erhalten – nichts wird zusammengeführt oder verworfen."
              : ""),
          { title: "Sitzung schließen", kind: "warning", okLabel: "Beenden", cancelLabel: "Abbrechen" }
        );
        if (!ok) return;
      }
      await api.closeSession(s.id);
    });

  const remove = (t: Task) =>
    run(t.id, async () => {
      const ok = await ask(
        `Aufgabe „${t.title}“ löschen?` +
          (t.worktree ? "\n\nIhr Worktree und Branch werden verworfen – nicht übernommene Änderungen gehen verloren." : ""),
        { title: "Löschen", kind: "warning" }
      );
      if (!ok) return;
      await api.deleteTask(t.id);
      if (selected === t.id) setSelected(null);
    });

  const card = (t: Task, col: Column) => {
    const s = sessions.find((x) => x.id === t.sessionId);
    return (
      <div
        key={t.id}
        className={"kanban-card" + (selected === t.id ? " active" : "")}
        onClick={() => setSelected(t.id)}
      >
        <div className="kanban-card-title">
          {s && <span className={`dot ${s.status}`} title={STATUS_LABEL[s.status]} />}
          {t.title}
        </div>
        {col === "question" && s?.questions?.length ? (
          <QuestionList questions={s.questions} compact />
        ) : (
          t.description && <div className="kanban-card-desc">{shortDescription(t.description)}</div>
        )}
        {overview && (
          <div className="kanban-card-project">
            {projectExists(t.projectId) ? (
              <button
                className="link-button"
                title={`Projekt: ${projectName(t.projectId)} – klicken zum Öffnen`}
                onClick={(e) => {
                  e.stopPropagation();
                  onOpenProject?.(t.projectId);
                }}
              >
                {projectIcon(t.projectId)} <span className="ellipsis">{projectName(t.projectId)}</span>
              </button>
            ) : (
              <span className="muted">
                {projectIcon(t.projectId)} {projectName(t.projectId)}
              </span>
            )}
          </div>
        )}
        <div className="kanban-card-meta">
          {t.branch && !t.merged && <span className="with-icon" title={t.worktree ?? ""}><Icon name="branch" /> {t.branch.replace("ai-cockpit/", "")}</span>}
          {t.merged && <span className="with-icon"><Icon name="merge" /> zusammengeführt</span>}
          {t.state !== "open" && !t.branch && !t.merged && <span>ohne Worktree</span>}
          {t.state !== "open" && t.worktree && !t.merged && !t.hasChanges && <span>keine Änderungen</span>}
          {t.finish && (
            <span className="with-icon">
              <Icon name="search" /> {t.finishMode === "merge" ? "Zusammenführen: Doku läuft" : "Abschluss: Review läuft"}
            </span>
          )}
        </div>
        {t.finishError && <div className="kanban-card-error">{t.finishError}</div>}
        <div className="kanban-card-actions" onClick={(e) => e.stopPropagation()}>
          {busy === t.id && <span className="muted small">…</span>}
          {col === "open" && (
            <button className="primary" onClick={() => start(t)}>
              <Icon name="play" /> Starten
            </button>
          )}
          {col === "review" && !s && t.state === "started" && <button onClick={() => start(t)}><Icon name="play" /> Weiter</button>}
          {col === "review" && !t.finish && !t.merged && (!t.worktree || t.hasChanges) && (
            <button
              className="primary"
              title="Review und Commit durch Claude, dann zusammenführen und pushen"
              onClick={() => finish(t)}
            >
              <Icon name="check" /> Abschließen
            </button>
          )}
          {t.finish && (
            <button
              title={(t.finishMode === "merge" ? "Zusammenführen" : "Abschluss") + " abbrechen (Sitzung läuft weiter)"}
              onClick={() => run(t.id, () => api.cancelFinish(t.id))}
            >
              Abbrechen
            </button>
          )}
          {!t.finish && t.conflicts?.length > 0 && t.worktree && (
            <button title="Claude holt den aktuellen Stand und löst die Konflikte" onClick={() => resolve(t)}>
              <Icon name="merge" /> Konflikte lösen
            </button>
          )}
          {col === "review" && !t.finish && t.worktree && t.hasChanges && (
            <button
              className="subtle"
              title="Ohne Review und ohne Push: Claude dokumentiert und committet, dann wird zusammengeführt"
              onClick={() => merge(t)}
            >
              Nur zusammenführen
            </button>
          )}
          {col === "review" && (
            <button title="Nur als erledigt markieren" onClick={() => run(t.id, () => api.setTaskState(t.id, "done"))}>
              <Icon name="check" /> Erledigt
            </button>
          )}
          {col === "done" && !t.finish && !t.merged && t.worktree && t.hasChanges && <button className="subtle" title="Ohne Review und ohne Push: Claude dokumentiert und committet, dann wird zusammengeführt" onClick={() => merge(t)}>Nur zusammenführen</button>}
          {col === "done" && s && (
            <button title="Sitzung schließen (Worktree und Branch bleiben erhalten)" onClick={() => closeTaskSession(t, s)}>
              <Icon name="terminal" /> Sitzung schließen
            </button>
          )}
          {col === "done" && (
            <button title="Wieder öffnen" onClick={() => run(t.id, () => api.setTaskState(t.id, t.sessionId ? "started" : "open"))}>
              <Icon name="undo" />
            </button>
          )}
          {col !== "working" && col !== "question" && (
            <button className="danger" title="Löschen" onClick={() => remove(t)}>
              <Icon name="x" />
            </button>
          )}
        </div>
      </div>
    );
  };

  return (
    <div className={"kanban" + (task ? " with-detail" : "")}>
      <div className="kanban-columns">
        {COLUMNS.map((c) => {
          const list = tasks
            .filter((t) => columnOf(t, sessions) === c.id)
            .sort((a, b) => a.createdAt - b.createdAt);
          return (
            <div key={c.id} className={`kanban-col col-${c.id}`}>
              <div className="kanban-col-head" title={c.hint}>
                {c.label} <span className="muted">{list.length || ""}</span>
              </div>
              {c.id === "open" &&
                (adding ? (
                  <NewTask
                    projects={overview ? nodes.filter((n) => n.kind === "project") : undefined}
                    projectName={projectName}
                    onCancel={() => setAdding(false)}
                    onCreate={async (projectId, title, desc, startNow) => {
                      setAdding(false);
                      const t = await api.createTask(project?.id ?? projectId, title, desc).catch((e) => {
                        message(String(e), { kind: "warning" });
                        return null;
                      });
                      if (t && startNow) start(t);
                    }}
                  />
                ) : (
                  <button className="kanban-add" onClick={() => setAdding(true)}>
                    + Aufgabe
                  </button>
                ))}
              {list.map((t) => card(t, c.id))}
            </div>
          );
        })}
      </div>

      {task && (
        <div className="kanban-detail">
          <div className="workspace-header">
            {session && <span className={`dot ${session.status}`} />}
            <strong className="kanban-detail-title">{task.title}</strong>
            <span className="muted small">
              {session ? STATUS_LABEL[session.status] : task.state === "open" ? "nicht gestartet" : "Sitzung beendet"}
              {task.branch && !task.merged && <> · <Icon name="branch" /> {task.branch}</>}
              {overview && <> · {projectIcon(task.projectId)} {projectName(task.projectId)}</>}
            </span>
            <span style={{ flex: 1 }} />
            {session && running && (
              <button title="In eigenem Fenster öffnen" onClick={() => api.openSessionWindow(session.id, session.title)}>
                <Icon name="window" />
              </button>
            )}
            {session && task.state === "done" && (
              <button title="Sitzung schließen (Worktree und Branch bleiben erhalten)" onClick={() => closeTaskSession(task, session)}>
                <Icon name="terminal" /> Sitzung schließen
              </button>
            )}
            <button title="Schließen" onClick={() => setSelected(null)}>
              <Icon name="x" />
            </button>
          </div>
          {running && session!.questions?.length > 0 && (
            <div className="kanban-questions">
              <QuestionList questions={session!.questions} />
              <div className="muted small">Antworten im Terminal darunter: Pfeiltasten oder Zahl, dann Enter.</div>
            </div>
          )}
          {running ? (
            <div className="terminals">
              <TerminalView key={session!.id} sessionId={session!.id} visible />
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
    </div>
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
  onCancel: () => void;
  onCreate: (projectId: string, title: string, description: string, startNow: boolean) => void;
}) {
  const [title, setTitle] = useState("");
  const [desc, setDesc] = useState("");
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
  const create = (startNow: boolean) => {
    if (!ready) return;
    if (p.projects) {
      try {
        localStorage.setItem(LAST_PROJECT_KEY, projectId);
      } catch {
        /* egal */
      }
    }
    p.onCreate(projectId, title, desc, startNow);
  };
  return (
    <div className="kanban-new">
      {p.projects && (
        <select value={projectId} onChange={(e) => setProjectId(e.target.value)} title="Projekt der Aufgabe">
          {sorted.length === 0 && <option value="">Noch kein Projekt angelegt</option>}
          {sorted.map((o) => (
            <option key={o.id} value={o.id}>
              {o.label}
            </option>
          ))}
        </select>
      )}
      <input
        autoFocus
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
      <div className="kanban-card-actions">
        <button disabled={!ready} onClick={() => create(false)}>
          Anlegen
        </button>
        <button className="primary" disabled={!ready} onClick={() => create(true)}>
          <Icon name="play" /> Anlegen &amp; starten
        </button>
        <button onClick={p.onCancel}>Abbrechen</button>
      </div>
    </div>
  );
}

/** Aufgabe ohne laufende Sitzung: Text bearbeiten und starten. */
function TaskEditor({ task, onStart, busy }: { task: Task; onStart: () => void; busy: boolean }) {
  const [title, setTitle] = useState(task.title);
  const [desc, setDesc] = useState(task.description);
  const dirty = title !== task.title || desc !== task.description;
  const onPaste = imagePasteHandler(setDesc);
  useEffect(() => {
    setTitle(task.title);
    setDesc(task.description);
  }, [task.title, task.description]);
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
        <button disabled={!dirty} onClick={() => api.updateTask(task.id, title, desc)}>
          Speichern
        </button>
        {task.state !== "done" && (
          <button className="primary" disabled={busy} onClick={onStart}>
            <Icon name="play" /> {task.state === "open" ? "Starten" : "Sitzung fortsetzen"}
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
