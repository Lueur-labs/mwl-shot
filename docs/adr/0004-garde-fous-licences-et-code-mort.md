# 0004 — Compléter les garde-fous d'audit : licences (`cargo deny`) et code mort (`cargo machete`)

- Statut : proposé
- Date : 2026-12-17
- Complète : [ADR 0003](0003-revue-de-code-reguliere.md)

## Contexte

L'ADR 0003 pose les garde-fous bloquants de `audit.yml` (clippy, cargo audit, gitleaks) et la
revue globale trimestrielle. Deux trous restaient : les licences des dépendances n'étaient pas
contrôlées, et les dépendances inutilisées n'étaient pas détectées automatiquement.

## Options

1. **Ne rien ajouter** : laisser `cargo deny` et `cargo machete` en manuels. Les licences
   dériveraient sans alarme et le code mort s'accumulerait.
2. **Garde-fous manuels documentés** dans `docs/REVUE.md` seulement. Insuffisant : rien ne
   bloque une PR qui ajoute une dépendance à licence incompatible.
3. **Garde-fous bloquants en CI** : `cargo deny check licenses` (allowlist `deny.toml` relevée
   sur le `Cargo.lock` réel) et `cargo machete` dans `audit.yml`, plus `permissions: contents:
   read` explicites sur les workflows `tests`, `dmg` et `installer-windows`.

## Décision

Option 3. `audit.yml` gagne deux jobs bloquants (`licences`, `code-mort`) ; `deny.toml` à la
racine porte l'allowlist des licences (tout ce qui n'y figure pas est refusé, donc AGPL/SSPL
exclus). Les avertissements clippy existants sont corrigés (`-D warnings` serait sinon rouge
sur `main`) et les deux dépendances inutilisées détectées par `cargo machete` sont retirées.

## Conséquences

- Toute PR qui ajoute une dépendance à licence non listée ou inutilisée échoue en CI.
- `Cargo.lock` est re-résolu (paquets orphelins retirés) avec le retrait des dépendances mortes.
- La revue trimestrielle de `docs/REVUE.md` peut s'appuyer sur des contrôles reproductibles.
