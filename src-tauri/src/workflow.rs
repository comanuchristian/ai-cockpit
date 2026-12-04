//! Abschluss-Workflow eines Projekts erkennen.
//!
//! Das Cockpit führt Kanban-Aufgaben nicht mehr selbst zusammen: Wie eine Aufgabe abgeschlossen
//! wird (Commit, Zusammenführen, Push), legt jedes Projekt in seinen Vorgaben für Claude fest
//! (CLAUDE.md, AGENTS.md, Skills …). Vor dem Start einer Aufgabe prüft die Oberfläche hier, ob diese
//! Vorgaben die nötigen Schritte nennen, und zeigt sonst einen Hinweis, was fehlt.
//!
//! Die Prüfung ist bewusst einfach (Stichwörter, keine KI): Sie liest dieselben Dateien, die Claude
//! Code beim Start lädt, und schaut, ob Commit, Zusammenführen und Push vorkommen. Bewertet wird je
//! Absatz bzw. Listenpunkt (umbrochene Sätze gehören zusammen); Tabellenzeilen zählen nicht (dort
//! stehen meist Datei- oder Begriffslisten). Steht im Absatz eine Einschränkung („nur auf Anweisung“,
//! „nicht“, „never“ …), zählt der Schritt als „nicht automatisch“.

