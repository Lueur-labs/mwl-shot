# 0003 — Miniatures des dernières captures dans le menu tray de l'app

- Statut : accepté
- Date : 2026-12-17

## Contexte

L'enveloppe Tauri (`capture-app`) vit dans la barre de menu (tray) : « Capturer l'écran » et
« Quitter ». Après une capture, l'utilisateur ne voit le résultat que dans le dossier de sortie
`~/Pictures/Captures-MCP/`. Le besoin est d'afficher les cinq dernières captures en miniatures
dans le menu du tray, avec une action « Ouvrir le dossier », et sans interface dédiée (pas de
fenêtre).

Deux choix techniques se posent : ouvrir un chemin (fichier ou dossier) depuis l'app, et
décoder les PNG des captures pour en faire des miniatures.

## Options

1. **Ouvrir les chemins avec `std::process::Command`** (`open`, `explorer`, `xdg-open`) : aucun
   plugin, mais une commande système exécutée hors de `CaptureProvider`, contraire à
   l'invariant « aucune commande système ailleurs », et un triplet de commandes à maintenir par
   plateforme. Écarté.
2. **`tauri-plugin-opener`**, plugin officiel Tauri (pendant de `tauri-plugin-dialog`, déjà
   présent) : `app.opener().open_path(...)`, multi-plateforme, aucune commande système dans
   notre code. Retenu.
3. **Miniatures via la feature `image-png` de Tauri** (crate `image` en `default-features =
   false`) : décode le PNG en pleine résolution, soit plusieurs dizaines de Mo de RGBA par
   capture retina en mémoire, cinq captures affichées. Écarté.
4. **Miniatures via la crate `png` + réduction maison** : `png` 0.18 est déjà dans le
   `Cargo.lock` (transitive de `muda`/`tray-icon`), donc zéro nouveau paquet dans le graphe pour
   le décodage ; la réduction par moyenne de blocs (~40 lignes) ramène chaque miniature à
   64 px de côté max. Retenu.

## Décision

Options 2 et 4. `capture-app` ajoute `tauri-plugin-opener = "2"` et `png = "0.18"`. Le menu du
tray liste les cinq dernières captures `capture-*.png` du dossier de sortie (tri chronologique
par nom horodaté) en entrées avec icône, l'entrée « Ouvrir le dossier » ouvre le dossier de
sortie, et cliquer une miniature ouvre le fichier. Le menu est reconstruit après chaque capture
réussie (`TrayIcon::set_menu`).

Justification chiffrée (invariant « légèreté », qui vise le serveur MCP ≈ 0,4 Mo) : `png` 0.18.1
est déjà résolu dans le `Cargo.lock` via `muda`/`tray-icon`, donc aucun paquet ajouté pour les
miniatures ; `tauri-plugin-opener` n'alourdit que l'app de bureau, pas le binaire MCP
(`capture-app` est hors `default-members`).

## Conséquences

- Le menu du tray reflète l'historique récent sans fenêtre dédiée. Sur Linux, une fois posé, le
  menu du tray ne peut pas être remplacé (`set_menu` en erreur est journalisé et ignoré) : la
  liste est à jour au lancement sur toutes les plateformes, et aussi après chaque capture sur
  macOS et Windows.
- Les miniatures sont des aperçus de 64 px max générés en mémoire à chaque reconstruction du
  menu (lancement, capture réussie) ; aucun cache disque n'est écrit.
- L'ouverture de fichier ou de dossier passe par le plugin officiel : aucune commande système
  n'est exécutée par notre code.
