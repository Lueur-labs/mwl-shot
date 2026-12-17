//! Réglages de l'application, persistés dans un fichier JSON unique.
//!
//! Un seul endroit pour tous les réglages : dossier de sortie, format
//! d'image et raccourci clavier. Le panneau de réglages de l'interface
//! lit et écrit cette structure, rien d'autre.

use capture_core::output::default_output_dir;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Format d'image unique produit par l'application (PNG sans perte).
pub const DEFAULT_FORMAT: &str = "png";

/// Raccourci clavier proposé par défaut pour « Capturer l'écran ».
pub const DEFAULT_SHORTCUT: &str = "CmdOrCtrl+Shift+C";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Dossier de sortie des captures (vide = dossier par défaut du système).
    pub output_dir: String,
    /// Format d'image (actuellement toujours `png`, seul format sans perte).
    pub format: String,
    /// Raccourci clavier de la capture d'écran (accélérateur Tauri).
    pub shortcut: String,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            output_dir: default_output_dir().to_string_lossy().to_string(),
            format: DEFAULT_FORMAT.to_string(),
            shortcut: DEFAULT_SHORTCUT.to_string(),
        }
    }
}

/// Chemin du fichier de réglages (`MWL_SHOT_SETTINGS` prioritaire).
pub fn settings_path() -> PathBuf {
    if let Some(path) = std::env::var_os("MWL_SHOT_SETTINGS") {
        return PathBuf::from(path);
    }
    let base = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(".config").join("mwl-shot").join("settings.json")
}

impl Settings {
    /// Charge les réglages depuis le disque ; repli sur les valeurs par défaut.
    pub fn load() -> Self {
        match fs::read_to_string(settings_path()) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Settings::default(),
        }
    }

    /// Persiste les réglages sur le disque.
    pub fn save(&self) -> Result<(), String> {
        let path = settings_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_png_and_shortcut() {
        let s = Settings::default();
        assert_eq!(s.format, "png");
        assert!(!s.shortcut.is_empty());
        assert!(!s.output_dir.is_empty());
    }

    #[test]
    fn save_then_load_roundtrip() {
        let path = std::env::temp_dir().join(format!("mwl-shot-settings-test-{}.json", std::process::id()));
        std::env::set_var("MWL_SHOT_SETTINGS", &path);
        let saved = Settings {
            output_dir: "/tmp/captures-test".to_string(),
            format: "png".to_string(),
            shortcut: "CmdOrCtrl+Shift+4".to_string(),
        };
        saved.save().unwrap();
        let loaded = Settings::load();
        std::env::remove_var("MWL_SHOT_SETTINGS");
        let _ = fs::remove_file(&path);
        assert_eq!(loaded, saved);
    }

    #[test]
    fn missing_file_falls_back_to_defaults() {
        let path = std::env::temp_dir().join(format!("mwl-shot-settings-absent-{}.json", std::process::id()));
        std::env::set_var("MWL_SHOT_SETTINGS", &path);
        let loaded = Settings::load();
        std::env::remove_var("MWL_SHOT_SETTINGS");
        assert_eq!(loaded, Settings::default());
    }
}
