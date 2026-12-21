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

# Build FreeType and HarfBuzz before Cargo links: built on demand during the link, SDL2_ttf's port
# asks for them while the link holds Emscripten's cache, and emcc stops ("attempt to lock the
# cache while a parent process is holding the lock").
embuilder build freetype harfbuzz

cargo build -p pushrod-showcase --release --target "$target" --no-default-features --features web

# Where emcc puts the files depends on the Cargo and Rust versions (the release folder or `deps`,
# with or without a hash, `-` or `_`): take the newest of each kind.  The page finds them under
# fixed names (Module.locateFile in index.html).
release="target/$target/release"
newest() {
  find "$release" -maxdepth 2 -type f -name "pushrod[-_]showcase*.$1" -print0 |
    xargs -0 -r ls -t | head -n 1
}
js="$(newest js)"
wasm="$(newest wasm)"
data="$(newest data)"

for file in "$js" "$wasm" "$data"; do
  if [[ -z "$file" ]]; then
    echo "missing build output; found:" >&2
    find "$release" -maxdepth 2 -type f \( -name '*.js' -o -name '*.wasm' -o -name '*.data' \) >&2
    exit 1
  fi
done

mkdir -p "$out"
cp "$js" "$out/pushrod-showcase.js"
cp "$wasm" "$out/pushrod-showcase.wasm"
cp "$data" "$out/pushrod-showcase.data"
cp pushrod-showcase/web/index.html "$out/index.html"

echo "web showcase: $out"
