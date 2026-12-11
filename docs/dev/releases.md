# Builds and releases

Two kinds of download, both on the [Releases
page](https://github.com/MartinoMadeddu/xms-imago/releases), both built by
GitHub Actions for Linux, macOS and Windows:

- **Builds:** every push to `main` that changes code is built and published as
  a pre-release, "Build N". A push never changes the version: build 154 and
  build 155 are both builds of the version `Cargo.toml` says, with what was
  pushed in between. Changes to documentation alone do not trigger a build.
- **Releases:** when a set of work is done, a version is released by hand, as
  below: "Imago 0.3.0", marked latest. The website's download buttons fetch
  the latest release, not the newest build.

Imago shows which it is beside its name, top left: `0.2.0 · build 155
(a1b2c3d)` for a build from GitHub (click it to copy it, for a bug report),
`0.2.0 (local)` when built on your own machine. A saved graph records it too
(`saved_with`).

## Versions

One version for the whole program: the root `Cargo.toml`'s
`[workspace.package] version`, which every crate takes (`version.workspace =
true`). Before 1.0 it reads `0.MINOR.PATCH`:

- **MINOR** (0.2 to 0.3): a milestone, or a change older Imagos cannot read.
- **PATCH** (0.2.0 to 0.2.1): fixes only.

A file's own layout has its own number, apart from the program's (a graph's
`version`, a compound's `format_version`), changed only when the layout does.

**Graph files** (`graph_io::FORMAT_VERSION`, now 2) are raised when a file's
meaning changes so an older one must be read otherwise, not for an operator or
parameter added, which older files simply lack:

- **Older:** brought up to date as it is read (`upgrade_json`, `upgrade`).
- **Newer layout:** refused, saying which Imago saved it: open it with that
  Imago or a newer one, rather than read wrong.
- **An operator this Imago does not have** (a newer Imago's, in a layout it
  reads; or one that cannot be read any more): it opens as a Placeholder with
  its wires and a note saying which Imago saved it; its inputs pass through,
  and saving (or copying it) writes it back as the file had it, so nothing is
  lost going through an older Imago.

## Making a release

1. In `CHANGELOG.md`, move what is under **Unreleased** under a new heading,
   `## [0.3.0] - <date>`.
2. Set `version = "0.3.0"` in the root `Cargo.toml`'s `[workspace.package]`,
   and run `cargo build` once so `Cargo.lock` follows.
3. Commit, tag and push:

       git commit -am "Imago 0.3.0"
       git tag -a v0.3.0 -m "Imago 0.3.0"
       git push && git push origin v0.3.0

The tag builds the release, named "Imago 0.3.0", with the changelog's section
as its notes. A tag that does not match the version in `Cargo.toml` fails the
build, so nothing is published under a wrong number. `git config --global
push.followTags true` makes a plain `git push` send the tag too.

| File | Platform |
|---|---|
| `xms-0.2.0-linux-x86_64.tar.gz` | Linux, 64-bit Intel or AMD |
| `xms-0.2.0-windows-x86_64.zip` | Windows, 64-bit |
| `xms-0.2.0-macos-arm64.tar.gz` | macOS, Apple silicon |
| `xms-0.2.0-macos-x86_64.tar.gz` | macOS, Intel |

Every name carries the version, and a build of `main` its number too:
`xms-0.2.0-build155-linux-x86_64.tar.gz`. So does the folder inside and the
program in it (`xms-0.2.0`, `xms-0.2.0-build155`, `.exe` on Windows), so
several versions and builds can be unpacked side by side. Builds are listed on
the Releases page with the releases, newest first, marked Pre-release; the
page's Latest is always a release.

Each archive holds the program (`xms-0.2.0`, or `xms-0.2.0.exe`; Cargo builds it as
`xms-imago`), the README, this documentation, the `examples` folder and the
`compounds` folder (the compound definitions Imago ships, from
`assets/compounds`), and `python`, the Python 3.13 it runs scripts with
(`ci/python.txt`; on Windows its DLLs beside the program too). Keep them
next to the program: the examples that load
files look for `examples` there, and the library finds the shipped compounds
there (see [compounds](../compounds.md)).

- Linux: built against glibc 2.28, so it runs on Rocky Linux 8, RHEL 8, Ubuntu
  20.04 and anything newer. It needs the X11 or Wayland libraries (libX11,
  libXcursor, libXi, libxkbcommon) and a Vulkan or OpenGL driver, which desktop
  installs have; they are loaded when the program starts.
- macOS: the program is not signed. On first run, right-click it and choose
  Open, or run `xattr -dr com.apple.quarantine .` in the unpacked folder
  (the program and its Python).
- Windows: SmartScreen may warn about an unsigned program.

The workflow is `.github/workflows/release.yml`. It can also be started by hand
from the Actions tab. The unit tests run on the Linux build. The Linux binary is
linked by `cargo zigbuild` against glibc 2.28, not the runner's own, and the
build fails if it asks for anything newer.

To build the same binary on your own machine:

    pip install --user ziglang
    cargo install cargo-zigbuild
    cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28

The program is then in `target/x86_64-unknown-linux-gnu/release/xms-imago`.

## Building from source

    cargo run --release

On Ubuntu or Debian, first:

    sudo apt install build-essential pkg-config libasound2-dev libudev-dev libx11-dev libxkbcommon-x11-0

## Website

The page at https://martinomadeddu.github.io/xms-imago/ is this
documentation, as the help of a DCC: the contents down the left as a tree,
where the page is above it, its headings on the right, a search over every
page at the top, and a page for every operator in the [Node
reference](../reference/nodes.json). `site/build.sh` makes it with `xms-docs`
(`cargo run -p xms-docs -- --standalone _site`, every image copied beside the
pages), and `.github/workflows/pages.yml` publishes it on every push to `main`
that touches the documentation, its maker, the node reference or the artwork.
Help > Documentation in Imago opens the same pages, made on your machine.

The contents are `docs/README.md`: each `##` heading a part, each page listed
a page, one indented under another under it. The node reference is made from
`docs/reference/nodes.json`, which a test of the program writes from what
every operator's Parameters panel draws (`src/docs_reference.rs`). It is
not checked in CI: before a release, `XMS_DOCS_UPDATE=1 cargo test --
--ignored` writes it again. A page of notes
of an operator's own, `docs/reference/nodes/<operator>.md`, goes on its page
under Details.

The downloads are on [Download and install](../install.md): a button per
platform, the visitor's marked, each pointed at its file of the latest
release by GitHub's public record of it, else at the release's page.

![The website: the Render Settings operator's page in the Node
reference](../xms_help.png)

One-time setup on GitHub: Settings > Pages > Source: "GitHub Actions". With
"Deploy from a branch" selected instead, GitHub also publishes the README as a
plain page at the same address, and whichever of the two finished last is what
visitors get.

To look at the site before pushing:

    sh site/build.sh _site

then open `_site/index.html`.
