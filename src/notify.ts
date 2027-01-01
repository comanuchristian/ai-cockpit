/**
 * Mac-Mitteilungen bei Statuswechseln einer Sitzung:
 * - Rückfrage (Claude fragt nach oder braucht eine Erlaubnis)
 * - fertig (Claude hat gearbeitet und wartet jetzt auf dich)
 *
 * Keine Mitteilung, wenn du genau diese Sitzung gerade vor dir hast.
 *
 * Zusätzlich sagt der Sprachassistent Bescheid (Einstellung `assistantAnnounce`, Kern: assistant.rs). Das auch bei
 * der sichtbaren Sitzung, wenn Claude länger gearbeitet hat – dann schaut man meist nicht mehr hin.
 */
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { api, SessionInfo, Status } from "./api";
import { getSettings } from "./theme";
import { voiceLanguage } from "./voice";

const lastStatus = new Map<string, Status>();
/** Seit wann eine Sitzung arbeitet (nur solange sie es tut) */
const workingSince = new Map<string, number>();
/** So lange muss Claude gearbeitet haben, damit auch die sichtbare Sitzung angesagt wird */
const LONG_WORK_MS = 30_000;
let allowed: boolean | null = null;

async function ensurePermission(): Promise<boolean> {
  if (allowed !== null) return allowed;
  try {
    allowed = (await isPermissionGranted()) || (await requestPermission()) === "granted";
  } catch {
    allowed = false;
  }
  return allowed;
}

/** Bekannte Sitzungen merken, ohne Mitteilung (z. B. beim Start der App). */
export function rememberStatuses(list: SessionInfo[]) {
  for (const s of list) if (!lastStatus.has(s.id)) lastStatus.set(s.id, s.status);
}

/**
 * Bei jedem Status-Ereignis aufrufen.
 * @param viewing ID der Sitzung, die gerade im (fokussierten) Fenster sichtbar ist
 */
export function onStatusChange(s: SessionInfo, viewing: string | null) {
  const prev = lastStatus.get(s.id);
  lastStatus.set(s.id, s.status);
  if (prev === s.status) return;
  const worked = Date.now() - (workingSince.get(s.id) ?? Date.now());
  if (s.status === "working") workingSince.set(s.id, Date.now());
  else workingSince.delete(s.id);

  const settings = getSettings();
  const inView = viewing === s.id && document.hasFocus();
  const news = s.status === "needs_input" || (s.status === "waiting" && prev === "working");
  if (news && settings.assistantAnnounce && !s.temporary && (!inView || worked >= LONG_WORK_MS))
    api.assistantAnnounce(s.id, voiceLanguage(), settings.assistantVoice).catch(() => {});
  if (inView) return;

  notifySession(s.status, prev, s.title);
}

/** Mitteilung bei Rückfrage/fertig, soweit eingeschaltet (auch für Sitzungen anderer Rechner). */
export function notifySession(status: Status, prev: Status | undefined, name: string) {
  const settings = getSettings();
  let title: string | null = null;
  if (status === "needs_input" && settings.notifyQuestion) title = `Rückfrage: ${name}`;
  else if (status === "waiting" && prev === "working" && settings.notifyDone) title = `Fertig: ${name}`;
  if (!title) return;

  const body =
    status === "needs_input"
      ? "Claude wartet auf deine Antwort oder Erlaubnis."
      : "Claude ist fertig und wartet auf deine nächste Eingabe.";
  ensurePermission().then((ok) => ok && sendNotification({ title, body }));
}
