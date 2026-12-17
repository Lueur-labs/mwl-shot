#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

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

/// Chaînes de l'interface, embarquées depuis `frontend/i18n/<locale>.json`.
#[derive(Deserialize)]
struct Strings {
    #[serde(rename = "tray.capture")]
    tray_capture: String,
    #[serde(rename = "tray.quit")]
    tray_quit: String,
    #[serde(rename = "capture.error")]
    capture_error: String,
}

/// Détecte la locale de l'interface : `MWL_SHOT_LANG` en priorité, puis les variables
/// d'environnement usuelles (`LC_ALL`, `LC_MESSAGES`, `LANG`). Français par défaut.
fn detect_locale() -> &'static str {
    for var in ["MWL_SHOT_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(value) = std::env::var(var) {
            let value = value.to_lowercase();
            if value.starts_with("en") {
                return "en";
            }
            if value.starts_with("fr") {
                return "fr";
            }
        }
    }
    "fr"
}

/// Charge les chaînes de l'interface pour la locale détectée (français par défaut).
fn load_strings() -> Strings {
    let json = match detect_locale() {
        "en" => include_str!("../frontend/i18n/en.json"),
        _ => include_str!("../frontend/i18n/fr.json"),
    };
    serde_json::from_str(json).expect("fichier i18n embarqué invalide")
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let strings = load_strings();
    let capture_item =
        MenuItem::with_id(app, "capture", &strings.tray_capture, true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", &strings.tray_quit, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&capture_item, &quit_item])?;
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    match state.provider.capture_full_screen(&CaptureOptions::default()) {
                        Ok(result) => {
                            eprintln!("capture enregistrée : {}", result.file_path);
                        }
                        Err(e) => {
                            let msg = strings.capture_error.replace("{error}", &e.to_string());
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
