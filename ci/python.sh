#!/usr/bin/env bash
# The Python Imago is built with and ships with, for one platform:
#   ci/python.sh [TARGET] [FOLDER]
# TARGET is a Rust target (x86_64-unknown-linux-gnu, aarch64-apple-darwin,
# x86_64-apple-darwin, x86_64-pc-windows-msvc; this machine's by default).
# The pinned build in ci/python.txt is downloaded once, its SHA256 checked,
# and unpacked to FOLDER/python (target/python/TARGET by default), with
# FOLDER/pyo3-config.txt beside it: PyO3's description of that Python, so the
# build links with it without running it (cross builds too). The last line
# printed is the config file's absolute path: point PYO3_CONFIG_FILE at it.
# Used by build.sh, build-macos.sh and the workflows; build.ps1 does the same.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:-}
if [ -z "$target" ]; then
  case "$(uname -s)-$(uname -m)" in
    Linux-x86_64) target=x86_64-unknown-linux-gnu ;;
    Darwin-arm64) target=aarch64-apple-darwin ;;
    Darwin-x86_64) target=x86_64-apple-darwin ;;
    MINGW*-x86_64 | MSYS*-x86_64 | CYGWIN*-x86_64) target=x86_64-pc-windows-msvc ;;
    *) echo "No Python is pinned for $(uname -s) $(uname -m)" >&2; exit 1 ;;
  esac
fi
folder=${2:-target/python/$target}

pin() { sed -n "s/^$1=//p" ci/python.txt; }
release=$(pin release)
version=$(pin version)
sum=$(pin "$target")
[ -n "$sum" ] || { echo "No Python is pinned for $target (ci/python.txt)" >&2; exit 1; }

mkdir -p "$folder"
folder=$(cd "$folder" && pwd)
stamp="$folder/python/.pinned"
if [ "$(cat "$stamp" 2>/dev/null)" != "$version+$release $sum" ]; then
  file="cpython-$version+$release-$target-install_only_stripped.tar.gz"
  url="https://github.com/astral-sh/python-build-standalone/releases/download/$release/${file/+/%2B}"
  echo "Fetching Python $version for $target" >&2
  curl -fsSL --retry 3 -o "$folder/$file" "$url"
  got=$( (sha256sum "$folder/$file" 2>/dev/null || shasum -a 256 "$folder/$file") | awk '{print $1}')
  [ "$got" = "$sum" ] || { echo "$file: SHA256 $got, expected $sum" >&2; rm -f "$folder/$file"; exit 1; }
  rm -rf "$folder/python"
  tar xzf "$folder/$file" -C "$folder"
  rm -f "$folder/$file"
  echo "$version+$release $sum" > "$stamp"
fi

# NumPy, from PyPI's wheels for the platform built (any Python's pip can
# fetch another platform's: the fetched one runs when it can, else this
# machine's).
numpy=$(pin numpy)
if [ "$target" = x86_64-pc-windows-msvc ]; then
  site="$folder/python/Lib/site-packages" py="$folder/python/python.exe"
else
  site="$folder/python/lib/python3.13/site-packages" py="$folder/python/bin/python3"
fi
if [ -n "$numpy" ] && [ ! -d "$site/numpy-$numpy.dist-info" ]; then
  case "$target" in
    x86_64-unknown-linux-gnu) platform=manylinux_2_28_x86_64 ;;
    aarch64-apple-darwin) platform=macosx_11_0_arm64 ;;
    x86_64-apple-darwin) platform=macosx_10_13_x86_64 ;;
    x86_64-pc-windows-msvc) platform=win_amd64 ;;
  esac
  "$py" -c "" 2>/dev/null || py=$(command -v python3 || command -v python)
  echo "Installing NumPy $numpy for $target" >&2
  "$py" -m pip install --quiet --disable-pip-version-check --root-user-action=ignore --no-deps --only-binary=:all: \
    --platform "$platform" --python-version 3.13 --implementation cp --abi cp313 \
    --target "$site" "numpy==$numpy" >&2
fi

# What PyO3 links with: the library's name and folder.
if [ "$target" = x86_64-pc-windows-msvc ]; then
  name=python$(echo "$version" | cut -d. -f1,2 | tr -d .)
  lib="$folder/python/libs"
  # PyO3 reads the path as Windows writes it
  command -v cygpath >/dev/null && lib=$(cygpath -m "$lib")
else
  name=python$(echo "$version" | cut -d. -f1,2)
  lib="$folder/python/lib"
fi
cat > "$folder/pyo3-config.txt" <<EOF
implementation=CPython
version=$(echo "$version" | cut -d. -f1,2)
shared=true
lib_name=$name
lib_dir=$lib
pointer_width=64
EOF
config="$folder/pyo3-config.txt"
command -v cygpath >/dev/null && config=$(cygpath -m "$config")
echo "$config"
