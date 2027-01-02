/**
 * Einstellungen der Oberfläche (Aussehen, Mitteilungen) und deren Anwendung.
 *
 * Zwei unabhängige Einstellungen:
 * - theme: welches Farbschema (z. B. "comanu", "github")
 * - appearance: "system" folgt dem Hell-/Dunkelmodus von macOS,
 *   "light"/"dark" legen die Variante fest.
 *
 * Gespeichert werden sie vom Rust-Kern (settings.json). Er meldet jede Änderung
 * mit "settings-changed" an alle Fenster, so wechseln auch Sitzungsfenster mit.
 * Eine Kopie liegt im localStorage, damit beim Start nichts aufblitzt.
 */
import { useSyncExternalStore } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api } from "./api";
import { DEFAULT_THEME, findTheme, Scheme, ThemeVariant } from "./themes";

export type Appearance = "system" | Scheme;

export interface Settings {
  theme: string;
  appearance: Appearance;
  /** Mac-Mitteilung, wenn eine Sitzung eine Rückfrage hat */
  notifyQuestion: boolean;
  /** Mac-Mitteilung, wenn eine Sitzung mit der Arbeit fertig ist */
  notifyDone: boolean;
  /** Projekte auf getrennten externen Laufwerken im Projektbaum ausblenden */
  hideOffline: boolean;
  /** Build-Ordner in Arbeitskopien nicht mehr gebrauchter Aufgaben automatisch löschen (Kern: cleanup.rs) */
  autoCleanup: boolean;
  /** Sprachassistent: globales Tastenkürzel ⌘⇧Leertaste (Kern meldet es an/ab, assistant.rs) */
  assistantShortcut: boolean;
  /** Sprachassistent: Antworten vorlesen */
  assistantSpeak: boolean;
  /** Sprachassistent: Stimme fürs Vorlesen („“ = automatisch, beste installierte; nur macOS) */
  assistantVoice: string;
  /** Sprachassistent: Claude-Modell (haiku, sonnet, opus) */
  assistantModel: string;
  /** Sprachassistent: Gesprächsmodus – nach jeder gesprochenen Antwort weiter zuhören */
  assistantConversation: boolean;
  /** Sprachassistent: freihändig auf den Rufname lauschen (Mikrofon dauerhaft an, Standard aus) */
  assistantWake: boolean;
  /** Rufname, mit dem eine Frage beginnt („Cockpit, …“) */
  assistantWakeName: string;
  /** Cockpit sagt von sich aus Bescheid (Sitzung fertig, Rückfrage). Ohne eigene Wahl wie `assistantWake` */
  assistantAnnounce: boolean;
}

const CACHE_KEY = "ai-cockpit.settings";
const media = window.matchMedia("(prefers-color-scheme: dark)");

function normalize(raw: unknown): Settings {
  const r = (raw && typeof raw === "object" ? raw : {}) as Partial<Settings>;
  return {
    theme: typeof r.theme === "string" ? findTheme(r.theme).id : DEFAULT_THEME,
    appearance: r.appearance === "light" || r.appearance === "dark" ? r.appearance : "system",
    notifyQuestion: r.notifyQuestion !== false,
    notifyDone: r.notifyDone !== false,
    hideOffline: r.hideOffline !== false,
    autoCleanup: r.autoCleanup !== false,
    assistantShortcut: r.assistantShortcut !== false,
    assistantSpeak: r.assistantSpeak !== false,
    assistantConversation: r.assistantConversation !== false,
    assistantWake: r.assistantWake === true,
    assistantAnnounce: typeof r.assistantAnnounce === "boolean" ? r.assistantAnnounce : r.assistantWake === true,
    assistantWakeName: typeof r.assistantWakeName === "string" && r.assistantWakeName.trim() ? r.assistantWakeName.slice(0, 30) : "Cockpit",
    assistantVoice: typeof r.assistantVoice === "string" ? r.assistantVoice.slice(0, 100) : "",
    assistantModel: ["haiku", "sonnet", "opus"].includes(r.assistantModel as string) ? (r.assistantModel as string) : "haiku",
  };
}

