#!/usr/bin/env bash
#
# Builds the experimental browser version of the Pushrod Showcase (issue #629) and gathers the
# page into one folder: index.html, pushrod-showcase.js, pushrod-showcase.wasm and
# pushrod-showcase.data.
#
# Needs the Emscripten SDK on the PATH (emcc; see https://emscripten.org/docs/getting_started/)
# and the Rust target: rustup target add wasm32-unknown-emscripten
#
# Usage: scripts/build_web_showcase.sh [output folder, default target/web-showcase]
# Serve the folder over HTTP to try it, for example: python3 -m http.server -d target/web-showcase

set -euo pipefail

target=wasm32-unknown-emscripten
out="${1:-target/web-showcase}"
root="$(cd "$(dirname "$0")/.." && pwd)"

cd "$root"

if ! command -v emcc >/dev/null 2>&1; then
  echo "emcc not found: install and activate the Emscripten SDK first" >&2
  exit 1
fi

cargo build -p pushrod-showcase --release --target "$target" --no-default-features --features web

# Emscripten writes the program under its hashed name next to Cargo's other outputs; take the
# newest build of it.
deps="target/$target/release/deps"
js="$(ls -t "$deps"/pushrod_showcase-*.js | head -n 1)"
stem="${js%.js}"

mkdir -p "$out"
cp "$stem.js" "$out/pushrod-showcase.js"
cp "$stem.wasm" "$out/pushrod-showcase.wasm"
cp "$stem.data" "$out/pushrod-showcase.data"
cp pushrod-showcase/web/index.html "$out/index.html"

echo "web showcase: $out"
