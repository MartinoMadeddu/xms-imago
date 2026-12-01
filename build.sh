#!/usr/bin/env bash
# Builds Imago on Linux: ./build.sh [--deps] [--debug] [--run]
#   --deps     install what the build needs first (apt, dnf or pacman), and Rust with rustup or bring it up to date
#   --debug    debug build (target/debug) instead of release (target/release)
#   --run      start Imago when the build is done
# Imago is pure Rust: cargo fetches and builds everything else. Export Movie needs ffmpeg on the PATH.
set -euo pipefail
cd "$(dirname "$0")"

[ "$(uname -s)" = Linux ] || { echo "This is the Linux build; on macOS use ./build-macos.sh"; exit 1; }

DEPS=0 RUN=0 PROFILE=release
for a in "$@"; do
  case "$a" in
    --deps) DEPS=1 ;;
    --debug) PROFILE=debug ;;
    --run) RUN=1 ;;
    \#*) break ;; # the rest of a line pasted with its comment: zsh passes "# ..." on as arguments
    *) echo "unknown option $a"; exit 1 ;;
  esac
done

if [ "$DEPS" = 1 ]; then
  if command -v apt >/dev/null; then
    sudo apt install -y build-essential pkg-config curl libasound2-dev libudev-dev libx11-dev libxkbcommon-x11-0 ffmpeg
  elif command -v dnf >/dev/null; then
    sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config curl alsa-lib-devel systemd-devel libX11-devel libxkbcommon-x11
    sudo dnf install -y ffmpeg || echo "ffmpeg not installed (Export Movie needs it; Fedora has it in RPM Fusion)"
  elif command -v pacman >/dev/null; then
    sudo pacman -S --needed base-devel pkgconf curl alsa-lib systemd-libs libx11 libxkbcommon-x11 ffmpeg
  else
    echo "Install by hand: a C compiler, pkg-config, curl, and the ALSA, udev, X11 and xkbcommon-x11 development files."
  fi
  # Rust from rustup, installed or brought up to date (Imago needs 1.95 or newer).
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
  if command -v rustup >/dev/null; then
    rustup update stable
  elif ! command -v cargo >/dev/null; then
    echo "Installing Rust with rustup."
    curl https://sh.rustup.rs -sSf | sh -s -- -y
  fi
fi

# Rust from rustup, for shells that haven't read ~/.cargo/env yet.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
command -v cargo >/dev/null || { echo "Rust is missing (./build.sh --deps installs it, or https://rustup.rs)"; exit 1; }

FLAGS=()
[ "$PROFILE" = release ] && FLAGS+=(--release)
cargo build "${FLAGS[@]}"
BIN=target/$PROFILE/xms-imago
echo "Built $BIN"

if [ "$RUN" = 1 ]; then
  exec "$BIN"
fi
