# 0003 — Raccourci clavier global pour déclencher la capture (plugin officiel Tauri)

- Statut : accepté
- Date : 2026-12-17

## Contexte

L'application de bureau `capture-app` ne se pilote aujourd'hui que par son menu tray :
« Capturer l'écran » déclenche une capture plein écran. Déclencher une capture impose donc
d'ouvrir ce menu à chaque fois. On veut un raccourci clavier global (⌘⇧4 sur macOS,
Ctrl+Maj+4 ailleurs) qui lance la même capture sans interaction avec le tray.

## Options

1. **Plugin officiel `tauri-plugin-global-shortcut`** : mécanisme natif de Tauri v2 pour
   enregistrer un raccourci système-wide depuis le code Rust, sans fenêtre ni frontend.
   Une seule dépendance, maintenue par l'équipe Tauri. Retenu.
2. **Event tap natif par OS** (CGEventTap sur macOS, `RegisterHotKey` sur Windows,
   XRecord sur X11) : aucun plugin, mais trois implémentations OS à écrire et maintenir dans
   `capture-app`, contraire à l'esprit « tout code OS derrière `CaptureProvider` » et plus
   lourd à l'usage. Rejeté.
3. **Raccourci fenêtre classique** (`tauri::Accelerator`) : gratuit mais ne fonctionne que
   quand la fenêtre de l'app a le focus ; l'app n'a justement aucune fenêtre. Rejeté.

## Décision

Option 1. `capture-app` dépend de `tauri-plugin-global-shortcut = "2"`, l'initialise via
`.plugin(tauri_plugin_global_shortcut::init())` et enregistre `CommandOrControl+Shift+4`
dans le `setup`. Le handler réutilise la même fonction `trigger_capture` que l'item tray
« Capturer l'écran » : comportement identique, zéro clic.

Justification chiffrée (invariant « légèreté ») : l'invariant porte sur le serveur MCP,
qui ne dépend pas de `capture-app` — binaire inchangé (≈ 0,4 Mo en release, borne < 1 Mo
tenue). La dépendance n'est compilée que dans l'exécutable de l'app de bureau, où elle
remplace un clic par un raccourci sans ajouter de dépendance système au runtime
(l'enregistrement du raccourci passe par les API natives de l'OS via le plugin).

## Conséquences

- La capture plein écran se déclenche par ⌘⇧4 (macOS) / Ctrl+Maj+4 (Windows, Linux) même
  quand l'app n'a ni fenêtre ni focus.
- Sur macOS, ⌘⇧4 est aussi le raccourci système de capture d'écran ; si l'OS l'intercepte
  en priorité, le combo reste modifiable en un seul endroit (`CAPTURE_SHORTCUT` dans
  `crates/capture-app/src/main.rs`).
- Aucun changement du contrat MCP : les six outils et le serveur restent intacts.
- Le raccourci est enregistré au lancement ; s'il est déjà pris par une autre app, le
  `setup` échoue avec l'erreur du plugin (pas de panique silencieuse).
