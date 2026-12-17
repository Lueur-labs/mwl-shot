# 0003 — Raccourci clavier global dans l'app Tauri via `tauri-plugin-global-shortcut`

- Statut : accepté
- Date : 2026-12-17

## Contexte

L'application de bureau `capture-app` vit dans la barre de menu (tray) : la seule façon de
déclencher une capture depuis l'UI est d'ouvrir le menu du tray puis « Capturer l'écran ».
Un raccourci clavier global (⌘⇧4 sur macOS, Ctrl+⇧+4 ailleurs) permettrait de déclencher la
même capture plein écran sans aucun clic, avec un comportement prévisible.

Dans Tauri 2, l'API de raccourcis globaux ne fait plus partie du cœur : elle est fournie par le
plugin officiel `tauri-plugin-global-shortcut` (qui s'appuie sur `global-hotkey`). Ajouter ce
raccourci implique donc d'ajouter une dépendance, ce qui est une décision structurante au sens
de l'ADR 0001.

## Options

1. **`tauri-plugin-global-shortcut`** : mécanisme officiel Tauri 2, multi-plateforme
   (macOS, Windows, Linux), enregistrement au démarrage via le builder du plugin. Ajoute une
   dépendance indirecte (`global-hotkey`) à `capture-app` uniquement — le serveur MCP
   (`capture-core` + `capture-mcp`) n'est pas concerné et reste à ≈ 0,4 Mo.
2. **Raccourci local à la fenêtre** (`tauri.conf.json` / accélérateur de menu) : zéro dépendance,
   mais ne fonctionne que quand la fenêtre a le focus — l'app n'a justement pas de fenêtre
   visible. Ne répond pas au besoin.
3. **Surveillance d'événements clavier par un thread dédié** (crate `rdev` ou équivalent) :
   dépendance plus lourde et plus intrusive (écoute globale du clavier), sans avantage sur le
   plugin officiel. Rejeté.

## Décision

Option 1. `capture-app` dépend de `tauri-plugin-global-shortcut` et enregistre
`CommandOrControl+Shift+4` au démarrage. Le handler réutilise la même fonction
`declencher_capture` que l'item du tray : une seule définition du comportement de capture,
deux points d'entrée (tray et clavier).

## Conséquences

- Le raccourci est actif dès le lancement de l'app, sans ouvrir le menu du tray ; sur macOS,
  l'enregistrement d'un raccourci global peut demander les permissions d'accessibilité.
- `capture-app` grossit légèrement (dépendance indirecte `global-hotkey`) ; l'invariant de
  légèreté porte sur le serveur MCP, inchangé.
- Le raccourci est codé en dur (`RACCOURCI_CAPTURE`) : le rendre configurable (fichier de
  config, préférences) serait un prochain ADR si le besoin émerge.
- Si le raccourci est déjà pris par le système ou une autre app, l'enregistrement échoue au
  démarrage : le `expect` rend l'échec visible plutôt que silencieux.

## Références

- ADR 0001 (décisions structurantes, dont « ajout d'une dépendance »).
- Documentation du plugin `tauri-plugin-global-shortcut` (v2).
