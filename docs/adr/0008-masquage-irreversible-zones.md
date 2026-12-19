# 0008 — Masquage irréversible de zones dans les captures

- Statut : accepté
- Date : 2026-12-17

## Contexte

Une capture d'écran peut contenir des secrets (identifiants, clés, notifications). Le client
IA qui reçoit la capture en base64 ou la colle depuis le presse-papiers ne doit pas pouvoir
récupérer ce qui a été masqué. `docs/audit-floutage-non-reversibilite.md` fixe les règles :
détruire l'information (pas de flou gaussien seul), aucun paramètre reconstructible, tests
de non-réversibilité, masquage effectif dans le fichier écrit.

## Options

1. **Masquage côté client MCP** (l'appelant édite l'image après coup) : rejeté — la copie
   presse-papiers et le fichier resteraient non masqués, et rien n'empêcherait un client
   d'oublier.
2. **Floutage gaussien** : rejeté — conserve les basses fréquences, partiellement inversible.
3. **Pixelisation (mosaïque) ou noir opaque, appliqués dans le pipeline avant toute sortie**
   : retenu.

## Décision

Option 3. Un paramètre optionnel `masks` (tableau de `{x, y, width, height, mode}`, pixels
dans l'image capturée) est exposé sur les quatre outils de capture image MCP. Deux modes :
`pixelate` (blocs de 16 px, taille fixe non configurable, chaque bloc réduit à sa couleur
moyenne RGBA) et `black` (noir opaque `#000000FF`).

- Le masquage vit dans `crates/capture-core/src/mask.rs` et s'applique dans
  `encode::finalize_capture`, **avant** le choix du format : le fichier final sur disque est
  le seul artefact produit, et le retour base64 MCP comme la copie presse-papiers en
  dérivent — les trois sorties sont donc toujours dérivées du fichier déjà masqué.
- Le fichier masqué est écrit dans un temporaire du même dossier puis renommé par-dessus
  l'original ; les pixels d'origine des zones masquées ne sont conservés ni en mémoire
  (buffer libéré) ni dans un paramètre stocké.
- Les zones sont recadrées dans l'image ; hors image, ignorées. Aucune dépendance ajoutée
  (la crate `png` existante suffit).

## Conséquences

- Non-réversibilité testée : deux images dont seule la zone masquée diffère produisent des
  pixels identiques dans la zone (tests dans `mask.rs`), et le noir est uniforme opaque.
- Le contrat MCP évolue par ajout d'un paramètre optionnel sur quatre outils ; les
  signatures existantes restent compatibles (paramètre absent = aucun masquage).
- `last_capture` relit un fichier déjà masqué à la source : aucun changement.
- L'application Tauri n'expose pas le masquage (pas de sélection de zones en UI) ; elle
  transmet `masks: []` via `..Default::default()`.
