#!/bin/sh
# Assemble the website into a folder: the documentation's pages, made from the
# repository's Markdown and the node reference (crates/xms-docs), every image
# beside them; Rust installed first when it is not here. Run from the root of the repository:
#
#     sh site/build.sh _site
#
# then open _site/index.html.
set -e
out="${1:-_site}"
# Rust, installed by the platform's build script when it is not here.
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if ! command -v cargo >/dev/null; then
  case "$(uname -s)" in
    Darwin) ./build-macos.sh --no-build ;;
    *) ./build.sh --no-build ;;
  esac
  . "$HOME/.cargo/env"
fi
rm -rf "$out"
cargo run --release -p xms-docs -- --standalone "$out"
cp assets/splash.png "$out/"
# No Jekyll processing: files are served as they are.
touch "$out/.nojekyll"
echo "site written to $out"
