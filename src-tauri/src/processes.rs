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
//! macOS: `ps` (mit `-E` für die Umgebung) und `lsof` für die Ports.
//! Windows: `sysinfo` (liest auch die Umgebung fremder Prozesse desselben Benutzers) und `netstat -ano` für die
//! Ports; Beenden per `taskkill /T` (ganzer Prozessbaum, dort gibt es keine Prozessgruppen).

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

/// Programmname ohne Pfad und ohne `.exe` (Windows: „node.exe“ → „node“).
fn stem(path: &str) -> &str {
    let b = basename(path);
    match b.len().checked_sub(4) {
        Some(i) if b.is_char_boundary(i) && b[i..].eq_ignore_ascii_case(".exe") => &b[..i],
        _ => b,
    }
}

fn is_browser(p: &Proc) -> bool {
    BROWSERS.contains(&stem(&p.exe))
}

fn is_claude(p: &Proc) -> bool {
    // Auch Claude Code aus npm, das als `node …/@anthropic-ai/claude-code/cli.js` läuft (Windows startet es so direkt)
    stem(&p.exe) == "claude"
        || (stem(&p.exe).eq_ignore_ascii_case("node") && p.args.replace('\\', "/").contains("@anthropic-ai/claude-code/"))
}

/// Anzeigename: Programm, bei Interpretern plus Skript („node vite“, „dotnet blazor-devserver.dll“).
fn label(p: &Proc) -> String {
    let base = stem(&p.exe).to_string();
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
        p.session.as_deref() == Some(session) && Some(p.pid) != root_pid && !is_claude(p)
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

/// Windows: Prozessliste mit Umgebung über `sysinfo`. Prozesse anderer Benutzer bzw. mit höheren Rechten
/// liefern keine Umgebung – sie gehören ohnehin nicht zu einer Sitzung.
#[cfg(windows)]
fn scan() -> Vec<Proc> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_exe(UpdateKind::Always)
            .with_cmd(UpdateKind::Always)
            .with_environ(UpdateKind::Always),
    );
    sys.processes()
        .values()
        .map(|p| {
            let pid = p.pid().as_u32();
            let exe = p
                .exe()
                .map(|e| e.to_string_lossy().into_owned())
                .unwrap_or_else(|| p.name().to_string_lossy().into_owned());
            let args = p.cmd().iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ");
            let env = p.environ();
            let session = env
                .iter()
                .find_map(|kv| kv.to_str()?.strip_prefix("AI_COCKPIT_SESSION=").map(str::to_string))
                .filter(|v| !v.is_empty());
            Proc {
                pid,
                ppid: p.parent().map(|x| x.as_u32()).unwrap_or(0),
                // Keine Prozessgruppen unter Windows; beendet wird der Baum (siehe `tree_root`).
                pgid: 0,
                exe,
                args,
                session,
                env_known: !env.is_empty(),
            }
        })
        .collect()
}

#[cfg(not(any(target_os = "macos", windows)))]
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

/// Windows: `netstat -ano` (IPv4 und IPv6). Lauschende Sockets erkennt man an der Gegenadresse mit Port 0 –
/// unabhängig von der Sprache des Systems (die Spalte „Status“ heißt je nach Sprache LISTENING, ABHÖREN …).
#[cfg(windows)]
fn listening_ports(pids: &[u32]) -> HashMap<u32, Vec<u16>> {
    if pids.is_empty() {
        return HashMap::new();
    }
    let mut cmd = std::process::Command::new("netstat");
    cmd.args(["-ano", "-p", "TCP"]);
    crate::platform::no_console_window(&mut cmd);
    let v4 = cmd.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let mut cmd = std::process::Command::new("netstat");
    cmd.args(["-ano", "-p", "TCPv6"]);
    crate::platform::no_console_window(&mut cmd);
    let v6 = cmd.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let wanted: HashSet<u32> = pids.iter().copied().collect();
    let mut out = parse_netstat(&(v4 + &v6));
    out.retain(|pid, _| wanted.contains(pid));
    out
}

#[cfg(not(any(target_os = "macos", windows)))]
fn listening_ports(_pids: &[u32]) -> HashMap<u32, Vec<u16>> {
    HashMap::new()
}

/// `netstat -ano`-Zeilen „TCP  <lokal>:<port>  <gegen>:0  <status>  <pid>“ → lauschende Ports je PID.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_netstat(text: &str) -> HashMap<u32, Vec<u16>> {
    let mut out: HashMap<u32, Vec<u16>> = HashMap::new();
    for l in text.lines() {
        let f: Vec<&str> = l.split_whitespace().collect();
        if f.len() < 5 || !f[0].eq_ignore_ascii_case("TCP") {
            continue;
        }
        let (Some(port), Some(remote_port), Ok(pid)) = (
            f[1].rsplit(':').next().and_then(|p| p.parse::<u16>().ok()),
            f[2].rsplit(':').next(),
            f[f.len() - 1].parse::<u32>(),
        ) else {
            continue;
        };
        if remote_port == "0" && pid != 0 {
            out.entry(pid).or_default().push(port);
        }
    }
    out
}

