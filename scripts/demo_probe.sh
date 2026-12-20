#!/usr/bin/env bash
# Probe temporaire : quelles interactions GUI fonctionnent sur le runner macOS ?
set -uo pipefail
cd "$(dirname "$0")/.."

echo "== probe 1 : System Events liste les processus =="
osascript -e 'with timeout of 10 seconds
    tell application "System Events" to get name of every process
end timeout' 2>&1 | head -c 600
echo

echo "== probe 2 : SystemUIServer menu bar items =="
osascript -e 'with timeout of 10 seconds
    tell application "System Events" to tell process "SystemUIServer" to get name of every menu bar item of menu bar 1
end timeout' 2>&1 | head -c 600
echo

echo "== probe 3 : déplacer la souris (mouse location) =="
osascript -e 'with timeout of 10 seconds
    tell application "System Events" to set mouse location to {500, 500}
    tell application "System Events" to get mouse location
end timeout' 2>&1 | head -c 300
echo

echo "== probe 4 : key code (raccourci) =="
osascript -e 'with timeout of 10 seconds
    tell application "System Events" to key code 4 using {command down, shift down}
end timeout' 2>&1 | head -c 300
echo " (key code envoyé)"

echo "== probe 5 : capture statique screencapture -x =="
screencapture -x /tmp/probe.png 2>&1 | head -c 300
ls -lh /tmp/probe.png 2>/dev/null || echo "probe.png absent"

echo "== probe 6 : résolution écran =="
system_profiler SPDisplaysDataType -json 2>/dev/null | python3 -c "import json,sys; d=json.load(sys.stdin); print([ (r.get('_name'), r.get('resolution')) for r in d['SPDisplaysDataType'][0]['_items'] ])" 2>/dev/null || echo "system_profiler KO"

echo "== probe 7 : processus mwl-shot présents ? =="
pgrep -laf "capture-app|mwl" || echo "aucun process mwl-shot"
