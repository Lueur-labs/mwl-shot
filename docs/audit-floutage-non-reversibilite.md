# Audit de non-réversibilité du floutage des captures

## Objectif

Vérifier qu'aucune information d'écran ne peut être récupérée après un
éventuel floutage des captures produites par mwl-shot — c'est-à-dire auditer
le code de floutage/masquage existant et s'assurer que tout masquage, s'il
existe, est irréversible.

## Méthode

1. Recherche systématique dans tout le dépôt (`crates/`, `docs/`, `scripts/`,
   frontend de `capture-app`) des mécanismes de floutage ou masquage :
   `blur`, `flout`, `pixelat`, `mosaic`, `redact`, `masqu`, `censor`, etc.
2. Revue du pipeline de capture : `CaptureProvider` (`provider.rs`) →
   implémentations par plateforme (`macos.rs`, `windows.rs`, `linux.rs`) →
   écriture du fichier (`output.rs`).
3. Vérification du format de sortie et des métadonnées produites.

## Résultat

**Aucun mécanisme de floutage, masquage ou pixelisation n'existe dans le
dépôt.** La recherche systématique ne remonte aucun code de ce type, et le
pipeline de capture n comporte aucune étape de post-traitement de l'image :

- sur macOS, `screencapture` écrit directement le PNG sur disque ;
- sur Windows et Linux, le bitmap de l'OS est encodé en PNG sans
  transformation des pixels ;
- `output.rs` se contente de nommer et de placer le fichier.

Conséquence directe : il n'y a aucune « zone floutée », donc aucune
information ne peut être récupérée après floutage — le risque de
réversibilité d'un masquage ne se pose pas aujourd'hui. Les captures
contiennent l'écran tel quel, en PNG sans perte (voir la constante
`CAPTURE_MIME_TYPE` dans `crates/capture-core/src/types.rs`, épinglée par un
test de non-régression).

## Règles à respecter si un floutage est ajouté un jour

Tout futur masquage de zone dans une capture devra :

1. **détruire l'information, pas la déplacer** : pixelisation (mosaïque) avec
   une taille de bloc suffisante, jamais un flou gaussien seul, qui conserve
   les basses fréquences et peut être partiellement inversé ;
2. **être non réversible par calcul** : aucune clé, aucun paramètre stocké
   permettant de reconstruire les pixels d'origine ;
3. **être couvert par un test de non-réversibilité** : deux captures dont
   seule la zone masquée diffère doivent produire des octets identiques dans
   la zone masquée, et aucune fonction du dépôt ne doit permettre de
   restaurer les pixels masqués ;
4. **ne jamais s'appliquer en amont de l'écriture** de façon réversible :
   le fichier PNG écrit doit déjà contenir la zone masquée de façon
   irréversible.

## Périmètre et limites

Cet audit couvre le code de ce dépôt à la date du commit qui l'introduit. Il
ne couvre pas les captures déjà produites avant l'existence d'un éventuel
floutage, ni les traitements effectués hors de mwl-shot (éditeur d'image,
client IA, etc.).

## Mise à jour : un masquage irréversible existe désormais

Depuis l'ADR 0008, les quatre outils de capture image acceptent un paramètre
`masks` (zones `{x, y, width, height, mode}`, mode `pixelate` ou `black`),
implémenté dans `crates/capture-core/src/mask.rs` et appliqué dans
`encode::finalize_capture` **avant** toute sortie (fichier, base64 MCP,
presse-papiers). Il respecte les règles ci-dessus : pixelisation par blocs de
16 px (jamais de flou seul), noir opaque, aucun paramètre reconstructible
stocké, et tests de non-réversibilité dans `mask.rs` (deux images dont seule la
zone masquée diffère produisent des pixels identiques dans la zone).
