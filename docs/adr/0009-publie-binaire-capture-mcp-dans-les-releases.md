# 0009 — Publier le binaire autonome `capture-mcp` dans les releases GitHub

- Statut : accepté
- Date : 2026-12-19

## Contexte

Jusqu'ici, le workflow `release.yml` ne publiait que les installateurs de l'application de
bureau (`.dmg` macOS, `.msi` Windows), construits par `dmg.yml` et `installer-windows.yml`
sur `main`. Le serveur MCP, lui, ne s'obtenait que par compilation
(`cargo build --release -p capture-mcp`) — alors que c'est un binaire autonome, sans
runtime, d'environ 0,4 Mo, que tout client MCP (Claude Desktop, etc.) peut exécuter
directement. Publier ce binaire à côté des installateurs supprime l'étape de compilation
pour les utilisateurs qui ne veulent que le serveur MCP.

Modifier le schéma de la CI (nouveau workflow de build + contenu de la release) est une
décision structurante au sens de l'ADR 0001.

## Options

1. **Nouveau workflow `mcp-binaries.yml` + téléchargement dans `release.yml`** : build du
   binaire `capture-mcp` en release sur une matrice de runners (Linux x86_64, Windows
   x86_64, macOS arm64), smoke test MCP (`initialize` + `tools/list`), empaquetage en
   archive nommée par OS/architecture, upload en artifact ; `release.yml` les télécharge
   depuis le dernier run réussi sur `main` et les ajoute à la release, exactement comme le
   `.dmg` et le `.msi` existants. Cohérent avec le schéma déjà en place.
2. **Build des binaires directement dans `release.yml` au moment du tag** : plus simple (un
   seul workflow), mais duplique la chaîne de build dans le workflow de release et allonge
   le run de publication ; le schéma « build sur main, release télécharge » reste préférable
   pour garder les artefacts vérifiés avant publication.
3. **Ne rien publier, garder la compilation locale** : rejeté, le binaire est autonome et
   l'installation sans toolchain Rust est un vrai confort.

## Décision

Option 1. Un workflow `mcp-binaries.yml` construit le binaire `capture-mcp` en release sur
`ubuntu-latest` (Linux x86_64), `windows-latest` (Windows x86_64) et `macos-15` (macOS
arm64), le smoke-teste (JSON-RPC `initialize` + `tools/list`) puis le publie en artifact
sous forme d'archive nommée : `capture-mcp-linux-x86_64.tar.gz`,
`capture-mcp-windows-x86_64.zip`, `capture-mcp-macos-aarch64.tar.gz`. Le workflow
`release.yml` télécharge ces artefacts et les joint à la GitHub Release avec le `.dmg` et le
`.msi`.

## Conséquences

- Les releases publiées contiennent désormais cinq artefacts : deux installateurs
  (application) et trois archives du serveur MCP, une par OS/architecture supporté.
- Les architectures publiées sont documentées dans le README : macOS arm64 (Apple Silicon),
  Windows x86_64, Linux x86_64. macOS Intel (x86_64) n'est pas couvert, comme le `.dmg`
  (build sur `macos-15` uniquement) ; un cross-build ou un runner `macos-13` serait un
  prochain ADR si le besoin émerge.
- Le binaire reste autonome (zéro dépendance au runtime) : l'archive ne contient que
  l'exécutable, renommable librement ; le bit exécutable est restauré à l'extraction
  (`tar.gz`) ou via les propriétés Windows (`.zip`).
- Le smoke test `tools/list` garantit qu'un binaire cassé ne soit pas publié : si le build
  ou le smoke test échoue, aucun artifact n'est produit et la release échoue plutôt que de
  publier un binaire invalide.

## Références

- ADR 0001 (décisions structurantes, dont « schéma de la CI »).
- Workflows `.github/workflows/mcp-binaries.yml` et `.github/workflows/release.yml`.
