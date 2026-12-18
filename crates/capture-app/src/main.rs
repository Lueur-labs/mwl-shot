#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

/// i18n léger : fichiers de chaînes embarqués, français par défaut.
/// La locale est détectée via les variables d'environnement usuelles
/// (LC_ALL, puis LC_CTYPE, puis LANG) ; toute valeur non « en » retombe sur le français.
mod i18n {
    use std::collections::HashMap;

    #[derive(Clone)]
    pub struct I18n {
        strings: HashMap<String, String>,
    }

    impl I18n {
        pub fn load() -> Self {
            let raw = if detect_locale().starts_with("en") {
                include_str!("../i18n/en.json")
            } else {
                include_str!("../i18n/fr.json")
            };
            let strings = serde_json::from_str(raw).expect("fichier de traductions invalide");
            I18n { strings }
        }

        pub fn t(&self, key: &str) -> String {
            self.strings
                .get(key)
                .cloned()
                .unwrap_or_else(|| key.to_string())
        }

        /// Traduit la clé puis remplace chaque `{param}` par sa valeur.
        pub fn tf(&self, key: &str, params: &[(&str, String)]) -> String {
            let mut out = self.t(key);
            for (name, value) in params {
                out = out.replace(&format!("{{{name}}}"), value);
            }
            out
        }
    }

    fn detect_locale() -> String {
        for var in ["LC_ALL", "LC_CTYPE", "LANG"] {
            if let Ok(value) = std::env::var(var) {
                let lang = value.split(['.', '@']).next().unwrap_or("");
                if !lang.is_empty() {
                    return lang.to_lowercase();
                }
            }
        }
        "fr".to_string()
    }
}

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

fn build_tray(app: &AppHandle, i18n: &i18n::I18n) -> tauri::Result<()> {
    let capture_item =
        MenuItem::with_id(app, "capture", i18n.t("tray.capture"), true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", i18n.t("tray.quit"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&capture_item, &quit_item])?;
    let i18n = i18n.clone();
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    match state
                        .provider
                        .capture_full_screen(&CaptureOptions::default())
                    {
                        Ok(result) => {
                            eprintln!(
                                "{}",
                                i18n.tf("capture.saved", &[("path", result.file_path.clone())])
                            );
                        }
                        Err(e) => {
                            let msg = i18n.tf("capture.error", &[("error", e.to_string())]);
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
    let i18n = i18n::I18n::load();
    let provider = match provider_for(std::env::consts::OS) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    let i18n_setup = i18n.clone();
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
        .setup(move |app| {
            build_tray(app.handle(), &i18n_setup)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect(&i18n.t("app.launch_error"));
}
