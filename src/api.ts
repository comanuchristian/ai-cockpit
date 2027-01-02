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
  /** Selbst gewähltes Logo (Bildpfad), fehlt = automatisch in den Ordnern suchen */
  logo?: string | null;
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
  /** Angeheftet: steht in Liste und Kanban oben (bei Aufgaben-Sitzungen zählt `Task.pinned`) */
  pinned: boolean;
  /** Temporäres Terminal (ein-/ausklappbar, nicht in der Übersicht) */
  temporary: boolean;
  /** Offene Rückfrage von Claude (AskUserQuestion), sonst leer */
  questions: Question[];
  /** Werkzeug, das Claude gerade ausführen will (bei Erlaubnis-Abfragen) */
  pendingTool?: { name: string; detail: string } | null;
  /** Beim Start gewähltes Modell bzw. gewählter Modus (null = Standard) */
  model?: string | null;
  mode?: string | null;
}

/** Eintrag im Chatfenster (Kern: chat.rs) */
export type ChatItem =
  | { kind: "user"; text: string }
  | { kind: "assistant"; text: string }
  | { kind: "tool"; name: string; detail: string; diff?: ChatDiff }
  | { kind: "thinking"; text: string }
  | { kind: "plan"; text: string }
  | { kind: "command"; text: string };

/** Skill oder eigener Befehl, den Claude Code in der Sitzung kennt (Kern: skills.rs) */
export interface SkillInfo {
  /** Aufruf ohne „/“, z. B. „projectfacts“ oder „plugin:skill“ */
  command: string;
  description: string;
  kind: "skill" | "command";
  /** „Projekt“, „Persönlich“ oder „Plugin <name>“ */
  source: string;
  /** Nur Claude ruft ihn auf (user-invocable: false) */
  modelOnly: boolean;
}

/** Änderung einer Datei (Edit/Write), je Seite gekürzt */
export interface ChatDiff {
  file: string;
  old: string;
  new: string;
  created: boolean;
  truncated: boolean;
}

