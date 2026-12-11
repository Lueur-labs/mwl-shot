# 0001 — Consigner les décisions d'architecture dans `docs/adr/`

- Statut : accepté
- Date : 2026-12-11

## Contexte

Les fichiers du dépôt décrivent ce que le code fait — `README.md` pour l'usage, `AGENTS.md` pour
les invariants, `CONVENTIONS.md` pour le nommage — mais aucun ne dit *pourquoi* un choix a été
retenu. Six décisions structurantes ne sont justifiées que dans l'historique des commits et des
pull requests :

- le contrat des six outils MCP, figé pour ne pas casser les clients existants ;
- la fusion en merge commit uniquement ;
- le checkout CI par `git init --object-format=sha256` puis `git fetch` du SHA de la PR ;
- macOS seul en v1, avec les providers Windows et Linux ensuite ;
- la sortie dans `~/Pictures/Captures-MCP/`, déplaçable par `CAPTURE_OUTPUT_DIR` ;
- Tauri plutôt qu'Electron pour l'enveloppe de bureau.

L'historique git ne comble pas ce manque : il dit ce qui a changé, pas ce qui a été refusé. Un
nouvel arrivant, ou un agent qui n'a lu que le README, peut donc défaire un choix sans le savoir,
et les mêmes options sont rediscutées en revue faute de trace de celles déjà écartées.

## Options

1. **Document de conception unique** : un `docs/ARCHITECTURE.md` réécrit à chaque décision. Un
   seul fichier, mais il grossit, diverge du code, et ne dit pas *quand* un choix a changé.
2. **ADR** : un fichier court, numéroté et immuable par décision structurante — contexte,
   options, décision, conséquences.
3. **Rien de plus** : s'appuyer sur les messages de commit et les descriptions de PR, déjà
   détaillés.

## Décision

Option 2. Les décisions structurantes sont consignées dans `docs/adr/NNNN-slug.md`, en français,
au format contexte / options / décision / conséquences, et ajoutées dans la pull request qui
applique la décision.

Une décision est structurante si elle est coûteuse à inverser : contrat MCP, frontière
`CaptureProvider`, stratégie de fusion, schéma de la CI, ajout d'une plateforme ou d'une
dépendance, emplacement et nommage des sorties. Tout le reste se règle en revue de PR.

La numérotation prend le plus grand numéro existant plus un, et ne se réutilise jamais. Un ADR
accepté ne se modifie pas : un changement de décision produit un nouvel ADR et passe l'ancien en
`Statut : remplacé par NNNN`.

## Conséquences

- Le « pourquoi » devient citable depuis une PR, une issue ou une revue, au lieu d'être
  reconstitué depuis l'historique.
- Les options écartées restent lisibles : elles ne sont pas redécouvertes six mois plus tard.
- Un agent lit la règle avant de toucher un invariant, au lieu de la déduire du code.
- Coût : un fichier à écrire pour chaque décision lourde, et un jugement sur ce qui est
  « structurant » — donc une revue.
- Risque : un ADR obsolète qui n'est pas marqué comme remplacé désinforme plus qu'il n'informe.
  Relire `docs/adr/` fait partie de la revue d'une PR qui contredit un invariant.
- Hors périmètre : l'état d'avancement (ce qui marche, ce qui reste à faire) reste dans le
  README et les issues. L'outiller demanderait un ADR distinct.

## Références

- Michael Nygard, « Documenting Architecture Decisions », 2011.
- Règles d'écriture et déclencheurs : `AGENTS.md`, section « Décisions (ADR) ».
