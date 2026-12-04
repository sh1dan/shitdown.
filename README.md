<div align="center">
  <p>
    <h1>
      <a href="https://github.com/sh1dan/shitdown.">
        <img src="assets/favicon.svg" alt="shitdown." width="96" height="96" />
      </a>
      <br />
      shitdown.
    </h1>
    <h4>capture. edit. share. — Fast, native Rust screenshot software with direct upload to <a href="https://shitdown.cc">shitdown.cc</a>.</h4>
  </p>
  <p>
    <a href="https://github.com/sh1dan/shitdown./actions/workflows/Linux-pack.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/sh1dan/shitdown%2E/Linux-pack.yml?branch=main&label=gnu%2Flinux" alt="GNU/Linux Build Status" />
    </a>
    <a href="https://github.com/sh1dan/shitdown./actions/workflows/Windows-pack.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/sh1dan/shitdown%2E/Windows-pack.yml?branch=main&label=windows" alt="Windows Build Status" />
    </a>
    <a href="https://github.com/sh1dan/shitdown./actions/workflows/MacOS-pack.yml">
      <img src="https://img.shields.io/github/actions/workflow/status/sh1dan/shitdown%2E/MacOS-pack.yml?branch=main&label=macos" alt="macOS Build Status" />
    </a>
    <a href="https://github.com/sh1dan/shitdown./releases">
      <img src="https://img.shields.io/github/v/release/sh1dan/shitdown%2E" alt="Latest Release" />
    </a>
    <a href="https://github.com/sh1dan/shitdown./releases">
      <img src="https://img.shields.io/github/downloads/sh1dan/shitdown%2E/total" alt="Total Downloads" />
    </a>
    <a href="https://github.com/sh1dan/shitdown./blob/main/LICENSE">
      <img src="https://img.shields.io/github/license/sh1dan/shitdown%2E" alt="License" />
    </a>
    <a href="https://shitdown.cc">
      <img src="https://img.shields.io/badge/upload-shitdown.cc-%23caff40" alt="shitdown.cc" />
    </a>
  </p>
</div>

## Index

