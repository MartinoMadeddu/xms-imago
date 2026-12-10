# Download and install

Imago runs on Linux, macOS and Windows. Download a build, or build it from
the source.

## Download

<div class="downloads">
<a class="dl" data-os="windows" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>Windows</b><span>64-bit, .zip</span></a>
<a class="dl" data-os="linux" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>Linux</b><span>x86-64, .tar.gz</span></a>
<a class="dl" data-os="mac-arm" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>macOS</b><span>Apple silicon, .tar.gz</span></a>
<a class="dl" data-os="mac-intel" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>macOS</b><span>Intel, .tar.gz</span></a>
</div>

The buttons download the latest release for each platform; your platform's is
marked. Every build is on the [Releases
page](https://github.com/MartinoMadeddu/xms-imago/releases): the [latest
release](https://github.com/MartinoMadeddu/xms-imago/releases/latest) (a
version, such as 0.5.8), and the newest build of `main` (a pre-release,
"Build N"). See [Builds and releases](releases.md) for the difference.

| Platform | File |
|---|---|
| Windows, 64-bit | `xms-<version>-windows-x86_64.zip` |
| Linux, x86-64 | `xms-<version>-linux-x86_64.tar.gz` |
| macOS, Apple silicon | `xms-<version>-macos-arm64.tar.gz` |
| macOS, Intel | `xms-<version>-macos-x86_64.tar.gz` |

A build of `main` has `-build<N>` after the version (`xms-0.5.8-build155`), so
a release and builds sit side by side.

## Install

There is no installer. Unpack the archive anywhere and run the program in it,
`xms-<version>` (`xms-<version>.exe` on Windows). The folder holds:

| In the folder | What it is |
|---|---|
| `xms-<version>` | The program |
| `docs/` | This documentation, as Markdown and as HTML (`docs/html`), which **Help > Documentation** opens |
| `examples/` | The example files the examples under **File > Examples** read |
| `compounds/` | The compounds Imago ships, in the Add menu's Compounds list. See [Compounds](compounds.md) |
| `renderers/` | A note on renderer definitions: yours go in your own renderers folder, not here. See [Renderer definitions](render.md#renderer-definitions) |
| `README.md` | [About XMS \| Imago](../README.md) |

Keep the folder together: the program finds its examples, compounds and
documentation beside it. Some example files are too big for the download, or
ask for a credit beside them: when an example needs one, Imago says what it
is, where it comes from and under which licence, and offers to download it
into `examples/`.

## What it needs

- **A GPU the Viewer can draw with:** Metal on macOS, Vulkan or DirectX 12
  elsewhere (the Viewer is drawn with [wgpu](https://wgpu.rs)).
- **Linux:** the build is made against glibc 2.28, so it runs on
  distributions with glibc 2.28 or newer.
- **Export Movie** (the Viewer as an MP4): [ffmpeg](https://ffmpeg.org) on the
  `PATH`. See [Export Movie](interface.md#export-movie).
- **Arnold**, to render with it in Imago (optional): your Arnold SDK. Imago
  loads it when it runs, nothing to build. Set its folder in **File >
  Settings > Renderers** (Arnold Folder), or `$ARNOLD_PATH`. Without a
  licence, Arnold's images are watermarked. See [Rendering](render.md).
- **Rray** needs nothing: it is built in. See [Rray](rray.md).
- **Python** needs nothing: Imago ships with its own Python 3.13, in
  `python/` beside the program. See [the Python API](python-api.md).

## Build from source

```
git clone https://github.com/MartinoMadeddu/xms-imago
cd xms-imago
./build.sh          # Linux
./build-macos.sh    # macOS
build.bat           # Windows
```

Each script installs whatever the build needs and is missing, every time,
builds, and starts Imago: nothing to set up first, nothing to add. The
Python 3.13 Imago is built with is fetched once into `target/python`.

| Option | Does |
|---|---|
| `--no-run` | Builds, without starting Imago |
| `--no-build` | Only installs what is missing, without building |
| `--debug` | A debug build (`target/debug`) rather than a release build (`target/release`) |

| Platform | What it installs when missing |
|---|---|
| Linux (apt, dnf or pacman, with sudo) | A C compiler, pkg-config, curl, the ALSA, udev, X11 and xkbcommon-x11 development files, ffmpeg |
| macOS | Xcode's command line tools (their installer opens, the script waits for it), Homebrew and ffmpeg |
| Windows (winget) | Visual Studio 2022 Build Tools with the C++ workload, ffmpeg |
| All | Rust with rustup, or `rustup update stable` when it is older than Imago needs; the Python 3.13 in `ci/python.txt` (about 30 MB), into `target/python` |

By hand, with [Rust](https://rustup.rs) 1.95 or newer (`rustup update` brings
it): `cargo run --release`, with the Python 3 PyO3 finds on the machine
(`--no-default-features` for none). On Ubuntu or Debian, first:

```
sudo apt install build-essential pkg-config libasound2-dev libudev-dev libx11-dev libxkbcommon-x11-0
```

`cargo test --release` runs the tests. `cargo run -p xms-docs` makes this
documentation as HTML in `docs/html`.

## First run

Imago opens in its default layout (xms_xsi_layout): the Tools bar down the
left, the Selection bar down the right, the Viewer over the Scene Explorer,
and the Node Graph. Start with an example (**File > Examples**), then see the
[Interface](interface.md). The version you run is beside the name at the top
left: click it to copy it, for a bug report.

Imago keeps its settings (layout, theme, navigation style, recent files,
renderer folders) in its own folder: `~/.config/xms` on Linux and macOS
(`$XDG_CONFIG_HOME/xms` when that is set), `%APPDATA%\xms` on Windows. See
[Command line and environment](command-line.md#where-imago-keeps-its-settings).

## Not done yet

- No installer or system package (`.dmg`, `.msi`, `.deb`): an archive to
  unpack.