function readCache(): Settings {
  try {
    return normalize(JSON.parse(localStorage.getItem(CACHE_KEY) ?? "null"));
  } catch {
    return normalize(null);
  }
}

let settings: Settings = readCache();
let scheme: Scheme = "light";
let variant: ThemeVariant = findTheme(settings.theme).light;
const listeners = new Set<() => void>();

function resolveScheme(): Scheme {
  if (settings.appearance !== "system") return settings.appearance;
  return media.matches ? "dark" : "light";
}

/** Setzt die CSS-Variablen und benachrichtigt Terminal-Ansichten. */
function apply() {
  scheme = resolveScheme();
  variant = findTheme(settings.theme)[scheme];
  const root = document.documentElement;
  const vars: Record<string, string> = {
    "--bg": variant.bg,
    "--panel": variant.panel,
    "--side": variant.side,
    "--line": variant.line,
    "--text": variant.text,
    "--muted": variant.muted,
    "--accent": variant.accent,
    "--on-accent": variant.onAccent,
    "--green": variant.green,
    "--orange": variant.orange,
    "--red": variant.red,
  };
  for (const [k, v] of Object.entries(vars)) root.style.setProperty(k, v);
  root.style.colorScheme = scheme;
  root.dataset.scheme = scheme;
  listeners.forEach((l) => l());
}

/** macOS-Titelleiste anpassen; null = dem System folgen. */
function applyWindowTheme() {
  const t = settings.appearance === "system" ? null : settings.appearance;
  try {
    getCurrentWindow()
      .setTheme(t)
      .catch(() => {});
  } catch {
    /* kein Tauri-Fenster, z. B. reine Browser-Vorschau */
  }
}

function setLocal(next: Settings) {
  const changedAppearance = next.appearance !== settings.appearance;
  settings = next;
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(settings));
  } catch {
    /* ohne Cache geht es auch */
  }
  apply();
  if (changedAppearance) applyWindowTheme();
}

/** Einmal beim Start jedes Fensters aufrufen, vor dem ersten Rendern. */
export function initTheme() {
  apply();
  applyWindowTheme();
  // Folgt dem System: macOS wechselt hell/dunkel → neu anwenden.
  media.addEventListener("change", apply);
  api
    .getSettings()
    .then((s) => setLocal(normalize(s)))
    .catch(() => {});
  listen<unknown>("settings-changed", (e) => setLocal(normalize(e.payload)));
}

export function getSettings(): Settings {
  return settings;
}

export function updateSettings(patch: Partial<Settings>) {
  const next = normalize({ ...settings, ...patch });
  setLocal(next);
  api.saveSettings(next).catch((e) => alert("Einstellungen nicht gespeichert: " + e));
}

export function subscribeTheme(fn: () => void): () => void {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export function getVariant(): ThemeVariant {
  return variant;
}

export function getScheme(): Scheme {
  return scheme;
}

export function useSettings(): Settings {
  return useSyncExternalStore(subscribeTheme, getSettings);
}

export function useScheme(): Scheme {
  return useSyncExternalStore(subscribeTheme, getScheme);
}

/** Farben für xterm.js aus der aktuellen Variante. */
export function xtermTheme(v: ThemeVariant) {
  const [
    black, red, green, yellow, blue, magenta, cyan, white,
    brightBlack, brightRed, brightGreen, brightYellow, brightBlue, brightMagenta, brightCyan, brightWhite,
  ] = v.ansi;
  return {
    background: v.bg,
    foreground: v.text,
    cursor: v.text,
    cursorAccent: v.bg,
    selectionBackground: v.accent + "55",
    black, red, green, yellow, blue, magenta, cyan, white,
    brightBlack, brightRed, brightGreen, brightYellow, brightBlue, brightMagenta, brightCyan, brightWhite,
  };
}
