// Bilder in Kanban-Aufgaben: Screenshot mit ⌘V / Strg+V in die Beschreibung einfügen.
// Der Kern legt das Bild dauerhaft im Datenordner ab (`task-images/`, siehe paste.rs);
// in der Beschreibung steht dann `[Bild: <pfad>]`. Claude bekommt die Beschreibung beim Start
// und sieht sich die Bilder mit dem Read-Werkzeug an.

import { useEffect, useState } from "react";
import { message } from "@tauri-apps/plugin-dialog";
import { api, bytesToB64 } from "./api";
import { Icon } from "./Icons";

const TOKEN = /\[Bild: ([^\]\n]+)\]/g;

/** Alle Bildpfade in einer Beschreibung (gleiche Regel wie `image_paths` im Kern). */
export function imagePaths(text: string): string[] {
  return Array.from(text.matchAll(TOKEN), (m) => m[1].trim()).filter(Boolean);
}

/** Beschreibung für die Karte: Bildmarkierungen gekürzt auf „[Bild]“. */
export function shortDescription(text: string): string {
  return text.replace(TOKEN, "[Bild]");
}

/** Bild als Markierung einfügen: eigene Zeile, an der Cursorposition des Feldes (sonst am Ende). */
function insertToken(text: string, token: string, el: HTMLTextAreaElement | HTMLInputElement | null): string {
  const pos = el instanceof HTMLTextAreaElement && document.activeElement === el ? el.selectionStart ?? text.length : text.length;
  const before = text.slice(0, pos);
  const after = text.slice(el instanceof HTMLTextAreaElement && document.activeElement === el ? el.selectionEnd ?? pos : pos);
  const pre = before && !before.endsWith("\n") ? "\n" : "";
  const post = after && !after.startsWith("\n") ? "\n" : "";
  return before + pre + token + post + after;
}

/**
 * Paste-Handler für Titel- und Beschreibungsfeld: Enthält die Zwischenablage ein Bild (und keinen Text),
 * wird es abgelegt und als `[Bild: …]` in die Beschreibung eingefügt. Text wird normal eingefügt.
 */
export function imagePasteHandler(setDesc: (fn: (d: string) => string) => void) {
  return (e: React.ClipboardEvent<HTMLTextAreaElement | HTMLInputElement>) => {
    const cd = e.clipboardData;
    if (!cd || cd.getData("text/plain")) return;
    const files = Array.from(cd.items)
      .filter((i) => i.kind === "file" && i.type.startsWith("image/"))
      .map((i) => i.getAsFile())
      .filter((f): f is File => !!f);
    if (!files.length) return;
    e.preventDefault();
    // Nur das Beschreibungsfeld bekommt die Markierung an der Cursorposition
    const el = e.currentTarget instanceof HTMLTextAreaElement ? e.currentTarget : null;
    (async () => {
      for (const file of files) {
        try {
          const buf = await file.arrayBuffer();
          const path = await api.saveTaskImage(bytesToB64(new Uint8Array(buf)), file.type);
          setDesc((d) => insertToken(d, `[Bild: ${path}]`, el));
        } catch (err) {
          await message(`Bild nicht eingefügt: ${err}`, { kind: "warning" });
        }
      }
    })();
  };
}

/** Vorschau der Bilder einer Beschreibung; Klick vergrößert, ✕ entfernt die Markierung. */
export function TaskImageStrip({ text, onRemove }: { text: string; onRemove?: (path: string) => void }) {
  const paths = imagePaths(text);
  const [urls, setUrls] = useState<Record<string, string | null>>({});
  const [big, setBig] = useState<string | null>(null);
  const key = paths.join("\n");

  useEffect(() => {
    let alive = true;
    for (const p of paths) {
      if (p in urls) continue;
      api
        .taskImageData(p)
        .then((u) => alive && setUrls((x) => ({ ...x, [p]: u })))
        .catch(() => alive && setUrls((x) => ({ ...x, [p]: null })));
    }
    return () => {
      alive = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);

  if (!paths.length) return null;
  return (
    <>
      <div className="task-images">
        {paths.map((p, i) => (
          <div key={p + i} className="task-image" title={p}>
            {urls[p] ? (
              <img src={urls[p]!} alt={`Bild ${i + 1}`} onClick={() => setBig(urls[p]!)} />
            ) : (
              <span className="muted small">{urls[p] === null ? "fehlt" : "…"}</span>
            )}
            {onRemove && (
              <button className="task-image-remove" title="Bild aus der Beschreibung entfernen" onClick={() => onRemove(p)}>
                <Icon name="x" />
              </button>
            )}
          </div>
        ))}
      </div>
      {big && (
        <div className="task-image-overlay" onClick={() => setBig(null)}>
          <img src={big} alt="Bild" />
        </div>
      )}
    </>
  );
}

/** Markierung eines Bildes (samt ihrer Zeile, wenn sie allein steht) aus dem Text entfernen. */
export function removeImage(text: string, path: string): string {
  const token = `[Bild: ${path}]`;
  const lines = text.split("\n");
  const i = lines.findIndex((l) => l.includes(token));
  if (i < 0) return text;
  if (lines[i].trim() === token) lines.splice(i, 1);
  else lines[i] = lines[i].replace(token, "").trimEnd();
  return lines.join("\n");
}
