//! Skills und eigene Befehle für das Chatfenster: Vorschläge beim Tippen von „/“ und die Übersicht „Skills“.
//!
//! Gesammelt wird, was Claude Code in dieser Sitzung kennt:
//! - Projekt: `<Arbeitsverzeichnis>/.claude/skills/<name>/SKILL.md` und `.claude/commands/**/*.md`
//! - Persönlich: `~/.claude/skills/<name>/SKILL.md` und `~/.claude/commands/**/*.md`
//!   (bzw. unter `CLAUDE_CONFIG_DIR`)
//! - Plugins: installierte und eingeschaltete Plugins (`plugins/installed_plugins.json`, `enabledPlugins` in den
//!   Einstellungen), darin `skills/` und `commands/`; Aufruf als `/plugin:name`.
//!
//! Gelesen werden nur Name und Beschreibung aus dem Kopf (Frontmatter) – höchstens `MAX_HEAD` Bytes je Datei,
//! höchstens `MAX_SKILLS` Einträge.

use crate::AppState;
use serde::Serialize;
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use tauri::State;

const MAX_SKILLS: usize = 500;
const MAX_HEAD: u64 = 16 * 1024;
const MAX_DESC: usize = 600;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SkillInfo {
    /// Aufruf im Chat ohne „/“, z. B. `projectfacts` oder `plugin:skill`
    pub command: String,
    pub description: String,
    /// „skill“ oder „command“ (eigener Befehl aus `commands/`)
    pub kind: String,
    /// „Projekt“, „Persönlich“ oder „Plugin <name>“
    pub source: String,
    /// Nur Claude darf ihn aufrufen (`user-invocable: false`) – im Chat nicht vorschlagen
    pub model_only: bool,
}

fn config_dir() -> Option<PathBuf> {
    std::env::var("CLAUDE_CONFIG_DIR")
        .ok()
        .map(PathBuf::from)
        .or_else(|| crate::platform::home_dir().map(|h| PathBuf::from(h).join(".claude")))
}

/// Anfang der Datei (für den Kopf reicht das).
fn head(path: &Path) -> Option<String> {
    let f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    f.take(MAX_HEAD).read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\''))) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

/// Name, Beschreibung und `user-invocable` aus dem YAML-Kopf (einfach gelesen: einzeilig, gefaltet `>`/`|`).
/// Ohne Kopf: erste Textzeile als Beschreibung.
fn frontmatter(text: &str) -> (Option<String>, String, bool) {
    let mut name = None;
    let mut desc = String::new();
    let mut user_invocable = true;
    let mut lines = text.lines();
    if lines.next().map(str::trim) == Some("---") {
        let mut in_desc = false;
        for line in lines.by_ref() {
            if line.trim() == "---" {
                break;
            }
            let indented = line.starts_with(' ') || line.starts_with('\t');
            if in_desc && indented {
                if !desc.is_empty() {
                    desc.push(' ');
                }
                desc.push_str(line.trim());
                continue;
            }
            in_desc = false;
            let Some((k, v)) = line.split_once(':') else { continue };
            match k.trim() {
                "name" => name = Some(unquote(v)).filter(|s| !s.is_empty()),
                "description" => {
                    let v = v.trim();
                    if v.is_empty() || v.starts_with('>') || v.starts_with('|') {
                        in_desc = true;
                    } else {
                        desc = unquote(v);
                    }
                }
                "user-invocable" => user_invocable = v.trim() != "false",
                _ => {}
            }
        }
    } else {
        desc = text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or("").to_string();
    }
    if desc.chars().count() > MAX_DESC {
        desc = format!("{}…", desc.chars().take(MAX_DESC).collect::<String>());
    }
    (name, desc, user_invocable)
}

struct Collector {
    out: Vec<SkillInfo>,
    seen: HashSet<String>,
}

impl Collector {
    fn push(&mut self, s: SkillInfo) {
        // Gleicher Name: die erste Quelle gewinnt (Projekt vor Persönlich vor Plugins)
        if self.out.len() < MAX_SKILLS && self.seen.insert(s.command.clone()) {
            self.out.push(s);
        }
    }

