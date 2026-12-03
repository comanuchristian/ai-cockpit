import { invoke } from "@tauri-apps/api/core";

export type NodeKind = "group" | "project";

export interface TreeNode {
  id: string;
  parentId: string | null;
  kind: NodeKind;
  name: string;
  folders: string[];
  order: number;
  /** Farbmarkierung (Schlüssel aus colors.ts), fehlt = keine eigene Farbe */
  color?: string | null;
}

export type Status = "starting" | "working" | "waiting" | "needs_input" | "exited";
export type Agent = "claude" | "shell";

export interface SessionInfo {
  id: string;
  projectId: string;
  title: string;
  agent: Agent;
  status: Status;
  startedAt: number;
  /** Zuletzt angefasst (Statuswechsel oder Eingabe), Unix-Sekunden */
  lastActivity: number;
  /** Archivier-Vorschlag bis dahin zurückgestellt */
  snoozedUntil: number;
  /** Temporäres Terminal (ein-/ausklappbar, nicht in der Übersicht) */
  temporary: boolean;
  /** Offene Rückfrage von Claude (AskUserQuestion), sonst leer */
  questions: Question[];
}

/** Eine Frage, die Claude mit Antwortmöglichkeiten stellt */
export interface Question {
  question: string;
  /** Kurzes Stichwort zur Frage */
  header: string;
  /** Mehrfachauswahl möglich (sonst genau eine Antwort) */
  multiSelect: boolean;
  options: { label: string; description: string }[];
}

/** Archivierte Sitzung mit Wiedervorlage (siehe src-tauri/src/archive.rs) */
export interface ArchiveEntry {
  id: string;
  projectId: string;
  title: string;
  agent: Agent;
  claudeId: string | null;
  startedAt: number;
  archivedAt: number;
  note: string;
  remindAt: number | null;
  checkPrompt: string | null;
  checkEveryHours: number;
  lastCheckAt: number | null;
  lastCheckResult: string | null;
  due: boolean;
  dueReason: string | null;
  checking: boolean;
}

export interface ArchivePlan {
  note: string;
  remindAt: number | null;
  checkPrompt: string | null;
  checkEveryHours: number;
}

export type TaskState = "open" | "started" | "done";

/** Kanban-Aufgabe (siehe src-tauri/src/tasks.rs) */
export interface Task {
  id: string;
  projectId: string;
  title: string;
  description: string;
  createdAt: number;
  state: TaskState;
  sessionId: string | null;
  claudeId: string | null;
  folders: string[];
  repo: string | null;
  worktree: string | null;
  branch: string | null;
  baseBranch: string | null;
  merged: boolean;
  /** „Abschließen“/„Nur zusammenführen“ läuft: Auftrag geschickt bzw. Claude arbeitet daran */
  finish: "requested" | "reviewing" | null;
  /** complete = Abschließen (Review, zusammenführen, pushen), merge = Nur zusammenführen (dokumentieren, zusammenführen) */
  finishMode: "complete" | "merge";
  /** Letzter Fehler beim Abschließen/Nur zusammenführen */
  finishError: string | null;
  /** Dateien mit Konflikten beim letzten Zusammenführen (dann „Konflikte lösen“ anbieten) */
  conflicts: string[];
  /** Etwas zu übernehmen: neue Commits oder offene Änderungen im Worktree (beim Auflisten berechnet) */
  hasChanges: boolean;
}

/** Stand der Aktualisierung (siehe src-tauri/src/update.rs) */
export interface UpdateInfo {
  dev: boolean;
  sourceFound: boolean;
  sourceDir: string;
  available: boolean;
  builtAt: number;
  changedFiles: number;
  /** "source": aus dem Quellcode bauen (macOS); "release": Installer von GitHub (Windows) */
  mode: "source" | "release";
  /** Laufende Version, z. B. "0.1.1" */
  version: string;
  /** Neueste Version auf GitHub (nur "release"), null = unbekannt/offline */
  latest: string | null;
  building: boolean;
  ready: boolean;
  error: string | null;
  log: string[];
}

/** Vorschlag von Claude fürs Archivieren */
export interface ArchiveSuggestion {
  notiz?: string;
  tage?: number | null;
  pruefung?: string | null;
}

