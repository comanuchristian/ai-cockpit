//! Hintergrundprozesse einer Sitzung: Dev-Server (Node, .NET, Python …) und Browser (z. B. Chrome,
//! das ein MCP-Server wie chrome-devtools startet). Angezeigt auf den Kanban-Karten, damit man sieht,
//! was eine Aufgabe nebenher laufen lässt, und es beenden kann.
//!
//! Zuordnung: Jede Sitzung startet mit `AI_COCKPIT_SESSION=<id>` (siehe sessions.rs). Alle Prozesse,
//! die Claude daraus startet, erben die Variable – auch solche, die sich vom Claude-Prozess gelöst
//! haben (Elternprozess 1, z. B. `npm run dev &` oder Hintergrund-Shells von Claude). Deshalb sucht
//! das Cockpit über die Umgebung statt über den Prozessbaum.
//!
//! Angezeigt wird nur, was auffällt: Prozesse mit offenem TCP-Port (Server) und Browser (nur der
//! Hauptprozess, nicht die Hilfsprozesse). MCP-Server und Hilfsprogramme ohne Port bleiben verborgen.
//!
//! macOS: `ps` (mit `-E` für die Umgebung) und `lsof` für die Ports. Andere Systeme: noch leer.

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, Manager};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SessionProcess {
    pub pid: u32,
    /// "server" (lauscht auf einem Port) oder "browser"
    pub kind: String,
    /// Kurzer Name, z. B. „node vite“ oder „Google Chrome“
    pub name: String,
    /// Vollständiger Befehl (gekürzt), für den Tooltip
    pub command: String,
    pub ports: Vec<u16>,
}

/// Ein Prozess aus der Prozessliste.
#[derive(Debug, Clone, Default)]
struct Proc {
    pid: u32,
    ppid: u32,
    pgid: u32,
    /// Pfad des Programms
    exe: String,
    args: String,
    /// Wert von `AI_COCKPIT_SESSION` in der Umgebung
    session: Option<String>,
    /// Konnte die Umgebung gelesen werden? (zsh überschreibt sie z. B.)
    env_known: bool,
}

/// Programme, die als Browser gelten (Name der ausführbaren Datei).
const BROWSERS: &[&str] = &[
    "Google Chrome",
    "Google Chrome for Testing",
    "Google Chrome Canary",
    "Chromium",
    "chrome",
    "chromium",
    "chrome-headless-shell",
    "headless_shell",
    "Microsoft Edge",
    "msedge",
    "Brave Browser",
    "firefox",
    "Firefox",
];

/// Interpreter, bei denen der Programmname allein nichts sagt („node“) – dann kommt das Skript dazu.
const INTERPRETERS: &[&str] = &[
    "node", "dotnet", "python", "python3", "ruby", "java", "bun", "deno", "php", "npm", "npx", "pnpm", "yarn",
];

fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

fn is_browser(p: &Proc) -> bool {
    BROWSERS.contains(&basename(&p.exe))
}

/// Anzeigename: Programm, bei Interpretern plus Skript („node vite“, „dotnet blazor-devserver.dll“).
fn label(p: &Proc) -> String {
    let base = basename(&p.exe).to_string();
    if !INTERPRETERS.contains(&base.as_str()) {
        return base;
    }
    let script = p
        .args
        .split_whitespace()
        .skip(1)
        .find(|a| !a.starts_with('-'))
        .map(|a| basename(a).trim_end_matches(".js").trim_end_matches(".mjs").to_string());
    match script {
        Some(s) if !s.is_empty() => format!("{base} {s}"),
        _ => base,
    }
}

/// Wählt die sichtbaren Prozesse einer Sitzung aus.
fn select(procs: &[Proc], session: &str, root_pid: Option<u32>, ports: &HashMap<u32, Vec<u16>>) -> Vec<SessionProcess> {
    let by_pid: HashMap<u32, &Proc> = procs.iter().map(|p| (p.pid, p)).collect();
    let member = |p: &Proc| {
        p.session.as_deref() == Some(session) && Some(p.pid) != root_pid && basename(&p.exe) != "claude"
    };
    // Liegt ein Browser über dem Prozess? Dann ist er ein Hilfsprozess (Renderer, GPU, crashpad …).
    let under_browser = |p: &Proc| {
        let mut cur = p.ppid;
        for _ in 0..64 {
            match by_pid.get(&cur) {
                Some(parent) if parent.pid > 1 => {
                    if is_browser(parent) {
                        return true;
                    }
                    cur = parent.ppid;
                }
                _ => break,
            }
        }
        false
    };
    let mut out: Vec<SessionProcess> = procs
        .iter()
        .filter(|p| member(p) && !under_browser(p))
        .filter_map(|p| {
            let mut ports = ports.get(&p.pid).cloned().unwrap_or_default();
            ports.sort_unstable();
            ports.dedup();
            let kind = if is_browser(p) {
                "browser"
            } else if !ports.is_empty() {
                "server"
            } else {
                return None;
            };
            let mut command = p.args.clone();
            if command.chars().count() > 400 {
                command = command.chars().take(400).collect::<String>() + " …";
            }
            Some(SessionProcess { pid: p.pid, kind: kind.into(), name: label(p), command, ports })
        })
        .collect();
    out.sort_by_key(|p| p.pid);
    out
}

