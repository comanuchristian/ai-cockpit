/**
 * Bausteine des Chatfensters: Arbeitsschritte (mit Kopieren, Datei öffnen, Änderung als Diff),
 * Denkschritte zum Aufklappen.
 */
import { useContext, useState } from "react";
import { ChatDiff } from "./api";
import { Icon } from "./Icons";
import { copyText, resetCopied } from "./copy";
import { FileLinkContext } from "./Markdown";

/** Werkzeugnamen verständlich */
const TOOL_LABEL: Record<string, string> = {
  Bash: "Befehl",
  Read: "Liest",
  Edit: "Ändert",
  MultiEdit: "Ändert",
  Write: "Schreibt",
  NotebookEdit: "Ändert",
  Grep: "Sucht",
  Glob: "Sucht Dateien",
  WebFetch: "Lädt Seite",
  WebSearch: "Sucht im Web",
  Task: "Unteragent",
  Agent: "Unteragent",
  TodoWrite: "Aufgabenliste",
  Skill: "Skill",
};

export function toolLabel(name: string): string {
  if (TOOL_LABEL[name]) return TOOL_LABEL[name];
  if (name.startsWith("mcp__")) return name.split("__").slice(1).join(" · ");
  return name;
}

/** Werkzeuge, deren Kurzfassung ein Dateipfad ist */
export const FILE_TOOLS = new Set(["Read", "Edit", "MultiEdit", "Write", "NotebookEdit"]);

export interface ToolStep {
  name: string;
  detail: string;
  diff?: ChatDiff;
}

type DiffLine = { t: " " | "-" | "+"; s: string };

/** Zeilenweiser Vergleich (längste gemeinsame Teilfolge). Zu groß → alles alt weg, alles neu dazu. */
export function lineDiff(a: string, b: string): DiffLine[] {
  const x = a ? a.split("\n") : [];
  const y = b ? b.split("\n") : [];
  if (x.length * y.length > 250_000) {
    return [...x.map((s): DiffLine => ({ t: "-", s })), ...y.map((s): DiffLine => ({ t: "+", s }))];
  }
  const n = x.length;
  const m = y.length;
  // L[i][j] = Länge der gemeinsamen Teilfolge von x[i..] und y[j..]
  const L = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--) L[i][j] = x[i] === y[j] ? L[i + 1][j + 1] + 1 : Math.max(L[i + 1][j], L[i][j + 1]);
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (x[i] === y[j]) {
      out.push({ t: " ", s: x[i] });
      i++;
      j++;
    } else if (L[i + 1][j] >= L[i][j + 1]) out.push({ t: "-", s: x[i++] });
    else out.push({ t: "+", s: y[j++] });
  }
  while (i < n) out.push({ t: "-", s: x[i++] });
  while (j < m) out.push({ t: "+", s: y[j++] });
  return out;
}

/** Änderung einer Datei: rot entfernt, grün hinzugefügt (wie die Diff-Ansicht in VS Code, nur kompakt) */
export function DiffView({ diff }: { diff: ChatDiff }) {
  const lines = lineDiff(diff.old, diff.new);
  const added = lines.filter((l) => l.t === "+").length;
  const removed = lines.filter((l) => l.t === "-").length;
  return (
    <div className="chat-diff">
      <div className="chat-diff-head">
        <span className="chat-diff-add">+{added}</span> <span className="chat-diff-del">−{removed}</span>
        {diff.created && <span className="muted"> · neue Datei</span>}
        {diff.truncated && <span className="muted"> · gekürzt, vollständig im Terminal bzw. in der Datei</span>}
      </div>
      <pre>
        {lines.map((l, i) => (
          <div key={i} className={l.t === "+" ? "add" : l.t === "-" ? "del" : undefined}>
            <span className="chat-diff-sign">{l.t}</span>
            {l.s || " "}
          </div>
        ))}
      </pre>
    </div>
  );
}

function ToolRow({ t }: { t: ToolStep }) {
  const files = useContext(FileLinkContext);
  const [showDiff, setShowDiff] = useState(false);
  const openable = files && FILE_TOOLS.has(t.name) && t.detail && files.exists(t.detail);
  return (
    <>
      <div className="chat-tool" title={t.detail}>
        <span className="chat-tool-name">{toolLabel(t.name)}</span>
        {t.detail &&
          (openable ? (
            <a className="chat-tool-detail" title={`Im Editor öffnen: ${t.detail}`} onClick={() => files!.open(t.detail, null)}>
              {t.detail}
            </a>
          ) : (
            <span className="chat-tool-detail">{t.detail}</span>
          ))}
        {t.diff && (
          <button className="chat-tool-diff" title="Änderung ansehen" onClick={() => setShowDiff((s) => !s)}>
            {showDiff ? "Änderung ausblenden" : "Änderung"}
          </button>
        )}
        {/* Befehle kopierbar – nur ungekürzte (der Kern kürzt lange auf 300 Zeichen mit „…“) */}
        {t.name === "Bash" && t.detail && !t.detail.endsWith("…") && (
          <button
            className="chat-tool-copy"
            title="Befehl kopieren"
            onClick={(e) => {
              resetCopied();
              copyText(t.detail, e.clientX, e.clientY);
            }}
          >
            <Icon name="copy" size={11} />
          </button>
        )}
      </div>
      {showDiff && t.diff && <DiffView diff={t.diff} />}
    </>
  );
}

/** Aufeinanderfolgende Arbeitsschritte; mehr als drei klappen zusammen. */
export function ToolGroup({ items }: { items: ToolStep[] }) {
  const [open, setOpen] = useState(false);
  const shown = open ? items : items.slice(-3);
  return (
    <div className="chat-tools">
      {items.length > 3 && (
        <button className="chat-tools-more" onClick={() => setOpen((o) => !o)}>
          {open ? "Weniger zeigen" : items.length === 4 ? "+ 1 weiterer Schritt" : `+ ${items.length - 3} weitere Schritte`}
        </button>
      )}
      {shown.map((t, i) => (
        <ToolRow key={i + (open ? 0 : items.length - shown.length)} t={t} />
      ))}
    </div>
  );
}

/** Denkschritte: zugeklappt, Klick zeigt den Text */
export function ThinkingRow({ text }: { text: string }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="chat-thinking">
      <button onClick={() => setOpen((o) => !o)} title={open ? "Zuklappen" : "Gedanken von Claude zeigen"}>
        <Icon name={open ? "chevronDown" : "chevronRight"} size={11} /> Gedanken
      </button>
      {open && <div className="chat-thinking-text">{text}</div>}
    </div>
  );
}
