# Revue de code

Cadence et checklist partagées pour garder le dépôt sain. La CI bloque les régressions
courantes ; la revue humaine vérifie le reste. Voir aussi [ADR 0003](docs/adr/0003-revue-de-code-reguliere.md).

## À chaque pull request (bloquant)

Sur chaque push et chaque PR vers `main`, la CI exécute :

- `tests.yml` : `cargo fmt --all --check`, `cargo test`, build release de `capture-mcp`,
  synchro des versions, captures réelles sur macOS ;
- `audit.yml` : `cargo clippy --all-targets -- -D warnings`, `cargo audit` (base RUSTSEC),
  scan de secrets `gitleaks` sur tout l'historique.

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

- Priorité aux fichiers récemment modifiés : `git log --name-only` entre deux revues globales.
- Code mort : `cargo clippy`, `cargo machete` (dépendances inutilisées) si disponible, audit des
  `#[allow(dead_code)]`.
- Relire les blocs `unsafe`, la gestion des secrets et les `permissions:` des workflows.
- Vérifier que les ADR (`docs/adr/`) ne contredisent pas le code ; un ADR contredit est un défaut.

## Hors périmètre

- La rotation de deux relecteurs est une organisation d'équipe, pas un réglage de dépôt : elle se
  discute en revue de PR.
- `cargo deny` (licences et versions bannies) est une piste à creuser : la configuration des
  licences acceptées doit d'abord être relevée sur `Cargo.lock`.
