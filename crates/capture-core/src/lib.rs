pub mod encode;
pub mod mask;
pub mod output;
pub mod platform;
pub mod prefs;
pub mod provider;
pub mod types;

#[cfg(target_os = "linux")]
pub mod linux;
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

pub use mask::{MaskMode, MaskZone, PIXELATE_BLOCK_SIZE};
pub use platform::{provider_for, ProviderError, SUPPORTED_PLATFORMS};
pub use prefs::{resolve_default_mode, CaptureMode, CAPTURE_DEFAULT_MODE_ENV};
pub use provider::CaptureProvider;
pub use types::{
    last_lines, parse_rect_line, parse_rect_output, CaptureOptions, CaptureResult, DisplayInfo,
    OutputFormat, Rect, TerminalCapture, TerminalOptions, WindowInfo, CAPTURE_MIME_TYPE,
};
