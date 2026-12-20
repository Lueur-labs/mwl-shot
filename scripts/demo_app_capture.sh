#!/usr/bin/env bash
# Démo réelle de l'APPLICATION mwl-shot (20 à 30 s), macOS uniquement :
# lance l'app (icône tray « mwl-shot » dans la barre de menu), ouvre un document
# derrière, filme l'écran pendant qu'on ouvre le menu de l'app (clic souris sur
# l'icône tray via cliclick) et qu'on choisit le type de capture
# (écran / fenêtre / sélection).
# Produit une vraie vidéo .mov tournée sur le runner, pas une maquette.
#
# Le workflow rogne ensuite la vidéo sur le coin supérieur droit
# (barre de menu + menu tray) pour produire le GIF du README.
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

CLICLICK="$(brew --prefix)/bin/cliclick"

echo "== build de l'application (release) =="
cargo build --release -p capture-app
APP_BIN="target/release/capture-app"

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
BARRE_H=30   # hauteur de la barre de menu

echo "== lancement de mwl-shot (tray) =="
"$APP_BIN" &
APP_PID=$!
sleep 4   # le temps que l'icône apparaisse dans la barre de menu
# debug : capture de la barre de menu pour voir si l'icône tray est là
screencapture -x "$OUT_DIR/debug-menubar.png" -R0,0,"$W",40 2>/dev/null || true
TRAY_X=$((W - 180))
TRAY_Y=$((BARRE_H / 2))
echo "écran ${W}x${H}, icône tray visée en ($TRAY_X,$TRAY_Y)"

echo "== enregistrement de l'écran pendant ${DUREE}s (${VIDEO}) =="
# -v : vidéo .mov ; -T : durée bornée ; -x : pas de bip sonore
screencapture -v -x -T "$DUREE" "$VIDEO" &
REC_PID=$!
sleep 2   # le temps que l'enregistrement démarre

echo "== ouverture du menu tray de mwl-shot (clic sur l'icône) =="
"$CLICLICK" "c:$TRAY_X,$TRAY_Y" || echo "clic tray KO"
sleep 2
screencapture -x "$OUT_DIR/debug-menu.png" -R$((W-420)),0,420,400 2>/dev/null || true
sleep 3   # le menu déroulant reste ouvert et visible dans la vidéo

echo "== choix du type de capture : « Capturer une sélection » (3e item du menu) =="
# menu ancré sous l'icône : item n ≈ TRAY_Y + barre + n*22 px
"$CLICLICK" "c:$TRAY_X,$((TRAY_Y + BARRE_H + 3 * 22))" || echo "clic menu item KO"
sleep 6   # la sélection interactive (screencapture -i) ou le menu reste visible

echo "== fermeture (Échap) et quitter =="
osascript -e 'with timeout of 10 seconds
    tell application "System Events" to key code 53
end timeout' || true   # Échap
sleep 1
kill "$APP_PID" 2>/dev/null || true
osascript -e 'with timeout of 10 seconds
    tell application "TextEdit" to quit
end timeout' 2>/dev/null || true

echo "== attente de la fin de l'enregistrement =="
wait "$REC_PID" || true
ls -lh "$VIDEO"
