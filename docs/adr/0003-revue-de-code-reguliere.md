# 0003 — Revue de code régulière : garde-fous CI bloquants et revue globale trimestrielle

- Statut : accepté
- Date : 2026-12-17

## Contexte

La CI vérifie déjà le formatage (`cargo fmt --all --check`), les tests et le build release sur
chaque PR (`tests.yml`). Il manque des garde-fous bloquants sur la qualité et la sécurité du code
(lints, vulnérabilités des dépendances, secrets) et une revue périodique de l'ensemble du dépôt :
aujourd'hui, seul le diff d'une PR est relu, le code mort et les décisions obsolètes ne sont jamais
repassés en revue.

## Options

1. **Rien de plus** : la revue de PR suffit. Le code mort et les dettes silencieuses s'accumulent
   sans jamais être recherchées.
2. **Garde-fous CI bloquants seuls** (`clippy -D warnings`, `cargo audit`, `gitleaks` sur chaque PR).
   Bon pour les régressions courantes, mais ne relit jamais l'existant.
3. **Garde-fous CI + revue globale trimestrielle** : option 2, plus un déclenchement planifié
   d'`audit.yml` quatre fois par an, adossé à une checklist écrite (`docs/REVUE.md`).

## Décision

Option 3. Un nouveau workflow `audit.yml` exécute sur chaque push/PR vers `main` :

- `cargo clippy --all-targets -- -D warnings` ;
- `cargo audit` (base RUSTSEC) ;
- `gitleaks detect --redact --log-opts=--all` (historique complet, secrets redactés dans les logs) ;

et se déclenche en plus le 1er janvier, avril, juillet et octobre pour la revue globale
trimestrielle, ainsi qu'en manuel (`workflow_dispatch`). Le checkout respecte le schéma sha256 du
dépôt (`git init --object-format=sha256` puis `git fetch` du SHA, jamais `actions/checkout`).
`docs/REVUE.md` porte la checklist de revue partagée. Les permissions du workflow sont limitées
à `contents: read`.

## Conséquences

- Une PR qui introduit un avertissement clippy, une dépendance vulnérable ou un secret échoue
  en CI avant revue humaine.
- La revue globale trimestrielle porte sur tout le dépôt, en priorisant les fichiers récemment
  modifiés (`git log --name-only`).
- Coût : quelques minutes de runner ubuntu par PR et par trimestre ; `cargo install cargo-audit`
  allonge le job (cache `rust-cache` conservé).
- Risque : un gate trop strict bloque des PR saines — commencer avec clippy/audit/gitleaks et
  assouplir en revue si un faux positif se répète. `cargo deny` reste une piste à creuser.
- Hors périmètre : la rotation de deux relecteurs (organisation d'équipe) et la signature des
  installeurs.

## Références

- Checklist et cadence : `docs/REVUE.md`.
- Règles ADR : `AGENTS.md`, section « Décisions (ADR) », et ADR 0001.
