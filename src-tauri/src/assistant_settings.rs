//! Einstellungen per Sprachassistent ändern (`assistant.rs`, Aktion „einstellung“).
//!
//! Liste der änderbaren Einstellungen mit Werten. Der Kern prüft jeden Vorschlag von Claude dagegen und beschreibt
//! ihn selbst. Harmloses, das sich genauso leicht zurückstellen lässt, gilt sofort; was das Mikrofon dauerhaft
//! einschaltet oder den Rufname ändert (leicht verhört, danach hört er nicht mehr), erst nach „Ja“.
//! Aufbau und Standardwerte wie `normalize` in `src/theme.ts`; Farbschemata wie `src/themes.ts` (Test unten).
use serde_json::Value;
use tauri::AppHandle;

/// Farbschemata: (Kennung, Name)
const THEMES: &[(&str, &str)] = &[
    ("comanu", "comanu"),
    ("github", "GitHub"),
    ("solarized", "Solarized"),
    ("catppuccin", "Catppuccin"),
    ("tokyo-night", "Tokyo Night"),
    ("gruvbox", "Gruvbox"),
    ("rose-pine", "Rosé Pine"),
    ("nord", "Nord"),
    ("one", "One"),
    ("dracula", "Dracula"),
];
const APPEARANCES: &[(&str, &str)] = &[("system", "System"), ("light", "Hell"), ("dark", "Dunkel")];
const MODELS: &[(&str, &str)] = &[("haiku", "Haiku"), ("sonnet", "Sonnet"), ("opus", "Opus")];
const MAX_NAME: usize = 30;
/// So viele Stimmen nennen wir Claude höchstens
const MAX_VOICES: usize = 40;

