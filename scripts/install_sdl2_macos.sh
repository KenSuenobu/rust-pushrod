#!/usr/bin/env bash
#
# Gets SDL2, SDL2_ttf, and SDL2_image for macOS from SDL's own releases, without Homebrew.
#
#   scripts/install_sdl2_macos.sh <folder>
#
# Homebrew has no builds of what SDL2_image needs for Intel Macs any more, so there it compiles
# dozens of packages, for hours, and fails. SDL's own disk images hold frameworks for both Apple
# silicon and Intel, in the versions the Windows build uses. This puts each one's library, for the
# processor it runs on, in the folder under two names: as libSDL2.dylib, for the linker (set LIBRARY_PATH to the folder), and as SDL2, the
# name the frameworks refer to each other by, which scripts/package_chassis.py looks for in its
# --lib-dir.
set -euo pipefail

folder="${1:?say which folder to put the libraries in}"
mkdir -p "$folder"
folder="$(cd "$folder" && pwd)"
work="$(mktemp -d)"
trap 'hdiutil detach -quiet "$work/mount" 2>/dev/null || true; rm -rf "$work"' EXIT

# Takes the library out of a disk image: the repository, the version, the library, its SHA-256.
get() {
    curl -fsSL --retry 3 -o "$work/image.dmg" "https://github.com/libsdl-org/$1/releases/download/release-$2/$3-$2.dmg"
    echo "$4  $work/image.dmg" | shasum -a 256 -c - >&2
    hdiutil attach -quiet -nobrowse -readonly -mountpoint "$work/mount" "$work/image.dmg"
    lipo "$work/mount/$3.framework/Versions/A/$3" -thin "$(uname -m)" -output "$folder/$3"
    ln -sf "$3" "$folder/lib$3.dylib"
    # What a library can do without, but reads more pictures with: WebP and AVIF for SDL2_image.
    for optional in "$work/mount/optional"/*.framework; do
        [ -d "$optional" ] || continue
        name="$(basename "$optional" .framework)"
        lipo "$optional/Versions/A/$name" -thin "$(uname -m)" -output "$folder/$name"
    done
    hdiutil detach -quiet "$work/mount"
}

get SDL 2.30.9 SDL2 e8f69d97dcab8faf41654d915ee1451d38a155e31c20945e974643d8d776ca9b
get SDL_ttf 2.22.0 SDL2_ttf 50a15998a2c02fefced89a31c1c202af3ee956c5c2866880b0538bcab987623d
get SDL_image 2.8.2 SDL2_image 593f560ba4072144b52845abfe3b9dc267853539fd171b31a26d941faa2cd2b5
