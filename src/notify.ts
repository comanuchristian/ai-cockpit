/**
 * Mac-Mitteilungen bei Statuswechseln einer Sitzung:
 * - Rückfrage (Claude fragt nach oder braucht eine Erlaubnis)
 * - fertig (Claude hat gearbeitet und wartet jetzt auf dich)
 *
 * Keine Mitteilung, wenn du genau diese Sitzung gerade vor dir hast.
 */
import {
  isPermissionGranted,
  requestPermission,
  sendNotification,
} from "@tauri-apps/plugin-notification";
import { SessionInfo, Status } from "./api";
import { getSettings } from "./theme";

const lastStatus = new Map<string, Status>();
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
  if (viewing === s.id && document.hasFocus()) return;

  const settings = getSettings();
  let title: string | null = null;
  if (s.status === "needs_input" && settings.notifyQuestion) title = `Rückfrage: ${s.title}`;
  else if (s.status === "waiting" && prev === "working" && settings.notifyDone) title = `Fertig: ${s.title}`;
  if (!title) return;

  const body =
    s.status === "needs_input"
      ? "Claude wartet auf deine Antwort oder Erlaubnis."
      : "Claude ist fertig und wartet auf deine nächste Eingabe.";
  ensurePermission().then((ok) => ok && sendNotification({ title, body }));
}
