# Kanban — feuille de route

Fichier **généré** par `scripts/kanban.sh` : ne pas l'éditer à la main.
La source de vérité est l'étiquette d'horizon portée par chaque issue ; ce tableau
n'est qu'une vue, régénérable à tout moment.

| Maintenant (`now`) | Ensuite (`next`) | Plus tard (`later`) |
| --- | --- | --- |
| **[#18](https://github.com/Lueur-labs/mwl-shot/issues/18)** [amelioration] Kanban de la feuille de route généré depuis les étiquettes _(en cours)_ | **[#19](https://github.com/Lueur-labs/mwl-shot/issues/19)** [amelioration] Fournir un provider de capture Windows | **[#20](https://github.com/Lueur-labs/mwl-shot/issues/20)** [amelioration] Fournir un provider de capture Linux |

## Déplacer une carte

Une issue change de colonne en changeant d'étiquette :

```bash
gh issue edit <numéro> --add-label next --remove-label now
```

L'étiquette `wip` marque la carte en cours, **deux au maximum** : au-delà, le travail
n'avance plus. Fermer une issue la retire du tableau, c'est la colonne « fait ».

Régénération après un déplacement :

```bash
scripts/kanban.sh
```

## Non planifié

_Aucune._
