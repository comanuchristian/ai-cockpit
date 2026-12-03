#!/bin/sh
# Erzeugt alle Größen des App-Symbols in src-tauri/icons/ aus den beiden SVG-Quellen:
#   app-icon.svg          macOS (Kachel im macOS-Raster mit Rand und Schatten) → icon.icns, icon.png
#   app-icon-windows.svg  Windows/Linux (Kachel füllt die Fläche)              → icon.ico, *.png, Square*Logo.png
# Beide zeigen dasselbe Motiv; Änderungen am Motiv immer in beiden Dateien machen.
set -e
cd "$(dirname "$0")/.."
icons=src-tauri/icons
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

npx tauri icon "$icons/app-icon-windows.svg" -o "$tmp/win" >/dev/null 2>&1
npx tauri icon "$icons/app-icon.svg" -o "$tmp/mac" >/dev/null 2>&1

cp "$tmp/win"/32x32.png "$tmp/win"/128x128*.png "$tmp/win"/Square*Logo.png "$tmp/win"/StoreLogo.png "$tmp/win/icon.ico" "$icons/"
cp "$tmp/mac/icon.icns" "$tmp/mac/icon.png" "$icons/"
echo "Symbole in $icons/ erneuert."