    /// `<dir>/<name>/SKILL.md`
    fn skills(&mut self, dir: &Path, prefix: &str, source: &str) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let file = p.join("SKILL.md");
            let Some(text) = head(&file) else { continue };
            let folder = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let (name, description, user_invocable) = frontmatter(&text);
            let name = name.unwrap_or(folder);
            self.push(SkillInfo {
                command: format!("{prefix}{name}"),
                description,
                kind: "skill".into(),
                source: source.into(),
                model_only: !user_invocable,
            });
        }
    }

    /// `<dir>/**/*.md` → Befehl (Unterordner mit „:“), höchstens zwei Ebenen
    fn commands(&mut self, dir: &Path, prefix: &str, source: &str, sub: &str, depth: usize) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
        entries.sort();
        for p in entries {
            let stem = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if p.is_dir() {
                if depth < 2 {
                    self.commands(&p, prefix, source, &format!("{sub}{stem}:"), depth + 1);
                }
                continue;
            }
            if p.extension().is_none_or(|e| e != "md") {
                continue;
            }
            let Some(text) = head(&p) else { continue };
            let (_, description, user_invocable) = frontmatter(&text);
            self.push(SkillInfo {
                command: format!("{prefix}{sub}{stem}"),
                description,
                kind: "command".into(),
                source: source.into(),
                model_only: !user_invocable,
            });
        }
    }
}

/// Eingeschaltete Plugins laut Einstellungen (Benutzer, Projekt, Projekt lokal): Name → an/aus.
fn enabled_plugins(config: &Path, workdir: Option<&Path>) -> std::collections::HashMap<String, bool> {
    let mut files = vec![config.join("settings.json")];
    if let Some(w) = workdir {
        files.push(w.join(".claude/settings.json"));
        files.push(w.join(".claude/settings.local.json"));
    }
    let mut m = std::collections::HashMap::new();
    for f in files {
        let Ok(s) = std::fs::read_to_string(&f) else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) else { continue };
        if let Some(o) = v["enabledPlugins"].as_object() {
            for (k, on) in o {
                m.insert(k.clone(), on.as_bool().unwrap_or(false));
            }
        }
    }
    m
}

