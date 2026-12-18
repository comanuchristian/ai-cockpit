#!/usr/bin/env node
// Startet `tauri <Befehl> …` und schaltet die Spracheingabe (Cargo-Feature `voice`, whisper.cpp) ein,
// sobald cmake vorhanden ist. Ohne cmake entsteht die App ohne Spracheingabe, statt dass der Build scheitert.
// Aufruf über package.json (app:dev, app:build, app:build:windows).
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { delimiter } from "node:path";

// Aus der Mac-Oberfläche gestartet (Update-Knopf) fehlt Homebrew manchmal im PATH
for (const dir of ["/opt/homebrew/bin", "/usr/local/bin"]) {
  if (existsSync(dir) && !(process.env.PATH ?? "").split(delimiter).includes(dir)) {
    process.env.PATH = `${process.env.PATH}${delimiter}${dir}`;
  }
}

const args = process.argv.slice(2);
const cmake = spawnSync("cmake", ["--version"], { stdio: "ignore", shell: process.platform === "win32" });
if (cmake.status === 0 && !args.includes("--features")) {
  args.splice(1, 0, "--features", "voice");
} else if (cmake.status !== 0) {
  console.warn("⚠ cmake fehlt: AI-Cockpit wird ohne Spracheingabe gebaut (macOS: brew install cmake).");
}
const r = spawnSync("npx", ["tauri", ...args], { stdio: "inherit", shell: process.platform === "win32" });
process.exit(r.status ?? 1);
