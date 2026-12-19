#!/usr/bin/env bash
# Démo réelle de mwl-shot (20 à 30 s), macOS uniquement :
# filme l'écran pendant qu'un client MCP — comme une IA — déclenche une capture :
# initialize -> tools/list -> tools/call capture_screen (JSON-RPC sur stdio),
# puis ouvre l'image renvoyée (base64 décodé) et montre l'enregistrement local
# dans ~/Pictures/Captures-MCP/. Produit une vraie vidéo .mov, pas une maquette.
#
# Prérequis : macOS, autorisation « Enregistrement d'écran » pour le terminal.
# Usage : ./scripts/demo_mcp_capture.sh [dossier-sortie]   (défaut : demo/)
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

echo "== build du serveur MCP (release) =="
cargo build --release -p capture-mcp
B=target/release/capture-mcp

VIDEO="$OUT_DIR/demo-mcp-capture.mov"
TRANSCRIPT="$OUT_DIR/demo-mcp-transcript.jsonl"
IMAGE="$OUT_DIR/demo-image-renvoyee.png"
CAPTURE_DIR="${CAPTURE_OUTPUT_DIR:-$HOME/Pictures/Captures-MCP}"

echo "== enregistrement de l'écran pendant ${DUREE}s (${VIDEO}) =="
# -v : vidéo .mov ; -T : durée bornée ; -x : pas de bip sonore
screencapture -v -x -T "$DUREE" "$VIDEO" &
REC_PID=$!

sleep 2   # le temps que l'enregistrement démarre

echo "== client MCP (rôle d'une IA) : échange JSON-RPC sur stdio =="
{
  printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"demo","version":"0.1.0"}}}'
  sleep 2
  printf '%s\n' '{"jsonrpc":"2.0","method":"notifications/initialized"}'
  sleep 1
  printf '%s\n' '{"jsonrpc":"2.0","id":2,"method":"tools/list"}'
  sleep 2
  printf '%s\n' '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"capture_screen","arguments":{}}}'
} | "$B" | tee "$TRANSCRIPT"

echo "== image renvoyée par le serveur : décodage base64 =="
python3 - "$TRANSCRIPT" "$IMAGE" <<'PYEOF'
import base64, json, sys
src, dst = sys.argv[1], sys.argv[2]
for line in open(src, encoding="utf-8"):
    line = line.strip()
    if not line:
        continue
    try:
        msg = json.loads(line)
    except json.JSONDecodeError:
        continue
    if msg.get("id") == 3:
        for content in msg.get("result", {}).get("content", []):
            if content.get("type") == "image":
                with open(dst, "wb") as f:
                    f.write(base64.b64decode(content["data"]))
                print(f"image décodée -> {dst}")
                sys.exit(0)
sys.exit("aucune image dans la réponse capture_screen")
PYEOF

sleep 1
echo "== ouverture de l'image renvoyée (Aperçu) =="
open "$IMAGE" 2>/dev/null || true   # purement visuel dans la vidéo

sleep 2
echo "== enregistrement local dans ${CAPTURE_DIR} =="
ls -la "$CAPTURE_DIR" | tail -n 5
open "$CAPTURE_DIR" 2>/dev/null || true   # Finder : le fichier est bien enregistré

wait "$REC_PID" || true   # screencapture -T s'arrête seul après DUREE secondes

test -s "$VIDEO" || { echo "vidéo absente ou vide : l'autorisation « Enregistrement d'écran » est requise." >&2; exit 1; }
ls "$CAPTURE_DIR"/capture-*.png >/dev/null 2>&1 || { echo "aucune capture trouvée dans $CAPTURE_DIR" >&2; exit 1; }

echo "DÉMO OK : ${VIDEO} ($(du -h "$VIDEO" | cut -f1), ${DUREE}s) — transcript : ${TRANSCRIPT}"
