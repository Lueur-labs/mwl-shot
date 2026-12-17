use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Rect {
    pub x: i64,
    pub y: i64,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_main: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WindowInfo {
    pub id: u64,
    pub title: String,
    pub app: String,
    pub bounds: Rect,
}

#[derive(Debug, Clone, Default)]
pub struct CaptureOptions {
    pub output_dir: Option<String>,
    pub display_id: Option<u32>,
}

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub file_path: String,
    pub mime_type: String,
    /// Vrai si l'image a également été copiée dans le presse-papiers
    /// (coller directement dans une conversation, par exemple).
    pub in_clipboard: bool,
}

/// Type MIME unique produit par tous les providers de capture.
///
/// PNG est un format sans perte : la capture écrite sur disque est bit-à-bit
/// identique à ce que l'OS a produit. Aucune étape de post-traitement
/// (floutage, compression avec perte, redimensionnement) n'est appliquée,
/// donc aucune information d'écran ne peut être « récupérée » après coup
/// depuis une zone censée être masquée — il n'existe tout simplement aucune
/// zone masquée. Toute évolution vers un masquage devra rester irréversible
/// (voir `docs/audit-floutage-non-reversibilite.md`).
pub const CAPTURE_MIME_TYPE: &str = "image/png";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_mime_is_lossless_png() {
        // Garde-fou : le format de sortie doit rester un PNG (sans perte).
        // Un format avec perte introduirait une transformation des pixels
        // et donc un risque de réversibilité d'un éventuel masquage.
        assert_eq!(CAPTURE_MIME_TYPE, "image/png");
    }
}
