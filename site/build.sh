#!/bin/sh
# Assemble the website into a folder: the documentation's pages, made from the
# repository's Markdown and the node reference (crates/xms-docs), every image
# beside them. Run from the root of the repository:
#
#     sh site/build.sh _site
#
# then open _site/index.html.
set -e
out="${1:-_site}"
rm -rf "$out"
cargo run --release -p xms-docs -- --standalone "$out"
cp assets/splash.png "$out/"
# No Jekyll processing: files are served as they are.
touch "$out/.nojekyll"
echo "site written to $out"
