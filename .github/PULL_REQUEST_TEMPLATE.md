## Résumé

<!-- Ce que fait la PR et pourquoi. Une PR traite un seul sujet. -->

## Type de changement

- [ ] Correction de bug (`correctif`)
- [ ] Nouvelle fonctionnalité (`ajout`)
- [ ] Refactorisation ou changement interne (`refonte`, `style`)
- [ ] Documentation (`doc`)
- [ ] CI ou outillage (`ci`)
- [ ] Sécurité (`secu`)

## Vérifications

- [ ] `cargo fmt --all --check` passe
- [ ] `cargo test` passe
- [ ] `cargo build --release -p capture-mcp` passe
- [ ] `cargo tauri dev` vérifié si l'interface change
- [ ] `./scripts/test_capture_macos.sh` exécuté sur un Mac si les captures réelles changent
- [ ] README mis à jour si le comportement ou les outils MCP changent

## Issue liée

Closes #

<!--
Toute PR référence une issue ouverte au préalable, avec `Closes #<numéro>`.
S'il n'y a réellement pas d'issue (montée de dépendance, coquille dans la doc),
indiquez-le ici explicitement plutôt que de laisser la ligne vide.
-->

<!-- Titre de PR au format `préfixe: description`, préfixes français listés dans CONVENTIONS.md. -->
