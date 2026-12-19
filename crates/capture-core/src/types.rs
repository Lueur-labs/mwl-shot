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
    pub format: OutputFormat,
    pub quality: Option<u8>,
    /// Zones à masquer de façon irréversible avant toute sortie (fichier,
    /// retour base64 MCP, presse-papiers). Voir `crate::mask`.
    pub masks: Vec<crate::mask::MaskZone>,
}

impl CaptureOptions {
    /// Qualité JPEG effective : bornée à 1..=100, `DEFAULT_JPEG_QUALITY` si absente.
    pub fn jpeg_quality(&self) -> u8 {
        self.quality.unwrap_or(DEFAULT_JPEG_QUALITY).clamp(1, 100)
    }
}

/// Format de sortie d'une capture.
///
/// `Png` reste le défaut et le seul format sans perte : la capture écrite sur
/// disque est bit-à-bit identique à ce que l'OS a produit (voir
/// `docs/audit-floutage-non-reversibilite.md`). `Jpeg` est une option explicite,
/// avec perte et qualité réglable, pour garder les fichiers légers quand le contenu
/// n'exige pas la non-réversibilité.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputFormat {
    #[default]
    Png,
    Jpeg,
}

impl OutputFormat {
    /// Parse un format demandé par un client MCP (`png`, `jpeg` ou `jpg`).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "png" => Some(Self::Png),
            "jpeg" | "jpg" => Some(Self::Jpeg),
            _ => None,
        }
    }

    pub fn extension(&self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    pub fn mime_type(&self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

/// Qualité JPEG appliquée quand `format = jpeg` et qu'aucune qualité n'est fournie.
pub const DEFAULT_JPEG_QUALITY: u8 = 80;

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub file_path: String,
    pub mime_type: String,
}

/// Options de la capture texte du terminal (scrollback).
#[derive(Debug, Clone, Default)]
pub struct TerminalOptions {
    pub output_dir: Option<String>,
    pub max_lines: Option<u32>,
}

/// Résultat d'une capture texte de terminal : le scrollback en texte brut,
/// bien plus léger qu'une image PNG de la même fenêtre.
#[derive(Debug, Clone)]
pub struct TerminalCapture {
    pub file_path: String,
    pub text: String,
}

/// Garde les `max` dernières lignes d'un texte (la fin du scrollback est la
/// partie la plus utile pour un agent). Retourne une chaîne normalisée sans
/// saut de ligne final.
pub fn last_lines(text: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() <= max {
        lines.join("\n")
    } else {
        lines[lines.len() - max..].join("\n")
    }
}

/// Type MIME du format de sortie par défaut.
///
/// PNG est un format sans perte : la capture écrite sur disque est bit-à-bit
/// identique à ce que l'OS a produit. Aucune étape de post-traitement
/// (floutage, compression avec perte, redimensionnement) n'est appliquée,
/// donc aucune information d'écran ne peut être « récupérée » après coup
/// depuis une zone censée être masquée — il n'existe tout simplement aucune
/// zone masquée. Toute évolution vers un masquage devra rester irréversible
/// (voir `docs/audit-floutage-non-reversibilite.md`). Le JPEG, avec perte, n'est
/// proposé qu'en option explicite (`OutputFormat::Jpeg`).
pub const CAPTURE_MIME_TYPE: &str = "image/png";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_mime_is_lossless_png() {
        // Garde-fou : le format de sortie par défaut doit rester un PNG (sans perte).
        // Un format avec perte introduirait une transformation des pixels
        // et donc un risque de réversibilité d'un éventuel masquage.
        assert_eq!(CAPTURE_MIME_TYPE, "image/png");
        assert_eq!(OutputFormat::default(), OutputFormat::Png);
        assert_eq!(OutputFormat::default().mime_type(), CAPTURE_MIME_TYPE);
    }

    #[test]
    fn output_format_parse() {
        assert_eq!(OutputFormat::parse("png"), Some(OutputFormat::Png));
        assert_eq!(OutputFormat::parse("JPEG"), Some(OutputFormat::Jpeg));
        assert_eq!(OutputFormat::parse("jpg"), Some(OutputFormat::Jpeg));
        assert_eq!(OutputFormat::parse("gif"), None);
    }

    #[test]
    fn output_format_extension_and_mime() {
        assert_eq!(OutputFormat::Png.extension(), "png");
        assert_eq!(OutputFormat::Jpeg.extension(), "jpg");
        assert_eq!(OutputFormat::Jpeg.mime_type(), "image/jpeg");
    }

    #[test]
    fn jpeg_quality_is_clamped_and_defaulted() {
        let o = CaptureOptions::default();
        assert_eq!(o.jpeg_quality(), DEFAULT_JPEG_QUALITY);
        let o = CaptureOptions {
            quality: Some(0),
            ..Default::default()
        };
        assert_eq!(o.jpeg_quality(), 1);
        let o = CaptureOptions {
            quality: Some(250),
            ..Default::default()
        };
        assert_eq!(o.jpeg_quality(), 100);
        let o = CaptureOptions {
            quality: Some(42),
            ..Default::default()
        };
        assert_eq!(o.jpeg_quality(), 42);
    }

    #[test]
    fn last_lines_garde_la_fin_du_scrollback() {
        let text = "l1\nl2\nl3\nl4\n";
        assert_eq!(last_lines(text, 2), "l3\nl4");
        assert_eq!(last_lines(text, 10), "l1\nl2\nl3\nl4");
        assert_eq!(last_lines(text, 0), "");
    }

    #[test]
    fn last_lines_texte_vide() {
        assert_eq!(last_lines("", 5), "");
    }
}
