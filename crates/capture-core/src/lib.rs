pub mod output;
pub mod platform;
pub mod provider;
pub mod types;

pub mod macos;

pub use platform::{provider_for, ProviderError, SUPPORTED_PLATFORMS};
pub use provider::CaptureProvider;
pub use types::{CaptureOptions, CaptureResult, DisplayInfo, Rect, WindowInfo};
