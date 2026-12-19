# mwl-shot

🇫🇷 Ce document est en anglais — lire la [version française](README.md).

[![tests](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml/badge.svg)](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml)

**MCP-compatible** (Model Context Protocol) screen capture application, written in **Rust**
to be as lightweight as possible: an AI assistant (Claude Desktop, etc.) can trigger
captures and receive the images directly.

## Overview

The app lives in the menu bar (tray) and triggers captures through the MCP tools.

(Real captures from the macOS CI runner remain downloadable as the `captures-macos-ci` artifact.)

- **Platform v1: macOS** (via `screencapture` / `osascript` / `system_profiler`, no native code required)
- **Roadmap: remaining Linux** (see below)
- **Sizes**: MCP server ≈ 0.4 MB (release); Tauri app ≈ a few MB (vs ~150-200 MB with Electron)

## Architecture (Rust workspace)

```
crates/
├── capture-core/    Library: CaptureProvider trait + per-OS providers + file output
│   ├── provider.rs      CaptureProvider contract (synchronous, Send + Sync)
│   ├── macos.rs         macOS provider (screencapture / osascript JXA / system_profiler)
│   ├── platform.rs      Platform registry (darwin supported, win32/linux next)
│   ├── output.rs        Output directory + timestamped file names
│   └── types.rs         Rect, WindowInfo, DisplayInfo, CaptureResult…
├── capture-mcp/     MCP server binary: JSON-RPC 2.0 over stdio, zero external runtime
│   ├── server.rs        Protocol loop (initialize, tools/list, tools/call, ping, JSON-RPC errors)
│   └── tools.rs         The 7 MCP tools + handlers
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
cargo test                # 24 unit tests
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
| `capture_interactive` | Interactive capture (manual on-screen selection) |
| `capture_terminal` | Returns the active terminal's scrollback as **plain text** (much lighter than an image) |
| `list_windows` | List visible windows with their identifiers |
| `list_displays` | List available displays |

Each capture returns the image as MCP content (`image/png`, base64) **and** saves it
to `~/Pictures/Captures-MCP/` (overridable via `outputDir` or the `CAPTURE_OUTPUT_DIR`
environment variable). `capture_terminal` returns the raw terminal text as MCP content
(`text`) and saves it to a `.txt` file in the same directory (`maxLines` caps the number
of returned lines, end of the scrollback). On macOS, the scrollback is read via
`osascript` (Terminal.app); on Linux, via `tmux capture-pane` when the server runs in a
tmux pane; elsewhere, the tool returns an explicit error.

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
2. **Windows** ✅ — native provider via `Windows.Graphics.Capture` (crate `windows`), registered in `platform.rs` (`capture_interactive` not supported: no native WGC picker)
3. **Linux** 🔜 — `grim` (Wayland) / `xcap` (X11) / XDG portal

To add a platform: implement `CaptureProvider` and register it in `provider_for()`.
The MCP tool contract stays identical, AI clients see no difference.
