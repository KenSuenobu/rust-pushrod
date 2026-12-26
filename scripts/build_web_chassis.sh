#!/usr/bin/env bash
#
# Builds the experimental browser version of Chassis (issue #958), gathers the page into one
# folder (index.html, projects.js, browser.js, loading.js, sizes.js, chassis.js, chassis.wasm, and
# the picture phones are shown, phone.png), and reports the size of the download.
#
# Needs the Emscripten SDK on the PATH (emcc; see https://emscripten.org/docs/getting_started/)
# and the Rust target: rustup target add wasm32-unknown-emscripten
#
# Usage: scripts/build_web_chassis.sh [output folder, default target/web-chassis]
# Serve the folder over HTTP to try it, for example: python3 -m http.server -d target/web-chassis

set -euo pipefail

target=wasm32-unknown-emscripten
out="${1:-target/web-chassis}"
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

cargo build -p pushrod-chassis --bin chassis --release --target "$target" --no-default-features --features web

# Where emcc puts the files depends on the Cargo and Rust versions (the release folder or `deps`,
# with or without a hash, `-` or `_`): take the newest of each kind.  The page finds them under
# fixed names (Module.locateFile in index.html).
release="${CARGO_TARGET_DIR:-target}/$target/release"
newest() {
  find "$release" -maxdepth 2 -type f \( -name "chassis.$1" -o -name "chassis-*.$1" \) -print0 |
    xargs -0 -r ls -t | head -n 1
}
js="$(newest js)"
wasm="$(newest wasm)"

for file in "$js" "$wasm"; do
  if [[ -z "$file" ]]; then
    echo "missing build output; found:" >&2
    find "$release" -maxdepth 2 -type f \( -name '*.js' -o -name '*.wasm' \) >&2
    exit 1
  fi
done

mkdir -p "$out"
cp "$js" "$out/chassis.js"
cp "$wasm" "$out/chassis.wasm"
cp chassis/web/index.html chassis/web/projects.js chassis/web/browser.js chassis/web/loading.js "$out/"
cp pushrod-docs/static/img/screenshots/chassis-web-sample.png "$out/phone.png"

echo "web chassis: $out"

# The size of the download, compressed as a web server sends it.  The goal is 10 MB.
goal=10000000
raw=0
packed=0

for file in "$out/index.html" "$out/projects.js" "$out/browser.js" "$out/loading.js" \
  "$out/chassis.js" "$out/chassis.wasm"; do
  raw=$((raw + $(wc -c <"$file")))
  packed=$((packed + $(gzip -9 -c "$file" | wc -c)))
done

# The page shows these while it loads (loading.js).
printf 'var chassisSizes = { download: %d, wasm: %d };\n' \
  "$packed" "$(wc -c <"$out/chassis.wasm")" >"$out/sizes.js"

megabytes() {
  awk -v bytes="$1" 'BEGIN { printf "%.1f MB", bytes / 1000000 }'
}

report="Chassis in the browser: $(megabytes "$packed") to download (gzip), $(megabytes "$raw") unpacked; the goal is $(megabytes "$goal")"
echo "$report"

if [[ -n "${GITHUB_STEP_SUMMARY:-}" ]]; then
  echo "$report" >>"$GITHUB_STEP_SUMMARY"
fi

if ((packed > goal)); then
  echo "::warning::The browser build of Chassis is over its download goal"
fi
