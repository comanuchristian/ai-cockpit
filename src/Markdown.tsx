/**
 * Kleine Markdown-Anzeige für Claudes Antworten im Chatfenster: Überschriften, Absätze, Listen,
 * Zitate, Codeblöcke, Tabellen und im Text `Code`, **fett**, *kursiv*, Links.
 * Baut React-Elemente (kein innerHTML) – Text aus dem Gespräch kann so nie als HTML wirken.
 * Codeblöcke haben (wie in VS Code) eine Kopfzeile mit Sprache und Knopf „Kopieren“;
 * `Code` im Text kopiert ein einfacher Klick. Dateipfade (als `Code` oder Link) öffnen per Klick im Editor,
 * wenn die Datei im Arbeitsverzeichnis existiert (`FileLinks` über den Kontext, sonst nur Kopieren).
 */
import { createContext, ReactNode, useContext, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Icon } from "./Icons";
import { copyText, resetCopied } from "./copy";

/** Dateiverweise: welche Pfade existieren, und wie man sie öffnet (vom Chatfenster gesetzt) */
export interface FileLinks {
  exists: (path: string) => boolean;
  open: (path: string, line: number | null) => void;
}
export const FileLinkContext = createContext<FileLinks | null>(null);

/** „src/a.ts:12“, „src/a.ts:12-20“, „src/a.ts#L12“ → Pfad und Zeile; null, wenn es nicht nach Pfad aussieht. */
export function parsePathRef(s: string): { path: string; line: number | null } | null {
  const t = s.trim();
  if (!t || t.length > 300 || /\s/.test(t) || /^[a-z]+:\/\//i.test(t)) return null;
  const m = t.match(/^(.+?)(?::(\d+)(?:[-:]\d+)?|#L(\d+)(?:-L?\d+)?)?$/);
  if (!m) return null;
  const path = m[1];
  // Pfad: enthält „/“ oder hat eine Dateiendung; keine Optionen wie „--watch“
  if (path.startsWith("-") || !(/\//.test(path) || /\.[A-Za-z0-9]{1,8}$/.test(path))) return null;
  if (!/^[\w@~.\/\\:-]+$/.test(path)) return null;
  const line = m[2] ?? m[3];
  return { path, line: line ? Number(line) : null };
}

/** Mögliche Dateipfade in einem Markdown-Text (`Code` und Links ohne http), zum Vorab-Prüfen. */
export function pathCandidates(text: string): string[] {
  const out = new Set<string>();
  for (const m of text.matchAll(/`([^`\n]+)`/g)) {
    const r = parsePathRef(m[1]);
    if (r) out.add(r.path);
  }
  for (const m of text.matchAll(/\]\(([^)\s]+)\)/g)) {
    const r = parsePathRef(decodeURI(m[1]));
    if (r) out.add(r.path);
  }
  return [...out];
}

type Block =
  | { t: "code"; lang: string; text: string }
  | { t: "h"; level: number; text: string }
  | { t: "list"; ordered: boolean; items: string[] }
  | { t: "quote"; text: string }
  | { t: "table"; rows: string[][] }
  | { t: "hr" }
  | { t: "p"; text: string };

const LIST = /^\s*([-*+]|\d+[.)])\s+/;

function blocks(src: string): Block[] {
  const lines = src.replace(/\r\n/g, "\n").split("\n");
  const out: Block[] = [];
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    const fence = line.match(/^\s*(```+|~~~+)\s*([\w+-]*)/);
    if (fence) {
      const close = fence[1];
      const body: string[] = [];
      i++;
      while (i < lines.length && !lines[i].trim().startsWith(close)) body.push(lines[i++]);
      i++; // schließender Zaun
      out.push({ t: "code", lang: fence[2], text: body.join("\n") });
      continue;
    }
    if (!line.trim()) {
      i++;
      continue;
    }
    const h = line.match(/^(#{1,6})\s+(.*)$/);
    if (h) {
      out.push({ t: "h", level: h[1].length, text: h[2] });
      i++;
      continue;
    }
    if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) {
      out.push({ t: "hr" });
      i++;
      continue;
    }
    if (line.trim().startsWith("|") && i + 1 < lines.length && /^\s*\|?\s*:?-{2,}/.test(lines[i + 1])) {
      const rows: string[][] = [];
      while (i < lines.length && lines[i].trim().startsWith("|")) {
        if (!/^\s*\|?\s*:?-{2,}/.test(lines[i]))
          rows.push(lines[i].trim().replace(/^\||\|$/g, "").split("|").map((c) => c.trim()));
        i++;
      }
      out.push({ t: "table", rows });
      continue;
    }
    if (line.startsWith(">")) {
      const q: string[] = [];
      while (i < lines.length && lines[i].startsWith(">")) q.push(lines[i++].replace(/^>\s?/, ""));
      out.push({ t: "quote", text: q.join("\n") });
      continue;
    }
    if (LIST.test(line)) {
      const ordered = /^\s*\d/.test(line);
      const items: string[] = [];
      while (i < lines.length && (LIST.test(lines[i]) || (/^\s{2,}\S/.test(lines[i]) && items.length))) {
        if (LIST.test(lines[i])) items.push(lines[i].replace(LIST, ""));
        else items[items.length - 1] += "\n" + lines[i].trim();
        i++;
      }
      out.push({ t: "list", ordered, items });
      continue;
    }
    const p: string[] = [];
    while (
      i < lines.length &&
      lines[i].trim() &&
      !/^(#{1,6}\s|>|\s*```|\s*~~~)/.test(lines[i]) &&
      !LIST.test(lines[i])
    )
      p.push(lines[i++]);
    out.push({ t: "p", text: p.join("\n") });
  }
  return out;
}

const INLINE = /(`[^`\n]+`)|(\*\*[^*\n]+\*\*|__[^_\n]+__)|(\*[^*\s][^*\n]*\*|_[^_\s][^_\n]*_)|(\[[^\]\n]+\]\([^)\s]+\))|(https?:\/\/[^\s)<>]+)/g;

function link(href: string, label: ReactNode, key: number) {
  const ok = /^https?:\/\//.test(href);
  if (!ok) return <FileLink key={key} href={href} label={label} />;
  return (
    <a
      key={key}
      href={ok ? href : undefined}
      title={href}
      onClick={(e) => {
        e.preventDefault();
        if (ok) openUrl(href).catch(() => {});
      }}
    >
      {label}
    </a>
  );
}

/** Sprache des Codeblocks lesbar; Befehle erkennt man an sh/bash/zsh … */
const LANG_LABEL: Record<string, string> = {
  sh: "Befehl",
  bash: "Befehl",
  zsh: "Befehl",
  shell: "Befehl",
  console: "Befehl",
  powershell: "PowerShell",
  ps1: "PowerShell",
  ts: "TypeScript",
  tsx: "TypeScript",
  js: "JavaScript",
  jsx: "JavaScript",
  rs: "Rust",
  py: "Python",
  cs: "C#",
};

/** Codeblock mit Kopfzeile (Sprache, Kopieren) wie in VS Code */
function CodeBlock({ lang, text }: { lang: string; text: string }) {
  const [done, setDone] = useState(false);
  const label = LANG_LABEL[lang.toLowerCase()] ?? (lang || "Code");
  return (
    <div className="md-code">
      <div className="md-code-head">
        <span>{label}</span>
        <button
          className="md-code-copy"
          title="Code kopieren"
          onClick={(e) => {
            resetCopied();
            copyText(text, e.clientX, e.clientY);
            setDone(true);
            window.setTimeout(() => setDone(false), 1200);
          }}
        >
          <Icon name={done ? "check" : "copy"} size={12} /> {done ? "Kopiert" : "Kopieren"}
        </button>
      </div>
      <pre data-lang={lang || undefined}>
        <code>{text}</code>
      </pre>
    </div>
  );
}

/** Link auf eine Datei (z. B. [App.tsx](src/App.tsx#L12)): öffnet im Editor, wenn vorhanden */
function FileLink({ href, label }: { href: string; label: ReactNode }) {
  const files = useContext(FileLinkContext);
  let ref: ReturnType<typeof parsePathRef> = null;
  try {
    ref = parsePathRef(decodeURI(href));
  } catch {
    ref = null;
  }
  if (!files || !ref || !files.exists(ref.path)) return <span title={href}>{label}</span>;
  const r = ref;
  return (
    <a
      href={href}
      title={`Im Editor öffnen: ${href}`}
      onClick={(e) => {
        e.preventDefault();
        files.open(r.path, r.line);
      }}
    >
      {label}
    </a>
  );
}

/** `Code` im Text: ein Klick kopiert (Markieren eines Teils bleibt möglich). Vorhandene Dateien öffnen
 *  stattdessen im Editor; ⌥-Klick (Alt) kopiert sie. */
function InlineCode({ text }: { text: string }) {
  const files = useContext(FileLinkContext);
  const ref = files ? parsePathRef(text) : null;
  if (files && ref && files.exists(ref.path)) {
    const r = ref;
    return (
      <code
        className="md-inline-copy md-file"
        title="Im Editor öffnen (⌥-Klick kopiert)"
        onClick={(e) => {
          const sel = window.getSelection();
          if (sel && !sel.isCollapsed) return;
          if (e.altKey) {
            resetCopied();
            copyText(text, e.clientX, e.clientY);
          } else files.open(r.path, r.line);
        }}
      >
        {text}
      </code>
    );
  }
  return (
    <code
      className="md-inline-copy"
      title="Klicken zum Kopieren"
      onClick={(e) => {
        const sel = window.getSelection();
        if (sel && !sel.isCollapsed) return; // markiert – das kopiert schon „Markieren = kopieren“
        if ((e.target as HTMLElement).closest("a")) return; // Teil eines Links: der Link öffnet
        resetCopied();
        copyText(text, e.clientX, e.clientY);
      }}
    >
      {text}
    </code>
  );
}

function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let last = 0;
  let k = 0;
  for (const m of text.matchAll(INLINE)) {
    const at = m.index ?? 0;
    if (at > last) out.push(text.slice(last, at));
    const s = m[0];
    if (m[1]) out.push(<InlineCode key={k++} text={s.slice(1, -1)} />);
    else if (m[2]) out.push(<strong key={k++}>{inline(s.slice(2, -2))}</strong>);
    else if (m[3]) out.push(<em key={k++}>{inline(s.slice(1, -1))}</em>);
    else if (m[4]) {
      const lm = s.match(/^\[([^\]]+)\]\(([^)]+)\)$/)!;
      out.push(link(lm[2], inline(lm[1]), k++));
    } else out.push(link(s, s, k++));
    last = at + s.length;
  }
  if (last < text.length) out.push(text.slice(last));
  // Zeilenumbrüche innerhalb eines Absatzes erhalten
  return out.flatMap((n, i): ReactNode[] =>
    typeof n === "string" ? n.split("\n").flatMap((part, j): ReactNode[] => (j ? [<br key={`b${i}-${j}`} />, part] : [part])) : [n],
  );
}

export function Markdown({ text }: { text: string }) {
  return (
    <div className="md">
      {blocks(text).map((b, i) => {
        switch (b.t) {
          case "code":
            return <CodeBlock key={i} lang={b.lang} text={b.text} />;
          case "h": {
            const H = `h${Math.min(b.level + 2, 6)}` as "h3";
            return <H key={i}>{inline(b.text)}</H>;
          }
          case "list": {
            const L = b.ordered ? "ol" : "ul";
            return (
              <L key={i}>
                {b.items.map((it, j) => (
                  <li key={j}>{inline(it)}</li>
                ))}
              </L>
            );
          }
          case "quote":
            return <blockquote key={i}>{inline(b.text)}</blockquote>;
          case "table":
            return (
              <div key={i} className="md-table">
                <table>
                  <tbody>
                    {b.rows.map((r, j) => (
                      <tr key={j}>
                        {r.map((c, n) => (j === 0 ? <th key={n}>{inline(c)}</th> : <td key={n}>{inline(c)}</td>))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            );
          case "hr":
            return <hr key={i} />;
          default:
            return <p key={i}>{inline(b.text)}</p>;
        }
      })}
    </div>
  );
}
