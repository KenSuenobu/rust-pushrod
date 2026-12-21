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

# Build Emscripten's ports before Cargo links: built on demand during the link, SDL2_ttf's port
# asks for FreeType while the link holds the port cache, and emcc stops ("attempt to lock the cache
# while a parent process is holding the lock").  FreeType and HarfBuzz first, then a one-line
# program linked with the Showcase's settings (pushrod-showcase/build.rs) builds the SDL2 ports.
embuilder build freetype harfbuzz
warm="$(mktemp -d)"
echo 'int main(void) { return 0; }' > "$warm/warm.c"
emcc "$warm/warm.c" -o "$warm/warm.js" -sUSE_SDL=2 -sUSE_SDL_TTF=2 -sUSE_SDL_IMAGE=2 \
  '-sSDL2_IMAGE_FORMATS=["png"]'
rm -rf "$warm"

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
