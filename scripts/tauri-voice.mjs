#!/usr/bin/env node
// Startet `tauri <Befehl> …` und schaltet die Spracheingabe (Cargo-Feature `voice`, whisper.cpp) ein,
// sobald cmake vorhanden ist. Ohne cmake entsteht die App ohne Spracheingabe, statt dass der Build scheitert.
// Aufruf über package.json (app:dev, app:build, app:build:windows).
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { delimiter, join } from "node:path";
import { fileURLToPath } from "node:url";

// Aus der Mac-Oberfläche gestartet (Update-Knopf) fehlt Homebrew manchmal im PATH
for (const dir of ["/opt/homebrew/bin", "/usr/local/bin"]) {
  if (existsSync(dir) && !(process.env.PATH ?? "").split(delimiter).includes(dir)) {
    process.env.PATH = `${process.env.PATH}${delimiter}${dir}`;
  }
}

// macOS: CMake merkt sich MACOSX_DEPLOYMENT_TARGET beim ersten Einrichten im CMakeCache. Stammt der Cache von
// whisper.cpp noch aus der Zeit vor `minimumSystemVersion` 10.15 (Standard 10.13), scheitert der Bau dauerhaft an
// std::filesystem. Solche Build-Ordner löschen, damit Cargo sie neu einrichtet.
if (process.platform === "darwin") {
  const target = fileURLToPath(new URL("../src-tauri/target/", import.meta.url));
  const stale = (dir, depth) => {
    if (depth > 5 || !existsSync(dir)) return;
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      if (!e.isDirectory()) continue;
      const p = join(dir, e.name);
      const cache = join(p, "out", "build", "CMakeCache.txt");
      if (dir.includes("whisper-rs-sys") || e.name.startsWith("whisper-rs-sys")) {
        if (existsSync(cache) && /^CMAKE_OSX_DEPLOYMENT_TARGET:STRING=10\.(1[0-4]|[0-9])$/m.test(readFileSync(cache, "utf8"))) {
          console.warn(`Veralteten whisper.cpp-Build entfernt (macOS-Mindestversion < 10.15): ${p}`);
          rmSync(p, { recursive: true, force: true });
          continue;
        }
      }
      if (e.name !== "out" && e.name !== "deps" && e.name !== "bundle") stale(p, depth + 1);
    }
  };
  try { stale(target, 0); } catch (err) { console.warn(`Prüfung des whisper.cpp-Builds übersprungen: ${err}`); }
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