- [Features](#features)
- [Usage](#usage)
  - [CLI examples](#cli-examples)
  - [Config file](#config-file)
- [Keyboard Shortcuts](#keyboard-shortcuts)
  - [Local](#local)
  - [Global](#global)
- [Installation](#installation)
  - [Windows](#windows)
  - [macOS](#macos)
  - [Linux](#linux)
- [Compilation](#compilation)
  - [Dependencies](#dependencies)
  - [Build & Test](#build--test)
- [Privacy & Security](#privacy--security)
- [License](#license)

## Features

- **Zero-overhead tray-first design** — runs silently in the system tray at **0% idle CPU/GPU**; wakes in `<2 ms` on <kbd>Print Screen</kbd> or tray click with zero white/black screen flash.
- **Full in-app screenshot editor** — Pencil, Line, Arrow, Hollow Rectangle, Filled Rectangle, Circle, Marker, transparent multi-line Inline Text, auto-incrementing Circle Counter, Pixelate, Invert, and Move, with full Undo/Redo and layer ordering.
- **Unredacter-proof Pixelate** — secure fringe pseudo-pixelation that never reads interior pixels (with optional classic blur/pixelate mode in settings) and live GPU partial-texture preview while dragging.
- **Customizable appearance** — circular Hue + SV color wheel, customizable UI accent & contrast colors, preset color ring, backdrop opacity, alignment grid, magnifier loupe, and selectable toolbar buttons.
- **Pin to Screen** — float any number of zoomable, always-on-top screenshot windows over your workspace.
- **Direct upload to [`shitdown.cc`](https://shitdown.cc)** — copies the short link to your clipboard automatically and saves every upload + deletion link in **Upload History**.
- **Cross-platform & CLI-scriptable** — native Rust binaries for Windows, macOS (Apple Silicon & Intel), and Linux with full CLI flag parity (`gui`, `full`, `screen`, `launcher`, `config`).

## Usage

Launching `shitdown` without arguments starts it silently in the background with a system tray icon.

- **Left-click** the tray icon or press <kbd>Print Screen</kbd> to capture immediately.
- **Right-click** the tray icon for the full menu: `Take Screenshot`, `Open Launcher`, `Upload History`, `Open Save Path`, `Configuration`, `About`, `Quit`.

### CLI examples

- Capture with GUI:

  ```shell
  shitdown gui
  ```

- Capture with GUI and custom save path:

  ```shell
  shitdown gui -p ~/Pictures/captures
  ```

- Capture with GUI after a 2-second delay (useful for hover menus/tooltips):

  ```shell
  shitdown gui -d 2000
  ```

- Capture a specific region (`WxH+x+y`) and upload directly to `shitdown.cc`:

  ```shell
  shitdown gui --region 800x600+100+100 --upload
  ```

- Fullscreen capture (no GUI) saved to a custom directory after 5 seconds:

  ```shell
  shitdown full -p ~/Pictures/captures -d 5000
  ```

- Fullscreen capture copied to clipboard and saved to disk:

  ```shell
  shitdown full -c -p ~/Pictures/captures
  ```

- Capture screen 0 and output raw PNG bytes to `stdout`:

  ```shell
  shitdown screen -n 0 -r > capture.png
  ```

- Open the Capture Launcher or Configuration window directly:

  ```shell
  shitdown launcher
  shitdown config
  ```

### Config file

Settings and upload history are stored as JSON:

- **Windows**: `%APPDATA%\shitdown\settings.json`
- **macOS / Linux**: `~/.config/shitdown/settings.json`

You can also export, import, or reset your configuration from **Configuration → General → Configuration File**.

## Keyboard Shortcuts

### Local

Available while the capture overlay is active:

| Keys | Description |
| --- | --- |
| <kbd>P</kbd> | Set the Pencil as paint tool |
| <kbd>D</kbd> | Set the Line as paint tool |
| <kbd>A</kbd> | Set the Arrow as paint tool |
| <kbd>S</kbd> | Set Selection (hollow rectangle) as paint tool |
| <kbd>R</kbd> | Set the Filled Rectangle as paint tool |
| <kbd>C</kbd> | Set the Circle as paint tool |
| <kbd>M</kbd> | Set the Marker as paint tool |
| <kbd>T</kbd> | Add transparent multi-line Text to your capture |
| <kbd>N</kbd> | Add an autoincrementing Circle Counter bubble |
| <kbd>B</kbd> | Set Pixelate as the paint tool |
| <kbd>I</kbd> | Set Inverter as the paint tool |
| <kbd>V</kbd> / <kbd>Ctrl</kbd>+<kbd>M</kbd> | Move selection area or drawn objects |
| <kbd>←</kbd>, <kbd>↓</kbd>, <kbd>↑</kbd>, <kbd>→</kbd> | Move selection 1px |
| <kbd>Shift</kbd> + <kbd>←</kbd>, <kbd>↓</kbd>, <kbd>↑</kbd>, <kbd>→</kbd> | Resize selection 1px |
| <kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>←</kbd>, <kbd>↓</kbd>, <kbd>↑</kbd>, <kbd>→</kbd> | Symmetrically resize selection 2px |
| <kbd>Esc</kbd> / <kbd>Ctrl</kbd>+<kbd>Q</kbd> | Quit capture |
| <kbd>Ctrl</kbd>+<kbd>A</kbd> | Select entire screen |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> | Copy selection to clipboard |
| <kbd>Ctrl</kbd>+<kbd>S</kbd> | Save screenshot to a file (`PNG`, `JPEG`, `BMP`) |
| <kbd>Ctrl</kbd>+<kbd>U</kbd> / <kbd>Return</kbd> | Upload selection to `shitdown.cc` |
| <kbd>Ctrl</kbd>+<kbd>O</kbd> | Open capture with another app |
| <kbd>Ctrl</kbd>+<kbd>P</kbd> | Pin selection on the desktop |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> | Undo the last modification |
| <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd> | Redo the next modification |
| <kbd>Ctrl</kbd>+<kbd>Backspace</kbd> | Cancel current selection |
| <kbd>Ctrl</kbd>+<kbd>Return</kbd> | Commit text in text area |
| <kbd>Del</kbd> | Delete selected annotation (or undo last) |
| <kbd>Space</kbd> | Toggle left side panel (tool size, color wheel, grid, layer list) |
| <kbd>G</kbd> | Grab pixel color from the screen (eyedropper) |
| Right Click | Show floating radial color wheel |
| Mouse Wheel / <kbd>+</kbd> <kbd>-</kbd> | Change tool thickness |
| <kbd>Ctrl</kbd> + draw *Line* / *Arrow* | Snap to 45° increments |
| <kbd>Ctrl</kbd> + draw *Rectangle* / *Circle* | Lock 1:1 aspect ratio |
| <kbd>Shift</kbd> + drag selection handle | Mirror resize around center |

### Global

- **Windows / Linux**: <kbd>Print Screen</kbd> — capture screen from anywhere.
- **macOS**: <kbd>⌘ Command</kbd> + <kbd>Shift</kbd> + <kbd>X</kbd> — capture screen from anywhere.

## Installation

Prebuilt binaries for every platform are published on the [**Releases**](https://github.com/sh1dan/shitdown./releases) page with `SHA256SUMS.txt`.

### Windows

- **Installer (recommended)**: download **`shitdown-setup-x86_64.exe`** from [Releases](https://github.com/sh1dan/shitdown./releases) and run it (includes Start Menu shortcut, optional startup autolaunch, and clean uninstaller).
- **Portable**: download **`shitdown-windows-x86_64.zip`**, extract, and run `shitdown.exe`.

### macOS

1. Download the `.dmg` installer for your Mac from [Releases](https://github.com/sh1dan/shitdown./releases):
   - **Apple Silicon (M1/M2/M3/M4)**: `shitdown-macos-arm64.dmg`
   - **Intel Mac**: `shitdown-macos-x86_64.dmg`
2. Open the `.dmg` and drag **`shitdown.app`** into **Applications**.
3. Because the release is not Apple-notarized yet, clear the download quarantine once in Terminal (or click **Open Anyway** in *System Settings → Privacy & Security*):

   ```shell
   xattr -cr /Applications/shitdown.app
   ```

4. Grant **Screen Recording** permission in *System Settings → Privacy & Security → Screen Recording*.

### Linux

- **Debian / Ubuntu**: download **`shitdown-linux-x86_64.deb`** and install with:

  ```shell
  sudo apt install ./shitdown-linux-x86_64.deb
  ```

- **Portable tarball**: download **`shitdown-linux-x86_64.tar.gz`**, extract, and move `shitdown` to `/usr/local/bin/`.

## Compilation

### Dependencies

- **Rust toolchain** (edition 2024 / `rustc 1.85+` via [rustup](https://rustup.rs/))
- **Windows / macOS**: no extra system packages required.
- **Linux (Debian / Ubuntu)**:

  ```shell
  sudo apt-get install -y pkg-config libgtk-3-dev libxcb-shape0-dev libxcb-xfixes0-dev \
    libxdo-dev libpipewire-0.3-dev libclang-dev libayatana-appindicator3-dev \
    libgbm-dev libegl1-mesa-dev
  ```

- **Linux (Fedora)**:

  ```shell
  sudo dnf install -y pkgconf-pkg-config gtk3-devel libxcb-devel xdotool-devel \
    pipewire-devel clang-devel libappindicator-gtk3-devel
  ```

- **Linux (Arch)**:

  ```shell
  sudo pacman -S --needed pkgconf gtk3 libxcb xdotool pipewire clang libayatana-appindicator
  ```

### Build & Test

```shell
git clone https://github.com/sh1dan/shitdown..git shitdown
cd shitdown
cargo test --workspace --all-targets
cargo build --release
```

The optimized binary is written to `target/release/shitdown` (`target\release\shitdown.exe` on Windows).

## Privacy & Security

- **Zero telemetry** — no analytics, crash reporting servers, or background network calls unless you explicitly click **Upload**.
- **Unredacter-proof Pixelate** — default pseudo-pixelation samples only the 1px outer fringe and never reads the pixels inside the redacted rectangle (verified by automated differential tests).
- **Strict upload validation** — uploads go exclusively over HTTPS to `https://shitdown.cc` with redirect disabled and response URL validation; original local filenames are never sent.

## License

`shitdown.` is licensed under the **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)**. See [LICENSE](LICENSE) for details.
