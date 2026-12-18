//! Unterschiede zwischen macOS/Linux und Windows an einer Stelle.
//!
//! - macOS/Linux: Programme laufen über die Login-Shell (`$SHELL -l -c …`), damit PATH
//!   wie im normalen Terminal gesetzt ist. Hooks sind ein kurzer Shell-Befehl.
//! - Windows: Es gibt keine Login-Shell; Programme erben PATH von Windows. `claude`
//!   wird im PATH gesucht (`claude.exe` vom Installer oder `claude.cmd` von npm),
//!   das Terminal ist PowerShell. Hooks ruft Claude Code mit der App selbst auf
//!   (`ai-cockpit.exe --hook`), weil Claude Hooks je nach Einrichtung in Git Bash
//!   oder cmd ausführt und ein Shell-Befehl nicht in beiden funktioniert.

use std::path::PathBuf;

/// Persönlicher Ordner (macOS/Linux `$HOME`, Windows `%USERPROFILE%`).
pub fn home_dir() -> Option<String> {
    std::env::var("HOME")
        .ok()
        .filter(|h| !h.is_empty())
        .or_else(|| std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty()))
}

/// Login-Shell des Nutzers (nur macOS/Linux).
#[cfg_attr(windows, allow(dead_code))]
pub fn login_shell() -> String {
    std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into())
}

/// Sucht ein Programm im PATH, auf Windows mit den Endungen aus PATHEXT.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn find_in_path(name: &str) -> Option<PathBuf> {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(|e| e.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in &exts {
            let p = dir.join(format!("{name}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Windows: vollständiger Pfad zu Claude Code. Sucht im PATH und an den üblichen
/// Installationsorten (nativer Installer, npm), falls die App mit knappem PATH läuft.
#[cfg(windows)]
pub fn claude_program() -> PathBuf {
    if let Some(p) = find_in_path("claude") {
        return p;
    }
    let mut candidates = vec![];
    if let Some(home) = home_dir() {
        candidates.push(PathBuf::from(&home).join(".local").join("bin").join("claude.exe"));
    }
    if let Ok(appdata) = std::env::var("APPDATA") {
        candidates.push(PathBuf::from(appdata).join("npm").join("claude.cmd"));
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("claude"))
}

/// Windows: Programm und Vorab-Argumente, um Claude Code **ohne cmd.exe** zu starten.
///
/// npm legt `claude.cmd` an. Startet man eine `.cmd`-Datei, reicht Windows sie an `cmd.exe /c` weiter, und das
/// zerlegt die Befehlszeile falsch, sobald der Pfad Leerzeichen hat (`C:\Program Files\…`) und weitere Argumente in
/// Anführungszeichen stehen: „Der Befehl "C:\Program" ist entweder falsch geschrieben …“. Außerdem wirken dort
/// Zeichen wie `&` oder `%` aus der Startnachricht als Befehle. Deshalb wird das Ziel der `.cmd`-Datei gelesen
/// (`node …\cli.js` bzw. eine `.exe`) und direkt gestartet. Klappt das nicht, bleibt es bei der `.cmd`-Datei.
#[cfg(windows)]
pub fn claude_launch() -> (PathBuf, Vec<String>) {
    let p = claude_program();
    let is_batch = p
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    if is_batch {
        if let Some(r) = std::fs::read_to_string(&p).ok().zip(p.parent()).and_then(|(text, dir)| {
            resolve_cmd_shim(&text, dir, || find_in_path("node"))
        }) {
            return r;
        }
    }
    (p, vec![])
}

/// Liest eine von npm erzeugte `.cmd`-Datei (cmd-shim): Zeile mit `%*`, darin Pfade mit `%dp0%` (= Ordner der
/// Datei). Ziel `.exe` → direkt; sonst Skript → `node` (neben der Datei oder im PATH) mit dem Skript als erstem
/// Argument. Nur vorhandene Dateien; sonst None.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn resolve_cmd_shim(
    text: &str,
    dir: &std::path::Path,
    node_in_path: impl FnOnce() -> Option<PathBuf>,
) -> Option<(PathBuf, Vec<String>)> {
    let resolve = |raw: &str| -> Option<PathBuf> {
        let rest = raw.split_once("%dp0%")?.1;
        let mut p = dir.to_path_buf();
        for part in rest.split(['\\', '/']).filter(|s| !s.is_empty()) {
            p.push(part);
        }
        Some(p)
    };
    let line = text.lines().rev().find(|l| l.contains("%*") && l.contains("%dp0%"))?;
    // Werte in Anführungszeichen: jedes zweite Stück nach dem Teilen an "
    let target = line
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|q| q.contains("%dp0%"))
        .filter_map(resolve)
        .find(|p| {
            p.is_file()
                && !p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.eq_ignore_ascii_case("node.exe"))
        })?;
    let ext = target.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "exe" {
        return Some((target, vec![]));
    }
    let local_node = dir.join("node.exe");
    let node = if local_node.is_file() { Some(local_node) } else { node_in_path() }?;
    Some((node, vec![target.to_string_lossy().into_owned()]))
}

