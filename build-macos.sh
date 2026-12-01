#!/usr/bin/env bash
# Builds Imago on macOS: ./build-macos.sh [--deps] [--debug] [--run]
#   --deps     install what the build needs first: Xcode's command line tools, Rust with rustup (or bring it up to
#              date), and ffmpeg with Homebrew when Homebrew is there
#   --debug    debug build (target/debug) instead of release (target/release)
#   --run      start Imago when the build is done
# Imago is pure Rust: cargo fetches and builds everything else. Export Movie needs ffmpeg on the PATH.
set -euo pipefail
cd "$(dirname "$0")"

[ "$(uname -s)" = Darwin ] || { echo "This is the macOS build; on Linux use ./build.sh"; exit 1; }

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
  # Xcode's command line tools: the compiler and linker. Their installer is a window of its own.
  if ! xcode-select -p >/dev/null 2>&1; then
    xcode-select --install 2>/dev/null || true
    echo "Waiting for Xcode's command line tools: finish the installer window that just opened."
    until xcode-select -p >/dev/null 2>&1; do sleep 10; done
  fi
  # Rust from rustup, installed or brought up to date (Imago needs 1.95 or newer).
  [ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
  if command -v rustup >/dev/null; then
    rustup update stable
  elif ! command -v cargo >/dev/null; then
    echo "Installing Rust with rustup."
    curl https://sh.rustup.rs -sSf | sh -s -- -y
  fi
  # ffmpeg for Export Movie, from Homebrew, even when this shell hasn't been told where Homebrew is.
  for b in /opt/homebrew/bin/brew /usr/local/bin/brew; do
    [ -x "$b" ] && { PATH="$(dirname "$b"):$PATH"; break; }
  done
  if command -v brew >/dev/null; then
    command -v ffmpeg >/dev/null || brew install ffmpeg
  else
    echo "Homebrew is missing, so ffmpeg was not installed (Export Movie needs it): see https://brew.sh"
  fi
fi

# Rust from rustup, for shells that haven't read ~/.cargo/env yet.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
command -v cargo >/dev/null || { echo "Rust is missing (./build-macos.sh --deps installs it, or https://rustup.rs)"; exit 1; }

FLAGS=()
[ "$PROFILE" = release ] && FLAGS+=(--release)
cargo build "${FLAGS[@]}"
BIN=target/$PROFILE/xms-imago
echo "Built $BIN"

if [ "$RUN" = 1 ]; then
  exec "$BIN"
fi
