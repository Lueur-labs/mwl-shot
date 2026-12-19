<p align="center">
  <img src="mockups/logo-cadre-noir.svg" alt="mwl-shot" width="110" />
</p>

# mwl-shot

🇬🇧 This document is in French — read the [English version](README.en.md).

**Capture d'écran 100 % locale, pour les humains et pour les IA.**
Une app de barre de menu (Tauri) + un serveur **MCP** (Model Context Protocol) en **Rust**,
conçus pour rester minuscules et ne jamais rien envoyer sur le réseau.

<p align="center">
  🍎 <strong>macOS</strong> &nbsp;·&nbsp; 🪟 <strong>Windows</strong> &nbsp;·&nbsp; 🐧 <strong>Linux</strong>
</p>

<p align="center">
  <a href="https://github.com/Lueur-labs/mwl-shot/releases/latest"><strong>⬇️ Télécharger la dernière release</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/Lueur-labs/mwl-shot/releases">📦 Toutes les releases</a>
</p>

[![tests](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml/badge.svg)](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml)
[![licence](https://img.shields.io/badge/licence-GPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/langage-Rust-dea584.svg)](https://www.rust-lang.org/)
[![plateformes](https://img.shields.io/badge/plateformes-macOS%20%7C%20Windows%20%7C%20Linux-8a8a8a.svg)](#disponible-sur-macos-windows-et-linux)

<p align="center">
  <img src="mockups/overlay-capture.png" alt="Capture de mwl-shot en action" width="640" />
</p>

## Pourquoi mwl-shot ?

| | mwl-shot | app Electron classique |
| --- | --- | --- |
| Serveur MCP (binaire release) | **≈ 0,4 Mo** (moins d'1 Mo) | n'existe pas |
| App de bureau | **quelques Mo** (Tauri) | ~150–200 Mo |
| Cloud / téléversement | **aucun** 🔒 | souvent requis |
| Format de sortie | **PNG sans perte** (JPEG réglable) | variable |

Trois convictions : **Léger** · **Privé** (100 % local) · **Connecté aux IA** (8 outils MCP).

## Utiliser avec une IA (MCP)

Le serveur MCP est un **binaire autonome** (zéro dépendance, ≈ 0,4 Mo). Configuration Claude Desktop :

```json
{
  "mcpServers": {
    "capture": {
      "command": "/usr/local/bin/capture-mcp"
    }
  }
}
```

**8 outils exposés** : `capture_screen` · `capture_window` · `capture_region` · `capture_interactive` · `capture_terminal` · `list_windows` · `list_displays` · `last_capture`

Chaque capture renvoie l'image en base64 à l'IA, l'enregistre dans `~/Pictures/Captures-MCP/` et la copie dans le presse-papiers.

## 🚀 Démarrage rapide

```bash
# 1. Télécharger le binaire MCP (exemple macOS arm64)
curl -LO https://github.com/Lueur-labs/mwl-shot/releases/latest/download/capture-mcp-macos-aarch64.tar.gz
tar -xzf capture-mcp-macos-aarch64.tar.gz && chmod +x capture-mcp
mv capture-mcp /usr/local/bin/

# 2. Configurer Claude Desktop (voir ci-dessus)
# 3. Demander à l'IA : « capture mon écran »
```

Artefacts publiés par release : `.dmg` (macOS), `.msi` (Windows), `.deb` + `.AppImage` (Linux), binaires `capture-mcp` (macOS/Windows/Linux), GIF animé de la démo.

## 🛡️ Masquage irréversible de zones

Paramètre `masks` sur les 4 outils de capture image : `pixelate` (mosaïque 16 px) ou `black` (noir opaque).
Appliqué **avant toute sortie** — aucun pixel d'origine conservé, données irrécupérables.

## 🎬 Démo réelle (20–30 s)

<p align="center">
  <img src="mockups/overlay-capture.png" alt="Capture d'écran générée par mwl-shot" width="480" />
</p>

**mwl-shot en action** : une IA demande « capture mon écran », le serveur MCP déclenche la capture localement, renvoie l'image en base64 et l'enregistre sur le disque — le tout sans aucun appel réseau.

Un **GIF animé** de ce flux complet (20–30 s, filmé en conditions réelles sur macOS) est généré en CI par le workflow [`demo.yml`](.github/workflows/demo.yml) et publié dans chaque release GitHub :

```text
releases/latest/download/demo-mcp-capture.gif
```

Pour le rejouer vous-même sur macOS : `./scripts/demo_mcp_capture.sh`

## 🖥️ Disponible sur macOS, Windows et Linux

| Plateforme | Provider |
| --- | --- |
| 🍎 **macOS** (Apple Silicon) | `screencapture` / `osascript` |
| 🪟 **Windows** (x86_64) | WGC (crate `windows`) |
| 🐧 **Linux** (x86_64) | Pur Rust : X11 (`x11rb`) + Wayland wlroots |

L'app Tauri vit dans la barre de menu (tray) sur les trois OS : raccourci global **⌘⇧4** (macOS) / **Ctrl+⇧+4** (Windows, Linux), miniatures des 5 dernières captures, copie auto presse-papiers, panneau de réglages unifié.

## 🏢 Pour les entreprises

- **Développement sur mesure** — nouveaux outils MCP, intégration SI
- **Marque blanche** — app Tauri rebrandable

Contact par email (adresse sur le profil GitHub de l'organisation Lueur-labs).

## 💙 Soutenir le projet

[GitHub Sponsors](https://github.com/sponsors/Lueur-labs) · [Patreon](https://www.patreon.com/lueur-labs)

---

📜 [GPL-3.0](LICENSE) — logiciel libre, sources ouvertes, aucune télémétrie.
📖 [Documentation complète](CONTRIBUTING.md) · [Architecture](AGENTS.md) · [ADR](docs/adr/)
