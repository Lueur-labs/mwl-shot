#!/usr/bin/env bash
# Démo réelle de l'APPLICATION mwl-shot, macOS uniquement (runner CI) :
# lance l'app (icône tray « mwl-shot »), ouvre un document derrière, puis
# capture chaque étape en PNG SUR LE RUNNER :
#   1. bureau + icône tray mwl-shot dans la barre de menu
#   2. menu tray ouvert : « Capturer l'écran / la fenêtre au premier plan / une sélection »
#   3. voile de la sélection interactive (screencapture -i)
#   4. zone tracée à la souris
#   5. la vraie capture PNG produite, ouverte dans Aperçu
# + une vidéo .mov de l'écran pendant toute la démo.
# Le workflow assemble le GIF du README à partir de ces images.
# Usage : ./scripts/demo_app_capture.sh [dossier-sortie]   (défaut : demo/)
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v screencapture >/dev/null 2>&1; then
  echo "macOS requis : screencapture introuvable." >&2
  exit 1
fi

OUT_DIR="${1:-demo}"
DUREE="${DEMO_DURATION_SECONDS:-25}"
if ! [[ "$DUREE" =~ ^[0-9]+$ ]] || [ "$DUREE" -lt 20 ] || [ "$DUREE" -gt 30 ]; then
  echo "DEMO_DURATION_SECONDS doit être un entier entre 20 et 30 (reçu : $DUREE)." >&2
  exit 1
fi
mkdir -p "$OUT_DIR"

CLICLICK="$(brew --prefix)/bin/cliclick"
CAPTURE_DIR="${CAPTURE_OUTPUT_DIR:-$HOME/Pictures/Captures-MCP}"

echo "== build de l'application (release) =="
cargo build --release -p capture-app
APP_BIN="target/release/capture-app"
# signature ad-hoc pour que TCC puisse accorder l'enregistrement d'écran au binaire
codesign --force --sign - "$APP_BIN" 2>/dev/null || true

VIDEO="$OUT_DIR/demo-app-capture.mov"

# Contenu visuel derrière l'app : un document texte ouvert dans TextEdit
# (`open`, pas d'Apple Event, pour éviter la boîte de permission Automation).
DOC="$OUT_DIR/demo.txt"
cat > "$DOC" <<'EOF'
Démo mwl-shot — capture d'écran depuis la barre de menu.

1. Cliquer sur l'icône mwl-shot dans la barre de menu.
2. Choisir : Capturer l'écran, Capturer la fenêtre au premier plan, ou Capturer une sélection.
3. L'image PNG est enregistrée dans ~/Pictures/Captures-MCP et copiée dans le presse-papiers.
EOF
open -a TextEdit "$DOC" 2>/dev/null || echo "TextEdit indisponible, on filme le bureau"
sleep 2

# Résolution de l'écran pour viser l'icône tray (coin supérieur droit)
screencapture -x /tmp/full.png
W=$(sips -g pixelWidth /tmp/full.png | awk '/pixelWidth/{print $2}')
H=$(sips -g pixelHeight /tmp/full.png | awk '/pixelHeight/{print $2}')
BARRE_H=30
TRAY_X=$((W - 180))
TRAY_Y=$((BARRE_H / 2))
echo "écran ${W}x${H}, icône tray visée en ($TRAY_X,$TRAY_Y)"

echo "== lancement de mwl-shot (tray) =="
"$APP_BIN" &
APP_PID=$!
sleep 4   # le temps que l'icône apparaisse dans la barre de menu

echo "== étape 1 : bureau + icône tray =="
screencapture -x "$OUT_DIR/etape1-bureau.png"

echo "== enregistrement vidéo de l'écran pendant ${DUREE}s =="
screencapture -v -x -T "$DUREE" "$VIDEO" &
REC_PID=$!
sleep 2

echo "== étape 2 : menu tray ouvert (clic sur l'icône mwl-shot) =="
"$CLICLICK" "c:$TRAY_X,$TRAY_Y" || echo "clic tray KO"
sleep 3   # le menu déroulant reste ouvert
screencapture -x "$OUT_DIR/etape2-menu.png"

echo "== étape 3 : choix « Capturer une sélection » (3e item) -> voile screencapture -i =="
"$CLICLICK" "c:$TRAY_X,$((TRAY_Y + BARRE_H + 3 * 22))" || echo "clic menu item KO"
sleep 3
screencapture -x "$OUT_DIR/etape3-voile.png"

echo "== étape 4 : trace une zone à la souris =="
"$CLICLICK" "dd:300,300" || true
sleep 0.5
"$CLICLICK" "m:720,520" || true
sleep 1
"$CLICLICK" "du:720,520" || true
sleep 1
screencapture -x "$OUT_DIR/etape4-zone.png"

echo "== validation de la sélection (Entrée) =="
osascript -e 'with timeout of 10 seconds
    tell application "System Events" to key code 36
end timeout' || true
sleep 3

echo "== étape 5 : la vraie capture produite, ouverte dans Aperçu =="
LAST=$(ls -t "$CAPTURE_DIR"/*.png 2>/dev/null | head -1 || true)
if [ -z "$LAST" ]; then
  echo "aucune capture dans $CAPTURE_DIR — capture statique de secours via screencapture"
  screencapture -x "$OUT_DIR/etape5-capture.png"
  LAST="$OUT_DIR/etape5-capture.png"
else
  cp "$LAST" "$OUT_DIR/etape5-capture.png"
fi
echo "capture utilisée : $LAST"
open "$LAST"   # Aperçu
sleep 3
screencapture -x "$OUT_DIR/etape5-resultat.png"

kill "$APP_PID" 2>/dev/null || true
osascript -e 'with timeout of 10 seconds
    tell application "TextEdit" to quit
end timeout' 2>/dev/null || true

echo "== attente de la fin de l'enregistrement =="
wait "$REC_PID" || true
ls -lh "$OUT_DIR"
