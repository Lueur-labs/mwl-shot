# AGENTS.md

Consignes pour tout agent qui modifie ce dépôt. Elles complètent
[CONTRIBUTING.md](CONTRIBUTING.md), [CONVENTIONS.md](CONVENTIONS.md) et
[SECURITY.md](SECURITY.md), qui restent les sources de vérité pour les humains.

## Commandes

```bash
cargo fmt --all --check           # bloquant en CI
cargo test                        # 24 tests unitaires, capture-core + capture-mcp
cargo build --release -p capture-mcp
./scripts/test_capture_macos.sh   # captures réelles, macOS uniquement
cargo tauri dev                   # interface Tauri, hors CI
```

`default-members` vaut `capture-core` + `capture-mcp` : à la racine, `cargo build` et
`cargo test` ignorent `capture-app`.

## Carte du code

- `crates/capture-core/src/provider.rs` : trait `CaptureProvider`, seule frontière avec l'OS.
- `crates/capture-core/src/platform.rs` : `provider_for()`, unique point d'enregistrement des
  plateformes.
- `crates/capture-core/src/macos.rs` : unique implémentation, via `screencapture`, `osascript`
  et `system_profiler`.
- `crates/capture-core/src/output.rs` : dossier de sortie, `CAPTURE_OUTPUT_DIR`, noms horodatés.
- `crates/capture-mcp/src/server.rs` : boucle JSON-RPC 2.0 sur stdio.
- `crates/capture-mcp/src/tools.rs` : les six outils et leurs handlers.
- `crates/capture-app/` : enveloppe Tauri, overlay transparent, frontend vanilla JS.

## Invariants à ne pas casser

- **Contrat MCP figé** : `capture_screen`, `capture_window`, `capture_region`,
  `capture_interactive`, `list_windows`, `list_displays`. Un ajout est possible, une signature
  existante ne change pas sans migration explicite des clients.
- **Tout code OS derrière `CaptureProvider`** ; aucune commande système ailleurs.
- **Zéro dépendance au runtime** pour le serveur MCP : binaire autonome, JSON-RPC sur stdio,
  aucun accès réseau, aucun port ouvert.
- **Légèreté** : pas de nouvelle dépendance sans justification chiffrée (le serveur pèse
  ≈ 0,4 Mo en release).
- **Langue** : documentation, messages de commit et issues en français ; identifiants de code et
  du protocole MCP en anglais (`capture_region`, `windowId`, `outputDir`).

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

## Pièges connus

- Le checkout CI n'utilise pas `actions/checkout` : il fait `git init --object-format=sha256`
  puis `git fetch` du SHA de la PR. Une modification de workflow doit respecter ce schéma.
- Le job `capture-macos` exige un runner `macos-15` et échoue sans `screencapture` ; ne pas y
  déplacer des tests qui ne dépendent pas de macOS.
- `cargo fmt` reformate tout le workspace : un `cargo fmt --all` mal maîtrisé produit un diff
  massif, à isoler dans un commit `style`.
- Les tests ne couvrent pas les captures réelles : toute modification de `macos.rs` demande une
  vérification manuelle via `scripts/test_capture_macos.sh`.
