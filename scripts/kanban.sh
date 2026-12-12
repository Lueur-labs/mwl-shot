#!/bin/sh
set -eu

repo=${1:-Lueur-labs/mwl-shot}
racine=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
sortie="$racine/docs/KANBAN.md"

colonne() {
  gh issue list --repo "$repo" --state open --label "$1" --limit 100 \
    --json number,title,labels \
    | jq -r --arg repo "$repo" '
        [ .[]
          | "**[#" + (.number | tostring) + "](https://github.com/" + $repo + "/issues/"
            + (.number | tostring) + ")** " + .title
            + (if any(.labels[]; .name == "wip") then " _(en cours)_" else "" end)
        ] | join("<br>")' \
    | sed 's/|/\\|/g'
}

non_planifie() {
  liste=$(gh issue list --repo "$repo" --state open --label unplanned --limit 100 \
    --json number,title \
    | jq -r --arg repo "$repo" '
        .[] | "- [#" + (.number | tostring) + "](https://github.com/" + $repo + "/issues/"
        + (.number | tostring) + ") " + .title')
  [ -n "$liste" ] || liste='_Aucune._'
  printf '%s' "$liste"
}

{
  printf '# Kanban — feuille de route\n\n'
  printf 'Fichier **généré** par `scripts/kanban.sh` : ne pas l'"'"'éditer à la main.\n'
  printf 'La source de vérité est l'"'"'étiquette d'"'"'horizon portée par chaque issue ; ce tableau\n'
  printf 'n'"'"'est qu'"'"'une vue, régénérable à tout moment.\n\n'
  printf '| Maintenant (`now`) | Ensuite (`next`) | Plus tard (`later`) |\n'
  printf '| --- | --- | --- |\n'
  printf '| %s | %s | %s |\n\n' "$(colonne now)" "$(colonne next)" "$(colonne later)"
  printf '## Déplacer une carte\n\n'
  printf 'Une issue change de colonne en changeant d'"'"'étiquette :\n\n'
  printf '```bash\ngh issue edit <numéro> --add-label next --remove-label now\n```\n\n'
  printf 'L'"'"'étiquette `wip` marque la carte en cours, **deux au maximum** : au-delà, le travail\n'
  printf 'n'"'"'avance plus. Fermer une issue la retire du tableau, c'"'"'est la colonne « fait ».\n\n'
  printf 'Régénération après un déplacement :\n\n'
  printf '```bash\nscripts/kanban.sh\n```\n\n'
  printf '## Non planifié\n\n'
  printf '%s\n' "$(non_planifie)"
} > "$sortie"

printf '%s\n' "$sortie"
