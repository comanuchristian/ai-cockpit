import { useRef } from "react";

/**
 * Titel einer Sitzung, der sich direkt bearbeiten lässt (Doppelklick oder Stift-Symbol).
 * Enter oder Klick daneben speichert, Esc bricht ab. Leere oder unveränderte Eingaben
 * werden verworfen.
 */
export function SessionTitle(p: {
  title: string;
  editing: boolean;
  onEdit: (editing: boolean) => void;
  onRename: (title: string) => void;
  className?: string;
  as?: "div" | "strong";
}) {
  const cancelled = useRef(false);
  const Tag = p.as ?? "div";

  if (!p.editing) {
    return (
      <Tag
        className={p.className}
        title={`${p.title}\n(Doppelklick zum Umbenennen)`}
        onDoubleClick={(e) => {
          e.stopPropagation();
          p.onEdit(true);
        }}
      >
        {p.title}
      </Tag>
    );
  }
  return (
    <input
      className="session-title-input"
      autoFocus
      defaultValue={p.title}
      maxLength={120 /* wie MAX_TITLE_CHARS in sessions.rs */}
      onFocus={(e) => e.target.select()}
      onClick={(e) => e.stopPropagation()}
      onDoubleClick={(e) => e.stopPropagation()}
      onBlur={(e) => {
        const v = e.target.value.trim();
        if (!cancelled.current && v && v !== p.title) p.onRename(v);
        cancelled.current = false;
        p.onEdit(false);
      }}
      onKeyDown={(e) => {
        // Tasten nicht an das Terminal oder globale Kürzel weiterreichen
        e.stopPropagation();
        if (e.key === "Enter") (e.target as HTMLInputElement).blur();
        if (e.key === "Escape") {
          cancelled.current = true;
          (e.target as HTMLInputElement).blur();
        }
      }}
    />
  );
}
