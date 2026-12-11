#!/usr/bin/env bash
#
# Installs everything needed to build Pushrod:
#   - a C toolchain, pkg-config and CMake (CMake is only needed for `--features bundled`)
#   - the SDL2, SDL2_ttf and SDL2_image development libraries
#   - the Rust toolchain (through rustup), with rustfmt and clippy
#
# Usage: ./install.sh [--with-docs] [--with-test-tools] [--yes] [--help]
#
#   --with-docs        also install Node.js 20+ (needed to build the Docusaurus site)
#   --with-test-tools  also install Xvfb, so the visual tests can run headless
#   --yes              don't prompt before installing system packages
#
# Supported: Debian/Ubuntu, Fedora/RHEL, Arch, openSUSE, Alpine, and macOS (Homebrew).
# Windows: see the installation guide in the documentation.

set -euo pipefail

# Keep in step with `rust-version` in Cargo.toml.
MIN_RUST="1.100"

WITH_DOCS=0
WITH_TEST_TOOLS=0
ASSUME_YES=0

usage() {
  sed -n '3,14p' "$0" | sed 's/^# \{0,1\}//'
}

for arg in "$@"; do
  case "$arg" in
    --with-docs) WITH_DOCS=1 ;;
    --with-test-tools) WITH_TEST_TOOLS=1 ;;
    -y|--yes) ASSUME_YES=1 ;;
    -h|--help) usage; exit 0 ;;
    *) echo "Unknown option: $arg" >&2; usage >&2; exit 2 ;;
  esac
done

