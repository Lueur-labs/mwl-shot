#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use capture_core::output::resolve_output_dir;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::image::Image;
use tauri::menu::{Menu, MenuBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

/// Nombre maximal de captures récentes affichées dans le menu tray.
const RECENT_LIMIT: usize = 5;
/// Côté maximal (en px) d'une miniature de capture dans le menu tray.
const THUMB_MAX: u32 = 64;
/// Identifiant du tray, pour reconstruire son menu après une nouvelle capture.
const TRAY_ID: &str = "mwl-shot";
/// Préfixe des identifiants des entrées « capture récente » dans le menu.
const RECENT_PREFIX: &str = "recent:";

struct AppState {
    provider: Box<dyn CaptureProvider>,
}

#[derive(Serialize)]
struct CaptureReply {
    file_path: String,
    image_data: String,
}

fn read_capture(file_path: &str) -> Result<CaptureReply, String> {
    let bytes = std::fs::read(file_path).map_err(|e| e.to_string())?;
    Ok(CaptureReply {
        file_path: file_path.to_string(),
        image_data: base64::engine::general_purpose::STANDARD.encode(bytes),
    })
}

#[tauri::command]
fn capture_full(state: State<'_, AppState>) -> Result<CaptureReply, String> {
    let result = state
        .provider
        .capture_full_screen(&CaptureOptions::default())
        .map_err(|e| e.to_string())?;
    read_capture(&result.file_path)
}

#[tauri::command]
fn capture_region(
    state: State<'_, AppState>,
    x: i64,
    y: i64,
    width: u32,
    height: u32,
) -> Result<CaptureReply, String> {
    let rect = Rect {
        x,
        y,
        width,
        height,
    };
    let result = state
        .provider
        .capture_region(rect, &CaptureOptions::default())
        .map_err(|e| e.to_string())?;
    read_capture(&result.file_path)
}

#[tauri::command]
fn capture_window(state: State<'_, AppState>, window_id: u64) -> Result<CaptureReply, String> {
    let result = state
        .provider
        .capture_window(window_id, &CaptureOptions::default())
        .map_err(|e| e.to_string())?;
    read_capture(&result.file_path)
}

#[tauri::command]
fn list_windows(state: State<'_, AppState>) -> Result<Vec<WindowInfo>, String> {
    state.provider.list_windows().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_displays(state: State<'_, AppState>) -> Result<Vec<DisplayInfo>, String> {
    state.provider.list_displays().map_err(|e| e.to_string())
}

/// Liste les dernières captures PNG du dossier de sortie, de la plus récente à la plus ancienne.
fn recent_captures(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .filter_map(|entry| {
                    let entry = entry.ok()?;
                    let path = entry.path();
                    let is_capture = path.is_file()
                        && path.extension().is_some_and(|ext| ext == "png")
                        && path
                            .file_name()
                            .is_some_and(|name| name.to_string_lossy().starts_with("capture-"));
                    if !is_capture {
                        return None;
                    }
                    let mtime = entry.metadata().ok()?.modified().ok()?;
                    Some((mtime, path))
                })
                .collect()
        })
        .unwrap_or_default();
    // Plus récentes d'abord (mtime décroissant ; le nom horodaté départage à l'égalité).
    files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    files
        .into_iter()
        .map(|(_, path)| path)
        .take(RECENT_LIMIT)
        .collect()
}

/// Décode un PNG en RGBA 8 bits (palette dépliée, 16 bits ramené à 8 bits).
fn decode_png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let pixels = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => pixels.to_vec(),
        png::ColorType::Rgb => pixels
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => pixels.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => pixels
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        // EXPAND déplie déjà la palette en RGB(A) : ce cas ne se produit pas.
        png::ColorType::Indexed => return None,
    };
    Some((info.width, info.height, rgba))
}

