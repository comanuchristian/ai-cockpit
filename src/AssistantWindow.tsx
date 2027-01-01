/**
 * Sprachassistent, Stufen 1 bis 4: schwebendes Fenster (Kern: assistant.rs, Konzept docs/KONZEPT-SPRACHASSISTENT.md).
 * Sprechen (Spracheingabe aus voice.tsx) oder tippen → Claude beantwortet Fragen zum Stand der Projekte und
 * Sitzungen → Antwort erscheint hier und wird vorgelesen. Sätze, die nicht ans Cockpit gingen, erscheinen blass
 * als „Überhört“. Einstellungen ändert der Kern meist sofort, Sitzungen zeigt er sofort im Hauptfenster. Will der Nutzer sonst etwas tun lassen, erscheint ein Vorschlag (Beschreibung vom Kern); ausgeführt
 * wird erst nach „Ja“ (Knopf, gesprochen oder getippt). Nach einem gesprochenen Vorschlag hört das Fenster einmal
 * von selbst zu, damit man gleich „Ja“ oder „Nein“ sagen kann.
 * Stufe 3, Gesprächsmodus: Nach jeder gesprochenen Antwort hört es noch einige Sekunden weiter (Nachfragen ohne
 * Knopf). Ob gesprochen wird, entscheidet der VAD im Kern (Silero, `voice_speech`) – Tippen, Musik oder Lüfter
 * halten die Aufnahme nicht offen und lösen keine Anfrage aus; ohne VAD die Lautstärke. „Pause“ schaltet stumm,
 * „Danke, das war's“ beendet. Überhörtes hält das Gespräch höchstens zweimal am Laufen.
 * Stufe 4, freihändig (`assistantWake`): Jede Anrede beginnt mit dem Rufname. Dann hört das Fenster nie von selbst
 * weiter zu (auch nicht nach „Soll ich …?“ – „Cockpit, ja“); Gesprächsmodus wirkt nur ohne Freihändig.
 */
import { useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { api, AssistantOutcome } from "./api";
import { Icon } from "./Icons";
import { shortcut } from "./platform";
import { updateSettings, useSettings } from "./theme";
import { useDictation, voiceAvailable, voiceLanguage } from "./voice";
import "./App.css";

type Kind = "you" | "cockpit" | "overheard" | "error" | "proposal" | "outcome";
type ProposalState = "open" | "busy" | "done" | "no" | "stale";
interface Entry {
  id: number;
  kind: Kind;
  text: string;
  /** Vorschlag: Kennung beim Kern, Beschreibungen, Stand */
  pid?: number;
  items?: string[];
  state?: ProposalState;
  /** Ergebnis einer Aktion */
  ok?: boolean;
}

/** Klare Zu- und Absagen gehen ohne Umweg über Claude (schneller); alles andere entscheidet Claude. */
const YES = /^(ja|jo|jep|jawohl|genau|klar|ok(ay)?|passt|mach( das| es| mal)?|bitte|ja,? (bitte|gerne|genau|passt|mach( das| es)?))$/i;
const NO = /^(nein|nee|ne|nö|stopp?|abbrechen|lass( es| das)?( sein)?|doch nicht|nein,? danke)$/i;
const plain = (t: string) => t.trim().replace(/[.!?,;]+$/g, "").replace(/\s+/g, " ");
export const isYes = (t: string) => YES.test(plain(t));
export const isNo = (t: string) => NO.test(plain(t));
/** Stummschalten bzw. Gespräch beenden – ohne Claude, sofort */
const PAUSE = /^(pause|stopp?|moment|warte( mal)?|sei (mal )?still|ruhe|nicht jetzt|ich telefonier(e)?( gerade)?|ich bin am telefon)$/i;
const END = /^((danke|vielen dank)(,? (das war['’]?s|das wäre alles|tschüss))?|das war['’]?s|das wäre alles|tschüss|ende)$/i;
export const isPause = (t: string) => PAUSE.test(plain(t));
export const isEnd = (t: string) => END.test(plain(t));

/** Höchstens so viele Einträge im Fenster (Speicher begrenzt) */
const MAX_ENTRIES = 40;
/** Pegel (RMS) ab dem Sprache bzw. bis zu dem Stille gilt; Pause, nach der die Aufnahme endet */
const SPEECH_LEVEL = 0.015;
const SILENCE_LEVEL = 0.006;
const SILENCE_MS = 1500;
/** Kommt so lange gar nichts, wird die Aufnahme verworfen */
const NOTHING_MS = 8000;
/** Gesprächsmodus: so lange hört es nach einer Antwort weiter, bevor es still aufhört */
const FOLLOW_MS = 7000;
/** Mit VAD reicht eine kürzere Pause, weil Geräusche nicht als Sprache zählen (dazu kommen ~0,4 s Nachlauf des VAD) */
const SILENCE_VAD_MS = 900;
/** Gesprächsmodus: höchstens so oft hintereinander nach Überhörtem weiter zuhören */
const MAX_OVERHEARD = 2;

export const ASSISTANT_SHORTCUT = shortcut("⇧Leertaste");

const startListening = new URLSearchParams(window.location.search).get("listen") === "1";
/** Vom Rufname geöffnet, bevor der ganze Satz erkannt war: schließt sich wieder, wenn es ein Fehlalarm war */
const openedByCall = new URLSearchParams(window.location.search).get("called") === "1";
/** So lange höchstens „gehört“ anzeigen, falls der Satz dazu nie ankommt (wie `CALL_FOR` im Kern) */
const CALLED_MS = 20_000;
/** Nur einmal je Fenster automatisch zuhören (React ruft Effekte im Entwicklungsmodus doppelt auf) */
let autoStarted = false;
/** VAD nur einmal anfordern: ein zweiter gleichzeitiger Download würde als „nicht verfügbar“ enden */
let vadOnce: Promise<boolean> | null = null;

export function AssistantWindow() {
  const settings = useSettings();
  const [entries, setEntries] = useState<Entry[]>([]);
  const [thinking, setThinking] = useState(false);
  const [speaking, setSpeaking] = useState(false);
  const [input, setInput] = useState("");
  const [voice, setVoice] = useState<boolean | null>(null);
  /** Rufname gehört, der Satz läuft noch oder wird gerade erkannt */
  const [called, setCalled] = useState(false);
  /** Das Fenster wurde schon gebraucht (Frage, Zuhören): nicht mehr von selbst schließen */
  const used = useRef(!openedByCall);
  const inputTextRef = useRef(input);
  inputTextRef.current = input;
  const nextId = useRef(1);
  const listRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);
  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const thinkingRef = useRef(false);

  const entriesRef = useRef(entries);
  entriesRef.current = entries;
  /** Nach dem Vorlesen einmal von selbst zuhören (Gesprächsmodus oder Antwort auf „Soll ich …?“) */
  const listenAfter = useRef(false);
  /** Freihändig: nur mit Rufname, nie von selbst weiter zuhören */
  const nameOnly = settings.assistantWake;
  const nameOnlyRef = useRef(nameOnly);
  nameOnlyRef.current = nameOnly;
  const conversation = settings.assistantConversation && !nameOnly;
  const conversationRef = useRef(conversation);
  conversationRef.current = conversation;
  /** Die letzte Aufnahme begann von selbst: Der Satz kann auch an andere gehen */
  const overhearing = useRef(false);
  /** Laufende Aufnahme wurde von selbst gestartet (Gesprächsmodus): endet still, wenn nichts kommt */
  const followUpRef = useRef(false);
  const [followUp, setFollowUp] = useState(false);
  const [heardSpeech, setHeardSpeech] = useState(false);
  const overheardStreak = useRef(0);
  const [vad, setVad] = useState(false);
  const vadRef = useRef(false);
  vadRef.current = vad;

  const add = (kind: Kind, text: string, extra: Partial<Entry> = {}) => {
    const id = nextId.current++;
    setEntries((e) => [...e, { id, kind, text, ...extra }].slice(-MAX_ENTRIES));
    return id;
  };
  const setProposals = (pred: (x: Entry) => boolean, state: ProposalState) =>
    setEntries((e) => e.map((x) => (x.kind === "proposal" && pred(x) ? { ...x, state } : x)));
  const openProposal = () => entriesRef.current.find((x) => x.kind === "proposal" && x.state === "open");

  /** Antwort zeigen und (falls eingestellt) vorlesen; danach ggf. gleich wieder zuhören */
  const say = async (text: string, thenListen = false) => {
    add("cockpit", text);
    listenAfter.current = thenListen && !!dRef.current?.available;
    if (settingsRef.current.assistantSpeak) {
      try {
        await api.assistantSpeak(text, voiceLanguage(), settingsRef.current.assistantVoice);
        setSpeaking(true);
        return;
      } catch (e) {
        add("error", String(e));
      }
    }
    if (listenAfter.current) {
      listenAfter.current = false;
      setTimeout(() => listenAgainRef.current(), 300);
    }
  };

  const showOutcomes = (done: AssistantOutcome[]) => {
    for (const o of done) add("outcome", o.text, { ok: o.ok });
  };

  const confirm = async (pid: number, viaVoice = false) => {
    if (thinkingRef.current) return;
    setProposals((x) => x.pid === pid, "busy");
    thinkingRef.current = true;
    setThinking(true);
    try {
      const done = await api.assistantConfirm(pid);
      setProposals((x) => x.pid === pid, "done");
      showOutcomes(done);
      say(done.every((o) => o.ok) ? "Erledigt." : "Nicht alles hat geklappt, siehe oben.", viaVoice && conversationRef.current);
    } catch (e) {
      setProposals((x) => x.pid === pid, "stale");
      add("error", String(e));
    } finally {
      thinkingRef.current = false;
      setThinking(false);
      askWaiting();
    }
  };

  const dismiss = (pid: number, viaVoice = false) => {
    api.assistantDismiss().catch(() => {});
    setProposals((x) => x.pid === pid, "no");
    say("Okay, ich mache nichts.", viaVoice && conversationRef.current);
  };

  const askCockpit = async (raw: string, viaVoice = false) => {
    const text = raw.trim();
    if (!text || thinkingRef.current) return;
    const youId = add("you", text);
    // Klare Antwort auf einen offenen Vorschlag: direkt ausführen bzw. verwerfen
    const open = openProposal();
    if (open?.pid != null && isYes(text)) return confirm(open.pid, viaVoice);
    if (open?.pid != null && isNo(text)) return dismiss(open.pid, viaVoice);
    // Stummschalten / Ende: sofort, ohne Claude und ohne weiter zuhören (beim Telefonieren nichts vorlesen)
    if (isPause(text)) {
      listenAfter.current = false;
      api.assistantMute().catch(() => {});
      add(
        "cockpit",
        nameOnlyRef.current
          ? `Okay, ich bin still und sage nichts mehr an, bis du mich wieder rufst („${settingsRef.current.assistantWakeName}, …“).`
          : `Okay, ich höre nicht mehr zu. ${ASSISTANT_SHORTCUT} holt mich zurück.`,
      );
      return;
    }
    if (isEnd(text)) {
      say("Gern.");
      return;
    }
    thinkingRef.current = true;
    setThinking(true);
    try {
      const r = await api.assistantAsk(text, settingsRef.current.assistantModel, !viaVoice || !overhearing.current);
      if (!r.addressed) {
        // Nicht ans Cockpit gerichtet: Satz blass als „überhört“ zeigen; ein offener Vorschlag bleibt
        setEntries((e) => e.map((x) => (x.id === youId ? { ...x, kind: "overheard" } : x)));
        // Im Gespräch kurz weiter zuhören – aber nicht endlos, wenn im Raum weitergeredet wird
        if (viaVoice && conversationRef.current && overheardStreak.current < MAX_OVERHEARD) {
          overheardStreak.current += 1;
          setTimeout(() => listenAgainRef.current(), 200);
        }
        return;
      }
      overheardStreak.current = 0;
      // Bestätigt – oder der Kern hat einen offenen Vorschlag mit dieser Äußerung verworfen bzw. ersetzt
      setProposals((x) => x.state === "open", r.confirmed ? "done" : "stale");
      showOutcomes(r.done);
      for (const why of r.rejected) add("error", `Nicht vorgeschlagen: ${why}`);
      // Erst die Frage („Soll ich …?“), darunter die Karte mit dem, was passieren würde
      if (r.answer) say(r.answer, viaVoice && !nameOnlyRef.current && (conversationRef.current || !!r.proposal));
      if (r.proposal) add("proposal", "", { pid: r.proposal.id, items: r.proposal.items, state: "open" });
    } catch (e) {
      add("error", String(e));
    } finally {
      thinkingRef.current = false;
      setThinking(false);
      askWaiting();
    }
  };

  /** Per Rufname gestellte Frage, die während einer laufenden kam: danach dran (nur die letzte) */
  const waiting = useRef<string | null>(null);
  const askWaiting = () => {
    const t = waiting.current;
    if (!t) return;
    waiting.current = null;
    listenAfter.current = false;
    api.assistantStopSpeaking().catch(() => {});
    setSpeaking(false);
    askRef.current(t, true);
  };

  const d = useDictation((t) => askCockpit(t, true));
  const dRef = useRef(d);
  dRef.current = d;

  useEffect(() => {
    voiceAvailable().then((ok) => {
      setVoice(ok);
      // VAD-Modell (0,9 MB) im Hintergrund bereitstellen; bis dahin bzw. ohne gilt die Lautstärke
      if (ok) (vadOnce ??= api.voiceVad().catch(() => false)).then(setVad);
      if (startListening && ok && !autoStarted) {
        autoStarted = true;
        // Eine laufende Ansage sonst mit aufgenommen
        api.assistantStopSpeaking().catch(() => {}).then(() => dRef.current.toggle());
      }
      else inputRef.current?.focus();
    });
  }, []);

  /** Tastenkürzel / Mikrofon-Knopf: zuhören, Aufnahme beenden oder Vorlesen unterbrechen und zuhören */
  const toggle = () => {
    const dict = dRef.current;
    if (!dict.available) {
      inputRef.current?.focus();
      return;
    }
    if (dict.phase === "recording") {
      dict.toggle();
      return;
    }
    startDictation();
  };
  /** Aufnahme auf Wunsch des Nutzers beginnen (Knopf, Kürzel oder Rufname) */
  const startDictation = () => {
    const dict = dRef.current;
    if (dict.phase !== "idle" || thinkingRef.current) return;
    used.current = true;
    api.assistantStopSpeaking().catch(() => {});
    setSpeaking(false);
    listenAfter.current = false;
    overheardStreak.current = 0;
    overhearing.current = false;
    followUpRef.current = false;
    setFollowUp(false);
    dict.toggle();
  };
  const askRef = useRef(askCockpit);
  askRef.current = askCockpit;
  const toggleRef = useRef(toggle);
  toggleRef.current = toggle;
  const startRef = useRef(startDictation);
  startRef.current = startDictation;

  /** Von selbst weiter zuhören (Gesprächsmodus / Antwort auf eine Rückfrage) */
  const listenAgain = () => {
    const dict = dRef.current;
    if (!dict.available || dict.phase !== "idle" || thinkingRef.current) return;
    followUpRef.current = true;
    overhearing.current = true;
    setFollowUp(true);
    dict.toggle();
  };
  const listenAgainRef = useRef(listenAgain);
  listenAgainRef.current = listenAgain;

  // Freihändig (Stufe 4): Rufname gehört (Anzeige), Frage danach übernehmen oder – kam nur der Rufname – zuhören;
  // beim Öffnen und solange das Fenster offen ist
  useEffect(() => {
    const take = () =>
      api
        .assistantTakeHeard()
        .then(({ text: t, call }) => {
          setCalled(call === "called");
          if (call === "listen") {
            used.current = true;
            voiceAvailable().then((ok) => ok && startRef.current());
          }
          if (!t) {
            // Fehlalarm: ein nur dafür geöffnetes, unbenutztes Fenster wieder schließen
            const untouched = !used.current && !entriesRef.current.length && !inputTextRef.current;
            if (!call && untouched) getCurrentWindow().close();
            return;
          }
          used.current = true;
          overhearing.current = false;
          if (thinkingRef.current) {
            waiting.current = t;
            return;
          }
          const dict = dRef.current;
          if (dict.phase === "recording") dict.cancel();
          api.assistantStopSpeaking().catch(() => {});
          setSpeaking(false);
          askRef.current(t, true);
        })
        .catch(() => {});
    take();
    const un = listen("assistant-heard", take);
    return () => {
      un.then((f) => f());
    };
  }, []);

  // Das Cockpit meldet sich von selbst (Sitzung fertig, Rückfrage): auch hier zeigen, ■/Esc beendet die Ansage
  useEffect(() => {
    const un = listen<string>("assistant-announced", (e) => {
      add("cockpit", e.payload);
      listenAfter.current = false;
      // Der Kern startet die Stimme erst gleich nach dem Ereignis
      setTimeout(() => setSpeaking(true), 500);
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  useEffect(() => {
    if (!called) return;
    const t = setTimeout(() => setCalled(false), CALLED_MS);
    return () => clearTimeout(t);
  }, [called]);

  useEffect(() => {
    const un = listen("assistant-toggle", () => toggleRef.current());
    return () => {
      un.then((f) => f());
    };
  }, []);

  // Aufnahme endet von selbst nach einer Sprechpause (bzw. wird verworfen, wenn gar nichts kommt).
  // Eigener Takt statt Reaktion auf den Pegel: Ein stummes Mikrofon ändert den Pegel nie.
  // Sprache erkennt der VAD im Kern; ohne ihn (nicht geladen, Fehler) die Lautstärke.
  useEffect(() => {
    if (d.phase !== "recording") {
      followUpRef.current = false;
      setFollowUp(false);
      setHeardSpeech(false);
      return;
    }
    const start = Date.now();
    let heard = false;
    let quietSince: number | null = null;
    let asking = false;
    let stopped = false;
    const tick = (speech: boolean | null) => {
      const dict = dRef.current;
      if (stopped || dict.phase !== "recording") return;
      const now = Date.now();
      const isSpeech = speech ?? dict.level >= SPEECH_LEVEL;
      const isQuiet = speech === null ? dict.level <= SILENCE_LEVEL : !speech;
      if (isSpeech) {
        if (!heard) {
          setHeardSpeech(true);
          api.assistantWarm().catch(() => {});
        }
        heard = true;
        quietSince = null;
      } else if (isQuiet) {
        quietSince ??= now;
        if (heard && now - quietSince >= (speech === null ? SILENCE_MS : SILENCE_VAD_MS)) {
          stopped = true;
          dict.toggle();
          return;
        }
      }
      if (!heard && now - start >= (followUpRef.current ? FOLLOW_MS : NOTHING_MS)) {
        stopped = true;
        dict.cancel();
        // Im Gespräch still aufhören; nach Knopfdruck Hinweis
        if (!followUpRef.current) add("error", "Nichts gehört – noch einmal versuchen oder etwas näher ans Mikrofon.");
      }
    };
    const t = setInterval(() => {
      if (!vadRef.current) return tick(null);
      if (asking) return;
      asking = true;
      api
        .voiceSpeech()
        .then((sp) => tick(sp))
        .catch(() => tick(null))
        .finally(() => (asking = false));
    }, 150);
    return () => {
      stopped = true;
      clearInterval(t);
    };
  }, [d.phase]);

  // Ende des Vorlesens erkennen; nach einer Rückfrage („Soll ich …?“) gleich zuhören
  useEffect(() => {
    if (!speaking) return;
    const t = setInterval(() => {
      api
        .assistantSpeaking()
        .then((s) => {
          if (s) return;
          setSpeaking(false);
          if (listenAfter.current) {
            listenAfter.current = false;
            listenAgainRef.current();
          }
        })
        .catch(() => setSpeaking(false));
    }, 150);
    return () => clearInterval(t);
  }, [speaking]);

  // Esc: Vorlesen beenden (Aufnahme bricht voice.tsx selbst ab)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && speaking) {
        listenAfter.current = false;
        api.assistantStopSpeaking().catch(() => {});
        setSpeaking(false);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [speaking]);

  useEffect(() => {
    listRef.current?.scrollTo({ top: listRef.current.scrollHeight });
  }, [entries, thinking]);

  const close = async () => {
    await api.assistantStopSpeaking().catch(() => {});
    if (dRef.current.phase === "recording") await api.voiceCancel().catch(() => {});
    getCurrentWindow().close();
  };

  const reset = () => {
    listenAfter.current = false;
    api.assistantReset().catch(() => {});
    api.assistantStopSpeaking().catch(() => {});
    setSpeaking(false);
    setEntries([]);
  };

  const phase: { cls: string; label: string } =
    d.phase === "recording"
      ? {
          cls: "listening",
          label:
            followUp && !heardSpeech
              ? `Hört weiter zu … noch ${Math.max(0, Math.ceil(FOLLOW_MS / 1000) - d.seconds)} s`
              : heardSpeech
                ? "Hört zu … (kurze Pause = fertig)"
                : "Hört zu …",
        }
      : d.phase === "working"
        ? { cls: "busy", label: "Erkenne Sprache …" }
        : d.phase === "download"
          ? { cls: "busy", label: `Lade Sprachmodell … ${Math.round(d.progress * 100)} %` }
          : called
            ? { cls: "called", label: "Gehört – ich höre dir zu …" }
          : thinking
            ? { cls: "busy", label: "Denkt nach …" }
            : speaking
              ? { cls: "speaking", label: "Spricht" }
              : { cls: "", label: voice === false ? "Bereit (tippen)" : nameOnly ? `Bereit – sag „${settings.assistantWakeName}, …“` : "Bereit" };
  const lvl = Math.min(1, Math.sqrt(d.level) * 4);

  return (
    <div className="assistant-window">
      <header className="assistant-head">
        <button
          className={`assistant-orb ${phase.cls}`}
          onClick={toggle}
          disabled={voice === false || d.phase === "working" || d.phase === "download" || thinking}
          aria-label={d.phase === "recording" ? "Zuhören beenden" : "Sprechen"}
          title={d.phase === "recording" ? "Fertig gesprochen" : `Sprechen (${ASSISTANT_SHORTCUT})`}
          style={d.phase === "recording" ? { boxShadow: `0 0 0 ${3 + lvl * 9}px color-mix(in srgb, var(--accent) 35%, transparent)` } : undefined}
        >
          {phase.cls === "busy" ? <span className="spinner" /> : <Icon name={phase.cls === "called" ? "check" : "mic"} size={18} />}
        </button>
        <div className="assistant-title">
          <b>Assistent</b>
          <span className="muted" role="status">
            {phase.label}
          </span>
        </div>
        {speaking && (
          <button className="icon-btn" onClick={() => { listenAfter.current = false; api.assistantStopSpeaking(); setSpeaking(false); }} title="Vorlesen beenden (Esc)">
            <Icon name="stop" />
          </button>
        )}
        {!nameOnly && (
          <button
            className={`icon-btn${settings.assistantConversation ? " on" : ""}`}
            onClick={() => updateSettings({ assistantConversation: !settings.assistantConversation })}
            aria-pressed={settings.assistantConversation}
            title={
              settings.assistantConversation
                ? "Gesprächsmodus an: hört nach jeder Antwort weiter zu (Klick: aus)"
                : "Gesprächsmodus aus: nach jeder Antwort wieder per Kürzel (Klick: an)"
            }
          >
            <Icon name="chat" />
          </button>
        )}
        <button className="icon-btn" onClick={reset} title="Neues Gespräch">
          <Icon name="restart" />
        </button>
        <button className="icon-btn" onClick={close} title="Schließen" aria-label="Schließen">
          <Icon name="x" />
        </button>
      </header>

      {phase.cls === "called" && (
        <div className="assistant-called">
          <Icon name="check" size={14} /> „{settings.assistantWakeName}“ gehört – sprich ruhig weiter
        </div>
      )}

      <div className="assistant-list" ref={listRef}>
        {entries.length === 0 && (
          <div className="assistant-empty muted">
            Frag zum Beispiel: „Was ist gerade los?“, „Wo wartet etwas auf mich?“ oder „Was hat die Aufgabe
            Login-Fehler gemacht?“
            <br />
            <br />
            {nameOnly ? (
              <>
                Beginne jeden Satz mit „{settings.assistantWakeName}“, auch Nachfragen und „{settings.assistantWakeName}, ja“. Alles
                andere ignoriert er. „{settings.assistantWakeName}, sei still“ stoppt die Ansagen, bis du ihn wieder rufst.
              </>
            ) : (
              <>
                Im Gesprächsmodus (Sprechblase oben) hört er nach jeder Antwort noch kurz weiter – Nachfragen gehen ohne
                Knopf. „Pause“ schaltet stumm, „Danke, das war's“ beendet.
              </>
            )}
            <br />
            <br />
            Er kann auch etwas tun: „Leg im Webshop eine Aufgabe an …“, „Nimm bei der Rückfrage die erste Möglichkeit“,
            „Schreib der Sitzung X …“, „Archivier die Sitzung Y“, „Lösch die Aufgabe Z“
            (nur noch nicht gestartete). Vorher fragt er nach – „Ja“ führt aus.
            <br />
            <br />
            „Zeig mir die Sitzung Login“ öffnet sie gleich im Hauptfenster.
            <br />
            <br />
            Einstellungen ändert er sofort: „Mach das Cockpit dunkel“, „Nimm das Farbschema Nord“, „Lies nicht mehr vor“.
          </div>
        )}
        {entries.map((e) =>
          e.kind === "proposal" ? (
            <div key={e.id} className={`assistant-proposal ${e.state}`}>
              <b>{e.state === "open" || e.state === "busy" ? "Soll ich das tun?" : "Vorschlag"}</b>
              <ul>
                {e.items?.map((it, i) => <li key={i}>{it}</li>)}
              </ul>
              {e.state === "open" && (
                <div className="assistant-proposal-buttons">
                  <button className="primary" onClick={() => confirm(e.pid!)} disabled={thinking}>
                    Ja, ausführen
                  </button>
                  <button onClick={() => dismiss(e.pid!)} disabled={thinking}>
                    Nein
                  </button>
                  <span className="muted small">oder „{nameOnly ? `${settings.assistantWakeName}, ja` : "Ja"}“ sagen</span>
                </div>
              )}
              {e.state === "busy" && <span className="muted small"><span className="spinner" /> Führe aus …</span>}
              {e.state === "done" && <span className="muted small">Ausgeführt</span>}
              {e.state === "no" && <span className="muted small">Verworfen – nichts passiert</span>}
              {e.state === "stale" && <span className="muted small">Nicht mehr gültig – nichts passiert</span>}
            </div>
          ) : e.kind === "outcome" ? (
            <div key={e.id} className={`assistant-outcome${e.ok ? "" : " failed"}`}>
              <Icon name={e.ok ? "check" : "warning"} size={13} /> {e.text}
            </div>
          ) : e.kind === "overheard" ? (
            <div key={e.id} className="assistant-overheard" title="Nicht ans Cockpit gerichtet – keine Antwort">
              <Icon name="x" size={12} /> Überhört: „{e.text}“
            </div>
          ) : (
            <div key={e.id} className={`assistant-msg ${e.kind}`}>
              {e.text}
            </div>
          ),
        )}
        {thinking && (
          <div className="assistant-msg cockpit muted">
            <span className="spinner" /> …
          </div>
        )}
      </div>

      {d.error && d.phase === "idle" && <div className="assistant-msg error">{d.error}</div>}

      <form
        className="assistant-input"
        onSubmit={(e) => {
          e.preventDefault();
          const t = input;
          setInput("");
          askCockpit(t);
        }}
      >
        <input
          ref={inputRef}
          value={input}
          onChange={(e) => {
            if (!input && e.target.value) api.assistantWarm().catch(() => {});
            setInput(e.target.value);
          }}
          placeholder={voice ? "Oder tippen …" : "Frage tippen …"}
          disabled={thinking}
        />
        <button className="icon-btn" type="submit" disabled={!input.trim() || thinking} aria-label="Senden">
          <Icon name="send" />
        </button>
      </form>
      <div className="assistant-foot muted">
        {settings.assistantShortcut ? `${ASSISTANT_SHORTCUT} in jedem Programm · ` : ""}Esc bricht ab
        {vad ? " · VAD" : ""}
      </div>
    </div>
  );
}