export interface ChatView {
  /** Stand der Gesprächsdatei; beim nächsten Abruf mitgeben */
  rev: number;
  items: ChatItem[];
  /** Modell und Modus laut Gespräch */
  model: string | null;
  mode: string | null;
  /** Ältere Einträge nicht geladen (stehen im Terminal) */
  truncated: boolean;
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
/** Build-Ordner eines Projekts (Kern: `cleanup.rs`) */
export interface BuildDir {
  path: string;
  /** „Rust“, „Angular“ … */
  kind: string;
  size: number;
  lastUsed: number;
  /** Liegt in der Arbeitskopie einer Aufgabe */
  worktree: boolean;
  /** Warum er gerade nicht gelöscht werden kann */
  busy: string | null;
}

export interface Task {
  id: string;
  projectId: string;
  title: string;
  description: string;
  createdAt: number;
  /** Letzte Aktion laut Aufgabe, Unix-Sekunden; mit laufender Sitzung `lastAction` nehmen */
  lastActivity: number;
  state: TaskState;
  sessionId: string | null;
  claudeId: string | null;
  folders: string[];
  repo: string | null;
  worktree: string | null;
  branch: string | null;
  baseBranch: string | null;
  /** Nur ältere Aufgaben: früher vom Cockpit zusammengeführt */
  merged: boolean;
  /** Erledigt und archiviert: im Kanban nur sichtbar, wenn der Filter „Archiv“ an ist */
  archived: boolean;
  /** Angeheftet: steht in ihrer Kanban-Spalte und mit ihrer Sitzung in der Liste oben */
  pinned: boolean;
  /** Etwas zu übernehmen: neue Commits oder offene Änderungen im Worktree (beim Auflisten berechnet) */
  hasChanges: boolean;
  /** Modell und Modus für Claude beim Start (null = Standard) */
  model?: string | null;
  mode?: string | null;
  /** Skill, mit dem die Aufgabe startet (ohne „/“; Startnachricht beginnt mit „/skill“) */
  skill?: string | null;
}

/** Hintergrundprozess einer Sitzung: Dev-Server mit Port oder Browser (siehe src-tauri/src/processes.rs) */
/** Offenes Cockpit-Browserfenster einer Sitzung (Kern: browser.rs) */
export interface SessionBrowser {
  sessionId: string;
  /** Zuletzt geladene Adresse */
  url: string;
  /** Titel der Seite, leer solange unbekannt */
  pageTitle: string;
}

export interface SessionProcess {
  pid: number;
  kind: "server" | "browser";
  /** Kurzname, z. B. „node vite“ oder „Google Chrome“ */
  name: string;
  /** Vollständiger Befehl (Tooltip) */
  command: string;
  ports: number[];
}

/** Laufwerksstand eines Projekts mit Ordnern auf externen Laufwerken (siehe src-tauri/src/drives.rs) */
export interface ProjectDrive {
  external: boolean;
  /** Laufwerk des Arbeitsverzeichnisses getrennt: Projekt nicht nutzbar */
  offline: boolean;
  /** Namen der externen Laufwerke des Projekts */
  volumes: string[];
  /** Davon gerade getrennt */
  missing: string[];
  /** Sitzungen, die nach dem Anschließen fortgesetzt werden */
  waitingSessions: number;
}

/** Ein Schritt des Abschluss-Workflows (siehe src-tauri/src/workflow.rs) */
export interface WorkflowStep {
  id: "commit" | "merge" | "push";
  label: string;
  /** found = beschrieben, restricted = nur eingeschränkt (z. B. „nur auf Anweisung“), missing = fehlt */
  status: "found" | "restricted" | "missing";
  source: string | null;
  line: string | null;
}

/** Ergebnis der Workflow-Prüfung eines Projekts */
export interface WorkflowCheck {
  git: boolean;
  repo: string | null;
  files: string[];
  steps: WorkflowStep[];
  complete: boolean;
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

/** projectfacts-Anbindung (Kern: `projectfacts.rs`); das Passwort kommt nie zurück */
export interface PfInfo {
  configured: boolean;
  host: string;
  username: string;
  hasPassword: boolean;
  /** projectfacts-Benutzer, dem der Gerätezugang gehört */
  userName: string | null;
}

export interface PfTicket {
  id: number;
  /** z. B. „IN20-4845“ */
  number: string;
  subject: string;
  state: string;
  organization: string | null;
  /** Projekt in projectfacts */
  project: string | null;
  /** Priorität aus projectfacts (Zahl, höher = wichtiger), fehlt oft */
  priority: number | null;
  /** Fälligkeit (ISO 8601) */
  due: string | null;
  changed: string | null;
  /** Ticketkanal, z. B. „Support“ oder „Projektarbeit“ */
  channel: string | null;
  /** Modul (erste Kategorie des Tickets) */
  module: string | null;
}

export interface PfTicketDetail extends PfTicket {
  contact: string | null;
  /** Text der ersten Anfrage (gekürzt) */
  content: string;
}

/** Fernsteuerung vom Smartphone (Kern: `remote.rs`) */
export interface RemoteDevice {
  id: string;
  name: string;
  pubKey: string;
  addedAt: number;
  lastSeen: number;
  /** Push-Mitteilungen eingeschaltet */
  push: boolean;
}

/** Tarif beim Relay (plans.mjs des Relays); `plans: false` = Relay ohne Tarife, alles frei */
export interface RemotePlan {
  plans: boolean;
  pro: boolean;
  devices: number | null;
  push: boolean;
  until: string | null;
  cancelAt: string | null;
  /** Kaufseite (mit Postfach), nur im kostenlosen Tarif */
  checkout: string | null;
  /** Abo verwaltbar (Kundenportal) */
  portal: boolean;
}

export interface RemoteInfo {
  enabled: boolean;
  /** Relay (fest, nur zur Anzeige), z. B. „relay.comanu.de“ */
  relay: string;
  devices: RemoteDevice[];
  lastContact: number;
  lastError: string | null;
  /** Offene Kopplung: Link fürs Handy, QR-Code (SVG), gültig bis */
  pairUrl: string | null;
  pairSvg: string | null;
  pairExpires: number | null;
  plan: RemotePlan | null;
  /** Gekoppelte Rechner dürfen Erlaubnis-Abfragen beantworten */
  allowApprove: boolean;
}

/** Sitzung auf einem anderen Rechner (Stand laut mobile/PROTOKOLL.md) */
export interface PeerSession {
  id: string;
  projectId: string;
  title: string;
  agent: Agent;
  status: Status;
  lastActivity: number;
  questions: Question[];
  pendingTool?: { name: string; detail: string };
  /** Letzte Antwort von Claude (gekürzt) */
  reply: string | null;
}

export interface PeerStatus {
  ts: number;
  computer: string;
  projects: { id: string; path: string }[];
  sessions: PeerSession[];
  tasks: {
    id: string;
    projectId: string;
    title: string;
    state: TaskState;
    sessionId: string | null;
    merged: boolean;
    archived: boolean;
  }[];
  /** Ergebnisse der letzten Aufträge von hier */
  results: { id: string; ok: boolean; text: string; at: number }[];
  /** Erlaubnis-Abfragen dort aus der Ferne freigegeben (fehlt bei älteren Versionen) */
  canApprove?: boolean;
  /** Gespräch der hier geöffneten Sitzung (fehlt bei älteren Versionen) */
  chat?: { sessionId: string; items: ChatItem[]; truncated: boolean };
}

/** Gekoppelter anderer Rechner (Kern: peers.rs) */
export interface Peer {
  id: string;
  name: string;
  addedAt: number;
  /** Der andere Rechner hat die Kopplung bestätigt */
  confirmed: boolean;
  error: string | null;
  status: PeerStatus | null;
}

/** Auftrag an einen anderen Rechner */
export type PeerOrder =
  | { type: "task"; projectId: string; title: string; description: string; start: boolean }
  | { type: "session"; projectId: string; text: string }
  | { type: "send"; sessionId: string; text: string }
  | { type: "archive"; sessionId: string }
  | { type: "answer"; sessionId: string; questions: string[]; answers: number[][] }
  | { type: "approve"; sessionId: string; tool: { name: string; detail: string }; allow: boolean }
  | { type: "stop"; sessionId: string }
  | { type: "view"; sessionId: string | null };

/** Whisper-Modell der Spracheingabe (Kern: voice.rs) */
export interface VoiceModel {
  id: string;
  label: string;
  hint: string;
  sizeMb: number;
  installed: boolean;
}

/** Stimme des Systems fürs Vorlesen (assistant.rs) */
export interface SpeechVoice {
  name: string;
  /** z. B. „de_DE“ */
  locale: string;
  quality: "premium" | "enhanced" | "standard";
}

/** Piper-Stimmen fürs Vorlesen (piper.rs) */
export interface PiperState {
  available: boolean;
  engineInstalled: boolean;
  engineMb: number;
  voices: { id: string; label: string; hint: string; sizeMb: number; installed: boolean }[];
}

/** Antwort des Sprachassistenten (assistant.rs) */
export interface AssistantReply {
  /** Claude hält sich für angesprochen; sonst wurde der Satz überhört */
  addressed: boolean;
  answer: string;
  /** Neuer Vorschlag, der auf „Ja“ wartet (Beschreibungen vom Kern) */
  proposal: { id: number; items: string[] } | null;
  /** Ergebnisse, wenn mit dieser Äußerung etwas ausgeführt wurde (Vorschlag bestätigt, Einstellung geändert) */
  done: AssistantOutcome[];
  /** `done` stammt aus dem bestätigten offenen Vorschlag */
  confirmed: boolean;
  /** Vorschläge von Claude, die der Kern verworfen hat (Grund) */
  rejected: string[];
}

export type WakeState = { on: boolean; error: string | null };

export interface AssistantOutcome {
  ok: boolean;
  text: string;
}

export interface VoiceState {
  /** In diesen Build eingebaut (beim Bauen war cmake vorhanden) */
  available: boolean;
  models: VoiceModel[];
  recording: boolean;
}

export const api = {
  voiceState: () => invoke<VoiceState>("voice_state"),
  /** Lädt ein Modell; Fortschritt per Ereignis „voice-download“ ({ model, done, total }) */
  voiceDownload: (modelId: string) => invoke<void>("voice_download", { modelId }),
  voiceCancelDownload: () => invoke<void>("voice_cancel_download"),
  voiceDelete: (modelId: string) => invoke<void>("voice_delete", { modelId }),
  /** modelId: dieses Modell lädt schon während der Aufnahme */
  voiceStart: (modelId?: string) => invoke<void>("voice_start", { modelId }),
  voiceLevel: () => invoke<number>("voice_level"),
  /** Aufnahme beenden und erkennen (language: „de“, „en“ … oder „auto“) */
  voiceStop: (modelId: string, language: string) => invoke<string>("voice_stop", { modelId, language }),
  voiceCancel: () => invoke<void>("voice_cancel"),
  /** Freihändig: auf den Rufname lauschen (an/aus); Ergebnis mit Fehler, falls es nicht ging */
  assistantWake: (enabled: boolean, name: string, model: string, language: string) =>
    invoke<WakeState>("assistant_wake", { enabled, name, model, language }),
  assistantWakeState: () => invoke<WakeState>("assistant_wake_state"),
  /** Frage nach dem Rufname abholen (einmal). call: „called“ = Rufname gehört, es wird noch gesprochen oder erkannt;
   *  „listen“ = es kam nur der Rufname, jetzt zuhören */
  assistantTakeHeard: () =>
    invoke<{ text: string | null; call: "called" | "listen" | null }>("assistant_take_heard"),
  /** VAD-Modell bereitstellen (lädt beim ersten Mal 0,9 MB); false = nicht verfügbar */
  voiceVad: () => invoke<boolean>("voice_vad"),
  /** Während der Aufnahme: wird gerade gesprochen? null = kein VAD (dann Lautstärke) */
  voiceSpeech: () => invoke<boolean | null>("voice_speech"),
  openAssistant: (listen?: boolean) => invoke<void>("open_assistant", { listen }),
  /** called: gezielt angesprochen (Rufname, Kürzel, getippt), nicht nur im Gesprächsmodus mitgehört */
  assistantAsk: (text: string, model?: string, called = false) =>
    invoke<AssistantReply>("assistant_ask", { text, model, called }),
  /** Sitzung fertig / Rückfrage: ansagen, sobald niemand redet */
  assistantAnnounce: (session: string, language?: string, voice?: string) =>
    invoke<void>("assistant_announce", { session, language, voice }),
  /** Keine Ansagen, bis der Nutzer das Cockpit wieder anspricht */
  /** Gleich kommt eine Frage: Claude schon starten, damit die Antwort schneller da ist */
  assistantWarm: () => invoke<void>("assistant_warm"),
  assistantMute: () => invoke<void>("assistant_mute"),
  assistantReset: () => invoke<void>("assistant_reset"),
  assistantConfirm: (id: number) => invoke<AssistantOutcome[]>("assistant_confirm", { id }),
  assistantDismiss: () => invoke<void>("assistant_dismiss"),
  /** voice: gewählte Systemstimme ("" = automatisch, beste installierte) */
  assistantSpeak: (text: string, language?: string, voice?: string) =>
    invoke<void>("assistant_speak", { text, language, voice }),
  /** Deutsche/englische Stimmen des Systems (nur macOS), beste zuerst; refresh liest neu */
  assistantVoices: (refresh = false) => invoke<SpeechVoice[]>("assistant_voices", { refresh }),
  /** Systemeinstellungen „Gesprochene Inhalte“ öffnen (dort weitere Stimmen laden) */
  openVoiceSettings: () => invoke<void>("open_voice_settings"),
  piperState: () => invoke<PiperState>("piper_state"),
  /** Lädt Stimme (und beim ersten Mal das Programm); Fortschritt per „piper-download“ ({ model, done, total }) */
  piperDownload: (voiceId: string) => invoke<void>("piper_download", { voiceId }),
  piperDelete: (voiceId: string) => invoke<void>("piper_delete", { voiceId }),
  assistantSpeaking: () => invoke<boolean>("assistant_speaking"),
  assistantStopSpeaking: () => invoke<void>("assistant_stop_speaking"),
  getNodes: () => invoke<TreeNode[]>("get_nodes"),
  /** Nur Projekte mit externen Ordnern; Änderungen meldet das Ereignis „drives-changed“ */
  driveStatus: () => invoke<Record<string, ProjectDrive>>("drive_status"),
  saveNodes: (nodes: TreeNode[]) => invoke<void>("save_nodes", { nodes }),
  /** Projektlogo als Data-URL (eigenes Bild oder in den Ordnern gefunden), null = keins */
  projectLogo: (folders: string[], custom: string | null) =>
    invoke<string | null>("project_logo", { folders, custom }),
  listSessions: () => invoke<SessionInfo[]>("list_sessions"),
  startSession: (projectId: string, agent: Agent, title: string, cols: number, rows: number, model?: string | null, mode?: string | null) =>
    invoke<SessionInfo>("start_session", { projectId, agent, title, cols, rows, model: model || null, mode: mode || null }),
  /** Chatfenster: Gespräch lesen (null = seit rev nichts Neues), Nachricht schicken, Rückfrage beantworten */
  sessionChat: (id: string, rev: number | null) => invoke<ChatView | null>("session_chat", { id, rev }),
  chatSend: (id: string, text: string) => invoke<void>("chat_send", { id, text }),
  sessionSkills: (id: string) => invoke<SkillInfo[]>("session_skills", { id }),
  /** Skills eines Projekts (erster Ordner), z. B. für „+ Aufgabe“ */
  projectSkills: (projectId: string) => invoke<SkillInfo[]>("project_skills", { projectId }),
  sessionFiles: (id: string, query: string) => invoke<string[]>("session_files", { id, query }),
  filesExist: (id: string, paths: string[]) => invoke<boolean[]>("files_exist", { id, paths }),
  openInEditor: (id: string, path: string, line: number | null) => invoke<void>("open_in_editor", { id, path, line }),
  chatAnswer: (id: string, questions: string[], answers: number[][]) =>
    invoke<string>("chat_answer", { id, questions, answers }),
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
  setSessionPinned: (id: string, pinned: boolean) => invoke<void>("set_session_pinned", { id, pinned }),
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
  createTask: (
    projectId: string,
    title: string,
    description: string,
    model?: string | null,
    mode?: string | null,
    skill?: string | null,
  ) =>
    invoke<Task>("create_task", { projectId, title, description, model: model || null, mode: mode || null, skill: skill || null }),
  updateTask: (
    id: string,
    title: string,
    description: string,
    model?: string | null,
    mode?: string | null,
    skill?: string | null,
  ) => invoke<void>("update_task", { id, title, description, model: model || null, mode: mode || null, skill: skill || null }),
  setTaskState: (id: string, taskState: TaskState) => invoke<void>("set_task_state", { id, taskState }),
  /** Erledigte Aufgaben archivieren bzw. zurückholen (nicht erledigte überspringt der Kern) */
  setTasksArchived: (ids: string[], archived: boolean) => invoke<void>("set_tasks_archived", { ids, archived }),
  setTaskPinned: (id: string, pinned: boolean) => invoke<void>("set_task_pinned", { id, pinned }),
  startTask: (id: string) => invoke<SessionInfo>("start_task", { id }),
  /** Beschreiben die Vorgaben des Projekts (CLAUDE.md …), wie Aufgaben abgeschlossen werden? */
  checkWorkflow: (projectId: string) => invoke<WorkflowCheck>("check_workflow", { projectId }),
  deleteTask: (id: string) => invoke<void>("delete_task", { id }),
  /** Dev-Server und Browser, die die Sitzungen gestartet haben (nur Sitzungen mit Treffern im Ergebnis) */
  sessionProcesses: (ids: string[]) => invoke<Record<string, SessionProcess[]>>("session_processes", { ids }),
  stopSessionProcess: (sessionId: string, pid: number) => invoke<void>("stop_session_process", { sessionId, pid }),
  openSessionBrowser: (sessionId: string, sessionTitle: string, url: string) =>
    invoke<void>("open_session_browser", { sessionId, sessionTitle, url }),
  sessionBrowsers: () => invoke<Record<string, SessionBrowser>>("session_browsers"),
  forgetSessionBrowser: (sessionId: string) => invoke<void>("forget_session_browser", { sessionId }),
  checkUpdate: () => invoke<UpdateInfo>("check_update"),
  startUpdate: () => invoke<void>("start_update"),
  installUpdate: () => invoke<void>("install_update"),
  remoteState: () => invoke<RemoteInfo>("remote_state"),
  remoteConfigure: (enabled: boolean) => invoke<RemoteInfo>("remote_configure", { enabled }),
  remoteAllowApprove: (allow: boolean) => invoke<RemoteInfo>("remote_allow_approve", { allow }),
  peerList: () => invoke<Peer[]>("peer_list"),
  peerAdd: (link: string) => invoke<void>("peer_add", { link }),
  peerRemove: (id: string) => invoke<void>("peer_remove", { id }),
  /** Dieser Rechner wird gerade angezeigt (häufiger abfragen), null = keiner */
  peerWatch: (id: string | null) => invoke<void>("peer_watch", { id }),
  /** Gibt die Kennung des Auftrags zurück; Ergebnis in `status.results` */
  peerSend: (id: string, order: PeerOrder) => invoke<string>("peer_send", { id, order }),
  remotePair: () => invoke<RemoteInfo>("remote_pair"),
  remoteCancelPair: () => invoke<RemoteInfo>("remote_cancel_pair"),
  remoteRemoveDevice: (id: string) => invoke<RemoteInfo>("remote_remove_device", { id }),
  remoteRefreshPlan: () => invoke<RemoteInfo>("remote_refresh_plan"),
  remotePortalUrl: () => invoke<string>("remote_portal_url"),
  pfState: () => invoke<PfInfo>("pf_state"),
  /** Leeres Passwort = gespeichertes behalten. Prüft den Zugang. */
  pfConfigure: (host: string, username: string, password: string) =>
    invoke<PfInfo>("pf_configure", { host, username, password }),
  pfForget: () => invoke<PfInfo>("pf_forget"),
  /** Eigene offene Tickets (Verantwortlicher = Benutzer des Gerätezugangs) */
  /** `query` sucht in projectfacts (Nummer, Betreff); leer = die zuletzt geänderten */
  pfMyTickets: (query = "", force = false) => invoke<PfTicket[]>("pf_my_tickets", { force, query }),
  pfTicket: (id: number) => invoke<PfTicketDetail>("pf_ticket", { id }),
  /** Popup „Neu in Version X“: laufende Version und ab welcher Version Neuerungen zu zeigen sind */
  whatsNew: () => invoke<{ current: string; since: string | null }>("whats_new"),
  whatsNewSeen: () => invoke<void>("whats_new_seen"),
  /** Build-Ordner aller Projekte suchen und messen (dauert bei vielen GB etwas) */
  cleanupScan: () => invoke<BuildDir[]>("cleanup_scan"),
  cleanupDelete: (paths: string[]) => invoke<{ freed: number; errors: string[] }>("cleanup_delete", { paths }),
  /** Letztes automatisches Aufräumen (`at` 0 = noch nie) */
  cleanupLast: () => invoke<{ at: number; freed: number; total: number }>("cleanup_last"),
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

/** Zeit seit einem Zeitpunkt, kurz („vor 5 Min.“). */
export function ago(ts: number): string {
  const s = Math.max(0, nowSec() - ts);
  if (s < 60) return "gerade eben";
  if (s < 3600) return `vor ${Math.floor(s / 60)} Min.`;
  if (s < 86400) return `vor ${Math.floor(s / 3600)} Std.`;
  return `vor ${Math.floor(s / 86400)} Tg.`;
}

/** Letzte Aktion einer Aufgabe und/oder ihrer Sitzung: der spätere Zeitpunkt. */
export function lastAction(task?: Task | null, session?: SessionInfo | null): number {
  return Math.max(task?.lastActivity ?? 0, session?.lastActivity ?? 0);
}

/** Genauer Zeitpunkt als Tooltip, z. B. „Letzte Aktion: 23.12.26, 14:05“ */
export function lastActionTitle(ts: number): string {
  return `Letzte Aktion: ${new Date(ts * 1000).toLocaleString("de-DE", { dateStyle: "short", timeStyle: "short" })}`;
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
