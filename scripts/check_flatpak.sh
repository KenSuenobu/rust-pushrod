#!/usr/bin/env bash
#
# Installs the Flatpak of the sample project that chassis/examples/flatpak_sample.rs makes, starts
# it, and opens a file in the home folder with its file chooser (issue #490). It fails unless the
# application says it read the file.
#
# Needs flatpak with the Flathub remote for this user, xdotool, ImageMagick (`import`), and an X11
# display and a D-Bus session, for example:
#
#   xvfb-run -a dbus-run-session -- scripts/check_flatpak.sh notes.flatpak com.example.notes
#
# Usage: scripts/check_flatpak.sh <bundle> <application ID> [picture to save when it fails]

set -euo pipefail

bundle="$1"
id="$2"
picture="${3:-flatpak-check.png}"
name="flatpak-check.txt"
log="$(mktemp)"
app=""

# Shows what the application said, and ends it.
finish() {
  status=$?

  if [ "$status" -ne 0 ]; then
    echo "The application's output:" >&2
    cat "$log" >&2
    import -window root "$picture" || true
  fi

  if [ -n "$app" ]; then
    flatpak kill "$id" || true
    wait "$app" || true
  fi

  rm -f "$log" "$HOME/$name"
  exit "$status"
}

# Clicks a place in the application's window.
click() {
  xdotool mousemove --window "$window" "$1" "$2"
  sleep 0.5
  xdotool click 1
  sleep 1
}

if [ -e "$HOME/$name" ]; then
  echo "$HOME/$name is in the way" >&2
  exit 1
fi

trap finish EXIT
printf 'Hello, Flatpak\n' > "$HOME/$name"

flatpak install --user --noninteractive "$bundle"
flatpak info --user --show-permissions "$id"

flatpak run --user "$id" > "$log" 2>&1 &
app=$!

# The window's title is the package's name, the last part of the ID.
window="$(timeout 60 xdotool search --sync --onlyvisible --name "^${id##*.}\$" | head -n 1)" || true

if [ -z "$window" ]; then
  echo "The application's window did not open" >&2
  exit 1
fi

xdotool windowfocus "$window"
sleep 2

# Open dialog…, then the chooser's Name field, in the middle of the 640 by 480 window.
click 90 124
click 280 324
xdotool type --delay 50 "$name"
sleep 1
xdotool key Return

for _ in $(seq 20); do
  if grep -q '^opened 15 bytes$' "$log"; then
    echo "$id opened $name in the home folder"
    exit 0
  fi

  sleep 0.5
done

echo "$id did not open $name in the home folder" >&2
exit 1
