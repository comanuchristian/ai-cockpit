/**
 * Skills im Chatfenster: Liste der eingebauten Befehle, Übersicht „Skills“ mit Erklärung und Suche.
 * Die Skills selbst liest der Kern (`session_skills`: Projekt, persönlich, Plugins). Aufruf im Chat mit `/name`;
 * Claude nutzt passende Skills außerdem von selbst.
 */
import { useEffect, useMemo, useState } from "react";
import { SkillInfo } from "./api";
import { Icon } from "./Icons";
import { MODELS } from "./StartOptions";

/** Eintrag der „/“-Vorschläge */
export interface SlashEntry {
  cmd: string;
  text: string;
  /** Herkunft, z. B. „Claude Code“, „Persönlich“, „Plugin x“ */
  source: string;
}

/** Eingebaute Befehle von Claude Code (nur solche, die ohne Auswahlmenü auskommen oder ins Terminal führen) */
export const BUILTIN: SlashEntry[] = [
  { cmd: "/compact", text: "Gespräch zusammenfassen – spart Kontext (optional mit Hinweis, was wichtig ist)" },
  { cmd: "/clear", text: "Neues Gespräch beginnen, Verlauf leeren" },
  { cmd: "/context", text: "Zeigen, wie voll der Kontext ist" },
  { cmd: "/review", text: "Änderungen prüfen lassen (Code-Review)" },
  { cmd: "/security-review", text: "Änderungen auf Sicherheitslücken prüfen" },
  { cmd: "/init", text: "CLAUDE.md mit Projekt-Hinweisen anlegen" },
  { cmd: "/rewind", text: "Zurückspulen auf eine frühere Nachricht (Auswahl im Terminal)" },
  ...MODELS.filter((m) => m.value).map((m) => ({ cmd: `/model ${m.value}`, text: `Modell wechseln: ${m.label}` })),
].map((e) => ({ ...e, source: "Claude Code" }));

/** Skills als „/“-Vorschläge (nur solche, die man selbst aufrufen darf) */
/** Eingebaute Befehle, die als Start einer Aufgabe sinnvoll sind */
const TASK_BUILTIN = ["/review", "/security-review", "/init"];

export function skillEntries(skills: SkillInfo[]): SlashEntry[] {
  return skills
    .filter((s) => !s.modelOnly)
    .map((s) => ({ cmd: `/${s.command}`, text: s.description || (s.kind === "command" ? "Eigener Befehl" : "Skill"), source: s.source }));
}

/** Passende Vorschläge zum getippten Text: erst Anfang des Namens, dann irgendwo im Namen */
export function matchSlash(all: SlashEntry[], typed: string): SlashEntry[] {
  const t = typed.trimEnd().toLowerCase();
  const start = all.filter((c) => c.cmd.toLowerCase().startsWith(t) && c.cmd !== typed.trimEnd());
  const q = t.slice(1);
  const inside =
    q.length >= 2 && !q.includes(" ")
      ? all.filter((c) => !start.includes(c) && c.cmd.toLowerCase().slice(1).includes(q))
      : [];
  return [...start, ...inside].slice(0, 40);
}

const SOURCE_HINT: Record<string, string> = {
  Projekt: "liegt im Projekt (.claude/skills, .claude/commands) – gilt für alle, die im Projekt arbeiten",
  Persönlich: "liegt in deinem Benutzerordner (~/.claude/skills, ~/.claude/commands) – gilt in jedem Projekt",
};

