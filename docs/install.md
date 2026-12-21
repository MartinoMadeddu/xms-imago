# Download and install

Imago runs on Linux, macOS and Windows. Download a build, or build it from
source.

## Download

<div class="downloads">
<a class="dl" data-os="windows" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>Windows</b><span>64-bit, .zip</span></a>
<a class="dl" data-os="linux" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>Linux</b><span>x86-64, .tar.gz</span></a>
<a class="dl" data-os="mac-arm" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>macOS</b><span>Apple silicon, .tar.gz</span></a>
<a class="dl" data-os="mac-intel" href="https://github.com/MartinoMadeddu/xms-imago/releases/latest"><b>macOS</b><span>Intel, .tar.gz</span></a>
</div>

The buttons download the latest release for your platform. Every build is on
the [Releases page](https://github.com/MartinoMadeddu/xms-imago/releases):

- **Releases** have a version number, such as `0.6.8`. Use these.
- **Builds** of the latest code are pre-releases named "Build N", with
  `-build<N>` in the file name.

| Platform | File |
|---|---|
| Windows, 64-bit | `xms-<version>-windows-x86_64.zip` |
| Linux, x86-64 | `xms-<version>-linux-x86_64.tar.gz` |
| macOS, Apple silicon | `xms-<version>-macos-arm64.tar.gz` |
| macOS, Intel | `xms-<version>-macos-x86_64.tar.gz` |

## Install

There is no installer. Unpack the archive anywhere and run
`xms-<version>` (`xms-<version>.exe` on Windows). Keep the folder together:
Imago finds its examples, compounds and documentation next to the program.

| In the folder | What it is |
|---|---|
| `xms-<version>` | The program |
| `docs/` | This documentation, opened by **Help > Documentation** |
| `examples/` | Files used by **File > Examples** |
| `compounds/` | The compounds Imago ships. See [Compounds](compounds.md) |
| `python/` | The Python 3.13 Imago runs scripts with |
| `README.md` | [About XMS \| Imago](../README.md) |

Some example files are too big for the download. When an example needs one,
Imago offers to download it into `examples/`.

## Requirements

| You need | For |
|---|---|
| A GPU with Metal (macOS), or Vulkan or DirectX 12 | The Viewer |
| glibc 2.28 or newer (Linux) | Running the Linux build |
| [ffmpeg](https://ffmpeg.org) on the `PATH` | [Export Movie](viewer.md#export-movie) (optional) |
| The Arnold SDK | Rendering with Arnold (optional). Set its folder in **File > Settings > Renderers**. See [Setting up Arnold](renderers.md#setting-up-arnold) |

Rray and Python are built in and need nothing extra.

## Build from source

```
git clone https://github.com/MartinoMadeddu/xms-imago
cd xms-imago
./build.sh          # Linux
./build-macos.sh    # macOS
build.bat           # Windows
```

Each script installs whatever is missing, builds Imago and starts it.

| Option | Does |
|---|---|
| `--no-run` | Builds without starting Imago |
| `--no-build` | Only installs what is missing |
| `--debug` | A debug build instead of a release build |
| `--app` | macOS: also makes `target/release/xms-imago.app` and starts Imago through it, so macOS lists it as an app (its name and icon in the Dock; screen recording and Claude's computer use can pick it). Errors still print in the terminal |

| Platform | What the script installs when missing |
|---|---|
| Linux (apt, dnf or pacman, with sudo) | A C compiler, pkg-config, curl, the ALSA, udev, X11 and xkbcommon-x11 development files, ffmpeg |
| macOS | Xcode's command line tools, Homebrew, ffmpeg |
| Windows (winget) | Visual Studio 2022 Build Tools with the C++ workload, ffmpeg |
| All | Rust (1.95 or newer), and the Python 3.13 Imago builds with, into `target/python` |

To build by hand with Rust installed, run `cargo run --release`. On Ubuntu or
Debian, install the development files first:

```
sudo apt install build-essential pkg-config libasound2-dev libudev-dev libx11-dev libxkbcommon-x11-0
```

`cargo test --release` runs the tests. `cargo run -p xms-docs` builds this
documentation as HTML in `docs/html`.

## Where Imago keeps your settings

Your layout, theme, navigation style, recent files and renderer folders are
kept in `~/.config/xms` on Linux and macOS, and `%APPDATA%\xms` on Windows.
See [Command line and environment](command-line.md#where-imago-keeps-its-settings).
