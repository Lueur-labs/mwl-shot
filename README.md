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
[![plateformes](https://img.shields.io/badge/plateformes-macOS%20%7C%20Windows%20%7C%20Linux-8a8a8a.svg)](#roadmap-multi-plateforme)

<p align="center">
  <img src="mockups/overlay-capture.png" alt="Overlay de capture de mwl-shot" width="640" />
</p>

## Pourquoi mwl-shot ?

| | mwl-shot | app Electron classique |
| --- | --- | --- |
| Serveur MCP (binaire release) | **≈ 0,4 Mo** (moins d'1 Mo) | n'existe pas |
| App de bureau | **quelques Mo** (Tauri) | ~150–200 Mo |
| Cloud / téléversement | **aucun** | souvent requis |
| Format de sortie | **PNG sans perte** (JPEG réglable en option), sur votre machine | variable |

Trois convictions :

- **Léger.** Le serveur MCP est un binaire autonome en Rust, sans runtime embarqué :
  ≈ 0,4 Mo en release. L'app Tauri pèse quelques Mo, contre ~150–200 Mo pour une app
  Electron équivalente.
- **Privé.** 100 % local : aucun service cloud, aucun compte, aucun téléversement.
  Les captures restent sur votre machine (`~/Pictures/Captures-MCP/`), en PNG sans perte.
  L'[audit de non-réversibilité du floutage](docs/audit-floutage-non-reversibilite.md)
  consigne l'état du masquage et les règles à suivre si un floutage est ajouté un jour.
- **Connecté aux IA.** Le serveur MCP expose 8 outils utilisables par Claude Desktop,
  Hermès ou tout client MCP : l'IA déclenche la capture et reçoit l'image directement
  en base64, sans passer par un service externe.

## 🖥️ Disponible sur macOS, Windows et Linux

| Plateforme | Statut | Provider |
| --- | --- | --- |
| 🍎 **macOS** (Apple Silicon) | ✅ | `screencapture` / `osascript` |
| 🪟 **Windows** (x86_64) | ✅ | WGC (crate `windows`) |
| 🐧 **Linux** (x86_64) | ✅ | Pur Rust : X11 via `x11rb`, Wayland wlroots via `zwlr_screencopy_manager_v1` |

L'app Tauri vit dans la barre de menu (tray) sur les trois OS, avec le raccourci global
**⌘⇧4** (macOS) / **Ctrl+⇧+4** (Windows, Linux), les miniatures des 5 dernières captures
et la copie automatique dans le presse-papiers.

## Télécharger (releases GitHub)

Chaque release (tag `v*`) publie ses artefacts sur
[la page de la release](https://github.com/Lueur-labs/mwl-shot/releases/latest) :

| Artefact | Contenu | Plateforme | Architecture |
| --- | --- | --- | --- |
| `mwl-shot_*_aarch64.dmg` | app de bureau (installateur) | macOS | arm64 (Apple Silicon) |
| `mwl-shot_*_x64*.msi` | app de bureau (installateur) | Windows | x86_64 |
| `capture-mcp-macos-aarch64.tar.gz` | serveur MCP autonome | macOS | arm64 (Apple Silicon) |
| `capture-mcp-windows-x86_64.zip` | serveur MCP autonome | Windows | x86_64 |
| `capture-mcp-linux-x86_64.tar.gz` | serveur MCP autonome | Linux | x86_64 |

Téléchargement direct du serveur MCP (exemple Linux) :

```bash
curl -LO https://github.com/Lueur-labs/mwl-shot/releases/latest/download/capture-mcp-linux-x86_64.tar.gz
```

## Utiliser avec une IA (MCP)

Le serveur MCP est un **binaire autonome** (zéro dépendance externe, ≈ 0,4 Mo en release).
Deux façons de l'obtenir :

```bash
# 1. Binaire précompilé publié dans chaque release (recommandé, aucune compilation)
curl -LO https://github.com/Lueur-labs/mwl-shot/releases/latest/download/capture-mcp-macos-aarch64.tar.gz
tar -xzf capture-mcp-macos-aarch64.tar.gz
chmod +x capture-mcp
mv capture-mcp /usr/local/bin/capture-mcp   # n'importe quel dossier du PATH

# 2. Build depuis les sources
cargo build --release -p capture-mcp   # produit target/release/capture-mcp
```

Configuration pour Claude Desktop
(`~/Library/Application Support/Claude/claude_desktop_config.json`) :

```json
{
  "mcpServers": {
    "capture": {
      "command": "/usr/local/bin/capture-mcp"
    }
  }
}
```

(ou `/CHEMIN/ABSOLU/mwl-shot/target/release/capture-mcp` après un build local)

Le serveur parle **JSON-RPC 2.0 sur stdio** (un message par ligne) : aucune dépendance
Node, aucun port ouvert, aucun accès réseau.

### Les 8 outils exposés

| Outil | Description |
| --- | --- |
| `capture_screen` | Capture l'écran complet (ou un écran donné via `display`) |
| `capture_window` | Capture une fenêtre via son `windowId` |
| `capture_region` | Capture une zone `{x, y, width, height}` |
| `capture_interactive` | Capture interactive (sélection manuelle à l'écran : `screencapture -i` sur macOS, sélecteur de zone puis `capture_region` sur Windows/Linux — voir ADR 0008) |
| `capture_terminal` | Renvoie le scrollback du terminal actif en **texte brut** (bien plus léger qu'une image) |
| `list_windows` | Liste les fenêtres visibles avec leurs identifiants |
| `list_displays` | Liste les écrans disponibles |
| `last_capture` | Renvoie la dernière capture enregistrée (chemin + image PNG), pour reprendre là où l'on s'est arrêté |

Chaque capture renvoie l'image en contenu MCP (`image/png`, **base64**) **et**
l'enregistre en local dans `~/Pictures/Captures-MCP/` (surchargeable via `outputDir`
ou la variable d'environnement `CAPTURE_OUTPUT_DIR`), **et la copie dans le
presse-papiers système** pour un collage direct (⌘V / Ctrl+V), y compris dans une
conversation IA. Si la plateforme ne fournit pas cette copie, la capture fichier
reste valide et la réponse MCP le signale sans erreur. `capture_terminal` renvoie le
texte brut du terminal en contenu MCP (`text`) et l'enregistre dans un fichier `.txt`
au même endroit (`maxLines` limite le nombre de lignes renvoyées, fin du scrollback).
Sur macOS, le scrollback est lu via `osascript` (Terminal.app) ; sur Linux, via
`tmux capture-pane` quand le serveur tourne dans un pane tmux ; ailleurs, l'outil
renvoie une erreur explicite. `last_capture` relit ce dossier pour renvoyer la capture
la plus récente (chemin + image PNG), utile pour reprendre une session là où elle
s'est arrêtée ; si aucune capture n'y figure, l'outil renvoie une erreur explicite.

Par défaut, le format de sortie est le **PNG sans perte** (`image/png`). Les quatre outils
de capture acceptent deux paramètres optionnels : `format` (`png` ou `jpeg`) et `quality`
(entier 1–100, défaut 80, seul le JPEG l'utilise). Avec `format: "jpeg"`, la capture est
enregistrée en `.jpg` (fichier plus léger, compression avec perte) et renvoyée en
`image/jpeg`.

### Masquage irréversible de zones

Les quatre outils de capture image (`capture_screen`, `capture_window`, `capture_region`,
`capture_interactive`) acceptent un paramètre optionnel `masks` : un tableau de zones
`{x, y, width, height, mode}`, en pixels dans l'image capturée (origine en haut à gauche).
Deux modes : `pixelate` (mosaïque irréversible par blocs de 16 px, chaque bloc réduit à sa
couleur moyenne) et `black` (noir opaque).

Le masquage est appliqué **avant toute sortie** : écriture du fichier, retour base64 MCP et
copie dans le presse-papiers dérivent du même fichier déjà masqué. **Aucun pixel d'origine
des zones masquées n'est conservé**, et aucun paramètre permettant de les reconstruire n'est
stocké (voir `docs/audit-floutage-non-reversibilite.md` et l'ADR 0008). Les zones sont
recadrées dans les bornes de l'image ; une zone hors image est ignorée.

```json
{
  "masks": [
    { "x": 100, "y": 200, "width": 300, "height": 80, "mode": "pixelate" },
    { "x": 0, "y": 0, "width": 200, "height": 40, "mode": "black" }
  ]
}
```

## Démo réelle (20 à 30 secondes)

```bash
./scripts/demo_mcp_capture.sh          # sur macOS, autorisation « Enregistrement d'écran » requise
```

Produit `demo/demo-mcp-capture.mov` : une **vraie vidéo d'écran** (pas une maquette) de 20 à
30 s qui montre, dans l'ordre : le déclenchement d'une capture depuis un client MCP (échange
JSON-RPC `initialize` → `tools/list` → `tools/call capture_screen` sur stdio, comme le ferait une
IA), la capture de l'écran, l'image renvoyée en base64 décodée puis ouverte, et son
enregistrement local dans `~/Pictures/Captures-MCP/` (listé, puis ouvert dans le Finder).
Le workflow [`demo.yml`](.github/workflows/demo.yml) (lancement manuel ou tag `v*`) rejoue cette
démo sur un runner macOS et publie la vidéo en artifact `demo-mcp-ci`.

## Lancer l'application (UI Tauri)

Sans compilation : téléchargez le `.dmg` (macOS) ou le `.msi` (Windows) publié dans la
[dernière release](https://github.com/Lueur-labs/mwl-shot/releases/latest) (voir le tableau
ci-dessus). Sinon, depuis les sources :

```bash
cargo tauri dev        # mode développement
cargo tauri build      # app + dmg (macOS)
```

L'app vit dans la barre de menu (tray). « Capturer l'écran » prend directement une
capture plein écran, sans overlay plein écran ; les captures par fenêtre ou par zone
passent par les outils MCP (`capture_window`, `capture_region`). La même capture plein
écran se déclenche aussi par le raccourci global **⌘⇧4** (macOS) / **Ctrl+⇧+4**
(Windows, Linux), sans ouvrir le menu du tray.

Le bundling est actif (`bundle.active`), ciblé sur `app` + `dmg`, avec le jeu d'icônes
`crates/capture-app/icons/` (dérivé de `mockups/logo-cadre-noir.svg`). Sorties attendues
sur macOS :

```
target/release/bundle/macos/mwl-shot.app
target/release/bundle/dmg/mwl-shot_0.1.0_<arch>.dmg
```

Pour signer et notariser : renseigner `bundle.macOS.signingIdentity` et les variables
`APPLE_CERTIFICATE`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID` / `APPLE_PASSWORD` /
`APPLE_TEAM_ID` (sans quoi l'app est signée ad-hoc et Gatekeeper la bloque sur une autre
machine).

## Build & tests

```bash
cargo build --release     # cœur + serveur MCP
cargo test                # 98 tests unitaires (capture-core + capture-mcp)
```

`default-members` = `capture-core` + `capture-mcp` : à la racine, `cargo build` et
`cargo test` ne compilent que le cœur et le serveur (l'app Tauri demande les libs système
d'un bureau). Les tests tournent **automatiquement** à chaque push/PR sur `main`
(workflow `.github/workflows/tests.yml` : `cargo fmt --check`, `cargo test`, build
release du serveur MCP).

Pour les **vraies captures sur macOS** (hors CI, sur un Mac) :

```bash
./scripts/test_capture_macos.sh
```

(Les vraies captures du runner macOS CI restent téléchargeables en artifact
`captures-macos-ci`.)

## Architecture (workspace Rust)

```
crates/
├── capture-core/    Bibliothèque : trait CaptureProvider + providers par OS + sortie fichiers
├── capture-mcp/     Binaire serveur MCP : JSON-RPC 2.0 over stdio, zéro runtime externe
└── capture-app/     Application de bureau Tauri (fenêtre + tray), partage capture-core
```

- `crates/capture-core/src/provider.rs` : trait `CaptureProvider`, seule frontière avec l'OS.
- `crates/capture-core/src/platform.rs` : `provider_for()`, unique point d'enregistrement des plateformes.
- `crates/capture-mcp/src/server.rs` : boucle JSON-RPC 2.0 sur stdio.
- `crates/capture-mcp/src/tools.rs` : les huit outils et leurs handlers.

## Prérequis

- Rust (`rustup`, toolchain stable)
- macOS (v1) pour les captures réelles — `screencapture` et `osascript` sont fournis par le système
- Pour l'UI : Tauri CLI (`cargo install tauri-cli` ou `npm i -g @tauri-apps/cli`)

« Réglages… » ouvre un panneau unique et plat qui regroupe tous les réglages de l'app
(dossier de sortie, format, raccourci clavier), sans menus imbriqués ; ils sont enregistrés
dans `settings.json` (dossier de configuration de l'app).

Les mises à jour automatiques sont **désactivées par défaut**. À la première ouverture de
l'app, une pop-up demande si vous souhaitez les activer, en expliquant que l'activation
entraîne le téléchargement du fichier de chaque nouvelle version depuis le GitHub du projet ;
sans accord explicite (refus ou aucune réponse), aucun contrôle réseau n'a lieu. Si vous
acceptez, l'app interroge alors discrètement la dernière release GitHub au lancement
(`api.github.com/repos/Lueur-labs/mwl-shot/releases/latest`, 5 s max) : si une version plus
récente existe, une notification l'annonce et le menu du tray propose « Télécharger la vX.Y.Z »
(lien vers la page de la release). Ce choix est persisté dans `settings.json` (dossier de
configuration de l'app) et modifiable à tout moment via la case « Vérifier les mises à jour »
du tray.

### Mode de capture par défaut (application)

L'action « Capturer » de la barre de menu lance par défaut une capture plein écran.
La variable d'environnement `CAPTURE_DEFAULT_MODE` choisit le mode lancé, pour ne pas
rechoisir à chaque capture :

| Valeur | Mode lancé |
| --- | --- |
| `screen` (défaut) | Écran complet |
| `window` | Fenêtre au premier plan |
| `selection` | Sélection interactive d'une zone |

Les formes françaises (`écran`, `fenêtre`, `sélection`) sont aussi acceptées ; une valeur
absente ou invalide retombe sur `screen`. Exemple :

```bash
CAPTURE_DEFAULT_MODE=selection cargo tauri dev
```

L'app démarre dans la barre de menu (tray). « Capturer l'écran » prend directement une
capture plein écran, sans overlay plein écran ; les captures par fenêtre ou par zone
passent par les outils MCP (`capture_window`, `capture_region`). Le menu affiche aussi les
cinq dernières captures en miniatures (cliquer sur une miniature ouvre le fichier) et une
action « Ouvrir le dossier » pour ouvrir le dossier de sortie dans le Finder/Explorateur.

## Roadmap multi-plateforme

Le trait `CaptureProvider` isole toute la logique spécifique à l'OS :

1. **macOS** ✅ — `screencapture` / `osascript` (fait)
2. **Windows** ✅ — provider natif via `Windows.Graphics.Capture` (crate `windows`), enregistré dans `platform.rs`. `capture_interactive` : overlay de sélection WinForms (script PowerShell embarqué) qui renvoie la zone, capturée ensuite via `capture_region` (Réf. ADR 0008)
3. **Linux** ✅ — provider natif pur Rust (`x11rb` pour X11 ; `wayland-client` + `zwlr_screencopy_manager_v1` pour Wayland wlroots), enregistré dans `platform.rs` (Réf. ADR 0002). `capture_interactive` : sélecteur externe `slop` (X11) / `slurp` (Wayland) puis `capture_region` (Réf. ADR 0008)

Pour ajouter une plateforme : implémenter `CaptureProvider` et l'ajouter à
`provider_for()`. Le contrat des outils MCP reste identique, les clients IA ne voient
aucune différence.

Limitations restantes :

- **Wayland non wlroots** (GNOME, KDE natifs) : pas de `zwlr_screencopy_manager_v1`, la
  capture renvoie une erreur explicite (portail XDG envisagé, écarté pour l'instant — ADR 0002) ;
- **`capture_window` / `list_windows`** : X11 uniquement (Wayland n'expose pas de liste de
  fenêtres standard) ;
- **`capture_interactive` sous Linux** requiert `slop` (X11) ou `slurp` (Wayland) installé ;
  sinon l'outil renvoie une erreur explicite invitant à utiliser `capture_region` ;
- une **zone à cheval sur plusieurs écrans** est rognée à l'écran contenant son origine
  (même comportement que `capture_region`).

## Pour les entreprises

mwl-shot reste un projet indépendant : aucun contrat-cadre ni engagement lourd n'est requis,
un simple email suffit pour échanger.

- **Développement sur mesure** — fonctionnalités dédiées (nouveaux outils MCP, formats de
  sortie métier, règles de nommage) et intégration dans votre système d'information
  (déploiement interne, supervision, chemins de sortie pilotés). Le socle reste distribué sous
  licence GPL v3 ; les développements spécifiques peuvent être menés sur une branche privée.
- **Distribution en marque blanche** — rebranding complet de l'application Tauri (nom, icônes,
  identité visuelle) et distribution interne sous votre marque, à partir de la même base de
  code.

**Contact** : écrivez-nous par email à l'adresse de contact publiée sur le profil GitHub de
l'organisation « Lueur-labs ».

## Soutenir le projet

mwl-shot est un projet indépendant, maintenu sur du temps libre. Pour financer la maintenance
et la roadmap (Linux, etc.) :

- [GitHub Sponsors](https://github.com/sponsors/Lueur-labs) : don ponctuel ou mensuel (le bouton
  « Sponsor » s'affiche aussi en haut du dépôt grâce à `.github/FUNDING.yml`) ;
- [Patreon](https://www.patreon.com/lueur-labs) : lien déclaré dans le même fichier.

## Licence

[GPL-3.0](LICENSE) — logiciel libre, sources ouvertes, aucune télémétrie.
