//! Transcodage du PNG de capture vers le format de sortie demandé.
//!
//! Toutes les plateformes produisent d'abord un PNG (sans perte) : c'est le
//! format par défaut et il préserve l'invariant de non-réversibilité. Quand le
//! client demande explicitement du JPEG, le PNG est décodé puis ré-encodé en
//! JPEG avec une qualité réglable (1..=100), en pur Rust (`png` + `jpeg-encoder`,
//! aucune dépendance système au runtime).

use crate::provider::{CaptureError, CaptureResultT};
use crate::types::{CaptureResult, OutputFormat};
use std::fs;
use std::path::{Path, PathBuf};

/// Décode un PNG en mémoire et l'encode en JPEG (qualité 1..=100).
///
/// Retourne les octets JPEG (marqueurs SOI `FF D8` … EOI `FF D9`).
pub fn png_bytes_to_jpeg(png: &[u8], quality: u8) -> CaptureResultT<Vec<u8>> {
    // EXPAND : palette → RGB/RGBA, niveaux de gris < 8 bits → 8 bits.
    // STRIP_16 : échantillons 16 bits → 8 bits (le JPEG encode en 8 bits).
    let mut decoder = png::Decoder::new(png);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| CaptureError::Parse(format!("décodage PNG : {e}")))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| CaptureError::Parse(format!("décodage PNG : {e}")))?;
    let (width, height) = (info.width, info.height);
    if width == 0 || height == 0 || width > u16::MAX as u32 || height > u16::MAX as u32 {
        return Err(CaptureError::Parse(format!(
            "dimensions {width}x{height} hors limites pour un encodage JPEG"
        )));
    }
    let raw = &buf[..info.buffer_size()];
    // Le JPEG n'a pas de canal alpha : il est ignoré (captures d'écran opaques)
    // ou abandonné (niveau de gris + alpha).
    let (pixels, color_type) = match info.color_type {
        png::ColorType::Grayscale => (raw.to_vec(), jpeg_encoder::ColorType::Luma),
        png::ColorType::Rgb => (raw.to_vec(), jpeg_encoder::ColorType::Rgb),
        png::ColorType::Rgba => (raw.to_vec(), jpeg_encoder::ColorType::Rgba),
        png::ColorType::GrayscaleAlpha => (
            raw.as_chunks::<2>().0.iter().map(|c| c[0]).collect(),
            jpeg_encoder::ColorType::Luma,
        ),
        other => {
            return Err(CaptureError::Parse(format!(
                "type de couleur PNG non pris en charge pour le JPEG : {other:?}"
            )))
        }
    };
    let mut out = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));
    encoder
        .encode(&pixels, width as u16, height as u16, color_type)
        .map_err(|e| CaptureError::Parse(format!("encodage JPEG : {e}")))?;
    Ok(out)
}

/// Transcode un fichier PNG en JPEG (qualité 1..=100) à côté du PNG, puis
/// supprime le PNG. Retourne le chemin du fichier `.jpg` produit.
pub fn png_file_to_jpeg_file(png_path: &Path, quality: u8) -> CaptureResultT<PathBuf> {
    let bytes = fs::read(png_path).map_err(CaptureError::Io)?;
    let jpeg = png_bytes_to_jpeg(&bytes, quality)?;
    let jpg_path = png_path.with_extension(OutputFormat::Jpeg.extension());
    fs::write(&jpg_path, &jpeg).map_err(CaptureError::Io)?;
    fs::remove_file(png_path).map_err(CaptureError::Io)?;
    Ok(jpg_path)
}

