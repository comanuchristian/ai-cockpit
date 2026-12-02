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
}
