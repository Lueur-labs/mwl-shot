#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use capture_core::provider::CaptureError;
use capture_core::{
    provider_for, resolve_default_mode, CaptureMode, CaptureOptions, CaptureProvider,
    CaptureResult, DisplayInfo, Rect, WindowInfo,
};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

struct AppState {
    provider: Box<dyn CaptureProvider>,
    default_mode: CaptureMode,
}

/// Lance le mode de capture par défaut sur le provider.
///
/// Le mode « fenêtre » capture la fenêtre au premier plan : `list_windows`
/// renvoie les fenêtres de l'avant vers l'arrière, la première est donc
/// la fenêtre active.
fn capture_with_mode(
    provider: &dyn CaptureProvider,
    mode: CaptureMode,
) -> Result<CaptureResult, CaptureError> {
    let options = CaptureOptions::default();
    match mode {
        CaptureMode::Screen => provider.capture_full_screen(&options),
        CaptureMode::Selection => provider.capture_interactive(&options),
        CaptureMode::Window => {
            let windows = provider.list_windows()?;
            match windows.first() {
                Some(window) => provider.capture_window(window.id, &options),
                None => Err(CaptureError::Parse("aucune fenêtre visible".to_string())),
            }
        }
    }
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

fn build_tray(app: &AppHandle, default_mode: CaptureMode) -> tauri::Result<()> {
    let capture_item = MenuItem::with_id(app, "capture", default_mode.label(), true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&capture_item, &quit_item])?;
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    match capture_with_mode(state.provider.as_ref(), state.default_mode) {
                        Ok(result) => {
                            eprintln!("capture enregistrée : {}", result.file_path);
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
    let default_mode = resolve_default_mode();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState {
            provider,
            default_mode,
        })
        .invoke_handler(tauri::generate_handler![
            capture_full,
            capture_region,
            capture_window,
            list_windows,
            list_displays
        ])
        .setup(|app| {
            build_tray(app.handle(), default_mode)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application");
}
