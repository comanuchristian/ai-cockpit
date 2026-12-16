import { useEffect, useRef } from "react";
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { listen } from "@tauri-apps/api/event";
import { api, b64ToBytes, bytesToB64 } from "./api";
import { getVariant, subscribeTheme, xtermTheme } from "./theme";
import { isMac } from "./platform";
import { copyText, resetCopied } from "./copy";

interface Props {
  sessionId: string;
  visible: boolean;
}

/**
 * Zeigt eine Sitzung als Terminal. Der Verlauf ist auf 5.000 Zeilen begrenzt,
 * damit der Speicher auch bei langen Agenten-Sitzungen klein bleibt.
 */
export function TerminalView({ sessionId, visible }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const fitRef = useRef<FitAddon | null>(null);
  const termRef = useRef<Terminal | null>(null);

  useEffect(() => {
    const term = new Terminal({
      scrollback: 5000,
      fontFamily: "Menlo, 'SF Mono', 'Cascadia Mono', Consolas, monospace",
      fontSize: 13,
      cursorBlink: true,
      allowProposedApi: true,
      macOptionIsMeta: true,
      theme: xtermTheme(getVariant()),
    });
    // Farbschema oder Hell/Dunkel gewechselt: Terminal sofort umfärben.
    const unsubTheme = subscribeTheme(() => {
      term.options.theme = xtermTheme(getVariant());
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    // Windows/Linux: Strg+C kopiert, wenn Text markiert ist (sonst Abbruch wie gewohnt),
    // Strg+V fügt ein. Auf dem Mac erledigen das ⌘C/⌘V ohnehin.
    if (!isMac) {
      term.attachCustomKeyEventHandler((e) => {
        if (e.type !== "keydown" || !e.ctrlKey || e.altKey || e.metaKey) return true;
        const k = e.key.toLowerCase();
        if (k === "c" && term.hasSelection()) {
          navigator.clipboard.writeText(term.getSelection()).catch(() => {});
          term.clearSelection();
          e.preventDefault();
          return false;
        }
        // Strg+V: das Einfüge-Ereignis des Browsers übernimmt, xterm sendet kein ^V
        if (k === "v" && !e.shiftKey) return false;
        return true;
      });
    }
    term.open(ref.current!);

    // Bild in der Zwischenablage (⌘V / Strg+V): Ein Terminal versteht nur Text. Der Kern legt
    // das Bild als Temp-Datei ab, eingefügt wird ihr Pfad. Claude Code macht daraus „[Image #1]“.
    // Fängt in der Capture-Phase ab, also bevor xterm (das nur Text kennt) das Ereignis bekommt.
    // Enthält die Zwischenablage auch Text (z. B. Zellen aus Excel), gewinnt der Text.
    const onPaste = (e: ClipboardEvent) => {
      const cd = e.clipboardData;
      if (!cd || cd.getData("text/plain")) return;
      const item = Array.from(cd.items).find((i) => i.kind === "file" && i.type.startsWith("image/"));
      const file = item?.getAsFile();
      if (!file) return;
      e.preventDefault();
      e.stopPropagation();
      file
        .arrayBuffer()
        .then((buf) => api.savePastedImage(bytesToB64(new Uint8Array(buf)), file.type))
        .then((path) => {
          // Sitzung inzwischen geschlossen: nichts mehr einfügen
          if (!disposed) term.paste(path);
        })
        .catch((err) => {
          if (!disposed) term.write(`\r\n\x1b[31mBild nicht eingefügt: ${err}\x1b[0m\r\n`);
        });
    };
    ref.current!.addEventListener("paste", onPaste, true);
    const pasteEl = ref.current!;
    // Markieren kopiert sofort (nach dem Loslassen der Maus), ohne ⌘C/Strg+C
    const onDown = () => resetCopied();
    const onUp = (e: MouseEvent) => {
      if (term.hasSelection()) copyText(term.getSelection(), e.clientX, e.clientY);
    };
    pasteEl.addEventListener("mousedown", onDown);
    pasteEl.addEventListener("mouseup", onUp);
    termRef.current = term;
    fitRef.current = fit;

    let disposed = false;
    let ready = false;
    const queue: Uint8Array[] = [];

    const unlistenP = listen<{ id: string; data: string }>("pty-output", (e) => {
      if (e.payload.id !== sessionId) return;
      const bytes = b64ToBytes(e.payload.data);
      if (ready) term.write(bytes);
      else queue.push(bytes);
    });

    // Bisherigen Verlauf laden (wichtig für neue Fenster), danach live weiter.
    api
      .sessionBuffer(sessionId)
      .then((b64) => {
        if (disposed) return;
        if (b64) term.write(b64ToBytes(b64));
      })
      .catch(() => {})
      .finally(() => {
        ready = true;
        // Was während des Ladens kam, steckt meist schon im Verlauf. Nur bei
        // leerem Verlauf nachreichen, um doppelte Ausgabe zu vermeiden.
        if (term.buffer.active.length <= term.rows) queue.forEach((b) => term.write(b));
        queue.length = 0;
      });

    const dataSub = term.onData((d) => api.writeSession(sessionId, d).catch(() => {}));

    const doFit = () => {
      if (!ref.current || ref.current.offsetWidth === 0) return;
      try {
        fit.fit();
        api.resizeSession(sessionId, term.cols, term.rows).catch(() => {});
      } catch {
        /* Fenster noch nicht sichtbar */
      }
    };
    const ro = new ResizeObserver(doFit);
    ro.observe(ref.current!);
    doFit();

    return () => {
      disposed = true;
      unsubTheme();
      ro.disconnect();
      pasteEl.removeEventListener("paste", onPaste, true);
      pasteEl.removeEventListener("mousedown", onDown);
      pasteEl.removeEventListener("mouseup", onUp);
      dataSub.dispose();
      unlistenP.then((u) => u());
      term.dispose();
    };
  }, [sessionId]);

  useEffect(() => {
    if (visible) {
      requestAnimationFrame(() => {
        try {
          fitRef.current?.fit();
          const t = termRef.current;
          if (t) api.resizeSession(sessionId, t.cols, t.rows).catch(() => {});
          t?.focus();
        } catch {
          /* ignorieren */
        }
      });
    }
  }, [visible, sessionId]);

  return <div className="terminal" ref={ref} style={{ display: visible ? "block" : "none" }} />;
}