export function SkillsDialog({
  skills,
  error,
  onPick,
  onClose,
  forTask = false,
}: {
  skills: SkillInfo[] | null;
  error: string | null;
  onPick: (cmd: string) => void;
  onClose: () => void;
  /** Auswahl für eine Kanban-Aufgabe: nur Befehle, die als Start einer Aufgabe taugen */
  forTask?: boolean;
}) {
  const [q, setQ] = useState("");
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const groups = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const hit = (cmd: string, text: string) =>
      !needle || cmd.toLowerCase().includes(needle) || text.toLowerCase().includes(needle);
    const out: { source: string; items: { cmd: string; text: string; note?: string }[] }[] = [];
    const bySource = new Map<string, { cmd: string; text: string; note?: string }[]>();
    for (const s of skills ?? []) {
      const cmd = `/${s.command}`;
      if (!hit(cmd, s.description)) continue;
      const list = bySource.get(s.source) ?? [];
      list.push({
        cmd,
        text: s.description || (s.kind === "command" ? "Eigener Befehl (ohne Beschreibung)" : "Ohne Beschreibung"),
        note: s.modelOnly ? "nur Claude ruft ihn auf" : s.kind === "command" ? "Befehl" : undefined,
      });
      bySource.set(s.source, list);
    }
    for (const [source, items] of bySource) out.push({ source, items });
    const builtin = BUILTIN.filter((b) => (!forTask || TASK_BUILTIN.includes(b.cmd)) && hit(b.cmd, b.text));
    if (builtin.length) out.push({ source: "Claude Code", items: builtin });
    return out;
  }, [skills, q, forTask]);

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal skills-dialog" onClick={(e) => e.stopPropagation()}>
        <div className="wizard-body">
          <h2>
            <Icon name="sparkles" /> Skills
          </h2>
          {forTask ? (
            <p className="muted skills-intro">
              Die Aufgabe startet mit diesem Skill: Claude ruft ihn als Erstes auf, Titel und Beschreibung der Aufgabe sind
              sein Auftrag.
            </p>
          ) : (
          <p className="muted skills-intro">
            Skills sind Anleitungen und Werkzeuge, die Claude für bestimmte Aufgaben mitbringt. Claude nutzt passende
            Skills von selbst; gezielt rufst du einen mit <code>/name</code> auf – im Chat schlägt „/“ sie beim Tippen vor.
            Hinter den Namen kannst du schreiben, worum es gehen soll.
          </p>
          )}
          <input
            className="skills-search"
            autoFocus
            placeholder="Suchen (Name oder Beschreibung) …"
            value={q}
            onChange={(e) => setQ(e.target.value)}
          />
          {error && <p className="chat-send-error">Skills nicht lesbar: {error}</p>}
          {skills === null && !error && <p className="muted">Lädt …</p>}
          {skills !== null && groups.length === 0 && <p className="muted">Nichts gefunden.</p>}
          {groups.map((g) => (
            <section key={g.source} className="skills-group">
              <h3>
                {g.source}
                <span className="muted">
                  {" "}
                  · {g.items.length}
                  {SOURCE_HINT[g.source] ? ` · ${SOURCE_HINT[g.source]}` : g.source.startsWith("Plugin ") ? " · aus einem installierten Plugin" : g.source === "Claude Code" ? " · eingebaut" : ""}
                </span>
              </h3>
              {g.items.map((it) => (
                <div key={it.cmd} className="skills-item">
                  <div className="skills-item-head">
                    <code>{it.cmd}</code>
                    {it.note && <span className="skills-note">{it.note}</span>}
                    <span className="spacer" />
                    {it.note !== "nur Claude ruft ihn auf" && (
                      <button
                        title={forTask ? "Aufgabe mit diesem Skill starten" : "In das Nachrichtenfeld übernehmen"}
                        onClick={() => onPick(it.cmd)}
                      >
                        {forTask ? "Auswählen" : "Verwenden"}
                      </button>
                    )}
                  </div>
                  <div className="skills-item-text">{it.text}</div>
                </div>
              ))}
            </section>
          ))}
          {skills !== null && skills.length === 0 && !q && (
            <p className="muted small">
              Eigene Skills legst du als Ordner mit einer Datei <code>SKILL.md</code> in <code>~/.claude/skills/</code>{" "}
              (für dich) oder <code>.claude/skills/</code> im Projekt an; Plugins bringen weitere mit.
            </p>
          )}
        </div>
        <div className="wizard-footer">
          <span style={{ flex: 1 }} />
          <button className="primary" onClick={onClose}>
            Schließen
          </button>
        </div>
      </div>
    </div>
  );
}