/// `ps`-Zeilen „pid ppid pgid programm“ (Programm darf Leerzeichen enthalten).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_ids(text: &str) -> Vec<(u32, u32, u32, String)> {
    text.lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let pid = it.next()?.parse().ok()?;
            let ppid = it.next()?.parse().ok()?;
            let pgid = it.next()?.parse().ok()?;
            // Rest der Zeile ab dem vierten Feld, Leerzeichen im Pfad bleiben erhalten
            let mut rest = l;
            for _ in 0..3 {
                rest = rest.trim_start();
                rest = &rest[rest.find(char::is_whitespace).unwrap_or(rest.len())..];
            }
            let exe = rest.trim().to_string();
            Some((pid, ppid, pgid, exe))
        })
        .collect()
}

/// `ps`-Zeilen „pid text“ → pid und Text.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_pid_text(text: &str) -> HashMap<u32, String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim_start();
            let (pid, rest) = l.split_once(char::is_whitespace)?;
            Some((pid.parse().ok()?, rest.trim_start().trim_end_matches('\n').to_string()))
        })
        .collect()
}

/// `AI_COCKPIT_SESSION` aus dem Umgebungsteil einer `ps -E`-Zeile. `args` ist die Zeile ohne
/// Umgebung: Nur was danach kommt, zählt (sonst träfe z. B. ein `grep AI_COCKPIT_SESSION=…`).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn session_from_env(with_env: &str, args: &str) -> (Option<String>, bool) {
    let env = match with_env.strip_prefix(args) {
        Some(rest) => rest,
        None => return (None, false),
    };
    if env.trim().is_empty() {
        return (None, false);
    }
    let id = env
        .split_whitespace()
        .find_map(|kv| kv.strip_prefix("AI_COCKPIT_SESSION="))
        .filter(|v| !v.is_empty())
        .map(str::to_string);
    (id, true)
}

/// `lsof -F pn`: Zeilen „p<pid>“ und „n<adresse>:<port>“.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn parse_lsof(text: &str) -> HashMap<u32, Vec<u16>> {
    let mut out: HashMap<u32, Vec<u16>> = HashMap::new();
    let mut pid = None;
    for l in text.lines() {
        if let Some(p) = l.strip_prefix('p') {
            pid = p.parse().ok();
        } else if let (Some(n), Some(pid)) = (l.strip_prefix('n'), pid) {
            if let Some(port) = n.rsplit(':').next().and_then(|p| p.parse().ok()) {
                out.entry(pid).or_default().push(port);
            }
        }
    }
    out
}

