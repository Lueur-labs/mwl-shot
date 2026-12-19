# mwl-shot

🇫🇷 Ce document est en anglais — lire la [version française](README.md).

<p align="center">
  <img src="mockups/logo-cadre-noir.svg" alt="mwl-shot" width="110" />
</p>

**100 % local screen capture, for humans and for AI.**
A menu-bar app (Tauri) + an **MCP** (Model Context Protocol) server in **Rust**,
designed to stay tiny and never send anything over the network.

<p align="center">
  🍎 <strong>macOS</strong> &nbsp;·&nbsp; 🪟 <strong>Windows</strong> &nbsp;·&nbsp; 🐧 <strong>Linux</strong>
</p>

<p align="center">
  <a href="https://github.com/Lueur-labs/mwl-shot/releases/latest"><strong>⬇️ Download latest release</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/Lueur-labs/mwl-shot/releases">📦 All releases</a>
</p>

[![tests](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml/badge.svg)](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml)
[![platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-8a8a8a.svg)](#multi-platform-roadmap)
[![licence](https://img.shields.io/badge/licence-GPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/langage-Rust-dea584.svg)](https://www.rust-lang.org/)

**MCP-compatible** (Model Context Protocol) screen capture application, written in **Rust**
to be as lightweight as possible: an AI assistant (Claude Desktop, etc.) can trigger
captures and receive the images directly.

## 🖥️ Available on macOS, Windows and Linux

| Platform | Status | Provider |
| --- | --- | --- |
| 🍎 **macOS** (Apple Silicon) | ✅ | `screencapture` / `osascript` |
| 🪟 **Windows** (x86_64) | ✅ | WGC (crate `windows`) |
| 🐧 **Linux** (x86_64) | ✅ | Pure Rust: X11 via `x11rb`, Wayland wlroots via `zwlr_screencopy_manager_v1` |

The Tauri app lives in the menu bar (tray) on all three OSes, with the global shortcut
**⌘⇧4** (macOS) / **Ctrl+⇧+4** (Windows, Linux), thumbnails of the 5 latest captures
and automatic clipboard copy.

## Overview

The app lives in the menu bar (tray) and triggers captures through the MCP tools.

(Real captures from the macOS CI runner remain downloadable as the `captures-macos-ci` artifact.)

- **Platforms: macOS, Windows and Linux** — macOS via `screencapture` / `osascript` / `system_profiler`, Windows via WGC (crate `windows`), Linux native pure Rust (`x11rb` + `wayland-client`) (see below)
- **Sizes**: MCP server ≈ 0.4 MB (release); Tauri app ≈ a few MB (vs ~150-200 MB with Electron)

## Architecture (Rust workspace)

```
crates/
├── capture-core/    Library: CaptureProvider trait + per-OS providers + file output
│   ├── provider.rs      CaptureProvider contract (synchronous, Send + Sync)
│   ├── macos.rs         macOS provider (screencapture / osascript JXA / system_profiler)
│   ├── windows.rs       Windows provider (WGC, crate windows)
│   ├── linux.rs         Linux provider, pure Rust (x11rb for X11 + wayland-client for wlroots)
│   ├── platform.rs      Platform registry (macOS, Windows and Linux registered)
│   ├── output.rs        Output directory + timestamped file names
│   └── types.rs         Rect, WindowInfo, DisplayInfo, CaptureResult…
├── capture-mcp/     MCP server binary: JSON-RPC 2.0 over stdio, zero external runtime
│   ├── server.rs        Protocol loop (initialize, tools/list, tools/call, ping, JSON-RPC errors)
│   └── tools.rs         The 8 MCP tools + handlers
└── capture-app/     Tauri desktop app (window + tray), shares capture-core
    └── frontend/    Minimal UI (vanilla JS, window.__TAURI__)
```

`default-members` = `capture-core` + `capture-mcp`: `cargo build` and `cargo test` at the
root only build the core and the server (the Tauri app requires desktop system libraries,
present natively on macOS).

## Prerequisites

- Rust (`rustup`, stable toolchain)
- macOS (v1) for real captures — `screencapture` and `osascript` ship with the system
- For the UI: Tauri CLI (`cargo install tauri-cli` or `npm i -g @tauri-apps/cli`)

## Build & tests

```bash
cargo build --release     # core + MCP server
cargo test                # 98 unit tests (capture-core + capture-mcp)
```

Tests run **automatically** on every push/PR to `main`
(workflow `.github/workflows/tests.yml`, ubuntu runner: `cargo test` + release build of the MCP server).

To test **real captures on macOS** (outside CI, on a Mac):

```bash
./scripts/test_capture_macos.sh
```

## Download (GitHub releases)

Each release (tag `v*`) publishes its artifacts on
[the release page](https://github.com/Lueur-labs/mwl-shot/releases/latest):

| Artifact | Content | Platform | Architecture |
| --- | --- | --- | --- |
| `mwl-shot_*_aarch64.dmg` | desktop app (installer) | macOS | arm64 (Apple Silicon) |
| `mwl-shot_*_x64*.msi` | desktop app (installer) | Windows | x86_64 |
| `capture-mcp-macos-aarch64.tar.gz` | standalone MCP server | macOS | arm64 (Apple Silicon) |
| `capture-mcp-windows-x86_64.zip` | standalone MCP server | Windows | x86_64 |
| `capture-mcp-linux-x86_64.tar.gz` | standalone MCP server | Linux | x86_64 |

Direct download of the MCP server (Linux example):

```bash
curl -LO https://github.com/Lueur-labs/mwl-shot/releases/latest/download/capture-mcp-linux-x86_64.tar.gz
```

## Using it as an MCP server (AI)

The MCP server is a **self-contained binary** (no external runtime, ≈ 0.4 MB in release).
Two ways to get it:

```bash
# 1. Prebuilt binary published in every release (recommended, no compilation needed)
curl -LO https://github.com/Lueur-labs/mwl-shot/releases/latest/download/capture-mcp-macos-aarch64.tar.gz
tar -xzf capture-mcp-macos-aarch64.tar.gz
chmod +x capture-mcp
mv capture-mcp /usr/local/bin/capture-mcp   # any directory on your PATH

# 2. Build from source
cargo run --release -p capture-mcp    # MCP server on stdio
```

Configuration for Claude Desktop (`~/Library/Application Support/Claude/claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "capture": {
      "command": "/usr/local/bin/capture-mcp"
    }
  }
}
```

(or `/ABSOLUTE/PATH/capture-mcp/target/release/capture-mcp` after a local build)

The MCP server is a self-contained binary (no Node dependency): it speaks JSON-RPC 2.0
over stdio, one message per line.

### Exposed tools

| Tool | Description |
| --- | --- |
| `capture_screen` | Capture the full screen (or a given display via `display`) |
| `capture_window` | Capture a window via its `windowId` |
| `capture_region` | Capture a region `{x, y, width, height}` |
| `capture_interactive` | Interactive capture (manual on-screen selection: `screencapture -i` on macOS, region picker then `capture_region` on Windows/Linux — see ADR 0008) |
| `capture_terminal` | Returns the active terminal's scrollback as **plain text** (much lighter than an image) |
| `list_windows` | List visible windows with their identifiers |
| `list_displays` | List available displays |
| `last_capture` | Returns the most recent saved capture (path + PNG image), to resume where you left off |

Each capture returns the image as MCP content (`image/png`, base64) **and** saves it
to `~/Pictures/Captures-MCP/` (overridable via `outputDir` or the `CAPTURE_OUTPUT_DIR`
environment variable), **and copies it to the system clipboard** for a direct paste
(⌘V / Ctrl+V), including in an AI conversation. If the platform does not provide this
copy, the file capture remains valid and the MCP response notes it without error.
`capture_terminal` returns the raw terminal text as MCP content
(`text`) and saves it to a `.txt` file in the same directory (`maxLines` caps the number
of returned lines, end of the scrollback). On macOS, the scrollback is read via
`osascript` (Terminal.app); on Linux, via `tmux capture-pane` when the server runs in a
tmux pane; elsewhere, the tool returns an explicit error. `last_capture` re-reads this
folder to return the most recent capture (path + PNG image); if none is there, the tool
returns an explicit error.

By default, the output format is **lossless PNG** (`image/png`). The four capture tools
accept two optional parameters: `format` (`png` or `jpeg`) and `quality` (integer 1–100,
default 80, JPEG only). With `format: "jpeg"`, the capture is saved as `.jpg` (lighter
file, lossy compression) and returned as `image/jpeg`.


### Irreversible masking of regions

The four image capture tools (`capture_screen`, `capture_window`, `capture_region`,
`capture_interactive`) accept an optional `masks` parameter: an array of regions
`{x, y, width, height, mode}`, in pixels of the captured image (origin at the top left).
Two modes: `pixelate` (irreversible mosaic in 16 px blocks, each block reduced to its
average color) and `black` (opaque black).

Masking is applied **before any output**: the written file, the base64 MCP return and the
clipboard copy all derive from the same already-masked file. **No original pixel of a
masked region is kept**, and no parameter allowing to reconstruct them is stored (see
`docs/audit-floutage-non-reversibilite.md` and ADR 0008). Regions are clamped to the image
bounds; a region outside the image is ignored.

```json
{
  "masks": [
    { "x": 100, "y": 200, "width": 300, "height": 80, "mode": "pixelate" },
    { "x": 0, "y": 0, "width": 200, "height": 40, "mode": "black" }
  ]
}
```

## Real demo (20 to 30 seconds)

```bash
./scripts/demo_mcp_capture.sh          # on macOS, requires the "Screen Recording" permission
```

Produces `demo/demo-mcp-capture.mov`: a **real screen recording** (not a mockup) of 20 to 30 s
showing, in order: a capture triggered from an MCP client (the JSON-RPC
`initialize` → `tools/list` → `tools/call capture_screen` exchange over stdio, as an AI would
do), the screen capture itself, the returned image (base64-decoded, then opened), and its local
save in `~/Pictures/Captures-MCP/` (listed, then opened in Finder).
The [`demo.yml`](.github/workflows/demo.yml) workflow (manual dispatch or `v*` tag) replays this
demo on a macOS runner and publishes the video as the `demo-mcp-ci` artifact.

## Running the app (Tauri UI)

Without compiling: download the `.dmg` (macOS) or `.msi` (Windows) published in the
[latest release](https://github.com/Lueur-labs/mwl-shot/releases/latest) (see the table
above). Or from source:

```bash
cargo tauri dev        # development mode
cargo tauri build      # app + dmg (macOS), see below for outputs
```

Bundling is enabled (`bundle.active`) and targets `app` + `dmg`, with the icon set
`crates/capture-app/icons/` (derived from `mockups/logo-cadre-noir.svg`). Expected outputs on macOS:

```
target/release/bundle/macos/mwl-shot.app
target/release/bundle/dmg/mwl-shot_0.1.0_<arch>.dmg
```

The `.dmg` is only produced on macOS; CI builds it in the `bundle-macos` job and publishes
it as an artifact. To sign and notarize, set `bundle.macOS.signingIdentity` and the
`APPLE_CERTIFICATE`, `APPLE_SIGNING_IDENTITY`, then `APPLE_ID` / `APPLE_PASSWORD` / `APPLE_TEAM_ID`
environment variables (otherwise the app is ad-hoc signed and Gatekeeper blocks it on another machine).

The app starts in the menu bar (tray). "Capture screen" takes a full-screen capture
directly, without a full-screen overlay; window or region captures go through the MCP
tools (`capture_window`, `capture_region`).

## Multi-platform roadmap

The `CaptureProvider` trait isolates all OS-specific logic:

1. **macOS** ✅ — `screencapture` / `osascript` (done)
2. **Windows** ✅ — native provider via `Windows.Graphics.Capture` (crate `windows`), registered in `platform.rs`. `capture_interactive`: WinForms selection overlay (embedded PowerShell script) returns the region, captured via `capture_region` (ref. ADR 0008)
3. **Linux** ✅ — pure-Rust native provider (`x11rb` for X11; `wayland-client` + `zwlr_screencopy_manager_v1` for wlroots Wayland), registered in `platform.rs` (ref. ADR 0002). `capture_interactive`: external picker `slop` (X11) / `slurp` (Wayland), then `capture_region` (ref. ADR 0008)

To add a platform: implement `CaptureProvider` and register it in `provider_for()`.
The MCP tool contract stays identical, AI clients see no difference.

Remaining limitations:

- **Non-wlroots Wayland** (GNOME, KDE native): no `zwlr_screencopy_manager_v1`, capture
  returns an explicit error (XDG portal considered, rejected for now — ADR 0002) ;
- **`capture_window` / `list_windows`**: X11 only (Wayland has no standard window list) ;
- **`capture_interactive` on Linux** requires `slop` (X11) or `slurp` (Wayland) to be
  installed; otherwise the tool returns an explicit error pointing to `capture_region` ;
- a **region spanning several screens** is cropped to the screen containing its origin
  (same behavior as `capture_region`).