fn collect(config: Option<&Path>, workdir: Option<&Path>) -> Vec<SkillInfo> {
    let mut c = Collector { out: Vec::new(), seen: HashSet::new() };
    if let Some(w) = workdir {
        c.skills(&w.join(".claude/skills"), "", "Projekt");
        c.commands(&w.join(".claude/commands"), "", "Projekt", "", 0);
    }
    if let Some(cfg) = config {
        c.skills(&cfg.join("skills"), "", "Persönlich");
        c.commands(&cfg.join("commands"), "", "Persönlich", "", 0);
        let enabled = enabled_plugins(cfg, workdir);
        if let Some(v) = std::fs::read_to_string(cfg.join("plugins/installed_plugins.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        {
            let mut plugins: Vec<_> = v["plugins"].as_object().into_iter().flatten().collect();
            plugins.sort_by(|a, b| a.0.cmp(b.0));
            for (id, installs) in plugins {
                if enabled.get(id) != Some(&true) {
                    continue;
                }
                let name = id.split('@').next().unwrap_or(id);
                let Some(path) = installs.as_array().and_then(|a| a.iter().find_map(|i| i["installPath"].as_str())) else {
                    continue;
                };
                let root = PathBuf::from(path);
                let source = format!("Plugin {name}");
                c.skills(&root.join("skills"), &format!("{name}:"), &source);
                c.commands(&root.join("commands"), &format!("{name}:"), &source, "", 0);
            }
        }
    }
    c.out
}

/// Erlaubter Skill-Name für den Start einer Aufgabe (`/name`): Buchstaben, Ziffern, `-`, `_`, `.`, `:` – nichts,
/// was die Startnachricht verändern könnte (Leerzeichen, Zeilenumbrüche, Anführungszeichen).
pub fn valid_skill(s: &str) -> bool {
    !s.is_empty()
        && s.chars().count() <= 100
        && !s.starts_with(['-', ':', '.'])
        && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

/// Skills eines Projekts (Arbeitsverzeichnis = erster Ordner), z. B. für die Auswahl bei „+ Aufgabe“.
#[tauri::command]
pub async fn project_skills(state: State<'_, AppState>, project_id: String) -> Result<Vec<SkillInfo>, String> {
    let workdir = state
        .store
        .lock()
        .unwrap()
        .project(&project_id)
        .and_then(|p| p.folders.first().map(PathBuf::from))
        .filter(|p| p.is_dir());
    tauri::async_runtime::spawn_blocking(move || collect(config_dir().as_deref(), workdir.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

/// Skills und eigene Befehle, die Claude Code in dieser Sitzung kennt.
#[tauri::command]
pub async fn session_skills(state: State<'_, AppState>, id: String) -> Result<Vec<SkillInfo>, String> {
    let workdir = state.sessions.folders(&id).and_then(|f| f.first().map(PathBuf::from)).filter(|p| p.is_dir());
    tauri::async_runtime::spawn_blocking(move || collect(config_dir().as_deref(), workdir.as_deref()))
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_namen_pruefen() {
        assert!(valid_skill("projectfacts") && valid_skill("plugin:check") && valid_skill("git:aufraeumen"));
        assert!(!valid_skill("") && !valid_skill("a b") && !valid_skill("x\n/clear") && !valid_skill("-p") && !valid_skill("a\"b"));
    }

    #[test]
    fn kopf_lesen() {
        let (n, d, u) = frontmatter("---\nname: pdf\ndescription: \"PDFs lesen\"\n---\n# Text");
        assert_eq!((n.as_deref(), d.as_str(), u), (Some("pdf"), "PDFs lesen", true));
        let (_, d, u) = frontmatter("---\ndescription: >\n  Erste Zeile\n  zweite Zeile\nuser-invocable: false\n---\n");
        assert_eq!((d.as_str(), u), ("Erste Zeile zweite Zeile", false));
        let (n, d, _) = frontmatter("# Titel\n\nPrüft die Änderungen.\n");
        assert_eq!((n, d.as_str()), (None, "Prüft die Änderungen."));
    }

    #[test]
    fn quellen_sammeln() {
        let base = std::env::temp_dir().join(format!("aic-skills-{}", std::process::id()));
        let cfg = base.join("cfg");
        let work = base.join("work");
        let w = |p: PathBuf, s: &str| {
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, s).unwrap();
        };
        w(work.join(".claude/skills/deploy/SKILL.md"), "---\nname: deploy\ndescription: Projekt-Deploy\n---\n");
        w(cfg.join("skills/deploy/SKILL.md"), "---\nname: deploy\ndescription: Persönlich, verdeckt\n---\n");
        w(cfg.join("skills/notizen/SKILL.md"), "---\nname: notizen\ndescription: Notizen\n---\n");
        std::fs::create_dir_all(cfg.join("skills/ohne-skill")).unwrap();
        w(cfg.join("commands/git/aufraeumen.md"), "---\ndescription: Branches aufräumen\n---\n");
        let plug = base.join("plug");
        w(plug.join("skills/check/SKILL.md"), "---\nname: check\ndescription: Prüfen\n---\n");
        w(
            cfg.join("plugins/installed_plugins.json"),
            &format!(r#"{{"plugins":{{"werkzeug@markt":[{{"installPath":"{}"}}],"aus@markt":[{{"installPath":"{}"}}]}}}}"#, plug.display(), plug.display()),
        );
        w(cfg.join("settings.json"), r#"{"enabledPlugins":{"werkzeug@markt":true,"aus@markt":false}}"#);

        let s = collect(Some(&cfg), Some(&work));
        let cmds: Vec<(&str, &str)> = s.iter().map(|x| (x.command.as_str(), x.source.as_str())).collect();
        assert_eq!(
            cmds,
            vec![
                ("deploy", "Projekt"),
                ("notizen", "Persönlich"),
                ("git:aufraeumen", "Persönlich"),
                ("werkzeug:check", "Plugin werkzeug"),
            ]
        );
        std::fs::remove_dir_all(&base).ok();
    }

    /// Gegen die echte Einrichtung dieses Rechners: `cargo test skills_echt -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn skills_echt() {
        let work = std::env::current_dir().unwrap();
        for s in collect(config_dir().as_deref(), work.parent()) {
            println!("/{} [{}{}] {}", s.command, s.source, if s.model_only { ", nur Claude" } else { "" }, s.description.chars().take(70).collect::<String>());
        }
    }
}
