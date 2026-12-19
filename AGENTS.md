# AGENTS.md

Consignes pour tout agent qui modifie ce dépôt. Elles complètent
[CONTRIBUTING.md](CONTRIBUTING.md), [CONVENTIONS.md](CONVENTIONS.md) et
[SECURITY.md](SECURITY.md), qui restent les sources de vérité pour les humains.

Le *pourquoi* des choix techniques vit dans [docs/adr/](docs/adr/) : le lire avant de toucher un
invariant.

## Commandes

```bash
cargo fmt --all --check                   # bloquant en CI
cargo clippy --all-targets -- -D warnings # bloquant en CI (audit.yml)
cargo audit                               # audit RUSTSEC des dépendances, bloquant en CI (audit.yml)
cargo deny check licenses                 # licences des dépendances, bloquant en CI (deny.toml)
cargo machete                             # dépendances inutilisées, bloquant en CI (audit.yml)
cargo test                                # 98 tests unitaires, capture-core + capture-mcp
cargo build --release -p capture-mcp
./scripts/test_capture_macos.sh           # captures réelles, macOS uniquement
cargo tauri dev                           # interface Tauri, hors CI
```

`default-members` vaut `capture-core` + `capture-mcp` : à la racine, `cargo build` et
`cargo test` ignorent `capture-app`.

## Carte du code

- `crates/capture-core/src/provider.rs` : trait `CaptureProvider`, seule frontière avec l'OS.
- `crates/capture-core/src/platform.rs` : `provider_for()`, unique point d'enregistrement des
  plateformes.
- `crates/capture-core/src/macos.rs` : provider macOS, via `screencapture`, `osascript` et
  `system_profiler`.
- `crates/capture-core/src/windows.rs` : provider Windows, via WGC (crate `windows`).
- `crates/capture-core/src/linux.rs` : provider Linux natif pur Rust (X11 via `x11rb`,
  Wayland wlroots via `wayland-client` + `wayland-protocols-wlr`).
- `crates/capture-core/src/output.rs` : dossier de sortie, `CAPTURE_OUTPUT_DIR`, noms horodatés.
- `crates/capture-mcp/src/server.rs` : boucle JSON-RPC 2.0 sur stdio.
- `crates/capture-mcp/src/tools.rs` : les huit outils et leurs handlers.
- `crates/capture-app/` : enveloppe Tauri (barre de menu / tray, sans overlay), frontend
  vanilla JS.

## Invariants à ne pas casser

- **Contrat MCP figé** : `capture_screen`, `capture_window`, `capture_region`,
  `capture_interactive`, `capture_terminal`, `list_windows`, `list_displays`, `last_capture`.
  Un ajout est possible (ex. `capture_terminal`, voir ADR 0005), une signature existante ne
  change pas sans migration explicite des clients.
- **Tout code OS derrière `CaptureProvider`** ; aucune commande système ailleurs.
- **Zéro dépendance au runtime** pour le serveur MCP : binaire autonome, JSON-RPC sur stdio,
  aucun accès réseau, aucun port ouvert.
- **Légèreté** : pas de nouvelle dépendance sans justification chiffrée (le serveur pèse
  ≈ 0,4 Mo en release).
- **Langue** : documentation, messages de commit et issues en français ; identifiants de code et
  du protocole MCP en anglais (`capture_region`, `windowId`, `outputDir`).

## Décisions (ADR)

Une décision structurante se consigne dans `docs/adr/` : un fichier court par décision, qui dit
le contexte, les options étudiées, le choix et ses conséquences. Voir
[0001](docs/adr/0001-consigner-les-decisions-architecture.md).

Déclencheur : la décision est coûteuse à inverser — contrat MCP, frontière `CaptureProvider`,
stratégie de fusion, schéma de la CI, ajout d'une plateforme ou d'une dépendance, emplacement et
nommage des sorties. Le reste se règle en revue de PR, sans ADR.

- Format : `docs/adr/NNNN-slug.md`, en français, une page au plus ; le numéro est le plus grand
  existant plus un et ne se réutilise jamais.
- Un ADR s'ajoute dans la PR qui applique la décision, jamais après coup ; cette PR le cite
  (`Réf. ADR 0001`) dès qu'elle touche un invariant.
- Un ADR accepté ne se modifie pas : un changement de décision crée le suivant et passe l'ancien
  en `Statut : remplacé par NNNN`.
- Un ADR que le code contredit est un défaut : soit le code revient à l'ADR, soit un nouvel ADR
  tranche.

## Git

- Branche : `correctif/…`, `ajout/…`, `doc/…`, `tache/…`, `secu/…`.
- Commit : `préfixe: description` avec les préfixes français listés dans `CONVENTIONS.md`.
- Le dépôt fusionne en **merge commit** : les commits de la branche arrivent tels quels sur
  `main`, donc les nettoyer (`git rebase -i origin/main`) avant d'ouvrir la PR.
- Une PR = un sujet. Les commits d'un correctif ne mélangent pas reformatage global, renommage
  massif ou montée de dépendances.
- **Ouvrir l'issue avant la PR** : la PR la référence avec `Closes #<numéro>`, ce qui la clôt à
  la fusion. Aucun contrôle technique ne l'impose, c'est donc à l'agent de le faire, et de
  justifier explicitement dans « Issue liée » les rares PR qui n'ont pas d'issue.
- Le gate `cargo fmt --all --check` fait partie du job `cargo-test` : un diff non formaté échoue.
- Le workflow `audit.yml` (`cargo clippy --all-targets -- -D warnings`, `cargo audit`,
  `cargo deny check licenses`, `cargo machete`, scan de secrets `gitleaks` sur tout
  l'historique) est bloquant sur chaque push/PR vers `main` et se rejoue chaque trimestre pour
  la revue globale du dépôt (checklist dans `docs/REVUE.md`, décisions consignées dans les
  ADR 0003 et 0004). Les workflows `tests`, `dmg` et `installer-windows` déclarent
  `permissions: contents: read`.

## Pièges connus

- Le checkout CI n'utilise pas `actions/checkout` : il fait `git init --object-format=sha256`
  puis `git fetch` du SHA de la PR. Une modification de workflow doit respecter ce schéma.
- Le job `capture-macos` exige un runner `macos-15` et échoue sans `screencapture` ; ne pas y
  déplacer des tests qui ne dépendent pas de macOS.
- `cargo fmt` reformate tout le workspace : un `cargo fmt --all` mal maîtrisé produit un diff
  massif, à isoler dans un commit `style`.
- Les tests ne couvrent pas les captures réelles : toute modification de `macos.rs` demande une
  vérification manuelle via `scripts/test_capture_macos.sh`.
