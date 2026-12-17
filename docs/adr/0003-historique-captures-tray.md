# 0003 — Historique des dernières captures dans le menu tray et ouverture de chemins via le provider

- Statut : accepté
- Date : 2026-12-17

## Contexte

L'application de bureau (`capture-app`) vit dans le tray : son menu ne proposait qu'une action
« Capturer l'écran » et « Quitter ». Après une capture, il fallait rouvrir le dossier de sortie
à la main pour retrouver le fichier. Le besoin est d'afficher les dernières captures directement
dans le menu tray, plus une action « Ouvrir le dossier », sans interface dédiée.

Deux contraintes du dépôt s'appliquent : tout code OS doit rester derrière `CaptureProvider`
(« aucune commande système ailleurs »), et aucune nouvelle dépendance sans justification chiffrée.

## Options

1. **Miniatures sans redimensionnement** : `tauri::image::Image` ne sait construire une image
   qu'à partir de PNG décodés en RGBA pleine résolution (`Image::from_bytes`, feature
   `image-png` non activée dans ce workspace). Un écran 4K décodé pèse ~30 Mo en RGBA :
   5 miniatures = ~165 Mo tenus en mémoire pour des icônes de 16 px. Rejeté.
2. **Redimensionnement via la crate `image`** : décoder le PNG, réduire à 64 px
   (`DynamicImage::thumbnail`), puis `Image::new` avec le RGBA résultant (~16 Ko par miniature).
   La crate `image` 0.25 entre dans l'arbre des dépendances, mais elle est déjà la version
   utilisée par l'écosystème Tauri et n'ajoute que le codec PNG (`default-features = false`).
   Retenu, avec la justification chiffrée ci-dessus.
3. **Ouverture du dossier / des fichiers** : `tauri-plugin-opener` ou un `Command::new("open")`
   direct dans `capture-app` sortiraient du cadre « tout code OS derrière `CaptureProvider` ».
   On ajoute donc une méthode `open_in_file_manager(path)` au trait `CaptureProvider`,
   implémentée par plateforme (`open` sur macOS, `xdg-open` sur Linux, `explorer` sur Windows).

## Décision

- `CaptureProvider` gagne `fn open_in_file_manager(&self, path: &Path) -> CaptureResultT<()>`.
  Le contrat MCP figé n'est pas touché : aucun outil ni signature existants ne change.
- `capture-app` affiche dans le menu tray les 5 dernières captures (`capture-*.png` du dossier
  de sortie, triées par date de modification décroissante) sous forme d'`IconMenuItem` avec
  miniature 64 px, cliquable pour ouvrir le fichier, plus une action « Ouvrir le dossier ».
  Le menu est reconstruit à chaque capture réussie. Pas d'interface dédiée.
- La dépendance `image` (0.25, `default-features = false`, `features = ["png"]`) est ajoutée à
  `capture-app` pour le redimensionnement des miniatures.

## Conséquences

- Le binaire de l'app grossit légèrement (codec PNG), le serveur MCP reste autonome et inchangé.
- Les miniatures sont relues depuis le disque à chaque reconstruction du menu : coût négligeable
  (5 fichiers), pas d'état à maintenir.
- Les faux `FakeProvider` des tests MCP implémentent la nouvelle méthode par une erreur explicite.
