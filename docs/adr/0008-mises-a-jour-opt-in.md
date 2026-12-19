# 0008 — Mises à jour automatiques sur accord explicite (désactivées par défaut)

- Statut : accepté
- Date : 2026-12-19

## Contexte

L'ADR 0003 a introduit la vérification des releases GitHub au lancement de l'app Tauri,
avec le réglage `check_updates` **actif par défaut** : dès le premier lancement, l'app
interrogeait `api.github.com/repos/Lueur-labs/mwl-shot/releases/latest` et proposait de
télécharger la nouvelle version, sans consentement préalable de l'utilisateur. Or aucun
contrôle réseau ni aucun téléchargement depuis le GitHub du projet ne doit avoir lieu
sans l'accord explicite de l'utilisateur.

## Options

1. **Laisser actif par défaut** : simple, mais l'app contacte le réseau et propose un
   téléchargement sans consentement. Rejeté.
2. **Désactivé par défaut + pop-up de première ouverture** : à la première ouverture,
   une boîte de dialogue demande si l'utilisateur souhaite activer les mises à jour, en
   expliquant que l'activation entraîne le téléchargement du fichier depuis le GitHub du
   projet. Le choix est persisté dans `settings.json` (`check_updates` +
   `update_prompt_seen`) ; refus ou fermeture de la pop-up = désactivé, et la question
   n'est plus reposée. Retenu.
3. **Ne jamais vérifier les releases** : trop restrictif, l'utilisateur perd le service.
   Rejeté.

## Décision

Option 2. `Settings::default()` renvoie désormais `check_updates: false` et
`update_prompt_seen: false`. Au lancement, `spawn_update_check` (thread d'arrière-plan)
affiche la pop-up (`tauri-plugin-dialog`, `MessageDialogButtons::YesNo`, `blocking_show`
hors thread principal) tant que `update_prompt_seen` est faux, enregistre le choix, puis
ne lance la vérification des releases que si `check_updates` est vrai. Un `check_updates`
déjà présent dans un `settings.json` existant est traité comme un choix explicite
antérieur (case du tray) : la pop-up n'est pas reposée. La case « Vérifier les mises à
jour » du tray reste le moyen de modifier le choix ensuite.

## Conséquences

- Tant que l'utilisateur n'a pas donné son accord, l'app n'effectue **aucun** appel
  réseau au lancement.
- Le serveur MCP (`capture-mcp`) n'est pas touché : toujours sans accès réseau et sans
  nouvelle dépendance ; seul `capture-app` est modifié.
- La pop-up bloque uniquement le thread d'arrière-plan : le lancement de l'app n'est
  jamais bloqué.
- Réglages existants : un choix explicite antérieur est préservé ; sinon, la pop-up
  s'affiche une fois au prochain lancement, et l'absence de réponse laisse les mises à
  jour désactivées.

Modifie la valeur par défaut décidée dans l'ADR 0003 (Réf. ADR 0003).
