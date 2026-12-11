# Sécurité

Ce dépôt capture l'écran et écrit des fichiers pilotés par un client IA local via le protocole
MCP. Les surfaces sensibles sont donc les commandes système, les chemins de sortie et le
parsing des messages JSON-RPC.

## Versions suivies

| Version | Supportée |
| --- | --- |
| `main` (0.1.x) | oui |

Le projet n'a pas encore de version publiée : seules les corrections présentes sur `main`
sont prises en compte.

## Signaler une vulnérabilité

N'ouvrez pas d'issue publique pour une vulnérabilité : elle serait immédiatement visible et
exploitable par tous.

1. Utilisez le signalement privé GitHub (Private Vulnerability Reporting) :
   <https://github.com/Lueur-labs/mwl-shot/security/advisories/new>
2. Si ce formulaire n'est pas disponible, ouvrez une issue **sans détail technique** en
   demandant un canal privé ; un mainteneur fournira un moyen de contact confidentiel.

Le rapport reste visible des seuls mainteneurs jusqu'à la publication de l'avis.

Un rapport exploitable contient : la version ou le commit, le système, une reproduction minimale,
l'impact concret et le PoC s'il existe. Retirez-y les chemins personnels et les données d'écran
sensibles.

## Périmètre

Dans le périmètre :

- **serveur MCP** (`crates/capture-mcp`) : parsing JSON-RPC 2.0 sur stdio, validation des
  arguments (`rect`, `windowId`, `display`, `outputDir`), gestion des erreurs et des méthodes
  inconnues ;
- **exécution de commandes** (`crates/capture-core/src/macos.rs`) : construction des arguments
  passés à `screencapture`, `osascript` et `system_profiler`, et injection d'arguments ou de
  scripts à travers les paramètres MCP ;
- **écriture de fichiers** (`crates/capture-core/src/output.rs`) : création du dossier de
  sortie, `outputDir` fourni par le client et variable `CAPTURE_OUTPUT_DIR`, risque de
  traversée de chemin, d'écrasement ou d'écriture hors du dossier prévu ;
- **application Tauri** (`crates/capture-app`) : commandes exposées au frontend, permissions de
  l'overlay, traitement du contenu renvoyé par les commandes système.

Hors périmètre : vulnérabilités du système d'exploitation et des permissions macOS, failles des
crates tierces (à signaler en amont, puis ici si l'impact touche ce projet), configuration des
clients IA (Claude Desktop et autres), et tout ce qui suppose un attaquant disposant déjà d'un
accès local avec les mêmes droits que l'utilisateur.

Le serveur MCP ne fait aucun accès réseau et n'expose aucun port.

## Délais

Objectifs indicatifs, sans engagement : accusé de réception sous 3 jours ouvrés, première
évaluation sous 10 jours, correctif selon la gravité et la complexité. La divulgation est
coordonnée via l'avis GitHub ; le rapporteur est crédité s'il le souhaite.
