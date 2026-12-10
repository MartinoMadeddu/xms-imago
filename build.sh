#!/usr/bin/env bash
# Builds and starts Imago on Linux: ./build.sh [--debug] [--no-run] [--no-build]
# Whatever the build needs and is missing is installed first, every time, nothing to ask for: a C compiler,
# pkg-config, curl, the ALSA, udev, X11 and xkbcommon-x11 development files and ffmpeg (apt, dnf or pacman,
# with sudo), and Rust with rustup (brought up to date when older than Imago needs).
#   --debug     debug build (target/debug) instead of release (target/release)
#   --no-run    build, but do not start Imago
#   --no-build  only install what is missing (site/build.sh uses it)
# --deps and --run, from before everything was installed and Imago started by itself, are still taken.
# Imago is Rust: cargo fetches and builds everything else, and ci/python.sh the Python 3.13 it is built
# with (once, into target/python). Export Movie needs ffmpeg on the PATH.
set -euo pipefail
cd "$(dirname "$0")"

[ "$(uname -s)" = Linux ] || { echo "This is the Linux build; on macOS use ./build-macos.sh"; exit 1; }

RUN=1 BUILD=1 PROFILE=release
for a in "$@"; do
  case "$a" in
    --deps) ;;
    --debug) PROFILE=debug ;;
    --run) ;;
    --no-run) RUN=0 ;;
    --no-build) BUILD=0 ;;
    \#*) break ;; # the rest of a line pasted with its comment: zsh passes "# ..." on as arguments
    *) echo "unknown option $a"; exit 1 ;;
  esac
done

# The rustc Imago needs (rust-version in Cargo.toml).
NEED=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NEED=${NEED:-1.95}

# System packages: installed when any of them is missing.
missing=0
for c in cc pkg-config curl ffmpeg; do command -v "$c" >/dev/null || missing=1; done
if command -v pkg-config >/dev/null; then
  for p in alsa libudev x11 xkbcommon-x11; do pkg-config --exists "$p" 2>/dev/null || missing=1; done
fi
if [ "$missing" = 1 ]; then
  echo "Installing what the build needs."
  if command -v apt-get >/dev/null; then
    sudo apt-get update
    sudo apt-get install -y build-essential pkg-config curl libasound2-dev libudev-dev libx11-dev libxkbcommon-x11-dev ffmpeg
  elif command -v dnf >/dev/null; then
    sudo dnf install -y gcc gcc-c++ make pkgconf-pkg-config curl alsa-lib-devel systemd-devel libX11-devel libxkbcommon-x11-devel
    sudo dnf install -y ffmpeg || echo "ffmpeg not installed (Export Movie needs it; Fedora has it in RPM Fusion)"
  elif command -v pacman >/dev/null; then
    sudo pacman -S --needed --noconfirm base-devel pkgconf curl alsa-lib systemd-libs libx11 libxkbcommon-x11 ffmpeg
  else
    echo "No apt, dnf or pacman: install a C compiler, pkg-config, curl, ffmpeg, and the ALSA, udev, X11 and xkbcommon-x11 development files."
    exit 1
  fi
fi

# Rust from rustup: installed when missing, brought up to date when older than Imago needs.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if ! command -v cargo >/dev/null; then
  echo "Installing Rust with rustup."
  curl https://sh.rustup.rs -sSf | sh -s -- -y
  . "$HOME/.cargo/env"
fi
have=$(rustc --version | awk '{print $2}')
if [ "$(printf '%s\n%s\n' "$NEED" "$have" | sort -V | head -1)" != "$NEED" ]; then
  echo "Rust $have is older than $NEED: bringing it up to date."
  if command -v rustup >/dev/null; then rustup update stable; else echo "Rust here is not rustup's: update it to $NEED or newer"; exit 1; fi
fi

[ "$BUILD" = 1 ] || exit 0

# Python 3.13, fetched once into target/python (ci/python.sh), built with
# and found by the program when it runs.
export PYO3_CONFIG_FILE="$(ci/python.sh | tail -1)"

FLAGS=()
[ "$PROFILE" = release ] && FLAGS+=(--release)
cargo build "${FLAGS[@]}"
BIN=target/$PROFILE/xms-imago
echo "Built $BIN"

if [ "$RUN" = 1 ]; then
  exec "$BIN"
fi
