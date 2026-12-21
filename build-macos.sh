#!/usr/bin/env bash
# Builds and starts Imago on macOS: ./build-macos.sh [--debug] [--no-run] [--no-build] [--app]
# Whatever the build needs and is missing is installed first, every time, nothing to ask for: Xcode's command
# line tools, Rust with rustup (brought up to date when older than Imago needs), and ffmpeg with Homebrew
# (Homebrew installed when it is not there).
#   --debug     debug build (target/debug) instead of release (target/release)
#   --no-run    build, but do not start Imago
#   --no-build  only install what is missing (site/build.sh uses it)
#   --app       also make target/<profile>/xms-imago.app, and start Imago through it: macOS then knows it as
#               an app (its name and icon in the Dock, and listed for other programs, such as screen
#               recording and Claude's computer use). Its errors still print in this terminal.
# --deps and --run, from before everything was installed and Imago started by itself, are still taken.
# Imago is Rust: cargo fetches and builds everything else, and ci/python.sh the Python 3.13 it is built
# with (once, into target/python). Export Movie needs ffmpeg on the PATH.
set -euo pipefail
cd "$(dirname "$0")"

[ "$(uname -s)" = Darwin ] || { echo "This is the macOS build; on Linux use ./build.sh"; exit 1; }

RUN=1 BUILD=1 APP=0 PROFILE=release
for a in "$@"; do
  case "$a" in
    --deps) ;;
    --debug) PROFILE=debug ;;
    --run) ;;
    --no-run) RUN=0 ;;
    --no-build) BUILD=0 ;;
    --app) APP=1 ;;
    \#*) break ;; # the rest of a line pasted with its comment: zsh passes "# ..." on as arguments
    *) echo "unknown option $a"; exit 1 ;;
  esac
done

# The rustc Imago needs (rust-version in Cargo.toml).
NEED=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml | head -1)
NEED=${NEED:-1.95}

# Xcode's command line tools: the compiler and linker. Their installer is a window of its own.
if ! xcode-select -p >/dev/null 2>&1; then
  xcode-select --install 2>/dev/null || true
  echo "Waiting for Xcode's command line tools: finish the installer window that just opened."
  until xcode-select -p >/dev/null 2>&1; do sleep 10; done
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

# ffmpeg for Export Movie, from Homebrew, even when this shell hasn't been told where Homebrew is.
if ! command -v ffmpeg >/dev/null; then
  for b in /opt/homebrew/bin/brew /usr/local/bin/brew; do
    [ -x "$b" ] && { eval "$("$b" shellenv)"; break; }
  done
  if ! command -v brew >/dev/null; then
    echo "Installing Homebrew, for ffmpeg."
    NONINTERACTIVE=1 /bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
    for b in /opt/homebrew/bin/brew /usr/local/bin/brew; do
      [ -x "$b" ] && { eval "$("$b" shellenv)"; break; }
    done
  fi
  brew install ffmpeg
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

# xms-imago.app: a bundle whose program starts the one just built, where it is,
# so it finds its Python, assets and examples as it does run directly.
if [ "$APP" = 1 ]; then
  APPDIR="target/$PROFILE/xms-imago.app"
  rm -rf "$APPDIR"
  mkdir -p "$APPDIR/Contents/MacOS" "$APPDIR/Contents/Resources"
  printf '#!/bin/sh\nexec "%s" "$@"\n' "$PWD/$BIN" > "$APPDIR/Contents/MacOS/xms-imago"
  chmod +x "$APPDIR/Contents/MacOS/xms-imago"
  VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
  cat > "$APPDIR/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Imago</string>
  <key>CFBundleDisplayName</key><string>XMS | Imago</string>
  <key>CFBundleIdentifier</key><string>com.xms.imago</string>
  <key>CFBundleExecutable</key><string>xms-imago</string>
  <key>CFBundleIconFile</key><string>xms-imago</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST
  # The icon, at the sizes macOS asks for, from assets/icon.png.
  SET="target/$PROFILE/xms-imago.iconset"
  rm -rf "$SET" && mkdir -p "$SET"
  for n in 16 32 64 128 256; do
    sips -z $n $n assets/icon.png --out "$SET/icon_${n}x${n}.png" >/dev/null
  done
  for n in 16 32 128; do cp "$SET/icon_$((n * 2))x$((n * 2)).png" "$SET/icon_${n}x${n}@2x.png"; done
  iconutil -c icns "$SET" -o "$APPDIR/Contents/Resources/xms-imago.icns" || echo "No icon: iconutil failed"
  rm -rf "$SET"
  echo "Made $APPDIR"
fi

if [ "$RUN" = 1 ]; then
  # Started as an app, its output and errors to this terminal.
  if [ "$APP" = 1 ] && TTY=$(tty); then
    exec open -W -n --stdout "$TTY" --stderr "$TTY" "$APPDIR"
  fi
  exec "$BIN"
fi
