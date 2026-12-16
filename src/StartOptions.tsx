/**
 * Modell und Modus für Claude beim Start einer Sitzung oder Aufgabe. Freiwillig: „Standard“ übergibt
 * nichts, dann gilt, was in Claude Code eingestellt ist. Der Kern prüft die Werte noch einmal
 * (`sessions::valid_model`/`valid_mode`).
 */

export const MODELS: { value: string; label: string; hint: string }[] = [
  { value: "", label: "Standard", hint: "Wie in Claude Code eingestellt" },
  { value: "fable", label: "Fable", hint: "Neuestes Fable-Modell" },
  { value: "opus", label: "Opus", hint: "Neuestes Opus-Modell" },
  { value: "sonnet", label: "Sonnet", hint: "Neuestes Sonnet-Modell (schneller)" },
  { value: "haiku", label: "Haiku", hint: "Neuestes Haiku-Modell (am schnellsten)" },
];

export const MODES: { value: string; label: string; hint: string }[] = [
  { value: "", label: "Standard", hint: "Wie in Claude Code eingestellt" },
  { value: "plan", label: "Planmodus", hint: "Claude plant erst und ändert nichts, bis du den Plan freigibst" },
  { value: "manual", label: "Jede Änderung fragen", hint: "Claude fragt vor Änderungen und Befehlen" },
  { value: "acceptEdits", label: "Änderungen annehmen", hint: "Dateiänderungen ohne Rückfrage, Befehle mit Rückfrage" },
  { value: "auto", label: "Automatisch", hint: "Claude entscheidet selbst, was es ohne Rückfrage darf" },
  {
    value: "bypassPermissions",
    label: "Ohne Rückfragen",
    hint: "Alles ohne Erlaubnis-Abfrage – nur in sicherer Umgebung",
  },
];

/** Anzeigename eines Modus (auch für Werte, die Claude selbst meldet, z. B. „default“). */
export function modeLabel(m: string | null | undefined): string {
  if (!m || m === "default" || m === "manual") return m === "manual" ? "Jede Änderung fragen" : "Standard";
  return MODES.find((x) => x.value === m)?.label ?? m;
}

/** Anzeigename eines Modells: „claude-opus-5-5“ → „Opus 5.5“, Kurzname → Name aus der Liste. */
export function modelLabel(m: string | null | undefined): string {
  if (!m) return "Standard";
  const short = MODELS.find((x) => x.value === m);
  if (short) return short.label;
  const full = m.match(/^claude-([a-z]+)-(\d+)(?:-(\d+))?/);
  if (full) return `${full[1][0].toUpperCase()}${full[1].slice(1)} ${full[2]}${full[3] ? "." + full[3] : ""}`;
  return m;
}

/** Zwei kleine Auswahlfelder „Modell“ und „Modus“. */
export function ModelModePicker(p: {
  model: string;
  mode: string;
  onChange: (model: string, mode: string) => void;
  compact?: boolean;
}) {
  return (
    <span className={"start-options" + (p.compact ? " compact" : "")}>
      <select
        value={p.model}
        title={"Modell: " + (MODELS.find((m) => m.value === p.model)?.hint ?? "")}
        onChange={(e) => p.onChange(e.target.value, p.mode)}
        className={p.model ? "active" : undefined}
      >
        {MODELS.map((m) => (
          <option key={m.value} value={m.value} title={m.hint}>
            {m.value ? m.label : "Modell: Standard"}
          </option>
        ))}
      </select>
      <select
        value={p.mode}
        title={"Modus: " + (MODES.find((m) => m.value === p.mode)?.hint ?? "")}
        onChange={(e) => p.onChange(p.model, e.target.value)}
        className={p.mode ? "active" : undefined}
      >
        {MODES.map((m) => (
          <option key={m.value} value={m.value} title={m.hint}>
            {m.value ? m.label : "Modus: Standard"}
          </option>
        ))}
      </select>
    </span>
  );
}