#[cfg(target_os = "macos")]
fn run(program: &str, args: &[&str]) -> String {
    std::process::Command::new(program)
        .args(args)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// Alle Prozesse des Nutzers samt Sitzungszuordnung.
#[cfg(target_os = "macos")]
fn scan() -> Vec<Proc> {
    let ids = run("ps", &["-axww", "-o", "pid=,ppid=,pgid=,comm="]);
    let args = parse_pid_text(&run("ps", &["-axww", "-o", "pid=,args="]));
    let env = parse_pid_text(&run("ps", &["-axwwE", "-o", "pid=,args="]));
    parse_ids(&ids)
        .into_iter()
        .map(|(pid, ppid, pgid, exe)| {
            let a = args.get(&pid).cloned().unwrap_or_default();
            let (session, env_known) =
                env.get(&pid).map(|e| session_from_env(e, &a)).unwrap_or((None, false));
            Proc { pid, ppid, pgid, exe, args: a, session, env_known }
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
fn scan() -> Vec<Proc> {
    Vec::new()
}

/// Offene TCP-Ports (LISTEN) der angegebenen Prozesse.
#[cfg(target_os = "macos")]
fn listening_ports(pids: &[u32]) -> HashMap<u32, Vec<u16>> {
    if pids.is_empty() {
        return HashMap::new();
    }
    let list = pids.iter().map(u32::to_string).collect::<Vec<_>>().join(",");
    parse_lsof(&run("lsof", &["-nP", "-iTCP", "-sTCP:LISTEN", "-a", "-p", &list, "-F", "pn"]))
}

#[cfg(not(target_os = "macos"))]
fn listening_ports(_pids: &[u32]) -> HashMap<u32, Vec<u16>> {
    HashMap::new()
}

/// Prozess-IDs der laufenden Sitzungen (Claude bzw. Shell), um sie selbst auszunehmen.
fn root_pids(app: &AppHandle, ids: &[String]) -> HashMap<String, u32> {
    let state = app.state::<crate::AppState>();
    ids.iter().filter_map(|id| Some((id.clone(), state.sessions.pid(id)?))).collect()
}

/// Sichtbare Hintergrundprozesse je Sitzung (auch für bereits geschlossene Sitzungen, deren
/// Server noch laufen). Läuft im Hintergrund, `ps`/`lsof` brauchen zusammen etwa 0,1 s.
#[tauri::command]
pub async fn session_processes(app: AppHandle, ids: Vec<String>) -> Result<HashMap<String, Vec<SessionProcess>>, String> {
    let roots = root_pids(&app, &ids);
    tauri::async_runtime::spawn_blocking(move || {
        let procs = scan();
        let wanted: HashSet<&str> = ids.iter().map(String::as_str).collect();
        let pids: Vec<u32> = procs
            .iter()
            .filter(|p| p.session.as_deref().is_some_and(|s| wanted.contains(s)))
            .map(|p| p.pid)
            .collect();
        let ports = listening_ports(&pids);
        ids.iter()
            .map(|id| (id.clone(), select(&procs, id, roots.get(id).copied(), &ports)))
            .filter(|(_, v)| !v.is_empty())
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

/// Darf die ganze Prozessgruppe beendet werden? Nur wenn sie weder die Sitzung selbst noch das
/// Cockpit enthält und alle ihre Mitglieder zu dieser Sitzung gehören (oder ohne lesbare Umgebung sind,
/// wie die Hintergrund-Shell von Claude). So endet z. B. `dotnet run` samt Server und Shell.
fn group_to_kill(procs: &[Proc], target: &Proc, session: &str, root_pid: Option<u32>) -> Option<u32> {
    let pgid = target.pgid;
    if pgid <= 1 {
        return None;
    }
    let own = std::process::id();
    let group: Vec<&Proc> = procs.iter().filter(|p| p.pgid == pgid).collect();
    let safe = group.iter().all(|p| {
        Some(p.pid) != root_pid
            && p.pid != own
            && basename(&p.exe) != "claude"
            && (p.session.as_deref() == Some(session) || (!p.env_known && p.session.is_none()))
    });
    safe.then_some(pgid)
}

/// Beendet einen angezeigten Prozess (bei Servern samt seiner Prozessgruppe, bei Browsern samt
/// Hilfsprozessen). Prüft vorher erneut, dass er zur Sitzung gehört.
#[tauri::command]
pub async fn stop_session_process(app: AppHandle, session_id: String, pid: u32) -> Result<(), String> {
    let root = root_pids(&app, std::slice::from_ref(&session_id)).get(&session_id).copied();
    tauri::async_runtime::spawn_blocking(move || {
        let procs = scan();
        let target = procs
            .iter()
            .find(|p| p.pid == pid && p.session.as_deref() == Some(session_id.as_str()))
            .ok_or("Der Prozess läuft nicht mehr oder gehört nicht zu dieser Sitzung")?;
        if Some(pid) == root || basename(&target.exe) == "claude" {
            return Err("Die Sitzung selbst wird hier nicht beendet".into());
        }
        kill(group_to_kill(&procs, target, &session_id, root), pid)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(unix)]
fn kill(group: Option<u32>, pid: u32) -> Result<(), String> {
    let target = match group {
        Some(g) => format!("-{g}"),
        None => pid.to_string(),
    };
    let out = std::process::Command::new("kill")
        .args(["-TERM", "--", &target])
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(not(unix))]
fn kill(_group: Option<u32>, _pid: u32) -> Result<(), String> {
    Err("Auf diesem System noch nicht unterstützt".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, exe: &str, args: &str, session: Option<&str>) -> Proc {
        Proc {
            pid,
            ppid,
            pgid: pid,
            exe: exe.into(),
            args: args.into(),
            session: session.map(str::to_string),
            env_known: session.is_some(),
        }
    }

    #[test]
    fn ps_zeilen_mit_leerzeichen_im_pfad() {
        let v = parse_ids("  5051     1  5051 /Applications/Google Chrome.app/Contents/MacOS/Google Chrome\n");
        assert_eq!(v, vec![(5051, 1, 5051, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".to_string())]);
    }

    #[test]
    fn sitzung_nur_aus_der_umgebung() {
        let args = "grep AI_COCKPIT_SESSION=abc";
        assert_eq!(session_from_env(&format!("{args} HOME=/x"), args), (None, true));
        let args = "node vite";
        assert_eq!(
            session_from_env(&format!("{args} TERM=x AI_COCKPIT_SESSION=abc PATH=/bin"), args),
            (Some("abc".into()), true)
        );
        // Umgebung nicht lesbar (z. B. zsh)
        assert_eq!(session_from_env("zsh -c x", "zsh -c x"), (None, false));
    }

    #[test]
    fn lsof_ports() {
        let m = parse_lsof("p86157\nf232\nn127.0.0.1:7217\nf233\nn[::1]:7217\np86070\nf576\nn*:5586\n");
        assert_eq!(m[&86157], vec![7217, 7217]);
        assert_eq!(m[&86070], vec![5586]);
    }

    #[test]
    fn auswahl_server_und_browser() {
        let chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
        let helper = "/Applications/Google Chrome.app/Contents/Frameworks/Helpers/Google Chrome Helper (Renderer)";
        let procs = vec![
            p(10, 1, "claude", "claude --settings x", Some("s1")),
            p(11, 10, "node", "node /opt/homebrew/bin/some-mcp-server", Some("s1")),
            p(20, 1, "/bin/zsh", "zsh -c npm run dev", None),
            p(21, 20, "npm", "npm run dev", Some("s1")),
            p(22, 21, "node", "node /repo/node_modules/.bin/vite --port 5173", Some("s1")),
            p(30, 11, chrome, "Google Chrome --remote-debugging-port=9222", Some("s1")),
            p(31, 30, helper, "Helper --type=renderer", Some("s1")),
            p(40, 1, "node", "node server.js", Some("andere")),
        ];
        let ports: HashMap<u32, Vec<u16>> = [(22, vec![5173, 5173]), (30, vec![9222]), (31, vec![1234]), (40, vec![3000])]
            .into_iter()
            .collect();
        let v = select(&procs, "s1", Some(10), &ports);
        assert_eq!(v.len(), 2);
        assert_eq!((v[0].pid, v[0].kind.as_str(), v[0].name.as_str(), v[0].ports.clone()), (22, "server", "node vite", vec![5173]));
        assert_eq!((v[1].pid, v[1].kind.as_str(), v[1].name.as_str()), (30, "browser", "Google Chrome"));
    }

    #[test]
    fn gruppe_nur_wenn_sicher() {
        let mut shell = p(20, 1, "/bin/zsh", "zsh -c dotnet run", None);
        shell.pgid = 20;
        let mut run = p(21, 20, "dotnet", "dotnet run", Some("s1"));
        run.pgid = 20;
        let mut api = p(22, 21, "Api", "Api", Some("s1"));
        api.pgid = 20;
        let procs = vec![shell.clone(), run, api.clone()];
        assert_eq!(group_to_kill(&procs, &api, "s1", Some(10)), Some(20));
        // Fremder Prozess in derselben Gruppe: nur den einen beenden
        let mut fremd = p(23, 20, "node", "node x", Some("andere"));
        fremd.pgid = 20;
        let procs = vec![shell, api.clone(), fremd];
        assert_eq!(group_to_kill(&procs, &api, "s1", Some(10)), None);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod live {
    /// Manuell: `PROBE_SESSION=<id> cargo test live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_scan() {
        let id = std::env::var("PROBE_SESSION").unwrap_or_default();
        let procs = super::scan();
        let pids: Vec<u32> = procs.iter().filter(|p| p.session.as_deref() == Some(id.as_str())).map(|p| p.pid).collect();
        let ports = super::listening_ports(&pids);
        println!("{:#?}", super::select(&procs, &id, None, &ports));
    }
}
