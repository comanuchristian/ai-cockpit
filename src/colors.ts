/**
 * Farbmarkierung für Projekte und Ordner. Feste Palette, unabhängig vom Farbschema,
 * mittlere Helligkeit, damit sie auf hellem und dunklem Hintergrund erkennbar bleibt.
 * Gespeichert wird nur der Schlüssel (`TreeNode.color`).
 */
import { TreeNode } from "./api";

export const PROJECT_COLORS: { key: string; name: string; hex: string }[] = [
  { key: "red", name: "Rot", hex: "#e5484d" },
  { key: "orange", name: "Orange", hex: "#f76b15" },
  { key: "yellow", name: "Gelb", hex: "#e2a336" },
  { key: "green", name: "Grün", hex: "#46a758" },
  { key: "teal", name: "Türkis", hex: "#12a594" },
  { key: "blue", name: "Blau", hex: "#0090ff" },
  { key: "indigo", name: "Indigo", hex: "#3e63dd" },
  { key: "purple", name: "Violett", hex: "#8e4ec6" },
  { key: "pink", name: "Pink", hex: "#d6409f" },
  { key: "brown", name: "Braun", hex: "#a07553" },
  { key: "gray", name: "Grau", hex: "#8b8d98" },
];

export function colorHex(key: string | null | undefined): string | null {
  return PROJECT_COLORS.find((c) => c.key === key)?.hex ?? null;
}

/** Farbe eines Knotens: eigene, sonst die des nächsten farbigen Ordners darüber. */
export function effectiveColor(nodes: TreeNode[], id: string | null | undefined): string | null {
  const seen = new Set<string>(); // Schutz bei fehlerhaftem Baum (Zyklus)
  let cur = nodes.find((n) => n.id === id);
  while (cur && !seen.has(cur.id)) {
    seen.add(cur.id);
    const hex = colorHex(cur.color);
    if (hex) return hex;
    cur = cur.parentId ? nodes.find((n) => n.id === cur!.parentId) : undefined;
  }
  return null;
}
