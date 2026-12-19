//! Masquage irréversible de zones d'une capture (pixelisation ou noir opaque).
//!
//! Objectif de sécurité : détruire définitivement l'information masquée, pas
//! la déplacer. Une fois le masquage appliqué, ni le fichier écrit, ni le
//! retour base64 MCP, ni la copie dans le presse-papiers ne contiennent les
//! pixels d'origine, et aucun paramètre permettant de les reconstruire n'est
//! conservé (voir `docs/audit-floutage-non-reversibilite.md`).
//!
//! Le masquage s'applique dans `encode::finalize_capture`, avant toute sortie :
//! le fichier final sur disque est le seul artefact produit, et les trois
//! sorties (fichier, base64 MCP, presse-papiers) en dérivent.

use crate::provider::{CaptureError, CaptureResultT};
use crate::types::Rect;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Taille de bloc de la pixelisation (mosaïque), en pixels.
///
/// Constante non configurable : un bloc de 16×16 (256 pixels) est réduit à une
/// seule couleur moyenne, ce qui rend la reconstruction des pixels d'origine
/// impossible par le calcul. Un bloc plus petit affaiblirait la garantie.
pub const PIXELATE_BLOCK_SIZE: u32 = 16;

/// Mode de masquage d'une zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MaskMode {
    /// Mosaïque irréversible : chaque bloc de [`PIXELATE_BLOCK_SIZE`] pixels
    /// est remplacé par sa couleur moyenne.
    Pixelate,
    /// Noir opaque : tous les pixels de la zone passent à `#000000FF`.
    Black,
}

impl MaskMode {
    /// Parse un mode demandé par un client MCP (`pixelate` ou `black`).
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "pixelate" => Some(Self::Pixelate),
            "black" => Some(Self::Black),
            _ => None,
        }
    }
}

/// Une zone rectangulaire à masquer, en pixels dans l'image capturée
/// (origine en haut à gauche), avec son mode de masquage.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MaskZone {
    pub rect: Rect,
    pub mode: MaskMode,
}

/// Décode un PNG en mémoire vers un buffer RGBA 8 bits.
pub fn decode_png_rgba(png: &[u8]) -> CaptureResultT<(u32, u32, Vec<u8>)> {
    // EXPAND : palette → RGB/RGBA, niveaux de gris < 8 bits → 8 bits.
    // STRIP_16 : échantillons 16 bits → 8 bits.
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
    if width == 0 || height == 0 {
        return Err(CaptureError::Parse("image de dimension nulle".to_string()));
    }
    let raw = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => raw
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => raw.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => raw
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        other => {
            return Err(CaptureError::Parse(format!(
                "type de couleur PNG non pris en charge pour le masquage : {other:?}"
            )))
        }
    };
    Ok((width, height, rgba))
}

/// Encode un buffer RGBA 8 bits en PNG (sans perte).
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> CaptureResultT<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|e| CaptureError::Parse(format!("encodage PNG : {e}")))?;
        writer
            .write_image_data(rgba)
            .map_err(|e| CaptureError::Parse(format!("encodage PNG : {e}")))?;
    }
    Ok(out)
}

/// Recadre un rectangle dans les bornes de l'image ; `None` s'il est entièrement
/// hors image. Les coordonnées négatives ou trop grandes sont bornées.
fn clamp_rect(rect: &Rect, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    let x0 = rect.x.clamp(0, width as i64) as u32;
    let y0 = rect.y.clamp(0, height as i64) as u32;
    let x1 = (rect.x + rect.width as i64).clamp(0, width as i64) as u32;
    let y1 = (rect.y + rect.height as i64).clamp(0, height as i64) as u32;
    if x1 <= x0 || y1 <= y0 {
        return None;
    }
    Some((x0, y0, x1 - x0, y1 - y0))
}

/// Applique tous les masques au buffer RGBA, en place.
///
/// Chaque zone est d'abord recadrée dans l'image ; une zone hors image est
/// ignorée. Aucun pixel d'origine d'une zone masquée n'est conservé dans le
/// buffer : il est écrasé, pas déplacé.
pub fn apply_masks(width: u32, height: u32, rgba: &mut [u8], masks: &[MaskZone]) {
    for zone in masks {
        let Some((x, y, w, h)) = clamp_rect(&zone.rect, width, height) else {
            continue;
        };
        match zone.mode {
            MaskMode::Black => fill_black(rgba, width, x, y, w, h),
            MaskMode::Pixelate => pixelate(rgba, width, x, y, w, h),
        }
    }
}

