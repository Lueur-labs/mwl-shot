#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use capture_core::output::default_output_dir;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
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
    settings_path: PathBuf,
}

/// Réglages de l'application, persistés dans un fichier JSON lisible.
///
/// Tous les réglages (dossier de sortie, format, raccourci) sont réunis ici :
/// le panneau de réglages les affiche en une seule liste, sans sous-menu.
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct AppSettings {
    /// Dossier de sortie ; chaîne vide = dossier par défaut (~/Pictures/Captures-MCP).
    output_dir: String,
    /// Format de sortie ; seul PNG (sans perte) est proposé.
    format: String,
    /// Raccourci clavier affiché pour déclencher la capture.
    shortcut: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            output_dir: String::new(),
            format: "png".to_string(),
            shortcut: "⇧⌘4".to_string(),
        }
    }
}

fn read_settings(state: &AppState) -> AppSettings {
    fs::read_to_string(&state.settings_path)
        .ok()
        .and_then(|content| serde_json::from_str(&content).ok())
        .unwrap_or_default()
}

/// Options de capture déduites des réglages enregistrés.
fn options_from_settings(state: &AppState) -> CaptureOptions {
    let settings = read_settings(state);
    let output_dir = if settings.output_dir.is_empty() {
        None
    } else {
        Some(settings.output_dir)
    };
    CaptureOptions {
        output_dir,
        display_id: None,
    }
}

#[tauri::command]
fn load_settings(state: State<'_, AppState>) -> AppSettings {
    read_settings(&state)
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    if settings.format != "png" {
        return Err("format non pris en charge : seul le PNG (sans perte) est proposé".to_string());
    }
    if let Some(parent) = state.settings_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(&state.settings_path, json).map_err(|e| e.to_string())
}

#[tauri::command]
fn default_output_dir() -> String {
    default_output_dir().to_string_lossy().into_owned()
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
        .capture_full_screen(&options_from_settings(&state))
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
        .capture_region(rect, &options_from_settings(&state))
        .map_err(|e| e.to_string())?;
    read_capture(&result.file_path)
}

#[tauri::command]
fn capture_window(state: State<'_, AppState>, window_id: u64) -> Result<CaptureReply, String> {
    let result = state
        .provider
        .capture_window(window_id, &options_from_settings(&state))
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

/// Ouvre (ou réactive) la fenêtre de réglages : un panneau unique et plat,
/// sans menus imbriqués, qui regroupe dossier, format et raccourci.
fn open_settings_window(app: &AppHandle, i18n: &i18n::I18n) {
    if let Some(window) = app.get_webview_window("settings") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        return;
    }
    let _ = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("index.html".into()))
        .title(i18n.t("settings.title"))
        .inner_size(460.0, 380.0)
        .resizable(false)
        .build();
}

fn build_tray(app: &AppHandle, i18n: &i18n::I18n) -> tauri::Result<()> {
    let capture_item =
        MenuItem::with_id(app, "capture", i18n.t("tray.capture"), true, None::<&str>)?;
    let settings_item =
        MenuItem::with_id(app, "settings", i18n.t("tray.settings"), true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", i18n.t("tray.quit"), true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&capture_item, &settings_item, &quit_item])?;
    let i18n = i18n.clone();
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let options = options_from_settings(&state);
                    match state.provider.capture_full_screen(&options) {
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
            "settings" => open_settings_window(app, &i18n),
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
        .invoke_handler(tauri::generate_handler![
            load_settings,
            save_settings,
            default_output_dir,
            capture_full,
            capture_region,
            capture_window,
            list_windows,
            list_displays
        ])
        .setup(move |app| {
            let settings_path = app
                .path()
                .app_config_dir()
                .map(|dir| dir.join("settings.json"))
                .unwrap_or_else(|_| std::env::temp_dir().join("mwl-shot-settings.json"));
            app.manage(AppState {
                provider,
                settings_path,
            });
            build_tray(app.handle(), &i18n_setup)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect(&i18n.t("app.launch_error"));
}
