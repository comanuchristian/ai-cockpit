/**
 * Unterschiede zwischen macOS und Windows/Linux in der Oberfläche:
 * Tastenkürzel (⌘ auf dem Mac, Strg sonst) und Bezeichnungen.
 */
export const isMac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);

/** Befehlstaste: ⌘ auf dem Mac, Strg auf Windows/Linux. */
export function modKey(e: { metaKey: boolean; ctrlKey: boolean }): boolean {
  return isMac ? e.metaKey : e.ctrlKey;
}

/** Anzeige eines Kürzels, z. B. shortcut(",") → "⌘," bzw. "Strg+,". */
export function shortcut(key: string): string {
  return isMac ? `⌘${key}` : `Strg+${key}`;
}

/** Wo der Status außerhalb des Fensters steht. */
export const trayName = isMac ? "in der Menüleiste" : "im Infobereich der Taskleiste";

/** Wonach sich „System“ beim Erscheinungsbild richtet. */
export const systemName = isMac ? "macOS" : "Windows";
