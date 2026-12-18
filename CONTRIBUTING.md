# Contribuer à mwl-shot

Toute personne disposant d'un compte GitHub peut ouvrir une issue ou une pull request sur ce
dépôt. Les échanges se font en français.

## Signaler un bug

Ouvrez une issue avec le template « Rapport de bug ». Un rapport exploitable contient :
- le composant concerné : `capture-core`, `capture-mcp`, `capture-app` ou la CI ;
- le système et sa version (macOS 15.2 Apple Silicon, Windows 11, Ubuntu 24.04…) ;
- les étapes de reproduction, le résultat attendu et le résultat obtenu ;
- la sortie exacte du serveur MCP ou le message d'erreur, sans données personnelles.

Vérifiez d'abord les issues existantes pour éviter les doublons. Pour une capture qui ne
correspond pas à la zone demandée, joignez le PNG produit dans `~/Pictures/Captures-MCP/`.

Une vulnérabilité ne se signale pas en issue publique : voir [SECURITY.md](SECURITY.md).

## Proposer une fonctionnalité

Ouvrez une issue avec le template « Demande de fonctionnalité » en décrivant l'usage visé,
pas seulement la solution technique.

Les sept outils MCP exposés (voir le README) forment un contrat stable : une proposition qui
les modifie doit expliquer la compatibilité avec les clients existants (Claude Desktop, etc.).

## Proposer du code

### 0. Ouvrir une issue d'abord

Aucune PR sans issue : elle porte le contexte, la reproduction ou le besoin, et sert de fil de
discussion avant d'écrire du code. Utilisez le template « Rapport de bug » ou « Demande de
fonctionnalité », attendez l'accord sur le principe, puis la PR référence l'issue avec
`Closes #<numéro>` — ce qui la ferme automatiquement à la fusion.

Seules les tâches internes sans valeur de discussion (montée de dépendance, correction de
faute dans la documentation) peuvent s'en passer, en l'indiquant explicitement dans la section
« Issue liée » du template.

### 1. Préparer le dépôt

```bash
gh repo fork Lueur-labs/mwl-shot --clone
cd mwl-shot
git switch -c fix/capture-region-x-negatif
```

Nommez la branche par intention, avec les préfixes français : `correctif/…`, `ajout/…`,
`doc/…`, `tache/…`, `secu/…`. Le détail est dans [CONVENTIONS.md](CONVENTIONS.md).

### 2. Développer

```bash
cargo build --release     # capture-core + capture-mcp (default-members)
cargo test                # tests unitaires
cargo tauri dev           # interface Tauri, si les libs système d'un bureau sont disponibles
```

`capture-app` n'est pas dans `default-members` : à la racine, `cargo build` et `cargo test`
ne compilent que le cœur et le serveur MCP.

### 3. Vérifier

```bash
cargo test
cargo build --release -p capture-mcp
./scripts/test_capture_macos.sh   # captures réelles, sur un Mac uniquement
```

`cargo test` doit rester vert et le build release de `capture-mcp` ne doit pas introduire
de nouvel avertissement.

### 4. Ouvrir la pull request

Le template de PR est prérempli. Ajoutez-y :

- ce que fait la PR et pourquoi ;
- les commandes exécutées pour la vérifier ;
- `Closes #<numéro>` de l'issue ouverte à l'étape 0 ; sans ce lien, la PR est incomplète.

Une PR traite un seul sujet. Les changements sans lien avec le correctif (renommage massif,
reformatage global, mise à jour de dépendances) vont dans une PR séparée.

Le dépôt fusionne en **merge commit** : tous les commits de votre branche arrivent sur `main`
tels quels. Nettoyez-la avant d'ouvrir la PR (`git rebase -i origin/main`) pour ne garder que
des commits cohérents, sans `wip`, `fix typo` ni reformatage accidentel.

## Ce que vérifie la CI

`.github/workflows/tests.yml` s'exécute sur chaque push et chaque PR vers `main` :

| Job | Runner | Contenu |
| --- | --- | --- |
| `cargo-test` | ubuntu-latest | `cargo fmt --all --check`, `cargo test`, puis build release de `capture-mcp` |
| `capture-macos` | macos-15 | `cargo test`, build release, puis smoke test MCP (`initialize`, `tools/list`, `capture_screen`, `capture_region`) et archivage des PNG |

`.github/workflows/audit.yml` s'exécute aussi sur chaque push et chaque PR vers `main` :
`cargo clippy --all-targets -- -D warnings`, `cargo audit` (base RUSTSEC),
`cargo deny check licenses` (config `deny.toml`), `cargo machete` (dépendances inutilisées)
et un scan de secrets `gitleaks` sur tout l'historique. Il se déclenche en plus le
1er janvier, avril, juillet et octobre, ainsi qu'en manuel, pour la revue globale
trimestrielle du dépôt — checklist dans [docs/REVUE.md](docs/REVUE.md).

## Revue de code

Chaque PR est relue par **deux relecteurs** avant fusion, selon la checklist partagée
[docs/REVUE.md](docs/REVUE.md) : diff + tests, contrat MCP, invariants (voir AGENTS.md),
CI verte, aucun secret dans le diff.

Une **revue globale trimestrielle** de l'entièreté du code suit la même checklist, en
priorisant les changements récents (`git log --since="3 months ago"`) : code mort
(`cargo machete`, `cargo +nightly udeps`, `#[allow(dead_code)]`), sécurité (`cargo audit`,
licences via `cargo deny`, blocs `unsafe`, secrets, permissions des workflows CI). Le
rapport est consigné dans `docs/audit-<AAAA-MM-JJ>.md`.

Deux conséquences pratiques :

- une PR ouverte depuis un fork nécessite l'accord d'un mainteneur pour lancer le workflow ;
- le checkout CI récupère le commit de la PR dans le dépôt amont par `git fetch` sur son SHA.
  Si cette étape échoue sur une PR de fork, signalez-le en commentaire de la PR.

## Conventions de code

- Rust stable, édition 2021 ; `cargo fmt --all` avant de committer, et la CI refuse un
  code non formaté (`cargo fmt --all --check`).
- Pas de nouvelle dépendance sans justification : le projet vise des binaires légers
  (serveur MCP ≈ 0,4 Mo, aucune dépendance Node au runtime).
- Le code spécifique à l'OS reste derrière le trait `CaptureProvider`
  (`crates/capture-core/src/provider.rs`) ; `platform.rs` est le seul point d'enregistrement
  des plateformes.
- Commentaires et documentation en français, comme le reste du dépôt.
- Messages de commit au format `préfixe: description`, avec les préfixes français (`ajout`,
  `correctif`, `doc`, `style`, `refonte`, `perf`, `test`, `ci`, `secu`, `tache`), en français,
  sans numéro de PR dans le sujet. Tableau complet et exemples dans
  [CONVENTIONS.md](CONVENTIONS.md).

## Ajouter une plateforme

1. Implémenter `CaptureProvider` dans un nouveau fichier de `crates/capture-core/src/`.
2. Enregistrer le provider dans `provider_for()` (`crates/capture-core/src/platform.rs`).
3. Ne pas modifier la signature des outils MCP existants : les clients IA doivent voir la même interface.
4. Ajouter des tests unitaires et, si possible, un job CI sur le runner correspondant.

## Licence

Le dépôt est sous licence GPL-3.0 (voir `LICENSE`). En soumettant une contribution, vous
acceptez qu'elle soit distribuée sous cette licence.