/// Windows: oberster Vorfahre des Prozesses, der noch zur Sitzung gehört (nicht die Sitzung selbst, nicht Claude,
/// nicht das Cockpit). `taskkill /T` darauf beendet z. B. `npm run dev` samt node und Shell.
#[cfg_attr(not(windows), allow(dead_code))]
fn tree_root(procs: &[Proc], target: &Proc, session: &str, root_pid: Option<u32>) -> u32 {
    let by_pid: HashMap<u32, &Proc> = procs.iter().map(|p| (p.pid, p)).collect();
    let own = std::process::id();
    let mut top = target;
    for _ in 0..64 {
        match by_pid.get(&top.ppid) {
            Some(parent)
                if parent.pid != top.pid
                    && parent.pid > 4
                    && Some(parent.pid) != root_pid
                    && parent.pid != own
                    && !is_claude(parent)
                    && parent.session.as_deref() == Some(session) =>
            {
                top = parent
            }
            _ => break,
        }
    }
    top.pid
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
#[cfg_attr(windows, allow(dead_code))]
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
            && !is_claude(p)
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
        if Some(pid) == root || is_claude(target) {
            return Err("Die Sitzung selbst wird hier nicht beendet".into());
        }
        #[cfg(windows)]
        {
            kill_tree(tree_root(&procs, target, &session_id, root))
        }
        #[cfg(not(windows))]
        {
            kill(group_to_kill(&procs, target, &session_id, root), pid)
        }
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

#[cfg(not(any(unix, windows)))]
fn kill(_group: Option<u32>, _pid: u32) -> Result<(), String> {
    Err("Auf diesem System noch nicht unterstützt".into())
}

/// Windows: Prozess samt allen Kindprozessen beenden.
#[cfg(windows)]
fn kill_tree(pid: u32) -> Result<(), String> {
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
    crate::platform::no_console_window(&mut cmd);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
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
    fn claude_aus_npm_erkannt() {
        assert!(is_claude(&p(1, 0, "C:\\Program Files\\nodejs\\node.exe", "node \"C:\\Program Files\\nodejs\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" --settings x", None)));
        assert!(!is_claude(&p(2, 0, "node", "node ./node_modules/.bin/vite", None)));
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
    fn windows_namen_und_netstat() {
        assert_eq!(stem("C:\\Program Files\\nodejs\\node.exe"), "node");
        assert_eq!(stem("C:\\x\\CLAUDE.EXE"), "CLAUDE");
        assert_eq!(stem("/usr/bin/node"), "node");
        let chrome = p(5, 1, "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", "chrome.exe", Some("s1"));
        assert!(is_browser(&chrome));
        let vite = p(6, 1, "C:\\Program Files\\nodejs\\node.exe", "node.exe C:\\repo\\node_modules\\vite\\bin\\vite.js", Some("s1"));
        assert_eq!(label(&vite), "node vite");
        let text = "\r\nAktive Verbindungen\r\n\r\n  Proto  Lokale Adresse         Remoteadresse          Status           PID\r\n  \
            TCP    0.0.0.0:5173           0.0.0.0:0              ABHÖREN          4242\r\n  \
            TCP    127.0.0.1:5173         127.0.0.1:50000        HERGESTELLT      4242\r\n  \
            TCP    [::1]:7217             [::]:0                 LISTENING        77\r\n";
        let m = parse_netstat(text);
        assert_eq!(m[&4242], vec![5173]);
        assert_eq!(m[&77], vec![7217]);
    }

    #[test]
    fn windows_baum_bis_zur_sitzungsgrenze() {
        let procs = vec![
            p(10, 1, "C:\\x\\claude.exe", "claude", Some("s1")),
            p(20, 10, "C:\\Windows\\System32\\cmd.exe", "cmd /c npm run dev", Some("s1")),
            p(21, 20, "C:\\nodejs\\node.exe", "node npm-cli.js run dev", Some("s1")),
            p(22, 21, "C:\\nodejs\\node.exe", "node vite.js", Some("s1")),
        ];
        assert_eq!(tree_root(&procs, &procs[3], "s1", Some(10)), 20, "bis unter Claude");
        // Fremder Elternprozess: nur der eigene Teilbaum
        let mut fremd = procs.clone();
        fremd[1].session = Some("andere".into());
        assert_eq!(tree_root(&fremd, &fremd[3], "s1", Some(10)), 21);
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
