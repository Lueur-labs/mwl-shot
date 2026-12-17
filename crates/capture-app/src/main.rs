#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::ShortcutState;

/// Raccourci global de capture : ⌘⇧4 sur macOS, Ctrl+⇧+4 sur Windows et Linux.
const RACCOURCI_CAPTURE: &str = "CommandOrControl+Shift+4";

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

/// Déclenche une capture plein écran, comme l'item « Capturer l'écran » du tray.
fn declencher_capture(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        match state
            .provider
            .capture_full_screen(&CaptureOptions::default())
        {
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

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let capture_item = MenuItem::with_id(app, "capture", "Capturer l'écran", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&capture_item, &quit_item])?;
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => declencher_capture(app),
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
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcut(RACCOURCI_CAPTURE)
                .expect("raccourci global invalide")
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        declencher_capture(app);
                    }
                })
                .build(),
        )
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
