use crate::macos::MacOsCaptureProvider;
use crate::provider::CaptureProvider;
use std::error::Error;
use std::fmt;

pub const SUPPORTED_PLATFORMS: &[&str] = &["darwin"];

#[derive(Debug)]
pub struct ProviderError(pub String);

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Error for ProviderError {}

pub fn is_supported_platform(platform: &str) -> bool {
    SUPPORTED_PLATFORMS.contains(&platform)
}

pub fn provider_for(platform: &str) -> Result<Box<dyn CaptureProvider>, ProviderError> {
    match platform {
        "darwin" => Ok(Box::new(MacOsCaptureProvider)),
        other => Err(ProviderError(format!(
            "Plateforme non supportée pour le moment : \"{other}\". Support actuel : {}. Windows et Linux sont prévus ensuite.",
            SUPPORTED_PLATFORMS.join(", ")
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn darwin_is_supported() {
        let provider = provider_for("darwin").unwrap();
        assert_eq!(provider.platform(), "darwin");
        assert!(is_supported_platform("darwin"));
    }

    #[test]
    fn other_platforms_are_rejected_with_clear_message() {
        let err = match provider_for("linux") {
            Err(e) => e.to_string(),
            Ok(_) => panic!("linux ne devrait pas être supporté"),
        };
        assert!(err.contains("non supportée"), "message: {err}");
        assert!(err.contains("darwin"));
        assert!(!is_supported_platform("win32"));
    }
}
