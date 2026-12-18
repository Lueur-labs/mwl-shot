#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updates;

use base64::Engine;
use capture_core::output::default_output_dir;
use capture_core::provider::CaptureError;
use capture_core::{
    provider_for, resolve_default_mode, CaptureMode, CaptureOptions, CaptureProvider,
    CaptureResult, DisplayInfo, Rect, WindowInfo,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::menu::{CheckItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use updates::{fetch_latest_release, is_newer, ReleaseInfo, Settings};

/// Raccourci global de capture : ⌘⇧4 sur macOS, Ctrl+⇧+4 sur Windows et Linux.
const RACCOURCI_CAPTURE: &str = "CommandOrControl+Shift+4";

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
    settings: Arc<Mutex<Settings>>,
    update: Arc<Mutex<Option<ReleaseInfo>>>,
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
    options: &CaptureOptions,
) -> Result<CaptureResult, CaptureError> {
    match mode {
        CaptureMode::Screen => provider.capture_full_screen(options),
        CaptureMode::Selection => provider.capture_interactive(options),
        CaptureMode::Window => {
            let windows = provider.list_windows()?;
            match windows.first() {
                Some(window) => provider.capture_window(window.id, options),
                None => Err(CaptureError::Parse("aucune fenêtre visible".to_string())),
            }
        }
    }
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

/// Fusionne un objet JSON dans le fichier de réglages existant, afin de
/// préserver les clés gérées ailleurs (ex. `check_updates`).
fn merge_settings_json(path: &std::path::Path, nouveau: &serde_json::Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut doc = fs::read_to_string(path)
        .ok()
        .and_then(|contenu| serde_json::from_str::<serde_json::Value>(&contenu).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    if let (Some(obj), Some(nouveau)) = (doc.as_object_mut(), nouveau.as_object()) {
        for (cle, valeur) in nouveau {
            obj.insert(cle.clone(), valeur.clone());
        }
    }
    let json = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    fs::write(path, json).map_err(|e| e.to_string())
}

#[tauri::command]
fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    if settings.format != "png" {
        return Err("format non pris en charge : seul le PNG (sans perte) est proposé".to_string());
    }
    let valeur = serde_json::to_value(&settings).map_err(|e| e.to_string())?;
    merge_settings_json(&state.settings_path, &valeur)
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

/// Déclenche une capture plein écran, comme le raccourci global.
fn declencher_capture(app: &AppHandle) {
    if let Some(state) = app.try_state::<AppState>() {
        let options = options_from_settings(&state);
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

fn build_menu(
    app: &AppHandle,
    i18n: &i18n::I18n,
    update: Option<&ReleaseInfo>,
) -> tauri::Result<Menu<tauri::Wry>> {
    let check_updates = app
        .try_state::<AppState>()
        .and_then(|state| state.settings.lock().ok().map(|s| s.check_updates))
        .unwrap_or(true);
    let default_mode = app
        .try_state::<AppState>()
        .map(|state| state.default_mode)
        .unwrap_or_default();
    let capture_key = match default_mode {
        CaptureMode::Screen => "tray.capture",
        CaptureMode::Window => "tray.capture_window",
        CaptureMode::Selection => "tray.capture_selection",
    };
    let capture_item = MenuItem::with_id(app, "capture", i18n.t(capture_key), true, None::<&str>)?;
    let settings_item =
        MenuItem::with_id(app, "settings", i18n.t("tray.settings"), true, None::<&str>)?;
    let separator_top = PredefinedMenuItem::separator(app)?;
    let toggle_updates = CheckItem::with_id(
        app,
        "toggle-updates",
        i18n.t("tray.check_updates"),
        true,
        check_updates,
        None::<&str>,
    )?;
    let separator_bottom = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", i18n.t("tray.quit"), true, None::<&str>)?;
    let download_item = update
        .map(|release| {
            MenuItem::with_id(
                app,
                "update-download",
                i18n.tf("tray.download", &[("version", release.tag.clone())]),
                true,
                None::<&str>,
            )
        })
        .transpose()?;
    match &download_item {
        Some(item) => Menu::with_items(
            app,
            &[
                &capture_item,
                &settings_item,
                &separator_top,
                &toggle_updates,
                item,
                &separator_bottom,
                &quit_item,
            ],
        ),
        None => Menu::with_items(
            app,
            &[
                &capture_item,
                &settings_item,
                &separator_top,
                &toggle_updates,
                &separator_bottom,
                &quit_item,
            ],
        ),
    }
}

fn persist_settings(app: &AppHandle, settings: &Settings) {
    match app.path().app_config_dir() {
        Ok(dir) => {
            let path = updates::settings_path(&dir);
            match serde_json::to_value(settings) {
                Ok(valeur) => {
                    if let Err(e) = merge_settings_json(&path, &valeur) {
                        eprintln!("impossible d'enregistrer les réglages : {e}");
                    }
                }
                Err(e) => eprintln!("impossible d'enregistrer les réglages : {e}"),
            }
        }
        Err(e) => eprintln!("dossier de configuration indisponible : {e}"),
    }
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

fn build_tray(
    app: &AppHandle,
    i18n: &i18n::I18n,
    update: Option<&ReleaseInfo>,
) -> tauri::Result<()> {
    let menu = build_menu(app, i18n, update)?;
    let i18n = i18n.clone();

    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let options = options_from_settings(&state);
                    match capture_with_mode(state.provider.as_ref(), state.default_mode, &options) {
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
            "toggle-updates" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let mut settings = state.settings.lock().unwrap();
                    settings.check_updates = !settings.check_updates;
                    persist_settings(app, &settings);
                }
            }
            "update-download" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let release = state.update.lock().unwrap().clone();
                    if let Some(release) = release {
                        if let Err(e) = app.opener().open_url(release.url.clone(), None::<&str>) {
                            eprintln!("impossible d'ouvrir la page de téléchargement : {e}");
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

/// Vérifie en arrière-plan la dernière release GitHub et notifie si elle est plus récente.
fn spawn_update_check(app: AppHandle) {
    std::thread::spawn(move || {
        let check_updates = app
            .try_state::<AppState>()
            .and_then(|state| state.settings.lock().ok().map(|s| s.check_updates))
            .unwrap_or(true);
        if !check_updates {
            return;
        }
        let Some(release) = fetch_latest_release() else {
            return;
        };
        if !is_newer(&release.tag, env!("CARGO_PKG_VERSION")) {
            return;
        }
        eprintln!(
            "nouvelle version disponible : {} ({})",
            release.tag, release.url
        );
        if let Some(state) = app.try_state::<AppState>() {
            *state.update.lock().unwrap() = Some(release.clone());
        }
        let _ = app.notification().request_permission();
        if let Err(e) = app
            .notification()
            .builder()
            .title(format!("mwl-shot {} disponible", release.tag))
            .body(format!("Télécharger : {}", release.url))
            .show()
        {
            eprintln!("notification indisponible : {e}");
        }
        if let Some(tray) = app.tray_by_id("main") {
            match build_menu(&app, &i18n::I18n::load(), Some(&release)) {
                Ok(menu) => {
                    if let Err(e) = tray.set_menu(Some(menu)) {
                        eprintln!("impossible de mettre à jour le menu du tray : {e}");
                    }
                }
                Err(e) => eprintln!("impossible de reconstruire le menu du tray : {e}"),
            }
        }
    });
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
    let default_mode = resolve_default_mode();

    let i18n_setup = i18n.clone();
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
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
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
            let handle = app.handle().clone();
            let config_dir = handle
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| PathBuf::from("."));
            let settings = Arc::new(Mutex::new(Settings::load(&updates::settings_path(
                &config_dir,
            ))));
            app.manage(AppState {
                provider,
                settings_path,
                settings,
                update: Arc::new(Mutex::new(None)),
                default_mode,
            });
            build_tray(&handle, &i18n_setup, None)?;
            spawn_update_check(handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect(&i18n.t("app.launch_error"));
}
