use crate::types::{CaptureOptions, CaptureResult, DisplayInfo, Rect, WindowInfo};
use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum CaptureError {
    CommandFailed { command: String, stderr: String },
    Io(std::io::Error),
    Parse(String),
}

impl fmt::Display for CaptureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaptureError::CommandFailed { command, stderr } => {
                write!(f, "échec de la commande {command} : {stderr}")
            }
            CaptureError::Io(e) => write!(f, "erreur I/O : {e}"),
            CaptureError::Parse(msg) => write!(f, "erreur de parsing : {msg}"),
        }
    }
}

impl Error for CaptureError {}

impl From<std::io::Error> for CaptureError {
    fn from(e: std::io::Error) -> Self {
        CaptureError::Io(e)
    }
}

pub type CaptureResultT<T> = Result<T, CaptureError>;

pub trait CaptureProvider: Send + Sync {
    fn platform(&self) -> &'static str;
    fn capture_full_screen(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult>;
    fn capture_window(
        &self,
        window_id: u64,
        options: &CaptureOptions,
    ) -> CaptureResultT<CaptureResult>;
    fn capture_region(&self, rect: Rect, options: &CaptureOptions)
        -> CaptureResultT<CaptureResult>;
    fn capture_interactive(&self, options: &CaptureOptions) -> CaptureResultT<CaptureResult>;
    fn list_displays(&self) -> CaptureResultT<Vec<DisplayInfo>>;
    fn list_windows(&self) -> CaptureResultT<Vec<WindowInfo>>;
    /// Copie le fichier PNG de la capture dans le presse-papiers.
    ///
    /// Implémentation par défaut : no-op (plateformes sans support clipboard).
    /// Un échec ici ne doit pas faire échouer la capture elle-même.
    fn copy_to_clipboard(&self, file_path: &str) -> CaptureResultT<()> {
        let _ = file_path;
        Ok(())
    }
}
