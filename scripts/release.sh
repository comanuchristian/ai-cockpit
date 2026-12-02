#!/bin/bash
# Baut AI-Cockpit für Apple Silicon und Intel (Universal-App), packt sie als ZIP und
# schreibt latest.txt für das Installationsskript (website/ai-cockpit/install.sh).
#
#   scripts/release.sh            # nur bauen → release/download/
#   scripts/release.sh --upload   # zusätzlich auf den Webserver laden (comanu.de/ai-cockpit/download/)
#
# Die Version kommt aus src-tauri/tauri.conf.json – vor einem Release dort (und in
# package.json, src-tauri/Cargo.toml) hochzählen.
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
OUT="$ROOT/release/download"
# Ziel auf dem Server: wird im Container comanu-website unter /ai-cockpit/download/ ausgeliefert
# (siehe website/README.md, Abschnitt „Server“).
REMOTE="${AI_COCKPIT_REMOTE:-comanu:/root/docker/comanu-website/downloads/ai-cockpit/}"

[ -f "$HOME/.cargo/env" ] && source "$HOME/.cargo/env"

VERSION="$(node -p "require('./src-tauri/tauri.conf.json').version")"
FILE="AI-Cockpit-$VERSION-macos-universal.zip"
echo "◆ AI-Cockpit $VERSION"

rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
npm ci --no-audit --no-fund
npm run tauri -- build --bundles app --target universal-apple-darwin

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

cat > "$OUT/latest.txt" <<EOF
VERSION=$VERSION
FILE=$FILE
SHA256=$SHA
DATE=$(date +%Y-%m-%d)
EOF
echo "✓ $OUT/$FILE"
echo "✓ $OUT/latest.txt (SHA256 $SHA)"

if [ "${1:-}" = "--upload" ]; then
  echo "◆ Lade hoch nach $REMOTE …"
  # Erst die ZIP, dann latest.txt: So zeigt latest.txt nie auf eine Datei, die noch fehlt.
  scp "$OUT/$FILE" "$REMOTE"
  scp "$OUT/latest.txt" "$REMOTE"
  echo "✓ Online: https://comanu.de/ai-cockpit/download/latest.txt"
fi
