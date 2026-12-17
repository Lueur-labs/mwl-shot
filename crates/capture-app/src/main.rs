#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updates;

use base64::Engine;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::menu::{CheckItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use updates::{fetch_latest_release, is_newer, ReleaseInfo, Settings};

struct AppState {
    provider: Box<dyn CaptureProvider>,
    settings: Arc<Mutex<Settings>>,
    update: Arc<Mutex<Option<ReleaseInfo>>>,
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

fn build_menu(app: &AppHandle, update: Option<&ReleaseInfo>) -> tauri::Result<Menu<tauri::Wry>> {
    let settings = app
        .try_state::<AppState>()
        .and_then(|state| state.settings.lock().ok().map(|s| s.clone()))
        .unwrap_or_default();
    let capture_item = MenuItem::with_id(app, "capture", "Capturer l'écran", true, None::<&str>)?;
    let separator_top = PredefinedMenuItem::separator(app)?;
    let toggle_updates = CheckItem::with_id(
        app,
        "toggle-updates",
        "Vérifier les mises à jour",
        true,
        settings.check_updates,
        None::<&str>,
    )?;
    let separator_bottom = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    let download_item = update
        .map(|release| {
            MenuItem::with_id(
                app,
                "update-download",
                format!("Télécharger la {}", release.tag),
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
            if let Err(e) = settings.save(&updates::settings_path(&dir)) {
                eprintln!("impossible d'enregistrer les réglages : {e}");
            }
        }
        Err(e) => eprintln!("dossier de configuration indisponible : {e}"),
    }
}

fn build_tray(app: &AppHandle, update: Option<&ReleaseInfo>) -> tauri::Result<()> {
    let menu = build_menu(app, update)?;
    TrayIconBuilder::new()
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    match state.provider.capture_full_screen(&CaptureOptions::default()) {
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
            match build_menu(&app, Some(&release)) {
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
    let provider = match provider_for(std::env::consts::OS) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            capture_full,
            capture_region,
            capture_window,
            list_windows,
            list_displays
        ])
        .setup(move |app| {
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
                settings,
                update: Arc::new(Mutex::new(None)),
            });
            build_tray(&handle, None)?;
            spawn_update_check(handle);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application");
}
