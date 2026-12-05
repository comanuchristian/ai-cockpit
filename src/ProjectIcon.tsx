/**
 * Projektsymbol: das Logo des Projekts (selbst gewählt oder in den Ordnern gefunden, s. `logo.rs`),
 * sonst ein Monogramm – Anfangsbuchstaben auf einer Fläche in der Projektfarbe.
 * Logos werden zwischengespeichert und beim Zurückkehren ins Fenster neu gesucht
 * (z. B. nachdem man ein logo.svg ins Projekt gelegt hat).
 */
import { useEffect, useState } from "react";
import { api, TreeNode } from "./api";
import { effectiveColor, PROJECT_COLORS } from "./colors";

const cache = new Map<string, Promise<string | null>>();
const listeners = new Set<() => void>();

/** Zwischenspeicher leeren, alle Symbole suchen neu. */
export function refreshProjectLogos() {
  cache.clear();
  listeners.forEach((l) => l());
}
// Beim Zurückkehren ins Fenster neu suchen, höchstens einmal pro Minute (Ordner durchsuchen kostet Zeit).
let lastRefresh = Date.now();
window.addEventListener("focus", () => {
  if (Date.now() - lastRefresh < 60_000) return;
  lastRefresh = Date.now();
  refreshProjectLogos();
});

function loadLogo(folders: string[], custom: string | null): Promise<string | null> {
  const key = (custom ?? "") + "\u0000" + folders.join("\u0000");
  let p = cache.get(key);
  if (!p) {
    p = api.projectLogo(folders, custom).catch(() => null);
    cache.set(key, p);
  }
  return p;
}

function useProjectLogo(node: TreeNode | undefined): string | null {
  const [logo, setLogo] = useState<string | null>(null);
  const [version, setVersion] = useState(0);
  useEffect(() => {
    const l = () => setVersion((v) => v + 1);
    listeners.add(l);
    return () => void listeners.delete(l);
  }, []);
  const folders = node?.folders ?? [];
  const custom = node?.logo ?? null;
  const key = custom + "|" + folders.join("|");
  useEffect(() => {
    if (!node || (folders.length === 0 && !custom)) {
      setLogo(null);
      return;
    }
    let alive = true;
    loadLogo(folders, custom).then((l) => alive && setLogo(l));
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, version]);
  return logo;
}

/** Anfangsbuchstaben: zwei Wörter → je ein Buchstabe („Kunde A“ → „KA“), ein Wort → einer. */
export function initials(name: string): string {
  const words = name.split(/[\s\-_.\/]+/).filter((w) => /[\p{L}\p{N}]/u.test(w));
  const first = (w: string) => (w.match(/[\p{L}\p{N}]/u)?.[0] ?? "").toUpperCase();
  if (words.length === 0) return "?";
  if (words.length === 1) return first(words[0]);
  return first(words[0]) + first(words[1]);
}

/** Feste Farbe aus dem Namen, damit Projekte ohne Farbe trotzdem unterscheidbar bleiben. */
function nameColor(name: string): string {
  let h = 0;
  for (const ch of name) h = (h * 31 + ch.codePointAt(0)!) >>> 0;
  const palette = PROJECT_COLORS.filter((c) => c.key !== "gray");
  return palette[h % palette.length].hex;
}

interface Props {
  nodes: TreeNode[];
  id: string;
  /** Kantenlänge in Pixeln */
  size?: number;
}

export function ProjectIcon({ nodes, id, size = 16 }: Props) {
  const node = nodes.find((n) => n.id === id);
  const logo = useProjectLogo(node);
  // Bild lässt sich nicht anzeigen (z. B. defektes SVG): Monogramm statt leerer Fläche
  const [broken, setBroken] = useState<string | null>(null);
  const name = node?.name ?? "?";
  if (logo && broken !== logo) {
    return (
      <img
        className="project-logo"
        src={logo}
        alt=""
        draggable={false}
        style={{ width: size, height: size }}
        onError={() => setBroken(logo)}
      />
    );
  }
  const text = initials(name);
  return (
    <span
      className="project-monogram"
      aria-hidden
      style={{
        width: size,
        height: size,
        background: effectiveColor(nodes, id) ?? nameColor(name),
        fontSize: Math.round(size * (text.length > 1 ? 0.48 : 0.62)),
        borderRadius: Math.max(3, Math.round(size * 0.24)),
      }}
    >
      {text}
    </span>
  );
}