use crate::AppState;
use serde::Serialize;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum StepStatus {
    /// In den Vorgaben beschrieben
    Found,
    /// Nur eingeschränkt erwähnt (z. B. „Pushes nur auf Anweisung“): läuft nicht von allein
    Restricted,
    /// Nirgends erwähnt
    Missing,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowStep {
    pub id: &'static str,
    pub label: &'static str,
    pub status: StepStatus,
    /// Datei, in der der Schritt gefunden wurde
    pub source: Option<String>,
    /// Bei `restricted`: die einschränkende Zeile (gekürzt)
    pub line: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowCheck {
    /// Nur bei Git-Projekten gibt es etwas zusammenzuführen; sonst ist die Prüfung leer.
    pub git: bool,
    /// Hauptverzeichnis des Repos (Vorschlag für die Vorgabedatei)
    pub repo: Option<String>,
    /// Gelesene Vorgabedateien
    pub files: Vec<String>,
    pub steps: Vec<WorkflowStep>,
    /// Alle Schritte gefunden (oder kein Git): kein Hinweis nötig
    pub complete: bool,
}

/// Schritte, die zum automatischen Abschluss einer Aufgabe im Worktree gehören.
const STEPS: &[(&str, &str)] = &[("commit", "Committen"), ("merge", "Zusammenführen"), ("push", "Pushen")];

/// Kommt der Schritt im (klein geschriebenen) Absatz vor? Wortweise, damit z. B. „Commitment“ oder
/// „Emergency“ nicht zählen.
fn mentions(step: &str, text: &str) -> bool {
    let words = || text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    match step {
        "commit" => words().any(|w| (w.starts_with("commit") || w.starts_with("gecommit")) && !w.starts_with("commitment")),
        "merge" => {
            words().any(|w| {
                w.starts_with("merg")
                    || w == "gemergt"
                    || w.starts_with("zusammenführ")
                    || w.starts_with("zusammenfuehr")
                    || w.starts_with("zusammengeführ")
                    || w.starts_with("zusammengefuehr")
            }) || ["pull request", "pull-request", "merge request", "gh pr"].iter().any(|p| text.contains(p))
        }
        "push" => words().any(|w| w.starts_with("push") || w.starts_with("gepush")),
        _ => false,
    }
}

/// Teilt Markdown in Absätze bzw. Listenpunkte (klein geschrieben, Zeilen zusammengefügt).
/// Tabellenzeilen werden übersprungen.
fn units(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let mut cur: Vec<&str> = vec![];
    let flush = |cur: &mut Vec<&str>, out: &mut Vec<(String, String)>| {
        if !cur.is_empty() {
            let orig = cur.join(" ");
            out.push((orig.to_lowercase(), orig));
            cur.clear();
        }
    };
    for line in text.lines() {
        let t = line.trim();
        let list_item = t.starts_with("- ")
            || t.starts_with("* ")
            || t.starts_with('#')
            || t.split_once(". ").is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if t.is_empty() || t.starts_with('|') || t.starts_with("```") || list_item {
            flush(&mut cur, &mut out);
        }
        if !t.is_empty() && !t.starts_with('|') && !t.starts_with("```") {
            cur.push(t);
        }
        if t.starts_with('#') {
            flush(&mut cur, &mut out); // Überschrift steht für sich
        }
    }
    flush(&mut cur, &mut out);
    out
}

/// Wörter und Wendungen, die einen Schritt einschränken statt ihn freizugeben.
const RESTRICT_WORDS: &[&str] = &["nicht", "nie", "niemals", "kein", "keine", "never", "not", "don", "dont"];
const RESTRICT_PHRASES: &[&str] = &[
    "nur auf",
    "nur nach",
    "nur wenn",
    "nur mit",
    "vorher fragen",
    "nach rückfrage",
    "only when",
    "only if",
    "only after",
    "only on",
    "ask before",
    "ask first",
];

fn restricted(line: &str) -> bool {
    let words: Vec<&str> = line.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    words.iter().any(|w| RESTRICT_WORDS.contains(w)) || RESTRICT_PHRASES.iter().any(|p| line.contains(p))
}

/// Dateinamen, die Claude Code (bzw. andere Agenten) in jedem Ordner bis hinauf zur Wurzel liest.
const INSTRUCTION_NAMES: &[&str] = &["CLAUDE.md", "CLAUDE.local.md", ".claude/CLAUDE.md", "AGENTS.md"];

/// Alle Vorgabedateien eines Projekts: globale CLAUDE.md, CLAUDE.md/AGENTS.md in den Projektordnern und
/// deren übergeordneten Ordnern, Skills und Befehle des Projekts, dazu per `@pfad` eingebundene Dateien.
fn instruction_files(dirs: &[PathBuf], global_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = vec![];
    let mut seen: HashSet<PathBuf> = HashSet::new();
    let mut add = |p: PathBuf, out: &mut Vec<PathBuf>| {
        if p.is_file() {
            let key = fs::canonicalize(&p).unwrap_or_else(|_| p.clone());
            if seen.insert(key) {
                out.push(p);
            }
        }
    };
    if let Some(g) = global_dir {
        add(g.join("CLAUDE.md"), &mut out);
    }
    for dir in dirs {
        for anc in dir.ancestors() {
            for name in INSTRUCTION_NAMES {
                add(anc.join(name), &mut out);
            }
        }
        if let Ok(rd) = fs::read_dir(dir.join(".claude").join("commands")) {
            for e in rd.flatten() {
                if e.path().extension().is_some_and(|x| x == "md") {
                    add(e.path(), &mut out);
                }
            }
        }
        if let Ok(rd) = fs::read_dir(dir.join(".claude").join("skills")) {
            for e in rd.flatten() {
                add(e.path().join("SKILL.md"), &mut out);
            }
        }
    }
    // `@pfad`-Einbindungen (z. B. `@docs/workflow.md`) bis zu drei Ebenen tief folgen
    let mut i = 0;
    let mut depth_end = out.len();
    let mut depth = 0;
    while i < out.len() && depth < 3 {
        let file = out[i].clone();
        for imp in imports(&file) {
            add(imp, &mut out);
        }
        i += 1;
        if i == depth_end {
            depth += 1;
            depth_end = out.len();
        }
    }
    out
}

/// `@pfad`-Verweise einer Datei, aufgelöst relativ zu ihrem Ordner (oder `~/`).
fn imports(file: &Path) -> Vec<PathBuf> {
    let Ok(text) = read_limited(file) else { return vec![] };
    let base = file.parent().unwrap_or(Path::new("."));
    let home = dirs_home();
    text.split(|c: char| c.is_whitespace() || c == '`' || c == '(' || c == ')')
        .filter_map(|tok| tok.strip_prefix('@'))
        // Satzzeichen am Ende („siehe @docs/ABLAUF.md.“) gehören nicht zum Pfad
        .map(|p| p.trim_end_matches(['.', ',', ';', ':', '!', '?', '"', '\'']))
        .filter(|p| p.ends_with(".md"))
        .map(|p| match (p.strip_prefix("~/"), &home) {
            (Some(rest), Some(h)) => h.join(rest),
            _ => base.join(p),
        })
        .collect()
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

/// Ordner der globalen Claude-Einstellungen (`CLAUDE_CONFIG_DIR` oder `~/.claude`).
fn claude_config_dir() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR")
        .map(PathBuf::from)
        .or_else(|| dirs_home().map(|h| h.join(".claude")))
}

/// Höchstens 512 KB lesen: Vorgaben sind klein, riesige Dateien wären kein Workflow.
fn read_limited(p: &Path) -> Result<String, String> {
    let meta = fs::metadata(p).map_err(|e| e.to_string())?;
    if meta.len() > 512 * 1024 {
        return Err("zu groß".into());
    }
    fs::read_to_string(p).map_err(|e| e.to_string())
}

/// Wertet die Vorgabedateien aus: je Schritt gefunden, eingeschränkt oder fehlend.
fn analyze(files: &[PathBuf]) -> Vec<WorkflowStep> {
    let texts: Vec<(String, Vec<(String, String)>)> = files
        .iter()
        .filter_map(|f| read_limited(f).ok().map(|t| (f.to_string_lossy().to_string(), units(&t))))
        .collect();
    STEPS
        .iter()
        .map(|&(id, label)| {
            let mut restricted_hit: Option<(String, String)> = None;
            for (file, units) in &texts {
                for (lower, orig) in units {
                    if !mentions(id, lower) {
                        continue;
                    }
                    if !restricted(lower) {
                        return WorkflowStep { id, label, status: StepStatus::Found, source: Some(file.clone()), line: None };
                    }
                    if restricted_hit.is_none() {
                        let mut l = orig.trim_start_matches(['-', '*', '#', ' ']).to_string();
                        if l.chars().count() > 160 {
                            l = l.chars().take(157).collect::<String>() + "…";
                        }
                        restricted_hit = Some((file.clone(), l));
                    }
                }
            }
            match restricted_hit {
                Some((source, line)) => WorkflowStep { id, label, status: StepStatus::Restricted, source: Some(source), line: Some(line) },
                None => WorkflowStep { id, label, status: StepStatus::Missing, source: None, line: None },
            }
        })
        .collect()
}

fn check(folders: &[String], global_dir: Option<&Path>) -> WorkflowCheck {
    let repo = folders.first().and_then(|f| crate::tasks::git(f, &["rev-parse", "--show-toplevel"]).ok());
    let Some(repo) = repo else {
        return WorkflowCheck { git: false, repo: None, files: vec![], steps: vec![], complete: true };
    };
    let mut dirs: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
    dirs.push(PathBuf::from(&repo));
    let files = instruction_files(&dirs, global_dir);
    let steps = analyze(&files);
    let complete = steps.iter().all(|s| s.status == StepStatus::Found);
    WorkflowCheck {
        git: true,
        repo: Some(repo),
        files: files.iter().map(|f| f.to_string_lossy().to_string()).collect(),
        steps,
        complete,
    }
}

/// Prüft, ob die Vorgaben des Projekts beschreiben, wie eine Aufgabe abgeschlossen wird.
#[tauri::command]
pub async fn check_workflow(app: AppHandle, project_id: String) -> Result<WorkflowCheck, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let folders = state
            .store
            .lock()
            .unwrap()
            .project(&project_id)
            .map(|p| p.folders.clone())
            .ok_or("Projekt nicht gefunden")?;
        Ok(check(&folders, claude_config_dir().as_deref()))
    })
    .await
    .map_err(|e| format!("Interner Fehler: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_with(claude_md: Option<&str>) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aic-wf-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        crate::tasks::git(&dir.to_string_lossy(), &["init", "-q"]).unwrap();
        if let Some(t) = claude_md {
            fs::write(dir.join("CLAUDE.md"), t).unwrap();
        }
        dir
    }

    fn status(c: &WorkflowCheck, id: &str) -> StepStatus {
        c.steps.iter().find(|s| s.id == id).unwrap().status
    }

    #[test]
    fn einschraenkungen() {
        assert!(restricted("commits und pushes nur auf anweisung."));
        assert!(restricted("never push to main"));
        assert!(restricted("nicht selbst mergen"));
        assert!(!restricted("änderungen werden reviewt, committet und gepusht, ohne zu fragen"));
        assert!(!restricted("nichts vergessen: committen und pushen"), "„nichts“ ist keine Einschränkung");
    }

    #[test]
    fn stichwoerter_und_absaetze() {
        assert!(!mentions("commit", "`commitment` (einsatz)"));
        assert!(mentions("commit", "änderungen werden committet"));
        assert!(!mentions("merge", "emergency-plan"));
        assert!(mentions("merge", "danach gemergt"));
        assert!(mentions("merge", "per pull request"));
        assert!(mentions("push", "und gepusht"));
        let u = units("Regel: werden committet und gepusht, ohne zu fragen —\nanders als dort, wo nur auf Anweisung committet wird.\n\
                       | `a.rs` | Zusammenführen |\n- Erster Punkt\n- Zweiter Punkt\n## Abschluss\nText");
        let texts: Vec<&str> = u.iter().map(|(_, o)| o.as_str()).collect();
        assert_eq!(texts.len(), 5, "{texts:?}");
        assert!(texts[0].contains("nur auf Anweisung"), "umbrochener Satz bleibt zusammen");
        assert!(!texts.iter().any(|t| t.contains("a.rs")), "Tabellenzeilen zählen nicht");
    }

    #[test]
    fn vollstaendiger_workflow() {
        let dir = repo_with(Some(
            "# Projekt\n## Abschluss\nWenn eine Aufgabe fertig ist: committen, den Branch per `git merge` in main \
             zusammenführen und pushen – ohne zu fragen.\n",
        ));
        let c = check(&[dir.to_string_lossy().to_string()], None);
        assert!(c.git && c.complete, "{c:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn fehlende_und_eingeschraenkte_schritte() {
        let dir = repo_with(Some("- Commits und Pushes nur auf Anweisung.\n"));
        let c = check(&[dir.to_string_lossy().to_string()], None);
        assert!(!c.complete);
        assert_eq!(status(&c, "commit"), StepStatus::Restricted);
        assert_eq!(status(&c, "push"), StepStatus::Restricted);
        assert_eq!(status(&c, "merge"), StepStatus::Missing);
        assert!(c.steps[0].line.as_deref().unwrap().starts_with("Commits"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn einbindungen_skills_und_global() {
        let dir = repo_with(Some("Siehe @docs/ABLAUF.md.\n"));
        fs::create_dir_all(dir.join("docs")).unwrap();
        fs::write(dir.join("docs/ABLAUF.md"), "Am Ende committen.\n").unwrap();
        fs::create_dir_all(dir.join(".claude/skills/abschluss")).unwrap();
        fs::write(dir.join(".claude/skills/abschluss/SKILL.md"), "Pull Request erstellen.\n").unwrap();
        let global = std::env::temp_dir().join(format!("aic-wf-g-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&global).unwrap();
        fs::write(global.join("CLAUDE.md"), "Immer pushen.\n").unwrap();
        let c = check(&[dir.to_string_lossy().to_string()], Some(&global));
        assert!(c.complete, "{c:?}");
        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_dir_all(&global);
    }

    #[test]
    fn ohne_git_kein_hinweis() {
        let dir = std::env::temp_dir().join(format!("aic-wf-plain-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let c = check(&[dir.to_string_lossy().to_string()], None);
        assert!(!c.git && c.complete);
        let _ = fs::remove_dir_all(&dir);
    }
}