/** Fernsteuerung vom Smartphone (Kern: `remote.rs`) */
export interface RemoteDevice {
  id: string;
  name: string;
  pubKey: string;
  addedAt: number;
  lastSeen: number;
}

export interface RemoteInfo {
  enabled: boolean;
  relayUrl: string;
  devices: RemoteDevice[];
  lastContact: number;
  lastError: string | null;
  /** Offene Kopplung: Link fürs Handy, QR-Code (SVG), gültig bis */
  pairUrl: string | null;
  pairSvg: string | null;
  pairExpires: number | null;
}

export const api = {
  getNodes: () => invoke<TreeNode[]>("get_nodes"),
  saveNodes: (nodes: TreeNode[]) => invoke<void>("save_nodes", { nodes }),
  listSessions: () => invoke<SessionInfo[]>("list_sessions"),
  startSession: (projectId: string, agent: Agent, title: string, cols: number, rows: number) =>
    invoke<SessionInfo>("start_session", { projectId, agent, title, cols, rows }),
  writeSession: (id: string, data: string) => invoke<void>("write_session", { id, data }),
  /** Bild aus der Zwischenablage als Temp-Datei ablegen, liefert den einzufügenden Pfad */
  savePastedImage: (data: string, mime: string) =>
    invoke<string>("save_pasted_image", { data, mime }),
  /** Bild für eine Kanban-Aufgabe dauerhaft ablegen (Datenordner/task-images); Rückgabe: Pfad */
  saveTaskImage: (data: string, mime: string) => invoke<string>("save_task_image", { data, mime }),
  /** Aufgabenbild als Data-URL (Vorschau) */
  taskImageData: (path: string) => invoke<string>("task_image_data", { path }),
  resizeSession: (id: string, cols: number, rows: number) =>
    invoke<void>("resize_session", { id, cols, rows }),
  startTempTerminal: (projectId: string | null, sessionId: string | null, cols: number, rows: number) =>
    invoke<SessionInfo>("start_temp_terminal", { projectId, sessionId, cols, rows }),
  keepSession: (id: string, title: string) => invoke<SessionInfo>("keep_session", { id, title }),
  renameSession: (id: string, title: string) => invoke<SessionInfo>("rename_session", { id, title }),
  sessionBuffer: (id: string) => invoke<string>("session_buffer", { id }),
  closeSession: (id: string) => invoke<void>("close_session", { id }),
  openSessionWindow: (id: string, title: string) =>
    invoke<void>("open_session_window", { id, title }),
  snoozeSession: (id: string, until: number) => invoke<void>("snooze_session", { id, until }),
  listArchive: () => invoke<ArchiveEntry[]>("list_archive"),
  archiveSession: (id: string, plan: ArchivePlan) => invoke<void>("archive_session", { id, plan }),
  updateArchive: (id: string, plan: ArchivePlan) => invoke<void>("update_archive", { id, plan }),
  dismissArchive: (id: string, remindAt: number | null) =>
    invoke<void>("dismiss_archive", { id, remindAt }),
  deleteArchive: (id: string) => invoke<void>("delete_archive", { id }),
  restoreArchive: (id: string) => invoke<SessionInfo>("restore_archive", { id }),
  suggestArchive: (id: string) => invoke<ArchiveSuggestion>("suggest_archive", { id }),
  checkArchiveNow: (id: string) => invoke<void>("check_archive_now", { id }),
  listTasks: () => invoke<Task[]>("list_tasks"),
  createTask: (projectId: string, title: string, description: string) =>
    invoke<Task>("create_task", { projectId, title, description }),
  updateTask: (id: string, title: string, description: string) =>
    invoke<void>("update_task", { id, title, description }),
  setTaskState: (id: string, taskState: TaskState) => invoke<void>("set_task_state", { id, taskState }),
  startTask: (id: string) => invoke<SessionInfo>("start_task", { id }),
  /** Nur zusammenführen: Claude dokumentiert und committet, danach führt das Cockpit zusammen (ohne Push). */
  mergeTask: (id: string) => invoke<void>("merge_task", { id }),
  /** Review + Commit durch Claude, danach automatisch zusammenführen und pushen */
  finishTask: (id: string) => invoke<void>("finish_task", { id }),
  cancelFinish: (id: string) => invoke<void>("cancel_finish", { id }),
  /** Claude in der Aufgabe die Konflikte lösen lassen (Dateien aus `task.conflicts`). */
  resolveConflicts: (id: string, files: string[]) => invoke<void>("resolve_conflicts", { id, files }),
  deleteTask: (id: string) => invoke<void>("delete_task", { id }),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  startUpdate: () => invoke<void>("start_update"),
  installUpdate: () => invoke<void>("install_update"),
  remoteState: () => invoke<RemoteInfo>("remote_state"),
  remoteConfigure: (enabled: boolean, relayUrl: string) =>
    invoke<RemoteInfo>("remote_configure", { enabled, relayUrl }),
  remotePair: () => invoke<RemoteInfo>("remote_pair"),
  remoteCancelPair: () => invoke<RemoteInfo>("remote_cancel_pair"),
  remoteRemoveDevice: (id: string) => invoke<RemoteInfo>("remote_remove_device", { id }),
  getSettings: () => invoke<unknown>("get_settings"),
  saveSettings: (settings: unknown) => invoke<void>("save_settings", { settings }),
};