enum Kind {
    /// an/aus mit Standardwert
    Toggle(bool),
    /// feste Werte, der erste ist der Standard
    Choice(&'static [(&'static str, &'static str)]),
    /// Rufname
    Name,
    /// Stimme fürs Vorlesen (nur, was installiert ist)
    Voice,
}

struct Setting {
    key: &'static str,
    label: &'static str,
    kind: Kind,
}

const SETTINGS: &[Setting] = &[
    Setting { key: "appearance", label: "Erscheinungsbild", kind: Kind::Choice(APPEARANCES) },
    Setting { key: "theme", label: "Farbschema", kind: Kind::Choice(THEMES) },
    Setting { key: "notifyQuestion", label: "Mitteilung bei Rückfragen", kind: Kind::Toggle(true) },
    Setting { key: "notifyDone", label: "Mitteilung, wenn eine Sitzung fertig ist", kind: Kind::Toggle(true) },
    Setting { key: "hideOffline", label: "Projekte auf getrennten Laufwerken ausblenden", kind: Kind::Toggle(true) },
    Setting { key: "autoCleanup", label: "Nicht mehr gebrauchte Build-Ordner automatisch löschen", kind: Kind::Toggle(true) },
    Setting { key: "assistantShortcut", label: "Tastenkürzel des Assistenten", kind: Kind::Toggle(true) },
    Setting { key: "assistantSpeak", label: "Antworten vorlesen", kind: Kind::Toggle(true) },
    Setting { key: "assistantVoice", label: "Stimme", kind: Kind::Voice },
    Setting { key: "assistantConversation", label: "Gesprächsmodus", kind: Kind::Toggle(true) },
    Setting { key: "assistantWake", label: "Freihändig (Mikrofon bleibt an)", kind: Kind::Toggle(false) },
    Setting { key: "assistantWakeName", label: "Rufname", kind: Kind::Name },
    Setting { key: "assistantAnnounce", label: "Ansagen", kind: Kind::Toggle(false) },
    Setting { key: "assistantModel", label: "Modell des Assistenten", kind: Kind::Choice(MODELS) },
];

/// Installierte Stimme: Wert in den Einstellungen und Name für Menschen
pub type Voice = (String, String);

/// Geprüfte Änderung
#[derive(Debug, PartialEq, Clone)]
pub struct Change {
    key: &'static str,
    value: Value,
    label: &'static str,
    /// neuer Wert für Menschen („Dunkel“, „an“)
    shown: String,
    /// Erst nach „Ja“
    pub confirm: bool,
}

impl Change {
    pub fn describe(&self) -> String {
        format!("Einstellung ändern – {}: {}", self.label, self.shown)
    }
}

/// Installierte Stimmen (nur macOS; sonst leer, dann ist die Stimme nicht per Sprache wählbar).
pub fn voices(app: &AppHandle) -> Vec<Voice> {
    #[cfg(target_os = "macos")]
    {
        let mut v: Vec<Voice> = vec![(String::new(), "Automatisch".into())];
        v.extend(crate::piper::installed(app).into_iter().map(|(id, label)| (format!("{}{id}", crate::piper::PREFIX), format!("Piper {label}"))));
        v.extend(crate::assistant::system_voices(false).into_iter().map(|s| (s.name.clone(), format!("{} {}", s.name, s.locale))));
        v.truncate(MAX_VOICES);
        v
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        Vec::new()
    }
}

/// Aktueller Wert, fehlende oder ungültige wie in der Oberfläche durch den Standard ersetzt
fn current(settings: &Value, s: &Setting) -> Value {
    let v = &settings[s.key];
    match &s.kind {
        Kind::Toggle(default) => {
            // Ansagen folgen ohne eigene Wahl der Einstellung „Freihändig“
            let default = if s.key == "assistantAnnounce" { settings["assistantWake"] == true } else { *default };
            v.as_bool().unwrap_or(default).into()
        }
        Kind::Choice(list) => list.iter().find(|(id, _)| v == id).unwrap_or(&list[0]).0.into(),
        Kind::Name => v.as_str().filter(|n| !n.trim().is_empty()).unwrap_or("Cockpit").into(),
        Kind::Voice => v.as_str().unwrap_or("").into(),
    }
}

/// Wert für Menschen
fn shown(s: &Setting, value: &Value, voices: &[Voice]) -> String {
    let text = value.as_str().unwrap_or("");
    match &s.kind {
        Kind::Toggle(_) => if value == true { "an" } else { "aus" }.into(),
        Kind::Choice(list) => list.iter().find(|(id, _)| *id == text).map_or(text, |(_, n)| n).into(),
        Kind::Name => format!("„{text}“"),
        Kind::Voice => voices.iter().find(|(id, _)| id == text).map_or(text, |(_, n)| n).into(),
    }
}

fn needs_yes(s: &Setting, value: &Value) -> bool {
    match s.key {
        "assistantWake" => value == true,
        "assistantWakeName" => true,
        _ => false,
    }
}

/// Einstellungen mit aktuellem Stand und möglichen Werten für den Prompt
pub fn overview(settings: &Value, voices: &[Voice]) -> String {
    let mut out = String::new();
    for s in SETTINGS {
        let values = match &s.kind {
            Kind::Toggle(_) => "true, false".to_string(),
            Kind::Choice(list) => list.iter().map(|(id, n)| format!("\"{id}\" ({n})")).collect::<Vec<_>>().join(", "),
            Kind::Name => format!("Text bis {MAX_NAME} Zeichen"),
            Kind::Voice if voices.is_empty() => continue,
            Kind::Voice => voices.iter().map(|(id, n)| format!("\"{id}\" ({n})")).collect::<Vec<_>>().join(", "),
        };
        let ask = match s.key {
            "assistantWake" => " · Einschalten nur mit Rückfrage",
            "assistantWakeName" => " · nur mit Rückfrage",
            _ => "",
        };
        out.push_str(&format!("- {} = {} · jetzt {} · möglich: {values}{ask}\n", s.key, s.label, current(settings, s)));
    }
    out
}

/// Vorschlag `{"typ": "einstellung", "name": …, "wert": …}` prüfen
pub fn parse(raw: &Value, voices: &[Voice]) -> Result<Change, String> {
    let s = SETTINGS
        .iter()
        .find(|s| raw["name"] == s.key)
        .ok_or("Diese Einstellung lässt sich nicht per Sprache ändern")?;
    let wert = &raw["wert"];
    let text = crate::remote::clean_text(wert.as_str().unwrap_or("")).split_whitespace().collect::<Vec<_>>().join(" ");
    let same = |a: &str| a.to_lowercase() == text.to_lowercase();
    let bad = || format!("{}: ungültiger Wert", s.label);
    let value: Value = match &s.kind {
        Kind::Toggle(_) => match (wert.as_bool(), text.to_lowercase().as_str()) {
            (Some(b), _) => b,
            (_, "true" | "an" | "ein") => true,
            (_, "false" | "aus") => false,
            _ => return Err(bad()),
        }
        .into(),
        Kind::Choice(list) => list.iter().find(|(id, n)| same(id) || same(n)).ok_or_else(bad)?.0.into(),
        Kind::Name => {
            let name: String = text.chars().take(MAX_NAME).collect();
            if !name.chars().any(char::is_alphanumeric) {
                return Err(bad());
            }
            name.trim().into()
        }
        Kind::Voice => {
            // Leerer Text heißt „Automatisch“, ein fehlender Wert nicht
            if !wert.is_string() {
                return Err(bad());
            }
            let v = voices.iter().find(|(id, n)| same(id) || same(n)).ok_or("Diese Stimme ist nicht installiert")?;
            v.0.clone().into()
        }
    };
    Ok(Change { key: s.key, shown: shown(s, &value, voices), label: s.label, confirm: needs_yes(s, &value), value })
}

/// Änderung in die Einstellungen eintragen; Ergebnis mit altem Wert, damit „mach das rückgängig“ geht.
fn merge(settings: &mut Value, c: &Change, voices: &[Voice]) -> String {
    if !settings.is_object() {
        *settings = serde_json::json!({});
    }
    let s = SETTINGS.iter().find(|s| s.key == c.key).expect("Change stammt aus SETTINGS");
    let old = current(settings, s);
    settings[c.key] = c.value.clone();
    if old == c.value {
        return format!("{}: schon {}", c.label, c.shown);
    }
    format!("{}: {} (vorher {})", c.label, c.shown, shown(s, &old, voices))
}

/// Speichern und allen Fenstern melden
pub fn apply(app: &AppHandle, c: &Change) -> Result<String, String> {
    let voices = if c.key == "assistantVoice" { voices(app) } else { vec![] };
    let mut text = String::new();
    crate::update_settings(app, |s| text = merge(s, c, &voices))?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn stimmen() -> Vec<Voice> {
        vec![("".into(), "Automatisch".into()), ("piper:thorsten-high".into(), "Piper Thorsten".into())]
    }

    #[test]
    fn farbschemata_wie_in_der_oberflaeche() {
        let ids: Vec<&str> = include_str!("../../src/themes.ts")
            .lines()
            .filter_map(|l| l.strip_prefix("    id: \"")?.strip_suffix("\","))
            .collect();
        assert_eq!(ids, THEMES.iter().map(|t| t.0).collect::<Vec<_>>());
    }

    #[test]
    fn schluessel_wie_in_der_oberflaeche() {
        let ts = include_str!("../../src/theme.ts");
        for s in SETTINGS {
            assert!(ts.contains(&format!("\n  {}: ", s.key)), "{} fehlt in theme.ts", s.key);
        }
    }

    #[test]
    fn werte_pruefen() {
        let p = |name: &str, wert: Value| parse(&json!({"typ": "einstellung", "name": name, "wert": wert}), &stimmen());
        let c = p("appearance", json!("dark")).unwrap();
        assert_eq!((c.value.clone(), c.confirm), (json!("dark"), false));
        assert_eq!(c.describe(), "Einstellung ändern – Erscheinungsbild: Dunkel");
        // Name statt Kennung, „an“ statt true
        assert_eq!(p("theme", json!("tokyo night")).unwrap().value, "tokyo-night");
        assert_eq!(p("notifyDone", json!("aus")).unwrap().value, false);
        // Mikrofon dauerhaft an und Rufname nur nach „Ja“
        assert!(p("assistantWake", json!(true)).unwrap().confirm);
        assert!(!p("assistantWake", json!(false)).unwrap().confirm);
        let c = p("assistantWakeName", json!(" Computer\n ")).unwrap();
        assert_eq!((c.value.clone(), c.confirm), (json!("Computer"), true));
        assert_eq!(p("assistantVoice", json!("piper:thorsten-high")).unwrap().shown, "Piper Thorsten");
        assert_eq!(p("assistantVoice", json!("")).unwrap().value, "");
        // Ungültiges
        assert!(p("theme", json!("lila")).is_err());
        assert!(p("notifyDone", json!("vielleicht")).is_err());
        assert!(p("assistantWakeName", json!("…")).is_err());
        assert!(p("assistantVoice", json!("Unbekannt")).is_err());
        assert!(p("assistantVoice", Value::Null).is_err());
        assert!(p("irgendwas", json!(true)).is_err());
    }

    #[test]
    fn eintragen_und_uebersicht() {
        let dunkel = parse(&json!({"name": "appearance", "wert": "dark"}), &[]).unwrap();
        // Noch nie gespeichert (null) und andere Werte bleiben erhalten
        let mut s = Value::Null;
        assert_eq!(merge(&mut s, &dunkel, &[]), "Erscheinungsbild: Dunkel (vorher System)");
        s["unbekannt"] = json!(1);
        assert_eq!(merge(&mut s, &dunkel, &[]), "Erscheinungsbild: schon Dunkel");
        assert_eq!(s, json!({"appearance": "dark", "unbekannt": 1}));
        let o = overview(&json!({"assistantWake": true}), &[]);
        assert!(o.contains("- appearance = Erscheinungsbild · jetzt \"system\""));
        assert!(o.contains("- assistantAnnounce = Ansagen · jetzt true")); // folgt Freihändig
        assert!(!o.contains("assistantVoice")); // ohne Stimmenliste nicht wählbar
        assert!(overview(&Value::Null, &stimmen()).contains("\"piper:thorsten-high\" (Piper Thorsten)"));
    }
}
