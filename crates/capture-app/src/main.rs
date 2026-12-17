#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::Serialize;
use tauri::image::Image;
use tauri::menu::{IconMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

const TRAY_ID: &str = "main";
const RECENT_ID_PREFIX: &str = "recent:";
const RECENT_CAPTURES_LIMIT: usize = 5;
const THUMBNAIL_SIZE: u32 = 64;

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

/// Retourne les `limit` dernières captures du dossier de sortie, de la plus récente
/// à la plus ancienne.
fn recent_captures(limit: usize) -> Vec<std::path::PathBuf> {
    let dir = capture_core::output::resolve_output_dir(None);
    let mut entries: Vec<(std::time::SystemTime, std::path::PathBuf)> =
        match std::fs::read_dir(&dir) {
            Ok(read_dir) => read_dir
                .filter_map(|entry| entry.ok())
                .filter(|entry| {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    name.starts_with("capture-") && name.ends_with(".png")
                })
                .filter_map(|entry| {
                    let modified = entry.metadata().ok()?.modified().ok()?;
                    Some((modified, entry.path()))
                })
                .collect(),
            Err(_) => Vec::new(),
        };
    entries.sort_by(|a, b| b.0.cmp(&a.0));
    entries.truncate(limit);
    entries.into_iter().map(|(_, path)| path).collect()
}

/// Décode la capture et en fait une miniature RGBA redimensionnée pour une icône de menu
/// (évite de décoder les PNG pleine résolution, ~30 Mo en RGBA pour un écran 4K).
fn thumbnail_image(path: &std::path::Path) -> Option<Image<'static>> {
    let bytes = std::fs::read(path).ok()?;
    let decoded = image::load_from_memory(&bytes).ok()?;
    let thumbnail = decoded
        .thumbnail(THUMBNAIL_SIZE, THUMBNAIL_SIZE)
        .into_rgba8();
    let (width, height) = (thumbnail.width(), thumbnail.height());
    let rgba = thumbnail.into_raw();
    Some(Image::new(&rgba, width, height).to_owned())
}

fn build_tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let capture_item = MenuItem::with_id(app, "capture", "Capturer l'écran", true, None::<&str>)?;
    let open_dir_item =
        MenuItem::with_id(app, "open_dir", "Ouvrir le dossier", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let sep_recent = PredefinedMenuItem::separator(app)?;
    let sep_dir = PredefinedMenuItem::separator(app)?;
    let sep_quit = PredefinedMenuItem::separator(app)?;

    let mut recent_items = Vec::new();
    for path in recent_captures(RECENT_CAPTURES_LIMIT) {
        let label = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let icon = thumbnail_image(&path);
        let item = IconMenuItem::with_id(
            app,
            format!("{RECENT_ID_PREFIX}{}", path.display()),
            label,
            true,
            icon,
            None::<&str>,
        )?;
        recent_items.push(item);
    }

    let mut items: Vec<&dyn IsMenuItem<tauri::Wry>> = vec![&capture_item];
    if !recent_items.is_empty() {
        items.push(&sep_recent);
        for item in &recent_items {
            items.push(item);
        }
    }
    items.push(&sep_dir);
    items.push(&open_dir_item);
    items.push(&sep_quit);
    items.push(&quit_item);
    Menu::with_items(app, &items)
}

/// Reconstruit le menu du tray pour refléter les dernières captures enregistrées.
fn refresh_tray_menu(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        match build_tray_menu(app) {
            Ok(menu) => {
                if let Err(e) = tray.set_menu(Some(menu)) {
                    eprintln!("mise à jour du menu tray : {e}");
                }
            }
            Err(e) => eprintln!("construction du menu tray : {e}"),
        }
    }
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = build_tray_menu(app)?;
    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(|app, event| {
            let id = event.id().as_ref();
            match id {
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
                "open_dir" => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let dir = capture_core::output::resolve_output_dir(None);
                        if let Err(e) = state.provider.open_in_file_manager(&dir) {
                            eprintln!("ouverture du dossier de sortie : {e}");
                        }
                    }
                }
                _ if id.starts_with(RECENT_ID_PREFIX) => {
                    if let Some(state) = app.try_state::<AppState>() {
                        let path = std::path::Path::new(&id[RECENT_ID_PREFIX.len()..]);
                        if let Err(e) = state.provider.open_in_file_manager(path) {
                            eprintln!("ouverture de la capture : {e}");
                        }
                    }
                }
                "quit" => app.exit(0),
                _ => {}
            }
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
