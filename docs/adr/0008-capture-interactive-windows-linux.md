# 0008 — Capture interactive (sélection de zone) sur Windows et Linux

- Statut : accepté
- Date : 2026-12-19

## Contexte

`capture_interactive` n'était fonctionnelle que sur macOS (`screencapture -i`) : les
providers Windows et Linux renvoyaient une erreur explicite (« pas de sélecteur natif »).
Le contrat MCP de l'outil existe déjà et ne change pas ; il s'agit de rendre la sélection
manuelle disponible sur Windows et Linux, toujours derrière `CaptureProvider`, sans alourdir
le serveur MCP (invariants AGENTS.md : contrat figé, zéro dépendance au runtime, légèreté).

## Options

1. **Réutiliser l'overlay de l'app Tauri** : écarté. Le serveur MCP doit rester un binaire
   autonome zéro dépendance (aucune crate Tauri/wry), et l'overlay plein écran de l'app a été
   retiré : les captures interactives de l'app passent déjà par le provider
   (`CaptureMode::Selection` → `capture_interactive`).
2. **Sélecteur natif codé en pur Rust** (rubber-band X11 via `x11rb`, fenêtre Win32 via la
   crate `windows`) : faisable, mais une quantité de code graphique non testable en CI headless,
   à écrire deux fois.
3. **Sélecteur OS existant, toujours derrière `CaptureProvider`** : Windows — overlay WinForms
   en PowerShell embarqué (PowerShell est déjà utilisé pour le presse-papiers) qui imprime la
   géométrie choisie ; Linux — `slop` (X11) / `slurp` (Wayland wlroots), comme `xclip` /
   `wl-copy` / `tmux` sont déjà utilisés. Dans les deux cas, la zone choisie est ensuite
   capturée par `capture_region`, qui gère le multi-écrans et le format de sortie PNG/JPEG.
   Retenu.

## Décision

Option 3. Aucune dépendance (crate) ajoutée : parsing partagé de la géométrie
(`parse_rect_output` dans `types.rs`, format « %x %y %w %h »), `windows.rs` (overlay PowerShell
→ `capture_region`), `linux.rs` (`slop`/`slurp` → `capture_region`). Erreurs explicites si le
sélecteur est absent ou si la sélection est annulée (Échap). Justification chiffrée (invariant
« légèreté ») : binaire release mesuré 968 424 → 971 928 octets (+3 504 octets, +0,34 %),
aucune nouvelle dépendance.

## Conséquences

- `capture_interactive` fonctionne sur macOS, Windows et Linux ; le contrat MCP est inchangé
  (mêmes outils, mêmes paramètres, mêmes types de retour).
- Linux : `slop` (X11) ou `slurp` (Wayland) doit être installé, sinon erreur explicite
  invitant à utiliser `capture_region` ; Wayland non wlroots reste non supporté (même limite
  que `capture_region`, voir ADR 0002).
- Windows : une zone à cheval sur plusieurs écrans est rognée à l'écran contenant son origine
  (limite existante de `capture_region` via WGC).
- Les vraies sélections interactives ne sont pas testables en CI headless : les tests unitaires
  couvrent le parsing de la géométrie, le choix du sélecteur selon la session et le contenu du
  script PowerShell de l'overlay.
