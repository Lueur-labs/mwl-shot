# 0003 — Nouvel outil MCP `capture_terminal` : le scrollback du terminal en texte

- Statut : accepté
- Date : 2026-12-17

## Contexte

Les outils de capture existants renvoient toujours une image PNG (écran, fenêtre, zone,
sélection). Pour un agent IA qui travaille dans un terminal, le contenu textuel du
scrollback est souvent plus utile — et bien plus léger — qu'une image de la fenêtre du
terminal : quelques kilooctets de texte contre plusieurs centaines de kilooctets de PNG,
et un texte directement exploitable sans OCR.

Le contrat MCP autorise les ajouts (voir l'invariant « Contrat MCP figé » dans `AGENTS.md`),
mais toute extension de ce contrat est une décision structurante : elle engage la
compatibilité avec les clients existants (Claude Desktop, etc.).

## Options

1. **Option `format: "text"` sur `capture_window`** : réutilise un outil existant, mais
   change le type de retour d'un outil existant (image → texte) selon un paramètre, ce qui
   fragilise le contrat pour les clients qui s'attendent à recevoir du `image/png`. Rejeté.
2. **Nouveau tool MCP `capture_terminal`** : ajout pur — aucune signature existante ne
   change, les clients qui ne connaissent pas le nouvel outil l'ignorent. Retenu.
3. **Ne rien ajouter** : le client devrait reconstruire le texte du terminal par OCR depuis
   une capture d'image, coûteux et peu fiable. Rejeté.

## Décision

Option 2. Un septième outil `capture_terminal` est exposé par le serveur MCP :

- **Entrées** : `maxLines` (optionnel, entier ≥ 1 — garde les N dernières lignes du
  scrollback, la fin étant la partie la plus utile) et `outputDir` (optionnel, même
  défaut que les captures : `~/Pictures/Captures-MCP/`, surchargeable par
  `CAPTURE_OUTPUT_DIR`).
- **Sortie** : le texte brut en contenu MCP `text`, plus un fichier
  `capture-terminal-<horodatage>.txt` enregistré dans le dossier de sortie
  (`build_output_file_path` généralise `build_capture_file_path` à une extension libre).
- **Frontière OS** : nouvelle méthode `capture_terminal_text(&self, &TerminalOptions)`
  sur le trait `CaptureProvider`, avec une **implémentation par défaut qui renvoie une
  erreur explicite**, remplacée là où une source de scrollback est lisible :
  - **macOS** : `osascript` (AppleScript) lit la propriété `history` de la fenêtre
    `Terminal.app` au premier plan ; sans fenêtre ouverte, `osascript` échoue avec un
    message explicite.
  - **Linux** : `tmux capture-pane -p -S -[-N] -t $TMUX_PANE` quand le serveur tourne dans
    un pane tmux ; sinon erreur explicite (le buffer du tty d'un autre processus n'est pas
    lisible directement).
  - **Windows** : implémentation par défaut (erreur explicite) — lire le scrollback de la
    console d'un *autre* processus via `ReadConsoleOutput` exige d'attacher d'abord sa
    console (`AttachConsole`, privilèges de debug), hors périmètre pour un serveur MCP
    lancé en processus séparé aux entrées pipées.

Justification chiffrée (invariant « légèreté ») : aucune dépendance ajoutée. Serveur MCP
release mesuré sur Linux : 778 400 octets (≈ 0,74 Mo) avant, 830 008 octets (≈ 0,79 Mo)
après — l'objectif « sous 1 Mo » est tenu.

## Conséquences

- `tools/list` renvoie sept outils ; les six outils existants gardent leurs signatures et
  leurs types de retour inchangés.
- Le texte du terminal transite en clair sur stdio entre le serveur et le client MCP :
  c'est le comportement attendu (le client est le consommateur légitime de l'écran), mais
  un scrollback peut contenir des secrets saisis au clavier — même niveau d'exposition
  qu'une capture d'écran de la fenêtre du terminal.
- Tests unitaires : construction des arguments `osascript` / `tmux capture-pane`, troncature
  `last_lines`, handler MCP avec un faux provider (texte renvoyé en contenu `text`,
  `maxLines` honoré). La capture réelle reste une vérification manuelle (macOS :
  `scripts/test_capture_macos.sh` ; Linux : lancer le serveur depuis un pane tmux).
- `README.md`, `AGENTS.md` et `CONTRIBUTING.md` sont mis à jour dans la même PR.
