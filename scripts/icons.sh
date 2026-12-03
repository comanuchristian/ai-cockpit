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

# Ausgabe nur bei einem Fehler zeigen (sonst listet tauri jede einzelne Datei auf).
gen() {
  npx tauri icon "$1" -o "$2" >"$tmp/log" 2>&1 || { cat "$tmp/log"; echo "Fehler beim Erzeugen aus $1" >&2; exit 1; }
}
gen "$icons/app-icon-windows.svg" "$tmp/win"
gen "$icons/app-icon.svg" "$tmp/mac"
# Erzeugt werden auch android/, ios/ und 64x64.png; die braucht die App nicht, sie bleiben im Temp-Ordner.

cp "$tmp/win"/32x32.png "$tmp/win"/128x128*.png "$tmp/win"/Square*Logo.png "$tmp/win"/StoreLogo.png "$tmp/win/icon.ico" "$icons/"
cp "$tmp/mac/icon.icns" "$tmp/mac/icon.png" "$icons/"
echo "Symbole in $icons/ erneuert."
