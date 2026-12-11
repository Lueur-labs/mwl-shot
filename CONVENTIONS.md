# Conventions de nommage

Règles appliquées aux commits, branches, issues et pull requests. Les préfixes sont en
français ; ils remplacent les types anglais de Conventional Commits (`feat`, `fix`, `chore`…).

## Commits

Format : `préfixe: description`.

| Préfixe | Usage | Équivalent anglais |
| --- | --- | --- |
| `ajout` | nouvelle fonctionnalité ou nouvel outil MCP | `feat` |
| `correctif` | correction de bug | `fix` |
| `doc` | documentation seule : README, CONTRIBUTING, commentaires | `docs` |
| `style` | formatage sans changement de comportement (`cargo fmt`) | `style` |
| `refonte` | réorganisation de code sans changement de comportement | `refactor` |
| `perf` | amélioration de performance | `perf` |
| `test` | ajout ou correction de tests | `test` |
| `ci` | workflow, outillage d'intégration continue | `ci` |
| `secu` | sécurité : SECURITY.md, permissions, durcissement | `security` |
| `tache` | maintenance diverse : dépendances, scripts | `chore` |

Règles :

- préfixe en minuscules, suivi de `: ` (deux-points puis une espace) ;
- description en français, à la troisième personne du présent (`corrige`, `ajoute`, `supprime`) ;
- pas de majuscule initiale, pas de point final ;
- un seul préfixe par commit : un commit qui corrige et documente se scinde en deux ;
- le sujet ne porte pas de numéro d'issue ou de PR : le dépôt fusionne en merge commit, donc
  GitHub n'ajoute rien aux commits. La référence vit dans le merge commit
  (`Merge pull request #12 from …`) et dans la ligne `Closes #12` de la description de PR.

Exemples :

```
ajout: expose l'outil MCP capture_window
correctif: borne la région de capture aux dimensions de l'écran
doc: documente la variable CAPTURE_OUTPUT_DIR
ci: verifie le formatage avec cargo fmt --check
```

Les caractères accentués sont acceptés dans les messages de commit.

## Branches

`préfixe/description-courte`, en minuscules et en kebab-case, avec les préfixes `ajout`,
`correctif`, `doc`, `tache`, `secu`.

```
correctif/capture-region-x-negatif
ajout/provider-windows
doc/conventions-nommage
```

## Issues

Le titre est préfixé par le type de demande ; les templates l'appliquent :

- `[anomalie] ` pour un comportement inattendu ;
- `[amelioration] ` pour une demande de fonctionnalité.

Les labels restent ceux du dépôt (`bug`, `enhancement`, `documentation`, `question`…), en
anglais, car ils sont définis au niveau GitHub.

Une issue précède la PR qui la traite, et la PR la clôt avec `Closes #<numéro>`. Le dépôt ne
l'impose pas techniquement (aucun ruleset, aucun workflow de vérification) : c'est une règle de
relecture, rappelée dans le template de PR.

## Stratégie de merge

Le dépôt n'autorise que le **merge commit** : chaque PR ajoute à `main` un commit de fusion à
deux parents, puis sa branche est supprimée automatiquement (`delete_branch_on_merge`).

Conséquences pour les contributeurs :

- tous les commits de la branche arrivent sur `main` tels quels : nettoyez la branche avant
  d'ouvrir la PR (`git rebase -i origin/main`) pour éviter les commits `wip`, `fix typo` ou les
  reformatages parasites ;
- l'historique de `main` n'est pas linéaire : `git log --first-parent` donne la vue par PR ;
- le sujet du commit de fusion reprend le titre de la PR, d'où la règle ci-dessous.

## Pull requests

Le titre suit le format des commits, `préfixe: description`. C'est lui qui devient le sujet du
commit de fusion sur `main` (réglage `PR_TITLE`), donc le format de l'historique dépend
directement de la qualité du titre.

## Fichiers et code

- Rust : `snake_case` pour les fonctions, variables et modules, `CamelCase` pour les types et
  les traits, `SCREAMING_SNAKE_CASE` pour les constantes.
- Noms de fichiers en `snake_case` sans accent ni espace (`macos.rs`, `platform.rs`).
- Documentation en français ; les identifiants du code et du protocole MCP restent en anglais
  (`capture_screen`, `windowId`, `outputDir`).
