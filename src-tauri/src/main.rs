// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Windows: Claude-Code-Hooks rufen die App mit `--hook` auf (siehe platform.rs).
    if ai_cockpit_lib::platform::run_hook_if_requested() {
        return;
    }
    ai_cockpit_lib::run()
}
