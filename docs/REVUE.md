# Revue de code

Cadence et checklist partagées pour garder le dépôt sain. La CI bloque les régressions
courantes ; la revue humaine vérifie le reste. Voir aussi [ADR 0003](docs/adr/0003-revue-de-code-reguliere.md).

## À chaque pull request (bloquant)

Sur chaque push et chaque PR vers `main`, la CI exécute :

- `tests.yml` : `cargo fmt --all --check`, `cargo test`, build release de `capture-mcp`,
  synchro des versions, captures réelles sur macOS ;
- `audit.yml` : `cargo clippy --all-targets -- -D warnings`, `cargo audit` (base RUSTSEC),
  `cargo deny check licenses` (config `deny.toml`), `cargo machete` (dépendances
  inutilisées), scan de secrets `gitleaks` sur tout l'historique.

Checklist de revue, à passer sur chaque PR :

- **Lisibilité** : nommage cohérent, commentaires et documentation en français, pas de code mort.
- **Tests** : les nouveaux comportements sont couverts, `cargo test` vert, pas de test supprimé
  sans justification.
- **Sécurité** : aucun secret ni donnée personnelle, permissions des workflows au plus juste
  (`contents: read` sauf `release.yml`), blocs `unsafe` justifiés, contrat MCP inchangé.
- **Performance / légèreté** : pas de nouvelle dépendance sans justification chiffrée
  (le serveur MCP pèse ≈ 0,4 Mo en release).
- **Documentation** : README, `AGENTS.md`, `CONVENTIONS.md` et ADR à jour si un invariant est touché.

Deux relecteurs par PR quand c'est possible, en rotation pour croiser les regards.

## Revue globale périodique (trimestrielle)

Le workflow `audit.yml` se déclenche aussi le 1er janvier, avril, juillet et octobre :
revue de **l'entièreté du dépôt** (crates, workflows, docs), pas seulement des diffs récents.

- Priorité aux fichiers récemment modifiés :
  `git log --name-only --since="3 months ago" main` entre deux revues globales.
- Code mort : `cargo machete` (dépendances déclarées mais inutilisées, bloquant en CI),
  `cargo +nightly udeps` (dépendances réellement non compilées), audit des
  `#[allow(dead_code)]` et des fonctions/constantes non appelées.
- Relire les blocs `unsafe`, la gestion des secrets et les `permissions:` des workflows
  (`contents: read` sauf `release.yml`).
- Vérifier que les ADR (`docs/adr/`) ne contredisent pas le code ; un ADR contredit est un défaut.
- Consigner le résultat dans `docs/audit-<AAAA-MM-JJ>.md`.

## Hors périmètre

- La rotation de deux relecteurs est une organisation d'équipe, pas un réglage de dépôt : elle se
  discute en revue de PR.
- `cargo deny` est en CI via `deny.toml` (allowlist des licences relevée sur `Cargo.lock`) :
  les évolutions de cette allowlist se font en revue de PR, pas dans ce document.
