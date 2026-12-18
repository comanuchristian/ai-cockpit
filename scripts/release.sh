#!/bin/bash
# Baut AI-Cockpit für Apple Silicon und Intel (Universal-App), packt sie als ZIP und
# schreibt latest.txt für das Installationsskript (website/ai-cockpit/install.sh).
#
#   scripts/release.sh            # nur bauen → release/download/
#   scripts/release.sh --upload   # zusätzlich auf den Webserver laden (comanu.de/ai-cockpit/download/)
#   scripts/release.sh --upload --windows <Setup.exe>   # Windows-Installer von Hand mitgeben
#
# Windows-Installer: Der Mac kann ihn nicht bauen. Ohne --windows holt das Skript ihn aus dem
# GitHub-Release v<Version> (gebaut von .github/workflows/release.yml, Datei
# AI-Cockpit-Windows-Setup.exe). Fehlt er dort, zeigt die Website weiter den Hinweis
# „wird bereitgestellt“ statt des Download-Buttons.
#
# Die Version kommt aus src-tauri/tauri.conf.json – vor einem Release dort (und in
# package.json, src-tauri/Cargo.toml) hochzählen.
set -euo pipefail

UPLOAD=0
WIN_EXE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --upload) UPLOAD=1 ;;
    --windows) WIN_EXE="${2:?--windows braucht den Pfad zur Setup.exe}"; shift ;;
    *) echo "✗ Unbekannte Option: $1"; exit 1 ;;
  esac
  shift
done
# Wenn --windows einen relativen Pfad bekommt: vor dem cd unten absolut machen.
[ -n "$WIN_EXE" ] && WIN_EXE="$(cd "$(dirname "$WIN_EXE")" && pwd)/$(basename "$WIN_EXE")"
GITHUB_REPO="${AI_COCKPIT_GITHUB_REPO:-comanuchristian/ai-cockpit}"

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
OUT="$ROOT/release/download"
# Ziel auf dem Webserver (scp-Ziel, z. B. host:/pfad/): aus AI_COCKPIT_REMOTE oder der nicht eingecheckten
# Datei .release.local im Repo (Zeile AI_COCKPIT_REMOTE=…). Betriebsdetails: privates Repo ai-cockpit-relay.
[ -z "${AI_COCKPIT_REMOTE:-}" ] && [ -f "$ROOT/.release.local" ] && source "$ROOT/.release.local"
REMOTE="${AI_COCKPIT_REMOTE:-}"

[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
FILE="AI-Cockpit-$VERSION-macos-universal.zip"
echo "◆ AI-Cockpit $VERSION"

rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
npm ci --no-audit --no-fund
command -v cmake >/dev/null || { echo "✗ cmake fehlt (Spracheingabe): brew install cmake"; exit 1; }
npm run tauri -- build --bundles app --target universal-apple-darwin --features voice

APP="$ROOT/src-tauri/target/universal-apple-darwin/release/bundle/macos/AI-Cockpit.app"
[ -d "$APP" ] || { echo "✗ $APP fehlt"; exit 1; }

# Ganzes Paket ad-hoc signieren (ohne Apple-Konto). Sonst ist nur die Programmdatei signiert,
# und macOS meldet bei einer im Browser geladenen ZIP „beschädigt“ statt „nicht verifiziert“
# (das sich per Rechtsklick → Öffnen umgehen lässt). Ersetzt später die echte Signatur + Notarisierung.
codesign --force --deep --sign - "$APP"
codesign --verify --deep --strict "$APP"

mkdir -p "$OUT"
rm -f "$OUT/$FILE"
# ditto erhält Signatur, Rechte und erweiterte Attribute (zip -r würde das Paket beschädigen).
ditto -c -k --keepParent "$APP" "$OUT/$FILE"
SHA="$(shasum -a 256 "$OUT/$FILE" | cut -d' ' -f1)"

echo "✓ $OUT/$FILE"

# Windows-Installer: von Hand (--windows) oder aus dem GitHub-Release derselben Version.
WIN_FILE="AI-Cockpit-$VERSION-windows-setup.exe"
rm -f "$OUT/$WIN_FILE"
if [ -n "$WIN_EXE" ]; then
  [ -f "$WIN_EXE" ] || { echo "✗ $WIN_EXE fehlt"; exit 1; }
  cp "$WIN_EXE" "$OUT/$WIN_FILE"
elif command -v gh >/dev/null && gh release view "v$VERSION" -R "$GITHUB_REPO" >/dev/null 2>&1; then
  gh release download "v$VERSION" -R "$GITHUB_REPO" -p AI-Cockpit-Windows-Setup.exe \
    -O "$OUT/$WIN_FILE" --clobber || rm -f "$OUT/$WIN_FILE"
fi

{
  echo "VERSION=$VERSION"
  echo "FILE=$FILE"
  echo "SHA256=$SHA"
  if [ -f "$OUT/$WIN_FILE" ]; then
    echo "WIN_VERSION=$VERSION"
    echo "WIN_FILE=$WIN_FILE"
    echo "WIN_SHA256=$(shasum -a 256 "$OUT/$WIN_FILE" | cut -d' ' -f1)"
  fi
  echo "DATE=$(date +%Y-%m-%d)"
} > "$OUT/latest.txt"

if [ -f "$OUT/$WIN_FILE" ]; then
  echo "✓ $OUT/$WIN_FILE"
else
  echo "⚠ Kein Windows-Installer für v$VERSION (GitHub-Release fehlt oder ohne .exe)."
  echo "  Die Website zeigt dann „wird bereitgestellt“. Nachreichen: Tag v$VERSION auf GitHub"
  echo "  pushen (Workflow baut die .exe), danach dieses Skript erneut mit --upload ausführen."
fi
echo "✓ $OUT/latest.txt (SHA256 $SHA)"

if [ "$UPLOAD" = 1 ]; then
  [ -n "$REMOTE" ] || { echo "Kein Upload-Ziel: AI_COCKPIT_REMOTE setzen oder .release.local anlegen." >&2; exit 1; }
  echo "◆ Lade hoch nach $REMOTE …"
  # Erst die Pakete, dann latest.txt: So zeigt latest.txt nie auf eine Datei, die noch fehlt.
  scp "$OUT/$FILE" "$REMOTE"
  if [ -f "$OUT/$WIN_FILE" ]; then scp "$OUT/$WIN_FILE" "$REMOTE"; fi
  scp "$OUT/latest.txt" "$REMOTE"
  echo "✓ Online: https://comanu.de/ai-cockpit/download/latest.txt"
fi
