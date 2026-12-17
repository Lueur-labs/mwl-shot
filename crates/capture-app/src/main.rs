#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod update;

use base64::Engine;
use capture_core::{provider_for, CaptureOptions, CaptureProvider, DisplayInfo, Rect, WindowInfo};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

struct AppState {
    provider: Box<dyn CaptureProvider>,
    update: Mutex<Option<update::LatestRelease>>,
    updates_enabled: AtomicBool,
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

/// Construit le menu du tray : entrée de téléchargement si une nouvelle release
/// existe, option « Vérifier les mises à jour au lancement », capture et quitter.
fn build_menu(
    app: &AppHandle,
    updates_enabled: bool,
    update: Option<&update::LatestRelease>,
) -> tauri::Result<Menu> {
    let capture_item = MenuItem::with_id(app, "capture", "Capturer l'écran", true, None::<&str>)?;
    let updates_item = CheckMenuItem::with_id(
        app,
        "toggle-updates",
        "Vérifier les mises à jour au lancement",
        true,
        updates_enabled,
        None::<&str>,
    )?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit_item = MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?;
    match update {
        Some(release) => {
            let update_item = MenuItem::with_id(
                app,
                "update-available",
                format!("Télécharger la {} disponible", release.tag),
                true,
                None::<&str>,
            )?;
            Menu::with_items(
                app,
                &[
                    &update_item,
                    &separator,
                    &capture_item,
                    &updates_item,
                    &quit_item,
                ],
            )
        }
        None => Menu::with_items(app, &[&capture_item, &updates_item, &separator, &quit_item]),
    }
}

/// Inverse le réglage « Vérifier les mises à jour au lancement », le persiste dans
/// `settings.json` et reflète le nouvel état dans la case à cocher du menu.
fn toggle_updates(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let enabled = !state.updates_enabled.load(Ordering::SeqCst);
    state.updates_enabled.store(enabled, Ordering::SeqCst);
    if let Ok(config_dir) = app.path().app_config_dir() {
        let mut settings = update::load_settings(&config_dir);
        settings.check_for_updates = enabled;
        if let Err(e) = update::save_settings(&config_dir, &settings) {
            eprintln!("impossible d'enregistrer les réglages : {e}");
        }
    }
    if let Some(menu) = app.menu() {
        if let Ok(items) = menu.items() {
            for item in items {
                if let MenuItemKind::Check(check) = item {
                    if check.id().as_ref() == "toggle-updates" {
                        let _ = check.set_checked(enabled);
                    }
                }
            }
        }
    }
}

/// Ouvre le lien de téléchargement de la release signalée dans le navigateur.
fn open_update_link(app: &AppHandle) {
    let release = app
        .try_state::<AppState>()
        .and_then(|state| state.update.lock().unwrap().clone());
    if let Some(release) = release {
        if let Err(e) = app.opener().open_url(&release.url, None::<&str>) {
            eprintln!("ouverture du lien de téléchargement impossible : {e}");
        }
    }
}

/// Vérifie en arrière-plan la dernière release GitHub et, si elle est plus récente
/// que la version courante, ajoute une entrée de téléchargement au menu du tray.
fn spawn_update_check(app: AppHandle, updates_enabled: bool) {
    if !updates_enabled {
        return;
    }
    std::thread::spawn(move || {
        let Some(release) = update::fetch_latest_release() else {
            return;
        };
        if !update::is_newer_release(&release.tag, env!("CARGO_PKG_VERSION")) {
            return;
        }
        let Some(state) = app.try_state::<AppState>() else {
            return;
        };
        *state.update.lock().unwrap() = Some(release.clone());
        if let Some(tray) = app.tray_by_id("main") {
            match build_menu(&app, updates_enabled, Some(&release)) {
                Ok(menu) => {
                    if let Err(e) = tray.set_menu(Some(menu)) {
                        eprintln!("mise à jour du menu du tray impossible : {e}");
                    }
                }
                Err(e) => eprintln!("construction du menu du tray impossible : {e}"),
            }
        }
    });
}

fn build_tray(app: &AppHandle, updates_enabled: bool) -> tauri::Result<()> {
    let menu = build_menu(app, updates_enabled, None)?;
    TrayIconBuilder::new()
        .with_id("main")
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
            "toggle-updates" => toggle_updates(app),
            "update-available" => open_update_link(app),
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
        .manage(AppState {
            provider,
            update: Mutex::new(None),
            updates_enabled: AtomicBool::new(true),
        })
        .invoke_handler(tauri::generate_handler![
            capture_full,
            capture_region,
            capture_window,
            list_windows,
            list_displays
        ])
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let settings = update::load_settings(&config_dir);
            if let Some(state) = app.try_state::<AppState>() {
                state.updates_enabled.store(settings.check_for_updates, Ordering::SeqCst);
            }
            build_tray(app.handle(), settings.check_for_updates)?;
            spawn_update_check(app.handle().clone(), settings.check_for_updates);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("erreur au lancement de l'application");
}
