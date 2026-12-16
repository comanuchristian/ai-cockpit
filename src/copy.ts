/**
 * Kopieren beim Markieren: Markierter Text (Chatfenster, Terminal) landet sofort in der Zwischenablage,
 * ohne ⌘C/Strg+C. Kurze Bestätigung „Kopiert“ an der Maus.
 */

let toast: HTMLDivElement | null = null;
let hideTimer: number | undefined;
let lastCopied = "";

/** Kleines „Kopiert“ an der Stelle (x, y) bzw. unten in der Mitte. */
function showCopied(x?: number, y?: number) {
  if (!toast) {
    toast = document.createElement("div");
    toast.className = "copy-toast";
    toast.setAttribute("role", "status");
    document.body.appendChild(toast);
  }
  toast.textContent = "Kopiert";
  const w = window.innerWidth;
  const h = window.innerHeight;
  toast.style.left = `${Math.min(Math.max((x ?? w / 2) + 10, 8), w - 80)}px`;
  toast.style.top = `${Math.min(Math.max((y ?? h - 60) + 12, 8), h - 32)}px`;
  toast.classList.add("show");
  window.clearTimeout(hideTimer);
  hideTimer = window.setTimeout(() => toast?.classList.remove("show"), 900);
}

/** Text kopieren und bestätigen. Denselben Text nicht zweimal hintereinander melden (Auswahl unverändert). */
export function copyText(text: string, x?: number, y?: number) {
  if (!text.trim() || text === lastCopied) return;
  lastCopied = text;
  navigator.clipboard.writeText(text).then(
    () => showCopied(x, y),
    () => {
      lastCopied = "";
    },
  );
}

/** Neue Markierung beginnt: dieselbe Auswahl darf danach wieder gemeldet werden. */
export function resetCopied() {
  lastCopied = "";
}

/**
 * Für Bereiche mit normalem Text (Chatfenster): nach dem Loslassen der Maus die Markierung kopieren,
 * sofern sie in `root` liegt. Eingabefelder bleiben außen vor (dort markiert man zum Überschreiben).
 */
export function copySelectionIn(root: HTMLElement, e: MouseEvent) {
  const t = e.target as HTMLElement | null;
  if (t?.closest("textarea, input, select")) return;
  const sel = window.getSelection();
  if (!sel || sel.isCollapsed || sel.rangeCount === 0) return;
  const range = sel.getRangeAt(0);
  if (!root.contains(range.commonAncestorContainer)) return;
  copyText(sel.toString(), e.clientX, e.clientY);
}
