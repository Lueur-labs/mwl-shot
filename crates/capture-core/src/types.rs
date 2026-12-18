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
