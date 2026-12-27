#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
EMSDK_ENV="${EMSDK_ENV:-$HOME/.local/share/emsdk/emsdk_env.sh}"
GODOT_BIN="${GODOT_BIN:-$SCRIPT_DIR/../godot}"

if [ -f "$EMSDK_ENV" ]; then
    # shellcheck disable=SC1090
    source "$EMSDK_ENV" >/dev/null
fi

echo "==> Building Rust GDExtension (wasm32-unknown-emscripten, single-threaded release)..."
(
    cd "$SCRIPT_DIR/rust"
    cargo +nightly build -Zbuild-std --target wasm32-unknown-emscripten --features nothreads --release
)

echo "==> Exporting Godot Web build to $SCRIPT_DIR/web/..."
mkdir -p "$SCRIPT_DIR/web"
touch "$SCRIPT_DIR/web/.gdignore"
rm -f "$SCRIPT_DIR/web/"*.import
"$GODOT_BIN" --headless --path "$SCRIPT_DIR" --export-release "Web" "$SCRIPT_DIR/web/index.html"
rm -f "$SCRIPT_DIR/web/index.png" "$SCRIPT_DIR/web/index.icon.png" "$SCRIPT_DIR/web/index.apple-touch-icon.png"

echo "==> Done! Host the '$SCRIPT_DIR/web/' folder on any static web host."
