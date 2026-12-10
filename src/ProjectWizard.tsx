import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { TreeNode, nodePath, shortPath } from "./api";
import { Icon } from "./Icons";

export interface WizardResult {
  /** Bestehender Ordner im Baum, oder null für oberste Ebene */
  parentId: string | null;
  /** Falls gesetzt: neuen Ordner mit diesem Namen anlegen (innerhalb von parentId) */
  newGroupName: string | null;
  name: string;
  folders: string[];
  startClaude: boolean;
}

interface Props {
  nodes: TreeNode[];
  defaultParentId: string | null;
  onCancel: () => void;
  onFinish: (r: WizardResult) => void;
}

const STEPS = ["Bereich", "Name", "Ordner", "Fertig"];

/** Assistent zum Anlegen eines Projekts, Schritt für Schritt. */
export function ProjectWizard({ nodes, defaultParentId, onCancel, onFinish }: Props) {
  const groups = nodes
    .filter((n) => n.kind === "group")
    .sort((a, b) => nodePath(nodes, a.id).localeCompare(nodePath(nodes, b.id), "de"));

  const [step, setStep] = useState(0);
  const [mode, setMode] = useState<"existing" | "new" | "none">(
    defaultParentId ? "existing" : groups.length > 0 ? "existing" : "new"
  );
  const [parentId, setParentId] = useState<string | null>(defaultParentId ?? groups[0]?.id ?? null);
  const [newGroupName, setNewGroupName] = useState("");
  const [name, setName] = useState("");
  const [folders, setFolders] = useState<string[]>([]);
  const [startClaude, setStartClaude] = useState(true);

  const areaLabel =
    mode === "none"
      ? "(oberste Ebene)"
      : mode === "new"
        ? newGroupName || "…"
        : parentId
          ? nodePath(nodes, parentId)
          : "…";

  const canNext = [
    mode === "none" || (mode === "new" ? newGroupName.trim() !== "" : parentId !== null),
    name.trim() !== "",
    true,
    true,
  ][step];

  const pickFolders = async () => {
    const picked = await open({ directory: true, multiple: true, title: "Ordner für das Projekt wählen" });
    if (!picked) return;
    const list = Array.isArray(picked) ? picked : [picked];
    setFolders((prev) => [...prev, ...list.filter((f) => !prev.includes(f))]);
    // Projektname aus dem ersten Ordner vorschlagen, falls noch leer
    if (!name.trim() && list[0]) setName(list[0].split(/[\\/]/).filter(Boolean).pop() ?? "");
  };

  const finish = () =>
    onFinish({
      parentId: mode === "none" ? null : mode === "new" ? null : parentId,
      newGroupName: mode === "new" ? newGroupName.trim() : null,
      name: name.trim(),
      folders,
      startClaude: startClaude && folders.length > 0,
    });

  return (
    <div className="modal-backdrop" onMouseDown={onCancel}>
      <div className="modal" onMouseDown={(e) => e.stopPropagation()}>
        <div className="wizard-steps">
          {STEPS.map((s, i) =>
            i < step ? (
              // Erledigte Schritte sind anklickbar: direkt dorthin zurückspringen.
              <button key={s} type="button" className="done" title={`Zurück zu „${s}“`} onClick={() => setStep(i)}>
                <Icon name="check" size={13} /> {s}
              </button>
            ) : (
              <span key={s} className={i === step ? "current" : ""}>
                {i + 1} {s}
              </span>
            )
          )}
        </div>

        {step === 0 && (
          <div className="wizard-body">
            <h2>In welchen Bereich gehört das Projekt?</h2>
            <p className="muted">
              Bereiche sind wie Ordner, z. B. eine Firma, ein Kunde oder ein Lebensbereich.
            </p>
            <p className="muted small">
              Keine Sorge: Du kannst jederzeit weitere Bereiche anlegen und das Projekt später per
              Drag &amp; Drop in einen anderen Bereich verschieben.
            </p>
            {groups.length > 0 && (
              <label className="choice">
                <input type="radio" checked={mode === "existing"} onChange={() => setMode("existing")} />
                Bestehender Bereich
                {mode === "existing" && (
                  <select value={parentId ?? ""} onChange={(e) => setParentId(e.target.value)}>
                    {groups.map((g) => (
                      <option key={g.id} value={g.id}>
                        {nodePath(nodes, g.id)}
                      </option>
                    ))}
                  </select>
                )}
              </label>
            )}
            <label className="choice">
              <input type="radio" checked={mode === "new"} onChange={() => setMode("new")} />
              Neuen Bereich anlegen
              {mode === "new" && (
                <div className="new-group">
                  <input
                    autoFocus
                    placeholder="z. B. Firma, Kunde, Verein oder Privat"
                    value={newGroupName}
                    onChange={(e) => setNewGroupName(e.target.value)}
                    onKeyDown={(e) => e.key === "Enter" && canNext && setStep(1)}
                  />
                </div>
              )}
            </label>
            <label className="choice">
              <input type="radio" checked={mode === "none"} onChange={() => setMode("none")} />
              Ohne Bereich (oberste Ebene)
            </label>
          </div>
        )}

        {step === 1 && (
          <div className="wizard-body">
            <h2>Wie heißt das Projekt?</h2>
            <p className="muted">Bereich: {areaLabel}</p>
            <input
              className="big-input"
              autoFocus
              placeholder="z. B. Website, App, Buchhaltung"
              value={name}
              onChange={(e) => setName(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && canNext && setStep(2)}
            />
          </div>
        )}

        {step === 2 && (
          <div className="wizard-body">
            <h2>Welche Ordner gehören dazu?</h2>
            <p className="muted">
              Du kannst mehrere Ordner verknüpfen, z. B. den Code und die Unterlagen in OneDrive. Der
              erste ist das Arbeitsverzeichnis (Haus-Symbol), die übrigen darf Claude zusätzlich lesen und bearbeiten.
            </p>
            {folders.map((f, i) => (
              <div className="folder-row" key={f}>
                <span className="with-icon" title={f}>
                  <Icon name={i === 0 ? "home" : "folderOpen"} />
                  {shortPath(f)}
                </span>
                {i > 0 && (
                  <button title="Als Arbeitsverzeichnis" onClick={() => setFolders([f, ...folders.filter((x) => x !== f)])}>
                    <Icon name="home" />
                  </button>
                )}
                <button className="danger" onClick={() => setFolders(folders.filter((x) => x !== f))}>
                  <Icon name="x" />
                </button>
              </div>
            ))}
            <button onClick={pickFolders}><Icon name="plus" /> Ordner auswählen</button>
            {folders.length === 0 && (
              <p className="muted small">Du kannst das auch überspringen und später nachholen.</p>
            )}
          </div>
        )}

        {step === 3 && (
          <div className="wizard-body">
            <h2>Alles bereit</h2>
            <table className="summary">
              <tbody>
                <tr>
                  <td>Bereich</td>
                  <td>
                    {areaLabel}
                    {mode === "new" && <span className="muted"> (wird neu angelegt)</span>}
                  </td>
                </tr>
                <tr>
                  <td>Projekt</td>
                  <td>{name}</td>
                </tr>
                <tr>
                  <td>Ordner</td>
                  <td>{folders.length ? folders.map((f) => <div key={f}>{shortPath(f)}</div>) : <span className="muted">keine</span>}</td>
                </tr>
              </tbody>
            </table>
            <label className="choice">
              <input
                type="checkbox"
                checked={startClaude && folders.length > 0}
                disabled={folders.length === 0}
                onChange={(e) => setStartClaude(e.target.checked)}
              />
              Gleich eine Sitzung starten
              {folders.length === 0 && <span className="muted"> (braucht mindestens einen Ordner)</span>}
            </label>
          </div>
        )}

        <div className="wizard-footer">
          <button onClick={onCancel}>Abbrechen</button>
          <span style={{ flex: 1 }} />
          {step > 0 && <button onClick={() => setStep(step - 1)}>Zurück</button>}
          {step < 3 ? (
            <button className="primary" disabled={!canNext} onClick={() => setStep(step + 1)}>
              Weiter
            </button>
          ) : (
            <button className="primary" onClick={finish}>
              Projekt anlegen
            </button>
          )}
        </div>
      </div>
    </div>
  );
}
