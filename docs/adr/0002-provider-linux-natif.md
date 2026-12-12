# 0002 — Provider Linux natif en pur Rust (X11 + Wayland), sans binaire externe

- Statut : accepté
- Date : 2026-12-12

## Contexte

L'issue #20 demande un provider de capture Linux couvrant Wayland et X11, enregistré dans
`crates/capture-core/src/platform.rs`, sans toucher au contrat MCP, avec une erreur explicite
quand une dépendance manque. La roadmap mentionnait `grim` (Wayland), `xcap` (X11) ou le portail
XDG. Le provider Windows, lui, est 100 % natif (Windows.Graphics.Capture via la crate `windows`) :
aucun binaire externe. La question s'est posée de faire pareil sur Linux (« coder sur mesure »).

## Options

1. **Binaires externes** (`grim`, `xcap`) : simples, mais dépendance système au runtime,
   comportements hétérogènes selon les distributions, et contraire à l'esprit du provider
   Windows. Rejeté par l'issue elle-même (elle demande un comportement documenté quand
   l'outil manque, ce qui revient à accepter une dépendance externe).
2. **Portail XDG ScreenCast** (`org.freedesktop.portal`) : couvre GNOME/KDE/Wayland/X11, mais
   c'est une API de *streaming* : il faut un nœud PipeWire pour lire les frames, ce qui est hors
   périmètre (« captures ponctuelles ») et alourdit massivement le binaire.
3. **Natif pur Rust** : `x11rb` pour X11 (GetImage, RandR, query_tree), `wayland-client` +
   `wayland-protocols-wlr` (`zwlr_screencopy_manager_v1`) pour Wayland, crate `png` pour
   l'encodage. Aucun binaire externe, aucune dépendance système au runtime. Retenu.

## Décision

Option 3. `crates/capture-core/src/linux.rs` implémente `CaptureProvider` en pur Rust :

- **X11** (`x11rb`) : `capture_full_screen` / `capture_region` / `capture_window` via
  `GetImage` sur la fenêtre racine, `list_displays` via RandR `GetMonitors` (repli : dimensions
  de l'écran racine), `list_windows` via `query_tree` + `_NET_WM_NAME`/`WM_NAME`, géométrie
  absolue via `translate_coordinates`, nom d'app via `_NET_WM_PID` + `/proc/<pid>/comm`.
- **Wayland** (`wayland-client` + `zwlr_screencopy_manager_v1`, protocoles wlroots) :
  `capture_full_screen` / `capture_region` via copie dans un pool shm `memfd`, `list_displays`
  via les globales `wl_output`. `capture_window` et `list_windows` renvoient une erreur
  explicite : le protocole Wayland core n'expose aucune liste de fenêtres standard.
- **Session** : détection par `XDG_SESSION_TYPE`, repli sur `WAYLAND_DISPLAY`.
- **Encodage** : BGRA/XRGB → RGBA, puis PNG via la crate `png` (les API macOS/Windows écrivent
  le PNG elles-mêmes ; Linux en a besoin).

Justification chiffrée (invariant « légèreté ») : dépendances ajoutées uniquement sous
`cfg(target_os = "linux")` — `x11rb`, `wayland-client`, `wayland-protocols-wlr`, `png`, `libc`,
toutes en pur Rust. Serveur MCP release mesuré : 385 912 octets (≈ 0,37 Mo) avant, 777 664 octets
(≈ 0,74 Mo) après — sous 1 Mo, l'objectif est tenu.

## Conséquences

- Les six outils MCP répondent sur X11 ; sur Wayland wlroots (Sway, Hyprland, Wayfire…),
  `capture_window`/`list_windows`/`capture_interactive` renvoient une erreur explicite, comme
  `capture_interactive` sur Windows.
- GNOME/KDE natifs ne fournissent pas `zwlr_screencopy_manager_v1` : la capture y renvoie
  l'erreur explicite « compositeur non wlroots » (le portail XDG reste une piste future,
  documentée ici comme écartée pour l'instant).
- Pas de dépendance système au runtime sur Linux : si aucun serveur X11 ni Wayland n'est
  présent, la connexion échoue avec un message clair (pas de panique).
- Les captures réelles X11/Wayland ne sont pas testables en CI headless : les tests unitaires
  couvrent la conversion de pixels, le rognage et la détection de session.
