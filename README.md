# Capture MCP

[![tests](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml/badge.svg)](https://github.com/Lueur-labs/mwl-shot/actions/workflows/tests.yml)

Application de capture d'écran **compatible MCP** (Model Context Protocol), écrite en **Rust**
pour être la plus légère possible : un assistant IA (Claude Desktop, etc.) peut déclencher des
captures et recevoir les images directement.

## Aperçu

Interface (overlay de capture plein écran) :

![Interface de l'app — overlay de capture](mockups/app-mockup.png)

Vraies captures produites par la CI sur un runner macOS (job `capture-macos`, via `screencapture`) :

![Capture plein écran réelle — runner macOS CI](mockups/capture-ecran-ci.png)

![Capture de zone 200×120 réelle — runner macOS CI](mockups/capture-zone-ci.png)

- **Plateforme v1 : macOS** (via `screencapture` / `osascript` / `system_profiler`, aucun code natif requis)
- **Roadmap : Windows, puis Linux** (voir ci-dessous)
- **Tailles** : serveur MCP ≈ 0,4 Mo (release) ; app Tauri ≈ quelques Mo (contre ~150-200 Mo en Electron)

## Architecture (workspace Rust)

```
crates/
├── capture-core/    Bibliothèque : trait CaptureProvider + providers par OS + sortie fichiers
│   ├── provider.rs      Contrat CaptureProvider (synchrone, Send + Sync)
│   ├── macos.rs         Provider macOS (screencapture / osascript JXA / system_profiler)
│   ├── platform.rs      Registre des plateformes (darwin supporté, win32/linux ensuite)
│   ├── output.rs        Dossier de sortie + noms de fichiers horodatés
│   └── types.rs         Rect, WindowInfo, DisplayInfo, CaptureResult…
├── capture-mcp/     Binaire serveur MCP : JSON-RPC 2.0 over stdio, zéro runtime externe
│   ├── server.rs        Boucle protocole (initialize, tools/list, tools/call, ping, erreurs JSON-RPC)
│   └── tools.rs         Les 6 outils MCP + handlers
└── capture-app/     Application de bureau Tauri (fenêtre + tray), partage capture-core
    └── frontend/    UI minimale (vanilla JS, window.__TAURI__)
```

`default-members` = `capture-core` + `capture-mcp` : `cargo build` / `cargo test` à la racine
ne compilent que le cœur et le serveur (l'app Tauri demande les libs système d'un bureau,
présentes nativement sur macOS).

## Prérequis

- Rust (`rustup`, toolchain stable)
- macOS (v1) pour les captures réelles — `screencapture` et `osascript` sont fournis par le système
- Pour l'UI : Tauri CLI (`cargo install tauri-cli` ou `npm i -g @tauri-apps/cli`)

## Build & tests

```bash
cargo build --release     # cœur + serveur MCP
cargo test                # 24 tests unitaires
```

Les tests tournent **automatiquement** à chaque push/PR sur `main`
(workflow `.github/workflows/tests.yml`, runner ubuntu : `cargo test` + build release du serveur MCP).

Pour tester les **vraies captures sur macOS** (hors CI, sur un Mac) :

```bash
./scripts/test_capture_macos.sh
```

## Utiliser comme serveur MCP (IA)

```bash
cargo run --release -p capture-mcp    # serveur MCP en stdio
```

Configuration pour Claude Desktop (`~/Library/Application Support/Claude/claude_desktop_config.json`) :

```json
{
  "mcpServers": {
    "capture": {
      "command": "/CHEMIN/ABSOLU/capture-mcp/target/release/capture-mcp"
    }
  }
}
```

Le serveur MCP est un binaire autonome (aucune dépendance Node) : il parle JSON-RPC 2.0
sur stdio, un message par ligne.

### Outils exposés

| Outil | Description |
| --- | --- |
| `capture_screen` | Capture l'écran complet (ou un écran donné via `display`) |
| `capture_window` | Capture une fenêtre via son `windowId` |
| `capture_region` | Capture une zone `{x, y, width, height}` |
| `capture_interactive` | Capture interactive (sélection manuelle à l'écran) |
| `list_windows` | Liste les fenêtres visibles avec leurs identifiants |
| `list_displays` | Liste les écrans disponibles |

Chaque capture renvoie l'image en contenu MCP (`image/png`, base64) **et** l'enregistre
dans `~/Pictures/Captures-MCP/` (surchargeable via `outputDir` ou la variable
d'environnement `CAPTURE_OUTPUT_DIR`).

## Lancer l'application (UI Tauri)

```bash
cargo tauri dev        # mode développement
cargo tauri build      # binaire + packagage (dmg sur macOS)
```

L'app démarre dans la barre de menu (tray). « Ouvrir la capture » prend une capture
plein écran (servant de fond) puis affiche l'**overlay transparent plein écran** :
sélection en pointillés, détection des zones, modes Sélection / Fenêtre / Écran.
`Échap` ou « Annuler » masque l'overlay.

## Roadmap multi-plateforme

Le trait `CaptureProvider` isole toute la logique spécifique à l'OS :

1. **macOS** ✅ — `screencapture` / `osascript` (fait)
2. **Windows** 🔜 — provider natif via `Windows.Graphics.Capture` (crate `windows`), enregistré dans `platform.rs`
3. **Linux** 🔜 — `grim` (Wayland) / `xcap` (X11) / portail XDG

Pour ajouter une plateforme : implémenter `CaptureProvider` et l'ajouter à `provider_for()`.
Le contrat des outils MCP reste identique, les clients IA ne voient aucune différence.
