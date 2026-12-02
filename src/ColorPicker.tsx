import { useEffect, useRef } from "react";
import { PROJECT_COLORS } from "./colors";
import { Icon } from "./Icons";

/** Farbfelder zum Markieren eines Projekts/Ordners. `null` = keine eigene Farbe. */
export function ColorSwatches({
  value,
  inherited,
  onChange,
}: {
  value: string | null | undefined;
  /** Geerbte Farbe vom Ordner (wird beim Feld „keine“ angedeutet) */
  inherited?: string | null;
  onChange: (key: string | null) => void;
}) {
  return (
    <div className="swatches">
      <button
        className={"swatch none" + (!value ? " on" : "")}
        title={inherited ? "Keine eigene Farbe (erbt vom Ordner)" : "Keine Farbe"}
        style={inherited ? { background: inherited } : undefined}
        onClick={() => onChange(null)}
      >
        {!inherited && <Icon name="x" size={12} />}
      </button>
      {PROJECT_COLORS.map((c) => (
        <button
          key={c.key}
          className={"swatch" + (value === c.key ? " on" : "")}
          title={c.name}
          style={{ background: c.hex }}
          onClick={() => onChange(c.key)}
        />
      ))}
    </div>
  );
}

/** Kleines Aufklappfeld an einer Bildschirmposition (Rechtsklick im Projektbaum). */
export function ColorPopover({
  x,
  y,
  title,
  value,
  inherited,
  onChange,
  onClose,
}: {
  x: number;
  y: number;
  title: string;
  value: string | null | undefined;
  inherited?: string | null;
  onChange: (key: string | null) => void;
  onClose: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const down = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    const key = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("mousedown", down);
    window.addEventListener("keydown", key);
    return () => {
      window.removeEventListener("mousedown", down);
      window.removeEventListener("keydown", key);
    };
  }, [onClose]);
  return (
    <div
      ref={ref}
      className="color-popover"
      style={{ left: Math.min(x, window.innerWidth - 230), top: Math.min(y, window.innerHeight - 110) }}
    >
      <div className="color-popover-title">Farbe für „{title}“</div>
      <ColorSwatches
        value={value}
        inherited={inherited}
        onChange={(k) => {
          onChange(k);
          onClose();
        }}
      />
    </div>
  );
}
