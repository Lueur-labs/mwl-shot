# 0003 — Vérification discrète des releases GitHub dans l'app Tauri

- Statut : accepté
- Date : 2026-12-17

## Contexte

L'app `capture-app` (tray Tauri) est distribuée via les GitHub Releases publiées par
`.github/workflows/release.yml` (tags `v*`, artefacts `.dmg` / `.msi`). L'utilisateur ne sait
pas qu'une nouvelle version existe tant qu'il ne revient pas sur le dépôt. Il faut vérifier au
lancement la dernière release et notifier discrètement, avec un lien de téléchargement, et
permettre de désactiver ce contrôle dans les réglages.

Deux invariants bornent la solution : le serveur MCP (`capture-mcp`) reste **sans aucun accès
réseau** et sans nouvelle dépendance (≈ 0,4 Mo en release), et aucune commande système ne vit
hors du `CaptureProvider`.

## Options

1. **Commande système `curl`** : aucun crate ajouté, mais une commande système hors provider,
   un parsing JSON fragile, et un comportement hétérogène selon l'OS. Rejeté.
2. **`reqwest` (bloquant + rustls)** : client HTTP complet et fiable, mais plusieurs Mo de
   dépendances transitives pour un seul `GET` JSON. Surdimensionné.
3. **`ureq` (rustls) + plugins officiels Tauri** : `ureq` est un client HTTP minimal (~1 Mo avec
   rustls) cantonné à `capture-app` ; `tauri-plugin-notification` et `tauri-plugin-opener`
   sont les moyens officiels Tauri pour notifier et ouvrir l'URL, sans commande système dans
   notre code. Retenu.

## Décision

Option 3. `crates/capture-app/src/updates.rs` interroge
`https://api.github.com/repos/Lueur-labs/mwl-shot/releases/latest` (5 s max, en thread
séparé) au lancement de l'app, compare `tag_name` à `CARGO_PKG_VERSION`, puis affiche une
notification native et ajoute une entrée « Télécharger la vX.Y.Z » au menu du tray qui ouvre
`html_url`. Le réglage `check_updates` (défaut : actif) est persisté dans `settings.json`
(dossier de config de l'app) et désactivable via la case « Vérifier les mises à jour » du tray.

## Conséquences

- Le serveur MCP n'est pas touché : aucune dépendance, aucun accès réseau (`cargo build
  --release -p capture-mcp` inchangé).
- `capture-app` grossit d'environ 1 Mo (ureq + rustls + deux plugins Tauri) sur un binaire de
  plusieurs Mo : justifié par la fonctionnalité, consigné ici.
- Le contrôle échoue silencieusement (pas de réseau, JSON inattendu) : jamais de blocage au
  lancement.
- `NSUserNotificationUsageDescription` est ajouté à l'`Info.plist` fusionné au bundle macOS via
  le fichier `crates/capture-app/Info.plist` (à côté de `tauri.conf.json`) pour les
  notifications.
