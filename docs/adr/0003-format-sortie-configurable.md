# 0003 — Format de sortie configurable (PNG sans perte par défaut, JPEG qualité réglable)

- Statut : accepté
- Date : 2026-12-17

## Contexte

Les captures sont écrites en PNG sans perte (`CAPTURE_MIME_TYPE`, voir
`docs/audit-floutage-non-reversibilite.md`) : le fichier est bit-à-bit identique à la
sortie de l'OS, ce qui rend tout masquage futur irréversible. Mais le PNG est lourd
(plusieurs Mo pour un écran 4K) et certains usages (partage rapide, envoi à un client
peu regardant) se passent volontiers de la non-réversibilité au profit de fichiers
légers. Il faut un format de sortie configurable, sans perdre le PNG par défaut.

## Options

1. **Encodage JPEG par OS** (`screencapture -tjpg` + `sips` sur macOS, WIC
   `JpegEncoderId` sur Windows, binaire externe sur Linux) : la qualité n'est pas
   réglable uniformément (`-t`/`sips` n'offrent pas de réglage portable), le code
   serait dupliqué par plateforme et Linux dépendrait d'un outil système. Rejeté.
2. **Transcodage pur Rust partagé** : chaque plateforme produit d'abord le PNG
   (pipeline inchangé), puis `encode::finalize_capture` transcode en JPEG via les
   crates `png` (décodeur) et `jpeg-encoder` (encodeur), 100 % pur Rust, testable en
   CI sur tous les OS. Retenu.
3. **PNG uniquement** : statu quo, ne répond pas au besoin de fichiers légers. Rejeté.

## Décision

Option 2. `OutputFormat` (`Png`, défaut / `Jpeg`) et `quality` (1..=100, défaut
`DEFAULT_JPEG_QUALITY = 80`) entrent dans `CaptureOptions` ; les quatre outils de
capture MCP (`capture_screen`, `capture_window`, `capture_region`,
`capture_interactive`) exposent deux propriétés optionnelles `format` et `quality`.
C'est un ajout rétrocompatible : les clients existants n'envoient pas ces propriétés
et le contrat (`additionalProperties: false`, six outils) est inchangé. Chaque
plateforme écrit d'abord le PNG, puis :

- `format = png` (défaut) : le PNG est conservé tel quel, `mimeType: image/png` ;
- `format = jpeg` : le PNG est décodé, ré-encodé en JPEG à la qualité demandée,
  écrit en `.jpg` (même nom horodaté), puis supprimé ; `mimeType: image/jpeg`.

Justification chiffrée (invariant « légèreté ») : `png` + `jpeg-encoder` sont en pur
Rust et communs à toutes les plateformes (le serveur n'embarque aucun binaire externe).
Serveur MCP release mesuré sur Linux : 778 400 octets avant, 906 136 octets après
(+127 736 octets, ≈ +0,12 Mo, soit ≈ 0,86 Mo au total) — sous 1 Mo, l'objectif est tenu.

## Conséquences

- Le contrat MCP évolue par ajout uniquement : les six outils gardent leur nom et
  leurs paramètres existants.
- PNG reste le défaut partout : l'invariant de non-réversibilité (aucun
  post-traitement des pixels avant écriture) est inchangé. Le JPEG est avec perte :
  s'il est réservé aux captures non sensibles. Si un masquage est ajouté un jour, il
  devra rester interdit en JPEG (à documenter dans l'audit de non-réversibilité).
- Nommage des sorties : le préfixe `capture-<kind>-<horodatage>` est inchangé, seule
  l'extension varie (`.png` / `.jpg`).
- `scripts/test_capture_macos.sh` smoke-teste aussi une capture JPEG (vérification
  manuelle sur macOS, comme toute modification des providers).