export function b64ToBytes(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

/** Bytes → Base64, stückweise (große Bilder würden String.fromCharCode(...alle) sprengen). */
export function bytesToB64(bytes: Uint8Array): string {
  let bin = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    bin += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(bin);
}

export const STATUS_LABEL: Record<Status, string> = {
  starting: "startet",
  working: "arbeitet",
  waiting: "fertig, wartet auf dich",
  needs_input: "Rückfrage",
  exited: "beendet",
};

/** Statustext einer Sitzung. Terminals melden keinen Status, sie laufen einfach. */
export function statusLabel(s: Pick<SessionInfo, "agent" | "status">): string {
  if (s.agent === "shell" && s.status !== "exited") return "Terminal";
  return STATUS_LABEL[s.status];
}

export function newId(): string {
  return crypto.randomUUID();
}

/** Pfad eines Knotens als "Kunde A / Webshop". */
export function nodePath(nodes: TreeNode[], id: string): string {
  const parts: string[] = [];
  let cur = nodes.find((n) => n.id === id);
  while (cur) {
    parts.unshift(cur.name);
    cur = cur.parentId ? nodes.find((n) => n.id === cur!.parentId) : undefined;
  }
  return parts.join(" / ");
}

export function isDescendant(nodes: TreeNode[], id: string, ancestorId: string): boolean {
  let cur = nodes.find((n) => n.id === id);
  while (cur?.parentId) {
    if (cur.parentId === ancestorId) return true;
    cur = nodes.find((n) => n.id === cur!.parentId);
  }
  return false;
}

export function shortPath(p: string): string {
  // macOS /Users/<name>, Windows C:\Users\<name> → ~
  return p.replace(/^\/Users\/[^/]+/, "~").replace(/^[A-Za-z]:[\\/]Users[\\/][^\\/]+/i, "~");
}

export const DAY = 86400;

export function nowSec(): number {
  return Math.floor(Date.now() / 1000);
}

/** Datum lesbar, z. B. „Mo., 7.12.“ */
export function fmtDate(ts: number): string {
  return new Date(ts * 1000).toLocaleDateString("de-DE", { weekday: "short", day: "numeric", month: "numeric" });
}

/** Zeitpunkt „in n Tagen, 9 Uhr“ */
export function daysFromNow(n: number): number {
  const d = new Date();
  d.setDate(d.getDate() + n);
  d.setHours(9, 0, 0, 0);
  return Math.floor(d.getTime() / 1000);
}

/** Eine Nutzungsgrenze des Claude-Abos (siehe src-tauri/src/usage.rs) */
export interface UsageWindow {
  key: string;
  label: string;
  /** Verbraucht in Prozent (0–100) */
  percent: number;
  /** Zurücksetzen (ISO 8601), falls bekannt */
  resetsAt: string | null;
}

export interface UsageReport {
  plan: string | null;
  windows: UsageWindow[];
  fetchedAt: number;
}

/** Nutzung des Claude-Abos; `force` umgeht den 60-s-Zwischenspeicher im Kern. */
export function subscriptionUsage(force = false): Promise<UsageReport> {
  return invoke("subscription_usage", { force });
}
