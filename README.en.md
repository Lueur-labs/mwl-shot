<p align="center">
  <img src="mockups/logo-cadre-noir.svg" alt="mwl-shot" width="110" />
</p>

# mwl-shot

🇫🇷 Ce document est en anglais — lire la [version française](README.md).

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
[![licence](https://img.shields.io/badge/licence-GPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/langage-Rust-dea584.svg)](https://www.rust-lang.org/)
[![platforms](https://img.shields.io/badge/platforms-macOS%20%7C%20Windows%20%7C%20Linux-8a8a8a.svg)](#available-on-macos-windows-and-linux)

<p align="center">
  <img src="mockups/overlay-capture.png" alt="mwl-shot in action" width="640" />
</p>

## Why mwl-shot?

| | mwl-shot | classic Electron app |
| --- | --- | --- |
| MCP server (release binary) | **≈ 0.4 MB** (under 1 MB) | doesn't exist |
| Desktop app | **a few MB** (Tauri) | ~150–200 MB |
| Cloud / upload | **none** 🔒 | often required |
| Output format | **lossless PNG** (adjustable JPEG) | variable |

Three convictions: **Lightweight** · **Private** (100 % local) · **AI-connected** (8 MCP tools).

## Use with an AI (MCP)

The MCP server is a **standalone binary** (zero dependencies, ≈ 0.4 MB). Claude Desktop config:

```json
{
  "mcpServers": {
    "capture": {
      "command": "/usr/local/bin/capture-mcp"
    }
  }
}
```

**8 tools exposed**: `capture_screen` · `capture_window` · `capture_region` · `capture_interactive` · `capture_terminal` · `list_windows` · `list_displays` · `last_capture`

Each capture returns the image as base64 to the AI, saves it to `~/Pictures/Captures-MCP/` and copies it to the clipboard.

## 🚀 Quick start

```bash
# 1. Download the MCP binary (example: macOS arm64)
curl -LO https://github.com/Lueur-labs/mwl-shot/releases/latest/download/capture-mcp-macos-aarch64.tar.gz
tar -xzf capture-mcp-macos-aarch64.tar.gz && chmod +x capture-mcp
mv capture-mcp /usr/local/bin/

# 2. Configure Claude Desktop (see above)
# 3. Ask the AI: "capture my screen"
```

Release artifacts: `.dmg` (macOS), `.msi` (Windows), `capture-mcp` binaries (macOS/Windows/Linux).

## 🛡️ Irreversible zone masking

`masks` parameter on the 4 image capture tools: `pixelate` (16 px mosaic) or `black` (opaque).
Applied **before any output** — no original pixel kept, data unrecoverable.

## 🎬 Real demo (20–30 s)

```bash
./scripts/demo_mcp_capture.sh    # macOS, produces demo/demo-mcp-capture.mov
```

Real screen recording: MCP trigger → capture → image returned → local file.
Replayed in CI on macOS (artifact `demo-mcp-ci` from [`demo.yml`](.github/workflows/demo.yml)).

> 🎥 The `.mov` video is not embedded directly in the README (GitHub doesn't render videos in markdown). It is published as a CI artifact on each `demo` workflow run (manual or `v*` tag) and attached to GitHub releases. See the [latest release](https://github.com/Lueur-labs/mwl-shot/releases/latest) to download it.

## 🖥️ Available on macOS, Windows and Linux

| Platform | Provider |
| --- | --- |
| 🍎 **macOS** (Apple Silicon) | `screencapture` / `osascript` |
| 🪟 **Windows** (x86_64) | WGC (crate `windows`) |
| 🐧 **Linux** (x86_64) | Pure Rust: X11 (`x11rb`) + Wayland wlroots |

The Tauri app lives in the menu bar (tray) on all three OSes: global shortcut **⌘⇧4** (macOS) / **Ctrl+⇧+4** (Windows, Linux), thumbnails of the 5 latest captures, automatic clipboard copy, unified settings panel.

## 🏢 For businesses

- **Custom development** — new MCP tools, SI integration
- **White label** — rebrandable Tauri app

Contact by email (address on the Lueur-labs GitHub organization profile).

## 💙 Support the project

[GitHub Sponsors](https://github.com/sponsors/Lueur-labs) · [Patreon](https://www.patreon.com/lueur-labs)

---

📜 [GPL-3.0](LICENSE) — free software, open source, no telemetry.
📖 [Full documentation](CONTRIBUTING.md) · [Architecture](AGENTS.md) · [ADR](docs/adr/)
