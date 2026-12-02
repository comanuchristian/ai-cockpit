/**
 * Update-Stand für die Oberfläche: prüft beim Start, alle 10 Minuten und wenn das
 * Fenster wieder in den Vordergrund kommt. Die Bauausgabe kommt live per Ereignis.
 */
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, UpdateInfo } from "./api";

const INTERVAL_MS = 10 * 60 * 1000;

export function useUpdate(enabled: boolean) {
  const [info, setInfo] = useState<UpdateInfo | null>(null);
  const [log, setLog] = useState<string[]>([]);

  useEffect(() => {
    if (!enabled) return;
    const check = () =>
      api
        .checkUpdate()
        .then((i) => {
          setInfo(i);
          setLog(i.log);
        })
        .catch(() => {});
    check();
    const t = setInterval(check, INTERVAL_MS);
    window.addEventListener("focus", check);
    const u1 = listen("update-state", check);
    const u2 = listen<string>("update-progress", (e) =>
      setLog((prev) => [...prev.slice(-199), e.payload])
    );
    return () => {
      clearInterval(t);
      window.removeEventListener("focus", check);
      u1.then((u) => u());
      u2.then((u) => u());
    };
  }, [enabled]);

  const recheck = () => api.checkUpdate().then(setInfo);
  return { info, log, recheck };
}