/// Applique le format de sortie demandé à une capture PNG écrite sur disque.
///
/// - `Png` : le fichier PNG est conservé tel quel (sans perte, non-réversible) ;
/// - `Jpeg` : le PNG est transcodé en `.jpg` avec la qualité demandée
///   (`options.quality`, ou `DEFAULT_JPEG_QUALITY`), puis supprimé.
pub fn finalize_capture(
    png_file: PathBuf,
    format: OutputFormat,
    quality: Option<u8>,
) -> CaptureResultT<CaptureResult> {
    match format {
        OutputFormat::Png => Ok(CaptureResult {
            file_path: png_file.to_string_lossy().to_string(),
            mime_type: OutputFormat::Png.mime_type().to_string(),
        }),
        OutputFormat::Jpeg => {
            let q = quality
                .unwrap_or(crate::types::DEFAULT_JPEG_QUALITY)
                .clamp(1, 100);
            let jpg = png_file_to_jpeg_file(&png_file, q)?;
            Ok(CaptureResult {
                file_path: jpg.to_string_lossy().to_string(),
                mime_type: OutputFormat::Jpeg.mime_type().to_string(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Encode un PNG 2x2 RGB en mémoire avec la crate `png`.
    fn tiny_png() -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 2, 2);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer
                .write_image_data(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0])
                .unwrap();
        }
        out
    }

    #[test]
    fn png_bytes_to_jpeg_produit_un_jpeg_valide() {
        let jpeg = png_bytes_to_jpeg(&tiny_png(), 80).unwrap();
        assert!(jpeg.starts_with(&[0xFF, 0xD8]), "marqueur SOI absent");
        assert!(jpeg.ends_with(&[0xFF, 0xD9]), "marqueur EOI absent");
        assert!(jpeg.len() > 100, "en-têtes JFIF présents attendus");
    }

    #[test]
    fn jpeg_quality_change_la_taille_produite() {
        // Image 64x64 pseudo-aléatoire (déterministe) : plus la qualité est haute,
        // plus le JPEG est gros.
        let (w, h) = (64u32, 64u32);
        let mut rgb = vec![0u8; (w * h * 3) as usize];
        let mut state = 0x12345678u32;
        for px in rgb.as_chunks_mut::<3>().0 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            px.copy_from_slice(&[(state >> 24) as u8, (state >> 16) as u8, (state >> 8) as u8]);
        }
        let mut png = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png, w, h);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .unwrap()
                .write_image_data(&rgb)
                .unwrap();
        }
        let low = png_bytes_to_jpeg(&png, 10).unwrap();
        let high = png_bytes_to_jpeg(&png, 100).unwrap();
        assert!(
            high.len() > low.len(),
            "q100 ({}) > q10 ({})",
            high.len(),
            low.len()
        );
    }

    #[test]
    fn png_bytes_to_jpeg_rejette_un_png_invalide() {
        let err = png_bytes_to_jpeg(b"ceci n'est pas un png", 80).unwrap_err();
        assert!(err.to_string().contains("décodage PNG"));
    }

    #[test]
    fn png_file_to_jpeg_file_remplace_le_png() {
        let dir = std::env::temp_dir().join(format!("capture-encode-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let png_path = dir.join("capture-test.png");
        fs::write(&png_path, tiny_png()).unwrap();
        let jpg = png_file_to_jpeg_file(&png_path, 70).unwrap();
        assert_eq!(jpg, dir.join("capture-test.jpg"));
        assert!(jpg.exists());
        assert!(!png_path.exists(), "le PNG source doit être supprimé");
        let bytes = fs::read(&jpg).unwrap();
        assert!(bytes.starts_with(&[0xFF, 0xD8]));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finalize_png_conserve_le_fichier_tel_quel() {
        let dir =
            std::env::temp_dir().join(format!("capture-finalize-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let png_path = dir.join("capture-test.png");
        fs::write(&png_path, tiny_png()).unwrap();
        let res = finalize_capture(png_path.clone(), OutputFormat::Png, None).unwrap();
        assert_eq!(res.mime_type, "image/png");
        assert!(png_path.exists());
        assert!(res.file_path.ends_with(".png"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn finalize_jpeg_transcode_avec_qualite() {
        let dir = std::env::temp_dir().join(format!("capture-finalize-jpg-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let png_path = dir.join("capture-test.png");
        fs::write(&png_path, tiny_png()).unwrap();
        let res = finalize_capture(png_path.clone(), OutputFormat::Jpeg, Some(60)).unwrap();
        assert_eq!(res.mime_type, "image/jpeg");
        assert!(res.file_path.ends_with(".jpg"));
        assert!(Path::new(&res.file_path).exists());
        assert!(!png_path.exists());
        fs::remove_dir_all(&dir).ok();
    }
}
