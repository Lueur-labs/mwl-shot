#!/usr/bin/env bash
# Démo réelle de l'APPLICATION mwl-shot (20 à 30 s), macOS uniquement :
# lance l'app (icône tray « mwl-shot » dans la barre de menu), ouvre un document
# TextEdit derrière, filme l'écran pendant qu'on ouvre le menu de l'app et qu'on
# choisit le type de capture (écran / fenêtre / sélection).
# Produit une vraie vidéo .mov du runner, pas une maquette.
#
# Prérequis : macOS (runner CI). La vidéo est rognée ensuite par le workflow
# sur le coin supérieur droit (barre de menu + menu tray) pour le GIF du README.
# Usage : ./scripts/demo_app_capture.sh [dossier-sortie]   (défaut : demo/)
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v screencapture >/dev/null 2>&1; then
  echo "macOS requis : screencapture introuvable." >&2
  exit 1
fi

OUT_DIR="${1:-demo}"
DUREE="${DEMO_DURATION_SECONDS:-25}"   # durée de la vidéo, bornée entre 20 et 30 s
if ! [[ "$DUREE" =~ ^[0-9]+$ ]] || [ "$DUREE" -lt 20 ] || [ "$DUREE" -gt 30 ]; then
  echo "DEMO_DURATION_SECONDS doit être un entier entre 20 et 30 (reçu : $DUREE)." >&2
  exit 1
fi
mkdir -p "$OUT_DIR"

echo "== build de l'application (release) =="
cargo build --release -p capture-app
APP_BIN="target/release/capture-app"

VIDEO="$OUT_DIR/demo-app-capture.mov"

echo "== lancement de mwl-shot (tray) =="
"$APP_BIN" &
APP_PID=$!
sleep 4   # le temps que l'icône apparaisse dans la barre de menu

echo "== ouverture d'un document TextEdit derrière (contenu visuel) =="
osascript <<'APPLESCRIPT'
tell application "TextEdit"
    activate
    if (count of documents) is 0 then make new document
    set text of document 1 to "Démo mwl-shot — capture d'écran depuis la barre de menu.

1. Cliquer sur l'icône mwl-shot dans la barre de menu.
2. Choisir : Capturer l'écran, Capturer la fenêtre au premier plan, ou Capturer une sélection.
3. L'image PNG est enregistrée dans ~/Pictures/Captures-MCP et copiée dans le presse-papiers."
end tell
APPLESCRIPT
sleep 2

echo "== enregistrement de l'écran pendant ${DUREE}s (${VIDEO}) =="
# -v : vidéo .mov ; -T : durée bornée ; -x : pas de bip sonore
screencapture -v -x -T "$DUREE" "$VIDEO" &
REC_PID=$!
sleep 2   # le temps que l'enregistrement démarre

echo "== ouverture du menu tray de mwl-shot via SystemUIServer =="
# Liste les items de la barre de menu pour le débogage, puis ouvre le menu
# de l'icône « mwl-shot » (tooltip du tray).
osascript <<'APPLESCRIPT'
tell application "System Events"
    tell process "SystemUIServer"
        set itemNames to name of every menu bar item of menu bar 1
        log "menu bar items: " & (itemNames as string)
        set targetIndex to 0
        repeat with i from 1 to count of itemNames
            if (item i of itemNames) contains "mwl" then set targetIndex to i
        end repeat
        if targetIndex is 0 then set targetIndex to count of itemNames
        click menu bar item targetIndex of menu bar 1
    end tell
end tell
APPLESCRIPT
sleep 5   # le menu déroulant reste ouvert et visible dans la vidéo

echo "== choix du type de capture : « Capturer une sélection » =="
osascript <<'APPLESCRIPT' || echo "clic sur le menu item impossible (fallback Échap)"
tell application "System Events"
    tell process "SystemUIServer"
        set mb to menu bar 1
        set targetIndex to 0
        repeat with i from 1 to count of menu bar items of mb
            if (name of menu bar item i of mb) contains "mwl" then set targetIndex to i
        end repeat
        if targetIndex is 0 then set targetIndex to count of menu bar items of mb
        click menu item "Capturer une sélection" of menu 1 of menu bar item targetIndex of mb
    end tell
end tell
APPLESCRIPT
sleep 6   # la sélection interactive (screencapture -i) ou le menu reste visible

echo "== fermeture (Échap) et quitter =="
osascript -e 'tell application "System Events" to key code 53'   # Échap
sleep 1
osascript <<'APPLESCRIPT' || true
tell application "System Events"
    if (name of every process) contains "mwl-shot" then
        tell process "mwl-shot" to click menu item "Quitter" of menu 1 of menu bar item 1 of menu bar 1
    end if
end tell
APPLESCRIPT
kill "$APP_PID" 2>/dev/null || true

echo "== attente de la fin de l'enregistrement =="
wait "$REC_PID" || true
ls -lh "$VIDEO"