/// Remplit la zone de noir opaque.
fn fill_black(rgba: &mut [u8], stride: u32, x: u32, y: u32, w: u32, h: u32) {
    for row in y..y + h {
        for col in x..x + w {
            let i = ((row * stride + col) * 4) as usize;
            rgba[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
}

/// Pixelise la zone : chaque bloc de [`PIXELATE_BLOCK_SIZE`] pixels (blocs de
/// bord réduits) est remplacé par sa couleur moyenne RGBA. La moyenne d'un
/// bloc de 256 pixels est une information à sens unique : les pixels d'origine
/// du bloc ne peuvent pas être reconstruits.
fn pixelate(rgba: &mut [u8], stride: u32, x: u32, y: u32, w: u32, h: u32) {
    let block = PIXELATE_BLOCK_SIZE;
    let mut by = y;
    while by < y + h {
        let bh = block.min(y + h - by);
        let mut bx = x;
        while bx < x + w {
            let bw = block.min(x + w - bx);
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for row in by..by + bh {
                for col in bx..bx + bw {
                    let i = ((row * stride + col) * 4) as usize;
                    for (c, s) in rgba[i..i + 4].iter().zip(sum.iter_mut()) {
                        *s += *c as u64;
                    }
                    count += 1;
                }
            }
            let avg = [
                (sum[0] / count) as u8,
                (sum[1] / count) as u8,
                (sum[2] / count) as u8,
                (sum[3] / count) as u8,
            ];
            for row in by..by + bh {
                for col in bx..bx + bw {
                    let i = ((row * stride + col) * 4) as usize;
                    rgba[i..i + 4].copy_from_slice(&avg);
                }
            }
            bx += bw;
        }
        by += bh;
    }
}

/// Applique les masques à un fichier PNG sur disque, de façon irréversible.
///
/// Le PNG est décodé, masqué en mémoire, ré-encodé, puis écrit dans un fichier
/// temporaire du même dossier avant de remplacer l'original par renommage :
/// après l'appel, le fichier ne contient plus aucun pixel d'origine des zones
/// masquées, et aucun paramètre de reconstruction n'est stocké. Le buffer
/// décodé est libéré à la fin de la fonction.
pub fn apply_masks_to_png_file(path: &Path, masks: &[MaskZone]) -> CaptureResultT<()> {
    if masks.is_empty() {
        return Ok(());
    }
    let bytes = fs::read(path).map_err(CaptureError::Io)?;
    let (width, height, mut rgba) = decode_png_rgba(&bytes)?;
    apply_masks(width, height, &mut rgba, masks);
    let masked = encode_png_rgba(width, height, &rgba)?;
    drop(rgba);
    drop(bytes);
    let tmp = path.with_extension("masque-tmp");
    fs::write(&tmp, &masked).map_err(CaptureError::Io)?;
    if fs::rename(&tmp, path).is_err() {
        // Windows : renommer par-dessus un fichier existant échoue.
        fs::remove_file(path).map_err(CaptureError::Io)?;
        fs::rename(&tmp, path).map_err(CaptureError::Io)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construit un PNG RGBA 8 bits à partir d'un buffer.
    fn png_from_rgba(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
        encode_png_rgba(width, height, rgba).unwrap()
    }

    /// Image 32x32 déterministe dont chaque pixel dépend de ses coordonnées.
    fn patterned_image(width: u32, height: u32, seed: u8) -> Vec<u8> {
        let mut rgba = vec![0u8; (width * height * 4) as usize];
        for row in 0..height {
            for col in 0..width {
                let i = ((row * width + col) * 4) as usize;
                rgba[i] = (col as u8).wrapping_mul(7).wrapping_add(seed);
                rgba[i + 1] = (row as u8).wrapping_mul(13).wrapping_add(seed);
                rgba[i + 2] = (col as u8 ^ row as u8).wrapping_add(seed);
                rgba[i + 3] = 255;
            }
        }
        rgba
    }

    fn zone(x: i64, y: i64, w: u32, h: u32, mode: MaskMode) -> MaskZone {
        MaskZone {
            rect: Rect {
                x,
                y,
                width: w,
                height: h,
            },
            mode,
        }
    }

    #[test]
    fn mask_mode_parse() {
        assert_eq!(MaskMode::parse("pixelate"), Some(MaskMode::Pixelate));
        assert_eq!(MaskMode::parse("BLACK"), Some(MaskMode::Black));
        assert_eq!(MaskMode::parse("blur"), None);
    }

    #[test]
    fn black_zone_est_noir_opaque_et_le_reste_intact() {
        let (w, h) = (32, 32);
        let mut rgba = patterned_image(w, h, 1);
        let original = rgba.clone();
        apply_masks(w, h, &mut rgba, &[zone(8, 8, 16, 16, MaskMode::Black)]);
        for row in 0..h {
            for col in 0..w {
                let i = ((row * w + col) * 4) as usize;
                if (8..24).contains(&col) && (8..24).contains(&row) {
                    assert_eq!(&rgba[i..i + 4], &[0, 0, 0, 255], "pixel {col},{row}");
                } else {
                    assert_eq!(&rgba[i..i + 4], &original[i..i + 4], "pixel {col},{row}");
                }
            }
        }
    }

    #[test]
    fn pixelate_rend_chaque_bloc_uniforme() {
        let (w, h) = (32, 32);
        let mut rgba = patterned_image(w, h, 2);
        apply_masks(w, h, &mut rgba, &[zone(0, 0, 32, 32, MaskMode::Pixelate)]);
        // Chaque bloc de 16x16 est uniforme : plus aucun détail d'origine.
        for block_y in 0..2u32 {
            for block_x in 0..2u32 {
                let first = ((block_y * 16 * w + block_x * 16) * 4) as usize;
                for row in block_y * 16..block_y * 16 + 16 {
                    for col in block_x * 16..block_x * 16 + 16 {
                        let i = ((row * w + col) * 4) as usize;
                        assert_eq!(&rgba[i..i + 4], &rgba[first..first + 4]);
                    }
                }
            }
        }
    }

    #[test]
    fn non_reversibilite_deux_images_differentes_zone_identiques() {
        // Deux images dont seule la zone masquée diffère produisent exactement
        // les mêmes pixels masqués : l'information d'origine est détruite.
        // (La différence porte sur une permutation de deux pixels d'un même
        // bloc : la somme du bloc, donc sa couleur moyenne pixelisée, est
        // inchangée — le masquage est bien à sens unique.)
        let (w, h) = (64, 64);
        let mut a = patterned_image(w, h, 10);
        let mut b = a.clone();
        let p = ((16 * w + 16) * 4) as usize;
        let q = ((17 * w + 17) * 4) as usize;
        for c in 0..4 {
            b.swap(p + c, q + c);
        }
        b[0] = b[0].wrapping_add(1); // hors zone, les deux images diffèrent
        let masks = [zone(16, 16, 32, 32, MaskMode::Pixelate)];
        apply_masks(w, h, &mut a, &masks);
        apply_masks(w, h, &mut b, &masks);
        for row in 16..48 {
            for col in 16..48 {
                let i = ((row * w + col) * 4) as usize;
                assert_eq!(&a[i..i + 4], &b[i..i + 4], "pixel {col},{row}");
            }
        }
        // Hors de la zone, les deux images restent différentes.
        let i = 0; // pixel (0,0)
        assert_ne!(&a[i..i + 4], &b[i..i + 4]);
    }

    #[test]
    fn non_reversibilite_noir_deux_images_differentes_zone_identiques() {
        let (w, h) = (16, 16);
        let mut a = patterned_image(w, h, 1);
        let mut b = patterned_image(w, h, 2);
        let masks = [zone(0, 0, 16, 16, MaskMode::Black)];
        apply_masks(w, h, &mut a, &masks);
        apply_masks(w, h, &mut b, &masks);
        assert_eq!(a, b, "images entièrement noircies identiques");
    }

    #[test]
    fn les_zones_sont_recadrees_dans_l_image() {
        let (w, h) = (20, 20);
        let mut rgba = patterned_image(w, h, 3);
        // Zone partiellement hors image (x négatif, dépassement à droite/bas).
        apply_masks(w, h, &mut rgba, &[zone(-10, -10, 20, 20, MaskMode::Black)]);
        // Seul le rectangle [0,10)x[0,10) est masqué.
        for row in 0..h {
            for col in 0..w {
                let i = ((row * w + col) * 4) as usize;
                if col < 10 && row < 10 {
                    assert_eq!(&rgba[i..i + 4], &[0, 0, 0, 255]);
                } else {
                    assert_eq!(rgba[i], (col as u8).wrapping_mul(7).wrapping_add(3));
                }
            }
        }
    }

    #[test]
    fn zone_hors_image_ignoree() {
        let (w, h) = (8, 8);
        let mut rgba = patterned_image(w, h, 4);
        let original = rgba.clone();
        apply_masks(w, h, &mut rgba, &[zone(100, 100, 10, 10, MaskMode::Black)]);
        assert_eq!(rgba, original);
    }

    #[test]
    fn masques_vides_ne_changent_rien() {
        let (w, h) = (8, 8);
        let mut rgba = patterned_image(w, h, 5);
        let original = rgba.clone();
        apply_masks(w, h, &mut rgba, &[]);
        assert_eq!(rgba, original);
    }

    #[test]
    fn apply_masks_to_png_file_remplace_le_contenu() {
        let dir =
            std::env::temp_dir().join(format!("capture-masquage-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("capture-test.png");
        let (w, h) = (32, 32);
        fs::write(&path, png_from_rgba(w, h, &patterned_image(w, h, 6))).unwrap();
        apply_masks_to_png_file(&path, &[zone(0, 0, 32, 32, MaskMode::Black)]).unwrap();
        // Le fichier ne contient plus que du noir opaque.
        let (_, _, rgba) = decode_png_rgba(&fs::read(&path).unwrap()).unwrap();
        assert!(rgba.as_chunks::<4>().0.iter().all(|p| *p == [0, 0, 0, 255]));
        // Le fichier temporaire est nettoyé.
        assert!(!dir.join("capture-test.masque-tmp").exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn apply_masks_to_png_file_sans_masque_ne_touche_pas_au_fichier() {
        let dir =
            std::env::temp_dir().join(format!("capture-masquage-vide-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("capture-test.png");
        let bytes = png_from_rgba(8, 8, &patterned_image(8, 8, 7));
        fs::write(&path, &bytes).unwrap();
        apply_masks_to_png_file(&path, &[]).unwrap();
        assert_eq!(fs::read(&path).unwrap(), bytes);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn apply_masks_to_png_file_deux_sources_zone_masquee_identique() {
        // Non-réversibilité au niveau fichier : deux PNG différents dont seule
        // la zone masquée diffère donnent le même contenu masqué.
        let dir = std::env::temp_dir().join(format!(
            "capture-masquage-irreversible-test-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        let (w, h) = (48, 48);
        let pa = dir.join("a.png");
        let pb = dir.join("b.png");
        // Deux sources différentes dans la zone, mais mêmes sommes par bloc
        // (permutation de deux pixels d'un même bloc) : mêmes pixels masqués.
        let ba = patterned_image(w, h, 11);
        let mut bb = ba.clone();
        let p = ((8 * w + 8) * 4) as usize;
        let q = ((9 * w + 9) * 4) as usize;
        for c in 0..4 {
            bb.swap(p + c, q + c);
        }
        fs::write(&pa, png_from_rgba(w, h, &ba)).unwrap();
        fs::write(&pb, png_from_rgba(w, h, &bb)).unwrap();
        let masks = [zone(8, 8, 32, 32, MaskMode::Pixelate)];
        apply_masks_to_png_file(&pa, &masks).unwrap();
        apply_masks_to_png_file(&pb, &masks).unwrap();
        let (_, _, ra) = decode_png_rgba(&fs::read(&pa).unwrap()).unwrap();
        let (_, _, rb) = decode_png_rgba(&fs::read(&pb).unwrap()).unwrap();
        for row in 8..40 {
            for col in 8..40 {
                let i = ((row * w + col) * 4) as usize;
                assert_eq!(&ra[i..i + 4], &rb[i..i + 4], "pixel {col},{row}");
            }
        }
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn decode_png_rgba_rejette_un_png_invalide() {
        let err = decode_png_rgba(b"pas un png").unwrap_err();
        assert!(err.to_string().contains("décodage PNG"));
    }

    #[test]
    fn aller_retour_decode_encode_conserve_les_pixels() {
        let (w, h) = (10, 6);
        let rgba = patterned_image(w, h, 9);
        let png = png_from_rgba(w, h, &rgba);
        let (dw, dh, back) = decode_png_rgba(&png).unwrap();
        assert_eq!((dw, dh), (w, h));
        assert_eq!(back, rgba);
    }
}
