#!/usr/bin/env bash
# Test de capture réelle sur macOS (à lancer sur un Mac) :
# build le serveur MCP, fait un smoke test JSON-RPC (initialize, tools/list,
# capture_screen, capture_region) et vérifie que des PNG réels sont produits.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo build --release -p capture-mcp
B=target/release/capture-mcp

OUT=/tmp/mcp-smoke-out.txt
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"smoke","version":"0.0.1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' \
  '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_windows","arguments":{}}}' \
  '{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"capture_screen","arguments":{}}}' \
  '{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"capture_region","arguments":{"x":10,"y":10,"width":200,"height":120}}}' \
  | "$B" > "$OUT"

grep -q '"capture_screen"' "$OUT"
grep -q '"mimeType":"image/png"' "$OUT"

DIR="${CAPTURE_OUTPUT_DIR:-$HOME/Pictures/Captures-MCP}"
echo "Captures produites dans $DIR :"
ls -la "$DIR"/*.png | tail -3
file "$DIR"/*.png | tail -3
echo "SMOKE TEST macOS OK"
