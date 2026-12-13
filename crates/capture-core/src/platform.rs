#[cfg(target_os = "linux")]
use crate::linux::LinuxCaptureProvider;
use crate::macos::MacOsCaptureProvider;
use crate::provider::CaptureProvider;
#[cfg(target_os = "windows")]
use crate::windows::WindowsCaptureProvider;
use std::error::Error;
use std::fmt;

#[cfg(target_os = "windows")]
pub const SUPPORTED_PLATFORMS: &[&str] = &["macos", "darwin", "windows", "win32"];
#[cfg(target_os = "linux")]
pub const SUPPORTED_PLATFORMS: &[&str] = &["macos", "darwin", "linux"];
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
pub const SUPPORTED_PLATFORMS: &[&str] = &["macos", "darwin"];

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
        "macos" | "darwin" => Ok(Box::new(MacOsCaptureProvider)),
        #[cfg(target_os = "linux")]
        "linux" => Ok(Box::new(LinuxCaptureProvider)),
        #[cfg(target_os = "windows")]
        "windows" | "win32" => Ok(Box::new(WindowsCaptureProvider)),
        other => Err(ProviderError(format!(
            "Plateforme non supportée pour le moment : \"{other}\". Support actuel : {}.",
            SUPPORTED_PLATFORMS.join(", ")
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_is_supported_under_both_names() {
        // std::env::consts::OS vaut "macos" sur macOS, "darwin" côté Node/process.platform
        for name in ["macos", "darwin"] {
            let provider = provider_for(name).unwrap();
            assert_eq!(provider.platform(), "macos");
            assert!(is_supported_platform(name));
        }
    }

    #[test]
    fn other_platforms_are_rejected_with_clear_message() {
        let err = match provider_for("freebsd") {
            Err(e) => e.to_string(),
            Ok(_) => panic!("freebsd ne devrait pas être supporté"),
        };
        assert!(err.contains("non supportée"), "message: {err}");
        assert!(err.contains("macos"));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_is_supported() {
        let provider = provider_for("linux").unwrap();
        assert_eq!(provider.platform(), "linux");
        assert!(is_supported_platform("linux"));
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn linux_is_not_supported_off_linux() {
        assert!(!is_supported_platform("linux"));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_is_supported() {
        let provider = provider_for("windows").unwrap();
        assert_eq!(provider.platform(), "windows");
        assert!(is_supported_platform("windows"));
        assert!(is_supported_platform("win32"));
    }

    #[cfg(not(target_os = "windows"))]
    #[test]
    fn windows_is_not_supported_off_windows() {
        assert!(!is_supported_platform("windows"));
    }
}
