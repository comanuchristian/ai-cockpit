import { useEffect } from "react";
import { WhatsNewRelease } from "./whatsnew";

/**
 * Popup „Neu in Version X“: erscheint einmalig nach einem Update (Kern: `whats_new`), auf Wunsch erneut über die
 * Einstellungen. Zeigt je Funktion Text und Screenshot.
 */
export function WhatsNewDialog({ releases, onClose }: { releases: WhatsNewRelease[]; onClose: () => void }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  if (!releases.length) return null;
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal whats-new" onClick={(e) => e.stopPropagation()}>
        <div className="wizard-body">
          <h2>Neu in Version {releases[0].version}</h2>
          {releases.map((r, ri) => (
            <section key={r.version}>
              {ri > 0 && <h3 className="whats-new-older">Version {r.version}</h3>}
              {r.items.map((it) => (
                <article key={it.title} className="whats-new-item">
                  <h3>{it.title}</h3>
                  <p>{it.text}</p>
                  {it.image && <img src={it.image} alt={it.title} loading="lazy" />}
                </article>
              ))}
              {r.also && r.also.length > 0 && (
                <>
                  <h4>Außerdem</h4>
                  <ul>
                    {r.also.map((a) => (
                      <li key={a}>{a}</li>
                    ))}
                  </ul>
                </>
              )}
            </section>
          ))}
        </div>
        <div className="wizard-footer">
          <span style={{ flex: 1 }} />
          <button className="primary" autoFocus onClick={onClose}>
            Alles klar
          </button>
        </div>
      </div>
    </div>
  );
}
