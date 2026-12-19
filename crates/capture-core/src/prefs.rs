use std::env;
use std::str::FromStr;

/// Variable d'environnement qui choisit le mode de capture lancé par défaut.
pub const CAPTURE_DEFAULT_MODE_ENV: &str = "CAPTURE_DEFAULT_MODE";

/// Mode de capture lancé par défaut par l'application de bureau.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CaptureMode {
    /// Capture de l'écran complet.
    #[default]
    Screen,
    /// Capture de la fenêtre au premier plan.
    Window,
    /// Capture interactive : l'utilisateur sélectionne la zone à capturer.
    Selection,
}

impl CaptureMode {
    /// Identifiant stable du mode, utilisé par la variable d'environnement.
    pub fn as_str(&self) -> &'static str {
        match self {
            CaptureMode::Screen => "screen",
            CaptureMode::Window => "window",
            CaptureMode::Selection => "selection",
        }
    }

    /// Libellé affiché dans l'interface, en français.
    pub fn label(&self) -> &'static str {
        match self {
            CaptureMode::Screen => "Capturer l'écran",
            CaptureMode::Window => "Capturer la fenêtre au premier plan",
            CaptureMode::Selection => "Capturer une sélection",
        }
    }
}

impl FromStr for CaptureMode {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "screen" | "ecran" | "écran" => Ok(CaptureMode::Screen),
            "window" | "fenetre" | "fenêtre" => Ok(CaptureMode::Window),
            "selection" | "sélection" => Ok(CaptureMode::Selection),
            other => Err(format!(
                "mode inconnu : {other} (attendu : screen, window ou selection)"
            )),
        }
    }
}

/// Résout le mode de capture lancé par défaut.
///
/// Lit la variable d'environnement `CAPTURE_DEFAULT_MODE` (`screen`, `window`
/// ou `selection`, formes françaises acceptées) ; une valeur absente ou
/// invalide retombe sur `screen`, le comportement historique.
pub fn resolve_default_mode() -> CaptureMode {
    env::var(CAPTURE_DEFAULT_MODE_ENV)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_english_and_french_values() {
        assert_eq!("screen".parse(), Ok(CaptureMode::Screen));
        assert_eq!("ÉCRAN".parse(), Ok(CaptureMode::Screen));
        assert_eq!("écran".parse(), Ok(CaptureMode::Screen));
        assert_eq!("window".parse(), Ok(CaptureMode::Window));
        assert_eq!("Fenêtre".parse(), Ok(CaptureMode::Window));
        assert_eq!("selection".parse(), Ok(CaptureMode::Selection));
        assert_eq!("Sélection".parse(), Ok(CaptureMode::Selection));
        assert_eq!(" selection ".parse(), Ok(CaptureMode::Selection));
    }

    #[test]
    fn parse_rejects_unknown_values() {
        assert!("étendue".parse::<CaptureMode>().is_err());
        assert!("".parse::<CaptureMode>().is_err());
    }

    #[test]
    fn default_mode_is_screen() {
        assert_eq!(CaptureMode::default(), CaptureMode::Screen);
        assert_eq!(CaptureMode::default().as_str(), "screen");
    }

    #[test]
    fn env_var_overrides_default_mode() {
        // Mutex pour éviter les race conditions avec les autres tests qui
        // lisent CAPTURE_DEFAULT_MODE (les tests Rust tournent en parallèle).
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap();

        env::set_var(CAPTURE_DEFAULT_MODE_ENV, "selection");
        assert_eq!(resolve_default_mode(), CaptureMode::Selection);
        env::set_var(CAPTURE_DEFAULT_MODE_ENV, "fenêtre");
        assert_eq!(resolve_default_mode(), CaptureMode::Window);
        env::set_var(CAPTURE_DEFAULT_MODE_ENV, "invalide");
        assert_eq!(resolve_default_mode(), CaptureMode::Screen);
        env::remove_var(CAPTURE_DEFAULT_MODE_ENV);
        assert_eq!(resolve_default_mode(), CaptureMode::Screen);
    }
}
