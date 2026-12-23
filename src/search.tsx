import { forwardRef } from "react";
import { nodePath, TreeNode } from "./api";
import { Icon } from "./Icons";
import { ProjectIcon } from "./ProjectIcon";
import { shortcut } from "./platform";

/**
 * Suche in Liste und Kanban: filtert Aufgaben und Sitzungen nach Titel, Beschreibung und Projekt und zeigt
 * passende Projekte zum Öffnen. Nur im Speicher der Ansicht (kein Speichern), gilt für alle Ansichten.
 */

/** Klein und ohne Akzente, damit „Übersicht“ auch mit „ubersicht“ gefunden wird. */
function fold(s: string): string {
  return s.toLocaleLowerCase("de").normalize("NFD").replace(/[\u0300-\u036f]/g, "");
}

/** Suchbegriff in Wörter zerlegt (leer = keine Suche). */
export function searchTerms(query: string): string[] {
  return fold(query).split(/\s+/).filter(Boolean);
}

/** Passt, wenn jedes Wort in irgendeinem der Texte vorkommt (Reihenfolge egal). Ohne Wörter passt alles. */
export function matchesTerms(terms: string[], ...texts: (string | null | undefined)[]): boolean {
  if (!terms.length) return true;
  const hay = fold(texts.filter(Boolean).join("\n"));
  return terms.every((t) => hay.includes(t));
}

/** Projekte, deren Name oder Pfad (Ordner / Projekt) zur Suche passt. */
export function projectHits(nodes: TreeNode[], terms: string[]): TreeNode[] {
  if (!terms.length) return [];
  return nodes.filter((n) => n.kind === "project" && matchesTerms(terms, nodePath(nodes, n.id)));
}

interface BoxProps {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
}

/** Suchfeld im Kopf von Liste und Kanban. Esc leert das Feld und verlässt es. */
export const SearchBox = forwardRef<HTMLInputElement, BoxProps>(function SearchBox({ value, onChange, placeholder }, ref) {
  return (
    <label className={"search-box" + (value ? " filled" : "")} title={`Projekte, Aufgaben und Sitzungen suchen (${shortcut("F")}) – Esc leert`}>
      <Icon name="search" />
      <input
        ref={ref}
        type="text"
        value={value}
        placeholder={placeholder ?? "Suchen …"}
        spellCheck={false}
        autoComplete="off"
        onChange={(e) => onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onChange("");
            e.currentTarget.blur();
          }
        }}
      />
      {value && (
        <button
          className="search-clear"
          title="Suche leeren"
          aria-label="Suche leeren"
          onClick={(e) => {
            e.preventDefault();
            onChange("");
          }}
        >
          <Icon name="x" />
        </button>
      )}
    </label>
  );
});

/** Passende Projekte als Knöpfe (Klick öffnet das Projekt); höchstens `max`, der Rest als Zahl. */
export function ProjectHits({
  nodes,
  hits,
  onOpen,
  max = 12,
}: {
  nodes: TreeNode[];
  hits: TreeNode[];
  onOpen: (id: string) => void;
  max?: number;
}) {
  if (!hits.length) return null;
  return (
    <div className="search-projects">
      <span className="muted">Projekte:</span>
      {hits.slice(0, max).map((n) => (
        <button key={n.id} className="search-project" title={`Projekt „${nodePath(nodes, n.id)}“ öffnen`} onClick={() => onOpen(n.id)}>
          <ProjectIcon nodes={nodes} id={n.id} size={14} />
          <span className="ellipsis">{nodePath(nodes, n.id)}</span>
        </button>
      ))}
      {hits.length > max && <span className="muted">+{hits.length - max}</span>}
    </div>
  );
}
