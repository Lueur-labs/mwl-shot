//! Vérification discrète des nouvelles releases GitHub au lancement de l'application.
//!
//! Les releases sont publiées sur `github.com/Lueur-labs/mwl-shot` par le workflow
//! `release.yml` (tags `v*`). La vérification interroge l'API GitHub en arrière-plan
//! et ne signale que si une version strictement plus récente que la version courante
//! existe. Elle est désactivable via le réglage `check_for_updates`, persisté dans
//! `settings.json` (menu « Vérifier les mises à jour au lancement » du tray).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// API GitHub de la dernière release publiée du dépôt.
const LATEST_RELEASE_API: &str = "https://api.github.com/repos/Lueur-labs/mwl-shot/releases/latest";
/// Page des releases, utilisée comme lien de téléchargement par défaut.
const RELEASES_PAGE: &str = "https://github.com/Lueur-labs/mwl-shot/releases";

/// Réglages persistés de l'application (`settings.json` dans le dossier de config).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    /// Vérifier les nouvelles releases au lancement (activé par défaut).
    #[serde(default = "default_check_for_updates")]
    pub check_for_updates: bool,
}

fn default_check_for_updates() -> bool {
    true
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            check_for_updates: default_check_for_updates(),
        }
    }
}

/// Chemin du fichier de réglages dans le dossier de config de l'app.
pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

/// Charge les réglages ; retombe sur les valeurs par défaut si le fichier est
/// absent ou illisible.
pub fn load_settings(config_dir: &Path) -> Settings {
    std::fs::read_to_string(settings_path(config_dir))
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

/// Enregistre les réglages (crée le dossier de config au besoin).
pub fn save_settings(config_dir: &Path, settings: &Settings) -> std::io::Result<()> {
    std::fs::create_dir_all(config_dir)?;
    let json = serde_json::to_string_pretty(settings).map_err(std::io::Error::other)?;
    std::fs::write(settings_path(config_dir), json)
}

/// Dernière release publiée sur GitHub.
#[derive(Debug, Clone)]
pub struct LatestRelease {
    /// Tag de la release (ex. `v0.2.0`).
    pub tag: String,
    /// Lien de téléchargement (page de la release).
    pub url: String,
}

/// Interroge l'API GitHub (`User-Agent` obligatoire, timeout global de 10 s).
/// Renvoie `None` en cas d'erreur réseau ou de réponse inattendue : la vérification
/// reste discrète et ne doit jamais bloquer ni faire échouer le lancement.
pub fn fetch_latest_release() -> Option<LatestRelease> {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut response = agent
        .get(LATEST_RELEASE_API)
        .header("User-Agent", "mwl-shot")
        .header("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    let body: serde_json::Value = response.body_mut().read_json().ok()?;
    let tag = body.get("tag_name")?.as_str()?.to_string();
    let url = body
        .get("html_url")
        .and_then(|value| value.as_str())
        .map(str::to_string)
        .unwrap_or_else(|| RELEASES_PAGE.to_string());
    Some(LatestRelease { tag, url })
}

/// Parse un tag `vX.Y.Z` ou une version `X.Y.Z` en triplet (majeure, mineure, correctif).
fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let trimmed = text.trim();
    let stripped = trimmed.strip_prefix('v').unwrap_or(trimmed);
    let mut parts = stripped.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

/// `true` si le tag publié est strictement plus récent que la version courante.
pub fn is_newer_release(tag: &str, current_version: &str) -> bool {
    match (parse_version(tag), parse_version(current_version)) {
        (Some(release), Some(current)) => release > current,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_version_accepte_un_tag_prefixe_v() {
        assert_eq!(parse_version("v0.2.1"), Some((0, 2, 1)));
    }

    #[test]
    fn parse_version_accepte_une_version_simple() {
        assert_eq!(parse_version("0.1.0"), Some((0, 1, 0)));
    }

    #[test]
    fn parse_version_complete_les_champs_manquants() {
        assert_eq!(parse_version("v1"), Some((1, 0, 0)));
    }

    #[test]
    fn parse_version_rejette_le_non_numerique() {
        assert_eq!(parse_version("nightly"), None);
    }

    #[test]
    fn is_newer_release_compare_les_triplets() {
        assert!(is_newer_release("v0.2.0", "0.1.0"));
        assert!(is_newer_release("v1.0.0", "0.9.9"));
        assert!(!is_newer_release("v0.1.0", "0.1.0"));
        assert!(!is_newer_release("v0.0.9", "0.1.0"));
        assert!(!is_newer_release("inconnu", "0.1.0"));
    }

    #[test]
    fn les_mises_a_jour_sont_activees_par_defaut() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.check_for_updates);
        assert!(Settings::default().check_for_updates);
    }
}
