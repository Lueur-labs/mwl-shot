use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn default_output_dir() -> PathBuf {
    let home = env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Pictures").join("Captures-MCP")
}

pub fn resolve_output_dir(output_dir: Option<&str>) -> PathBuf {
    output_dir
        .map(PathBuf::from)
        .or_else(|| env::var_os("CAPTURE_OUTPUT_DIR").map(PathBuf::from))
        .unwrap_or_else(default_output_dir)
}

pub fn ensure_output_dir(output_dir: Option<&str>) -> std::io::Result<PathBuf> {
    let dir = resolve_output_dir(output_dir);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

pub fn timestamp(now: SystemTime) -> String {
    let secs = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    // Conversion UTC manuelle (année/mois/jour/heure) suffisante pour un nom de fichier.
    let days = (secs / 86_400) as i64;
    let tod = secs % 86_400;
    let (hour, min, sec) = (tod / 3600, (tod % 3600) / 60, tod % 60);
    let (year, month, day) = civil_from_days(days);
    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        year, month, day, hour, min, sec
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn strip_accents(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'ç' => 'c',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ñ' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ý' | 'ÿ' => 'y',
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' => 'A',
            'Ç' => 'C',
            'È' | 'É' | 'Ê' | 'Ë' => 'E',
            'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
            'Ñ' => 'N',
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => 'O',
            'Ù' | 'Ú' | 'Û' | 'Ü' => 'U',
            'Ý' => 'Y',
            other => other,
        })
        .collect()
}

pub fn sanitize_kind(kind: &str) -> String {
    let stripped = strip_accents(kind);
    let mut out = String::with_capacity(stripped.len());
    let mut last_dash = false;
    for c in stripped.chars() {
        if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            out.push('-');
            last_dash = true;
        }
    }
    out.trim_matches('-').to_string()
}

pub fn build_capture_file_path(output_dir: Option<&str>, kind: &str) -> std::io::Result<PathBuf> {
    let dir = ensure_output_dir(output_dir)?;
    let file = format!(
        "capture-{}-{}.png",
        sanitize_kind(kind),
        timestamp(SystemTime::now())
    );
    Ok(dir.join(file))
}

/// Chemin de la capture la plus récente du dossier de sortie (`capture-*.png`),
/// la plus récente au sens du horodatage de modification, le nom servant de départage.
/// `None` si le dossier n'existe pas ou ne contient aucune capture.
pub fn latest_capture(output_dir: Option<&str>) -> std::io::Result<Option<PathBuf>> {
    let dir = resolve_output_dir(output_dir);
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut best: Option<((SystemTime, String), PathBuf)> = None;
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !(name.starts_with("capture-") && name.ends_with(".png")) {
            continue;
        }
        let modified = entry
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        let key = (modified, name.to_string());
        if best.as_ref().map_or(true, |(k, _)| key > *k) {
            best = Some((key, path));
        }
    }
    Ok(best.map(|(_, path)| path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_strips_accents_and_spaces() {
        assert_eq!(sanitize_kind("Écran complet"), "ecran-complet");
        assert_eq!(sanitize_kind("Zone 42!"), "zone-42");
    }

    #[test]
    fn timestamp_is_formatted() {
        // 2026-01-05 09:07:03 UTC = 1767604023
        let t = UNIX_EPOCH + std::time::Duration::from_secs(1_767_604_023);
        assert_eq!(timestamp(t), "20260105-090703");
    }

    #[test]
    fn build_path_lands_in_output_dir() {
        let tmp = env::temp_dir().join(format!("capture-core-test-{}", std::process::id()));
        let path = build_capture_file_path(Some(tmp.to_str().unwrap()), "écran").unwrap();
        assert!(path.to_str().unwrap().contains("capture-ecran-"));
        assert!(path.to_str().unwrap().ends_with(".png"));
        assert!(tmp.exists());
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn latest_capture_returns_most_recent_png() {
        let tmp = env::temp_dir().join(format!("capture-core-latest-{}", std::process::id()));
        fs::create_dir_all(&tmp).unwrap();
        let old = tmp.join("capture-ecran-20260101-000000.png");
        let new = tmp.join("capture-zone-20260102-000000.png");
        let other = tmp.join("autre-fichier.png");
        fs::write(&old, b"old").unwrap();
        fs::write(&new, b"new").unwrap();
        fs::write(&other, b"other").unwrap();
        // `new` est écrite après `old` (mtime >=) et son nom est supérieur :
        // le résultat est déterministe sans toucher aux horodatages.
        let found = latest_capture(Some(tmp.to_str().unwrap())).unwrap();
        assert_eq!(found, Some(new.clone()));
        fs::remove_dir_all(&tmp).ok();
    }

    #[test]
    fn latest_capture_none_when_empty_or_missing() {
        let tmp = env::temp_dir().join(format!("capture-core-latest-vide-{}", std::process::id()));
        fs::create_dir_all(&tmp).unwrap();
        assert_eq!(latest_capture(Some(tmp.to_str().unwrap())).unwrap(), None);
        fs::remove_dir_all(&tmp).ok();
        let missing =
            env::temp_dir().join(format!("capture-core-inexistant-{}", std::process::id()));
        assert_eq!(
            latest_capture(Some(missing.to_str().unwrap())).unwrap(),
            None
        );
    }

    #[test]
    fn env_var_overrides_default_dir() {
        env::set_var("CAPTURE_OUTPUT_DIR", "/tmp/capture-env-test");
        assert_eq!(
            resolve_output_dir(None),
            PathBuf::from("/tmp/capture-env-test")
        );
        assert_eq!(
            resolve_output_dir(Some("/tmp/explicit")),
            PathBuf::from("/tmp/explicit")
        );
        env::remove_var("CAPTURE_OUTPUT_DIR");
    }
}
