//! Vérification discrète des nouvelles releases GitHub au lancement.
//!
//! Ce module ne dépend pas de Tauri : il manipule des chemins et du JSON,
//! ce qui le rend testable unitairement.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// URL de l'API GitHub pour la dernière release publiée (voir `.github/workflows/release.yml`).
const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/Lueur-labs/mwl-shot/releases/latest";

/// Réglages persistés de l'application (fichier `settings.json`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Interroger les releases GitHub au lancement (désactivable).
    pub check_updates: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            check_updates: true,
        }
    }
}

impl Settings {
    /// Charge les réglages depuis `path` ; renvoie les valeurs par défaut si le fichier est absent ou illisible.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|contenu| serde_json::from_str(&contenu).ok())
            .unwrap_or_default()
    }

    /// Enregistre les réglages dans `path` (dossier parent créé si besoin).
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())
    }
}

/// Chemin du fichier de réglages, dans le dossier de config de l'app.
pub fn settings_path(app_config_dir: &Path) -> PathBuf {
    app_config_dir.join("settings.json")
}

/// Release GitHub intéressant l'utilisateur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Etiquette de la release, ex. `v0.2.0`.
    pub tag: String,
    /// Page de téléchargement de la release.
    pub url: String,
}

/// Extrait les composantes numériques d'une version (`v0.2.0-beta` → `[0, 2, 0]`).
fn composantes(version: &str) -> Vec<u64> {
    version
        .trim_start_matches(['v', 'V'])
        .split('.')
        .map(|part| {
            let chiffres: String = part.chars().take_while(|c| c.is_ascii_digit()).collect();
            chiffres.parse().unwrap_or(0)
        })
        .collect()
}

/// Vrai si `tag` est strictement plus récent que `current` (`v0.2.0` > `0.1.0`).
pub fn is_newer(tag: &str, current: &str) -> bool {
    let tag_parts = composantes(tag);
    let current_parts = composantes(current);
    for i in 0..tag_parts.len().max(current_parts.len()) {
        let a = tag_parts.get(i).copied().unwrap_or(0);
        let b = current_parts.get(i).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

/// Interroge l'API GitHub (5 s max) et renvoie la dernière release publiée.
///
/// Renvoie `None` en cas d'absence de réseau, de réponse non 200 ou de JSON inattendu :
/// l'application ne doit jamais bloquer ni échouer à cause de ce contrôle.
pub fn fetch_latest_release() -> Option<ReleaseInfo> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(5))
        .build();
    let response = agent
        .get(LATEST_RELEASE_URL)
        .set(
            "User-Agent",
            concat!("mwl-shot/", env!("CARGO_PKG_VERSION")),
        )
        .set("Accept", "application/vnd.github+json")
        .call()
        .ok()?;
    if response.status() != 200 {
        return None;
    }
    let body: serde_json::Value = response.into_json().ok()?;
    let tag = body.get("tag_name")?.as_str()?.to_string();
    let url = body
        .get("html_url")
        .and_then(|url| url.as_str())
        .unwrap_or(LATEST_RELEASE_URL)
        .to_string();
    Some(ReleaseInfo { tag, url })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_newer_compare_les_versions() {
        assert!(is_newer("v0.2.0", "0.1.0"));
        assert!(is_newer("v1.0.0", "0.9.9"));
        assert!(is_newer("v0.1.1", "0.1.0"));
        assert!(is_newer("v0.10.0", "v0.9.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("0.1.0", "0.1.0"));
        assert!(!is_newer("v0.1.0", "v0.1.1"));
        assert!(!is_newer("v0.1.0-beta", "0.1.0"));
    }

    #[test]
    fn settings_par_defaut_verifient_les_mises_a_jour() {
        let s: Settings = serde_json::from_str("{}").unwrap();
        assert!(s.check_updates);
        assert_eq!(
            Settings::default(),
            Settings {
                check_updates: true
            }
        );
    }

    #[test]
    fn settings_deserialise_l_option_desactivee() {
        let s: Settings = serde_json::from_str(r#"{"check_updates":false}"#).unwrap();
        assert!(!s.check_updates);
    }

    #[test]
    fn settings_aller_retour_fichier() {
        let dir = std::env::temp_dir().join(format!("mwl-shot-test-{}", std::process::id()));
        let path = settings_path(&dir);
        let settings = Settings {
            check_updates: false,
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path), settings);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn settings_absent_donne_les_valeurs_par_defaut() {
        let path = std::env::temp_dir().join("mwl-shot-test-absent/settings.json");
        assert_eq!(Settings::load(&path), Settings::default());
    }
}