/// Windows: Shell für Terminal-Sitzungen. PowerShell 7 (`pwsh`), wenn installiert,
/// sonst die eingebaute Windows PowerShell.
#[cfg(windows)]
pub fn windows_terminal_shell() -> PathBuf {
    find_in_path("pwsh").unwrap_or_else(|| PathBuf::from("powershell.exe"))
}

/// Windows: Hintergrundprogramme (git, claude -p) ohne aufblitzendes Konsolenfenster
/// starten. Auf anderen Systemen ohne Wirkung.
pub fn no_console_window(cmd: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = cmd;
}

/// Befehl, den Claude Code bei jedem Hook ausführt.
pub fn hook_command() -> String {
    if cfg!(windows) {
        // Die App selbst übernimmt das Anhängen (siehe `run_hook`). Schrägstriche statt
        // Backslashes, damit der Pfad in Git Bash und cmd gleichermaßen funktioniert.
        let exe = std::env::current_exe()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|_| "ai-cockpit".into());
        format!("\"{exe}\" --hook")
    } else {
        r#"if [ -n "$AI_COCKPIT_EVENTS" ]; then { cat; echo; } >> "$AI_COCKPIT_EVENTS"; else cat >/dev/null; fi"#.into()
    }
}

/// Wird die App mit `--hook` aufgerufen (Windows-Hooks), hängt sie das Ereignis von
/// stdin an die Datei aus `$AI_COCKPIT_EVENTS` an und beendet sich sofort, ohne
/// ein Fenster zu öffnen. Gibt `true` zurück, wenn es ein Hook-Aufruf war.
pub fn run_hook_if_requested() -> bool {
    if !std::env::args().skip(1).any(|a| a == "--hook") {
        return false;
    }
    use std::io::{Read, Write};
    let mut input = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut input);
    if let Some(file) = std::env::var_os("AI_COCKPIT_EVENTS").filter(|f| !f.is_empty()) {
        input.push(b'\n');
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
            // Ein einziger write-Aufruf, damit sich parallele Hooks nicht vermischen.
            let _ = f.write_all(&input);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_befehl() {
        let cmd = hook_command();
        if cfg!(windows) {
            assert!(cmd.ends_with("--hook") && !cmd.contains('\\'));
        } else {
            assert!(cmd.contains("$AI_COCKPIT_EVENTS"));
        }
    }

    #[test]
    fn programm_im_pfad() {
        let name = if cfg!(windows) { "cmd" } else { "sh" };
        assert!(find_in_path(name).is_some());
        assert!(find_in_path("gibt-es-sicher-nicht-xyz").is_none());
    }

    #[test]
    fn npm_cmd_aufloesen() {
        let dir = std::env::temp_dir().join(format!("aic-shim-{}", std::process::id()));
        let cli = dir.join("node_modules").join("@anthropic-ai").join("claude-code").join("cli.js");
        std::fs::create_dir_all(cli.parent().unwrap()).unwrap();
        std::fs::write(&cli, "").unwrap();
        // So erzeugt npm (cmd-shim) die Datei
        let shim = "@ECHO off\r\nGOTO start\r\n:find_dp0\r\nSET dp0=%~dp0\r\nEXIT /b\r\n:start\r\nSETLOCAL\r\nCALL :find_dp0\r\n\r\n\
IF EXIST \"%dp0%\\node.exe\" (\r\n  SET \"_prog=%dp0%\\node.exe\"\r\n) ELSE (\r\n  SET \"_prog=node\"\r\n)\r\n\r\n\
endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & \"%_prog%\"  \"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\cli.js\" %*\r\n";
        let fake_node = PathBuf::from("/x/node.exe");
        let (prog, pre) = resolve_cmd_shim(shim, &dir, || Some(fake_node.clone())).unwrap();
        assert_eq!(prog, fake_node);
        assert_eq!(pre, vec![cli.to_string_lossy().into_owned()]);
        // node.exe neben der Datei hat Vorrang
        std::fs::write(dir.join("node.exe"), "").unwrap();
        let (prog, _) = resolve_cmd_shim(shim, &dir, || None).unwrap();
        assert_eq!(prog, dir.join("node.exe"));
        // Ziel ist eine .exe: direkt starten
        let exe = dir.join("node_modules").join("@anthropic-ai").join("claude-code").join("bin").join("claude.exe");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "").unwrap();
        let shim_exe = "\"%dp0%\\node_modules\\@anthropic-ai\\claude-code\\bin\\claude.exe\"   %*";
        assert_eq!(resolve_cmd_shim(shim_exe, &dir, || None), Some((exe, vec![])));
        // Unbekannter Aufbau oder fehlendes Ziel: None (dann bleibt es bei der .cmd-Datei)
        assert_eq!(resolve_cmd_shim("@echo hallo", &dir, || None), None);
        assert_eq!(resolve_cmd_shim("\"%dp0%\\fehlt.js\" %*", &dir, || None), None);
        std::fs::remove_dir_all(&dir).ok();
    }
}
