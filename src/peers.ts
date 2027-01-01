/**
 * Andere Rechner: gekoppelte AI-Cockpits, deren Sitzungen sich von hier steuern lassen (Kern: peers.rs).
 * Der Stand kommt alle paar Sekunden über das Relay; Aufträge gehen hin, ihr Ergebnis steht im nächsten Stand.
 */
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { api, nowSec, Peer, PeerOrder, PeerSession, Status } from "./api";
import { notifySession } from "./notify";

/** Der andere Rechner meldet sich mindestens jede Minute; danach gilt er als nicht erreichbar. */
const OFFLINE_AFTER = 150;
/** So lange auf das Ergebnis eines Auftrags warten */
const RESULT_TIMEOUT = 45_000;

export function peerOnline(p: Peer): boolean {
  return !!p.status && !p.error && nowSec() - p.status.ts < OFFLINE_AFTER;
}

/** Gerade angezeigte Sitzung eines anderen Rechners (dafür keine Mitteilung) */
let viewing: string | null = null;
export function setViewedPeerSession(key: string | null) {
  viewing = key;
}
export const peerSessionKey = (peerId: string, sessionId: string) => `${peerId}/${sessionId}`;

/** Gekoppelte Rechner samt Stand. `notify`: Mitteilung bei Rückfrage/fertig (nur im Hauptfenster). */
export function usePeers(notify: boolean): Peer[] {
  const [peers, setPeers] = useState<Peer[]>([]);
  const last = useRef(new Map<string, Map<string, Status>>());
  useEffect(() => {
    let alive = true;
    let seq = 0;
    const load = () => {
      const n = ++seq;
      api
        .peerList()
        .then((list) => {
          if (!alive || n !== seq) return;
          if (notify) announce(list, last.current);
          setPeers(list);
        })
        .catch(() => {});
    };
    load();
    const un = listen("peers-changed", load);
    return () => {
      alive = false;
      un.then((f) => f());
    };
  }, [notify]);
  return peers;
}

function announce(peers: Peer[], last: Map<string, Map<string, Status>>) {
  for (const id of [...last.keys()]) if (!peers.some((p) => p.id === id)) last.delete(id);
  for (const p of peers) {
    if (!p.status) continue;
    const before = last.get(p.id);
    last.set(p.id, new Map(p.status.sessions.map((s) => [s.id, s.status])));
    if (!before) continue; // erster Stand: nichts melden
    for (const s of p.status.sessions) {
      const prev = before.get(s.id);
      if (s.agent !== "claude" || prev === s.status) continue;
      if (viewing === peerSessionKey(p.id, s.id) && document.hasFocus()) continue;
      notifySession(s.status, prev, `${s.title} (${p.name})`);
    }
  }
}

/** Gruppen der Sitzungsliste, Dringendes zuerst */
const ORDER: Status[] = ["needs_input", "waiting", "working", "starting", "exited"];
export function sortPeerSessions(list: PeerSession[]): PeerSession[] {
  return [...list].sort((a, b) => ORDER.indexOf(a.status) - ORDER.indexOf(b.status) || b.lastActivity - a.lastActivity);
}

type Waiter = { ok: (text: string) => void; fail: (e: Error) => void; timer: number };

/**
 * Aufträge an einen Rechner: Das Versprechen erfüllt sich mit dem Ergebnis von dort
 * bzw. scheitert mit dessen Meldung (oder nach 45 s ohne Rückmeldung).
 */
export function usePeerOrders(peer: Peer): (order: PeerOrder) => Promise<string> {
  const waiters = useRef(new Map<string, Waiter>());
  const results = useRef(peer.status?.results ?? []);
  results.current = peer.status?.results ?? [];

  const settle = () => {
    for (const r of results.current) {
      const w = waiters.current.get(r.id);
      if (!w) continue;
      waiters.current.delete(r.id);
      window.clearTimeout(w.timer);
      if (r.ok) w.ok(r.text);
      else w.fail(new Error(r.text));
    }
  };
  useEffect(settle, [peer.status]);
  useEffect(() => {
    const open = waiters.current;
    return () => {
      for (const w of open.values()) window.clearTimeout(w.timer);
      open.clear();
    };
  }, []);

  return async (order) => {
    const id = await api.peerSend(peer.id, order);
    return new Promise<string>((ok, fail) => {
      const timer = window.setTimeout(() => {
        waiters.current.delete(id);
        fail(new Error("Noch keine Rückmeldung vom anderen Rechner. Der Auftrag wird ausgeführt, sobald er erreichbar ist."));
      }, RESULT_TIMEOUT);
      waiters.current.set(id, { ok, fail, timer });
      settle(); // das Ergebnis kann schon da sein
    });
  };
}