/// Réduit une image RGBA pour tenir dans `max` px de côté (ratio conservé), par moyenne de blocs.
fn downscale_rgba(rgba: &[u8], width: u32, height: u32, max: u32) -> (u32, u32, Vec<u8>) {
    let scale = (max as f64 / width.max(height) as f64).min(1.0);
    let out_w = ((width as f64 * scale).round() as u32).max(1);
    let out_h = ((height as f64 * scale).round() as u32).max(1);
    if out_w == width && out_h == height {
        return (width, height, rgba.to_vec());
    }
    let mut out = vec![0u8; (out_w * out_h * 4) as usize];
    for ty in 0..out_h {
        for tx in 0..out_w {
            let x0 = (tx as f64 * width as f64 / out_w as f64) as u32;
            let x1 = (((tx + 1) as f64 * width as f64 / out_w as f64) as u32).max(x0 + 1);
            let y0 = (ty as f64 * height as f64 / out_h as f64) as u32;
            let y1 = (((ty + 1) as f64 * height as f64 / out_h as f64) as u32).max(y0 + 1);
            let mut sum = [0u64; 4];
            let mut count = 0u64;
            for y in y0..y1.min(height) {
                for x in x0..x1.min(width) {
                    let i = ((y * width + x) * 4) as usize;
                    sum[0] += u64::from(rgba[i]);
                    sum[1] += u64::from(rgba[i + 1]);
                    sum[2] += u64::from(rgba[i + 2]);
                    sum[3] += u64::from(rgba[i + 3]);
                    count += 1;
                }
            }
            let o = ((ty * out_w + tx) * 4) as usize;
            for (c, channel) in out[o..o + 4].iter_mut().enumerate() {
                *channel = (sum[c] / count.max(1)) as u8;
            }
        }
    }
    (out_w, out_h, out)
}

/// Charge la miniature d'une capture pour le menu tray (PNG décodé puis réduit).
fn load_thumbnail(path: &Path) -> Option<Image<'static>> {
    let bytes = std::fs::read(path).ok()?;
    let (width, height, rgba) = decode_png_rgba(&bytes)?;
    let (w, h, data) = downscale_rgba(&rgba, width, height, THUMB_MAX);
    Some(Image::new_owned(data, w, h))
}

/// Construit le menu du tray : capture, dernières captures en miniatures, dossier de sortie, quitter.
fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu> {
    let mut builder = MenuBuilder::new(app).text("capture", "Capturer l'écran");

    let output_dir = resolve_output_dir(None);
    let recents = recent_captures(&output_dir);
    if !recents.is_empty() {
        builder = builder.separator();
        for path in &recents {
            let id = format!("{RECENT_PREFIX}{}", path.display());
            let label = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            builder = match load_thumbnail(path) {
                Some(icon) => builder.icon(id, label, icon),
                None => builder.text(id, label),
            };
        }
        builder = builder.separator();
    }

    builder
        .text("open-folder", "Ouvrir le dossier")
        .separator()
        .text("quit", "Quitter")
        .build()
}

/// Reconstruit le menu du tray, par exemple après une nouvelle capture.
fn refresh_tray_menu(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        match build_tray_menu(app) {
            Ok(menu) => {
                // Sur Linux, un menu de tray posé ne peut pas être remplacé.
                if let Err(e) = tray.set_menu(Some(menu)) {
                    eprintln!("mise à jour du menu tray ignorée : {e}");
                }
            }
            Err(e) => eprintln!("reconstruction du menu tray échouée : {e}"),
        }
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_tray_menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    match state.provider.capture_full_screen(&CaptureOptions::default()) {
                        Ok(result) => {
                            eprintln!("capture enregistrée : {}", result.file_path);
                            refresh_tray_menu(app);
                        }
                        Err(e) => {
                            let msg = format!(
                                "Échec de la capture : {e}\n\nSur macOS, vérifiez que mwl-shot a l'autorisation « Enregistrement d'écran » (Réglages Système → Confidentialité et sécurité)."
                            );
                            eprintln!("{msg}");
                            app.dialog().message(msg);
                        }
                    }
                }
            }
            "open-folder" => {
                let dir = resolve_output_dir(None);
                let path = dir.to_string_lossy().into_owned();
                if let Err(e) = app.opener().open_path(path, None::<&str>) {
                    eprintln!("ouverture du dossier de sortie échouée : {e}");
                }
            }
            id if id.starts_with(RECENT_PREFIX) => {
                let path = &id[RECENT_PREFIX.len()..];
                if let Err(e) = app.opener().open_path(path, None::<&str>) {
                    eprintln!("ouverture de la capture échouée : {e}");
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn main() {
    let provider = match provider_for(std::env::consts::OS) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { provider })
        .invoke_handler(tauri::generate_handler![
            capture_full,
            capture_region,
            capture_window,
            list_windows,
            list_displays
        ])
        .setup(|app| {
            build_tray(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application");
}
