import { useEffect, useState } from "react";
import { message } from "@tauri-apps/plugin-dialog";
import { api, SessionInfo, Task } from "./api";
import { Icon } from "./Icons";

/**
 * Anheften von Aufgaben und Sitzungen: Angeheftete stehen in ihrer Kanban-Spalte bzw. in der Liste oben,
 * durch eine Linie von den anderen getrennt. Gespeichert im Kern (`Task.pinned` in tasks.json,
 * `SessionInfo.pinned` in sessions.json). Die Sitzung einer Aufgabe folgt der Aufgabe – so ist eine Aufgabe
 * im Kanban und in der Liste gleich angeheftet.
 *
 * Schlüssel: `t:<Aufgaben-ID>` bzw. `s:<Sitzungs-ID>`.
 */
export type PinKey = `t:${string}` | `s:${string}`;

/** Wonach sich das Anheften einer Sitzung richtet: ihrer Aufgabe, falls sie eine hat, sonst ihr selbst. */
export function sessionPinKey(s: SessionInfo, tasks: Task[]): PinKey {
  const t = tasks.find((x) => x.sessionId === s.id);
  return t ? `t:${t.id}` : `s:${s.id}`;
}

/** Gespeicherter Wert zu einem Schlüssel (undefined = Aufgabe/Sitzung nicht mehr da). */
function realPinned(key: PinKey, tasks: Task[], sessions: SessionInfo[]): boolean | undefined {
  const id = key.slice(2);
  return key.startsWith("t:") ? tasks.find((t) => t.id === id)?.pinned : sessions.find((s) => s.id === id)?.pinned;
}

/**
 * Anheften mit sofortiger Anzeige: Bis der Kern die neue Liste schickt (unter Windows kann das dauern),
 * gilt der vorläufige Wert. Er fällt weg, sobald die Daten ihn bestätigen oder die Aufgabe/Sitzung weg ist.
 */
export function usePins(tasks: Task[], sessions: SessionInfo[]) {
  const [over, setOver] = useState<Partial<Record<PinKey, boolean>>>({});
  useEffect(() => {
    const entries = Object.entries(over) as [PinKey, boolean][];
    if (!entries.length) return;
    const left = entries.filter(([k, v]) => {
      const real = realPinned(k, tasks, sessions);
      return real !== undefined && real !== v;
    });
    if (left.length !== entries.length) setOver(Object.fromEntries(left));
  }, [tasks, sessions, over]);

  const isPinned = (key: PinKey): boolean => over[key] ?? realPinned(key, tasks, sessions) ?? false;

  const setPinned = async (key: PinKey, pinned: boolean) => {
    setOver((o) => ({ ...o, [key]: pinned }));
    const id = key.slice(2);
    try {
      await (key.startsWith("t:") ? api.setTaskPinned(id, pinned) : api.setSessionPinned(id, pinned));
    } catch (e) {
      setOver((o) => {
        const { [key]: _, ...rest } = o;
        return rest;
      });
      await message(String(e), { title: "Hinweis", kind: "warning" });
    }
  };

  return { isPinned, setPinned };
}

/** Angeheftete zuerst, Reihenfolge sonst unverändert. */
export function splitPinned<T>(list: T[], pinned: (x: T) => boolean): [T[], T[]] {
  return [list.filter(pinned), list.filter((x) => !pinned(x))];
}

/** Knopf zum Anheften/Lösen (Klick löst nichts am umgebenden Eintrag aus). */
export function PinButton({ pinned, onToggle, disabled }: { pinned: boolean; onToggle: () => void; disabled?: boolean }) {
  return (
    <button
      className={"pin-button" + (pinned ? " on" : "")}
      title={pinned ? "Lösen (nicht mehr oben anheften)" : "Anheften (steht dann oben)"}
      aria-pressed={pinned}
      disabled={disabled}
      onClick={(e) => {
        e.stopPropagation();
        onToggle();
      }}
    >
      <Icon name="pin" />
    </button>
  );
}

/** Kleine Stecknadel vor dem Titel einer angehefteten Karte (der Streifen oben gehört der Projektfarbe). */
export function PinMark() {
  return (
    <span className="pin-mark" title="Angeheftet">
      <Icon name="pin" />
    </span>
  );
}

/** Trennlinie zwischen angehefteten und übrigen Einträgen. */
export function PinDivider() {
  return <div className="pin-divider" role="separator" aria-label="Ende der angehefteten Einträge" />;
}
