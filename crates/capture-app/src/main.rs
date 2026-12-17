#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod settings;

use base64::Engine;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::Serialize;
use settings::Settings;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;

struct AppState {
    provider: Box<dyn CaptureProvider>,
    settings: Mutex<Settings>,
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

/// Options de capture déduites des réglages : dossier de sortie choisi dans le panneau.
fn options_from_settings(settings: &Settings) -> CaptureOptions {
    CaptureOptions {
        output_dir: if settings.output_dir.is_empty() {
            None
        } else {
            Some(settings.output_dir.clone())
        },
        display_id: None,
    }
}

/// Options de capture courantes, lues depuis l'état de l'application.
fn current_options(state: &State<'_, AppState>) -> CaptureOptions {
    options_from_settings(&state.settings.lock().unwrap())
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<(), String> {
    settings.save()?;
    *state.settings.lock().unwrap() = settings;
    Ok(())
}

#[tauri::command]
fn capture_full(state: State<'_, AppState>) -> Result<CaptureReply, String> {
    let options = current_options(&state);
    let result = state
        .provider
        .capture_full_screen(&options)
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
    let options = current_options(&state);
    let result = state
        .provider
        .capture_region(rect, &options)
        .map_err(|e| e.to_string())?;
    read_capture(&result.file_path)
}

#[tauri::command]
fn capture_window(state: State<'_, AppState>, window_id: u64) -> Result<CaptureReply, String> {
    let options = current_options(&state);
    let result = state
        .provider
        .capture_window(window_id, &options)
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

/// Ouvre (ou réaffiche) la fenêtre unique des réglages.
fn open_settings_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("reglages") {
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "reglages", WebviewUrl::App("index.html".into()))
        .title("Réglages")
        .inner_size(560.0, 400.0)
        .resizable(false)
        .build();
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let shortcut = app
        .try_state::<AppState>()
        .map(|state| state.settings.lock().unwrap().shortcut.clone())
        .unwrap_or_default();
    let accelerator = if shortcut.is_empty() {
        None
    } else {
        Some(shortcut.as_str())
    };
    let capture_item = match MenuItem::with_id(app, "capture", "Capturer l'écran", true, accelerator)
    {
        Ok(item) => item,
        // Raccourci invalide : on retombe sur un menu sans accélérateur.
        Err(_) => MenuItem::with_id(app, "capture", "Capturer l'écran", true, None::<&str>)?,
    };
    let settings_item = MenuItem::with_id(app, "settings", "Réglages…", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&capture_item, &settings_item, &quit_item])?;
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let options = options_from_settings(&state.settings.lock().unwrap());
                    match state.provider.capture_full_screen(&options) {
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
            "settings" => open_settings_window(app),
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
        .manage(AppState {
            provider,
            settings: Mutex::new(Settings::load()),
        })
        .invoke_handler(tauri::generate_handler![
            capture_full,
            capture_region,
            capture_window,
            list_windows,
            list_displays,
            get_settings,
            save_settings
        ])
        .setup(|app| {
            build_tray(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application");
}
