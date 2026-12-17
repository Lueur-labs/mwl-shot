# 0003 — Ajout de l'outil MCP `last_capture` (lecture de la dernière capture)

- Statut : accepté
- Date : 2026-12-12

## Contexte

Les outils de capture écrivent chaque image dans le dossier de sortie
(`~/Pictures/Captures-MCP/`, surchargeable via `outputDir` ou `CAPTURE_OUTPUT_DIR`) et la
renvoient en base64. Une IA qui reprend une session après interruption ne peut pas
récupérer la dernière image produite sans lister le dossier à la main : il manquait un outil
de lecture dans le contrat MCP.

## Options

1. **Ne rien ajouter** : le client lit le dossier de sortie lui-même. Rejeté : le dossier est
   un détail d'implémentation interne, et les chemins absolus varient selon l'OS.
2. **Ajouter un outil `last_capture` en lecture seule** : resolve le dossier de sortie avec la
   même précédence que les captures (`outputDir` > `CAPTURE_OUTPUT_DIR` > défaut), puis
   renvoie le `capture-*.png` le plus récent (horodatage de modification, nom en départage) sous
   forme de contenu MCP image + chemin. Retenu.
3. **Ajouter un outil qui liste tout l'historique** : plus riche, mais hors périmètre (une seule
   image suffit à « reprendre là où on s'est arrêté ») et plus coûteux en tokens. écarté.

## Décision

Option 2. Le contrat MCP figé gagne un septième outil, `last_capture` :

- argument optionnel `outputDir`, même sémantique que pour les captures ;
- la sélection du fichier le plus récent vit dans `capture-core`
  (`output::latest_capture`), pas dans la couche MCP : aucun code OS n'est ajouté, la frontière
  `CaptureProvider` est inchangée, et aucune commande système n'est exécutée (simple `read_dir`) ;
- pas de nouvelle dépendance : le serveur reste un binaire autonome, aucune E/S réseau ;
- aucune capture trouvée → résultat MCP en erreur (`isError: true`) avec un message explicite ;
- les six signatures existantes ne changent pas : les clients MCP existants continuent de
  fonctionner tels quels (ajout rétrocompatible).

## Conséquences

- `tools/list` renvoie désormais sept outils ; les tests de `capture-mcp` passent de six à sept.
- La doc (README, AGENTS.md, CONTRIBUTING.md) reflète le septième outil.
- La sélection « plus récent » s'appuie sur le nom de fichier horodaté *et* sur le mtime :
  deux captures produites la même seconde restent départagées par le nom.
- Un dossier de sortie vide ou absent n'est pas une erreur de protocole, mais un `isError`
  explicite pour que le client distingue « aucune capture » d'une panne.
