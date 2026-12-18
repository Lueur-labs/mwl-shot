# 0006 — Ajout de l'outil MCP `last_capture` (dernière capture enregistrée)

- Statut : accepté
- Date : 2026-12-17

## Contexte

Toutes les captures sont déjà persistées sur disque dans le dossier de sortie
(`~/Pictures/Captures-MCP/` par défaut, surchargeable via `outputDir` ou
`CAPTURE_OUTPUT_DIR`) avec des noms horodatés `capture-<kind>-<timestamp>.png`. Un client IA
qui démarre une nouvelle session ne sait pas quelle capture était la dernière : il devrait
re-lister le dossier à la main ou relancer une capture. La demande est d'exposer cette
dernière capture comme un outil MCP, avec le chemin et le contenu de l'image.

## Options

1. **Outil `last_capture`** qui lit le dossier de sortie et renvoie la capture la plus
   récente en contenu MCP (`image/png` base64 + chemin en texte). Retenu.
2. **Mémoriser le dernier chemin côté serveur** (état en mémoire dans la boucle stdio) :
   rejeté — l'état disparaît à chaque redémarrage du serveur, exactement quand une nouvelle
   session client en a besoin ; le disque est la source de vérité.
3. **Ressource MCP (`resources/list` / `resources/read`)** : rejeté — le serveur n'expose
   aujourd'hui que des outils, et le contrat figé évolue par ajout d'outil, pas par nouveau
   chapitre de protocole.

## Décision

Option 1. `last_capture` est un huitième outil, en lecture seule :

- entrée : `outputDir` optionnel, même sémantique que les autres outils ;
- sélection : fichiers `capture-*.png` du dossier, critère principal = date de
  modification, départage à seconde égale par nom horodaté (`last_capture_path` dans
  `crates/capture-core/src/output.rs`) ;
- sortie : contenu MCP identique aux autres captures (`image` base64 + `text` avec le
  chemin), via le `image_result` existant ; dossier inexistant ou sans capture = erreur
  explicite `isError`, jamais de contenu vide ;
- aucune commande système impliquée : la lecture du dossier vit dans `output.rs`, pas dans
  un provider (invariant `CaptureProvider` respecté) ; aucune dépendance ajoutée.

## Conséquences

- Le serveur reste sans état : `last_capture` fonctionne après un redémarrage, entre deux
  sessions client, et reflète aussi les captures écrites par l'application de bureau.
- Le contrat MCP gagne un outil ; les sept signatures existantes ne changent pas.
- La sélection dépend du système de fichiers (mtime) : sur un dossier partagé ou copié,
  « dernière » peut suivre la copie plutôt que la capture — acceptable, documenté ici.
- Tests unitaires avec dossiers temporaires (capture-core + capture-mcp) ; aucune capture
  réelle impliquée, donc rien à vérifier sur macOS via `scripts/test_capture_macos.sh`.