info() { printf '\n==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

# Run a command as root, using sudo when we aren't root already.
as_root() {
  if [[ "$(id -u)" -eq 0 ]]; then
    "$@"
  elif have sudo; then
    sudo "$@"
  else
    die "root privileges are needed to install packages, and sudo isn't available"
  fi
}

confirm() {
  [[ "$ASSUME_YES" -eq 1 ]] && return 0
  [[ -t 0 ]] || die "not a terminal: re-run with --yes to install without prompting"
  read -r -p "$1 [y/N] " reply
  [[ "$reply" =~ ^[Yy]$ ]]
}

# ---------------------------------------------------------------------------
# System packages
# ---------------------------------------------------------------------------

install_system_packages() {
  local os
  os="$(uname -s)"

  if [[ "$os" == "Darwin" ]]; then
    have brew || die "Homebrew is required on macOS: https://brew.sh"
    local pkgs=(sdl2 sdl2_image sdl2_ttf pkg-config cmake)
    [[ "$WITH_DOCS" -eq 1 ]] && pkgs+=(node)
    info "Installing with Homebrew: ${pkgs[*]}"
    brew install "${pkgs[@]}"
    # Xcode command line tools provide the C compiler and linker.
    xcode-select -p >/dev/null 2>&1 || xcode-select --install || true
    return
  fi

  [[ "$os" == "Linux" ]] || die "unsupported OS: $os (see the installation guide in the documentation)"

  local pkgs=() update=() install=()
  if have apt-get; then
    update=(apt-get update)
    install=(apt-get install -y)
    pkgs=(build-essential pkg-config cmake curl git libsdl2-dev libsdl2-ttf-dev libsdl2-image-dev)
    [[ "$WITH_TEST_TOOLS" -eq 1 ]] && pkgs+=(xvfb)
    [[ "$WITH_DOCS" -eq 1 ]] && pkgs+=(nodejs npm)
  elif have dnf || have yum; then
    local mgr=dnf
    have dnf || mgr=yum
    update=("$mgr" makecache)
    install=("$mgr" install -y)
    pkgs=(gcc gcc-c++ make pkgconf-pkg-config cmake curl git SDL2-devel SDL2_ttf-devel SDL2_image-devel)
    [[ "$WITH_TEST_TOOLS" -eq 1 ]] && pkgs+=(xorg-x11-server-Xvfb)
    [[ "$WITH_DOCS" -eq 1 ]] && pkgs+=(nodejs npm)
  elif have pacman; then
    update=(pacman -Sy)
    install=(pacman -S --needed --noconfirm)
    pkgs=(base-devel pkgconf cmake curl git sdl2 sdl2_ttf sdl2_image)
    [[ "$WITH_TEST_TOOLS" -eq 1 ]] && pkgs+=(xorg-server-xvfb)
    [[ "$WITH_DOCS" -eq 1 ]] && pkgs+=(nodejs npm)
  elif have zypper; then
    update=(zypper refresh)
    install=(zypper --non-interactive install)
    pkgs=(gcc gcc-c++ make pkg-config cmake curl git SDL2-devel SDL2_ttf-devel SDL2_image-devel)
    [[ "$WITH_TEST_TOOLS" -eq 1 ]] && pkgs+=(xvfb-run)
    [[ "$WITH_DOCS" -eq 1 ]] && pkgs+=(nodejs npm)
  elif have apk; then
    update=(apk update)
    install=(apk add)
    pkgs=(build-base pkgconf cmake curl git sdl2-dev sdl2_ttf-dev sdl2_image-dev)
    [[ "$WITH_TEST_TOOLS" -eq 1 ]] && pkgs+=(xvfb)
    [[ "$WITH_DOCS" -eq 1 ]] && pkgs+=(nodejs npm)
  else
    die "no supported package manager found (apt, dnf, yum, pacman, zypper, apk)"
  fi

  info "System packages to install: ${pkgs[*]}"
  confirm "Install these with ${install[0]} (needs root)?" || die "aborted"
  as_root "${update[@]}"
  as_root "${install[@]}" "${pkgs[@]}"
}

# ---------------------------------------------------------------------------
# Rust
# ---------------------------------------------------------------------------

# True when version $1 >= version $2 (dotted numbers).
version_ge() {
  [[ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" == "$2" ]]
}

install_rust() {
  if ! have rustup; then
    [[ -x "$HOME/.cargo/bin/rustup" ]] || {
      info "Installing Rust with rustup"
      have curl || die "curl is required to install rustup"
      curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain stable
    }
    # shellcheck disable=SC1091
    [[ -f "$HOME/.cargo/env" ]] && . "$HOME/.cargo/env"
  fi
  have rustup || die "rustup is not on PATH; add \$HOME/.cargo/bin to PATH and re-run"

  info "Updating the stable Rust toolchain, with rustfmt and clippy"
  rustup toolchain install stable --profile minimal --component rustfmt --component clippy
  rustup default stable >/dev/null

  local current
  current="$(rustc --version | awk '{print $2}')"
  version_ge "$current" "$MIN_RUST" \
    || die "rustc $current is older than the required $MIN_RUST"
  echo "rustc $current (minimum $MIN_RUST)"
}

# ---------------------------------------------------------------------------
# Verify
# ---------------------------------------------------------------------------

verify() {
  info "Verifying"
  local failed=0
  for lib in sdl2 SDL2_ttf SDL2_image; do
    if pkg-config --exists "$lib" 2>/dev/null; then
      echo "ok   $lib $(pkg-config --modversion "$lib")"
    elif [[ "$(uname -s)" == "Darwin" ]]; then
      echo "ok   $lib (Homebrew)"
    else
      echo "MISSING $lib" >&2
      failed=1
    fi
  done
  [[ "$failed" -eq 0 ]] || die "some SDL2 libraries were not found by pkg-config"
}

main() {
  install_system_packages
  install_rust
  verify

  info "Done"
  if [[ "$(uname -s)" == "Darwin" ]]; then
    cat <<'EOF'
On macOS, add this to your shell profile so the linker finds Homebrew's libraries:
  export LIBRARY_PATH="${LIBRARY_PATH:+$LIBRARY_PATH:}$(brew --prefix)/lib"
EOF
  fi
  cat <<'EOF'
If cargo isn't found in a new shell, add it to your PATH:
  . "$HOME/.cargo/env"

Build and check:
  cargo build --workspace
  cargo run -p pushrod-sdl2 --example base
EOF
  if [[ "$WITH_DOCS" -eq 1 ]]; then
    echo "Docs site: cd pushrod-docs && npm ci && npm run build"
  fi
}

main
