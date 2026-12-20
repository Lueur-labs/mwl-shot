#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod updates;

use base64::Engine;
use capture_core::output::default_output_dir as core_default_output_dir;
use capture_core::provider::CaptureError;
use capture_core::{
    provider_for, CaptureMode, CaptureOptions, CaptureProvider, CaptureResult, DisplayInfo,
    OutputFormat, Rect, WindowInfo,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IconMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons};
use tauri_plugin_global_shortcut::ShortcutState;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use updates::{fetch_latest_release, is_newer, ReleaseInfo, Settings};

/// Raccourci global de capture : ⌘⇧4 sur macOS, Ctrl+⇧+4 sur Windows et Linux.
const RACCOURCI_CAPTURE: &str = "CommandOrControl+Shift+4";

/// Identifiant du tray et préfixe des entrées « captures récentes » de son menu.
const TRAY_ID: &str = "main";
const RECENT_ID_PREFIX: &str = "recent:";
const RECENT_CAPTURES_LIMIT: usize = 5;
const THUMBNAIL_SIZE: u32 = 64;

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
/// Tous les réglages (dossier de sortie, format, qualité, mode par défaut,
/// raccourci) sont réunis ici : le panneau de réglages les affiche en une
/// seule liste, sans sous-menu.
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct AppSettings {
    /// Dossier de sortie ; chaîne vide = dossier par défaut (~/Pictures/Captures-MCP).
    output_dir: String,
    /// Format de sortie : `png` (sans perte, défaut) ou `jpeg` (avec perte, plus léger).
    format: String,
    /// Qualité JPEG (1..=100), utilisée quand `format` vaut `jpeg`.
    quality: u8,
    /// Mode de capture lancé par défaut (écran, fenêtre ou sélection).
    default_mode: String,
    /// Raccourci clavier affiché pour déclencher la capture (lecture seule).
    shortcut: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            output_dir: String::new(),
            format: "png".to_string(),
            quality: 80,
            default_mode: "screen".to_string(),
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
    let format = OutputFormat::parse(&settings.format).unwrap_or_default();
    CaptureOptions {
        output_dir,
        display_id: None,
        format,
        quality: Some(settings.quality),
        ..Default::default()
    }
}

/// Résout le mode de capture par défaut : d'abord depuis les réglages
/// enregistrés (`default_mode`), sinon via la variable d'environnement
/// `CAPTURE_DEFAULT_MODE`, sinon `screen`.
fn resolve_mode_from_settings(state: &AppState) -> CaptureMode {
    let settings = read_settings(state);
    settings
        .default_mode
        .parse()
        .unwrap_or_default()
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
    if OutputFormat::parse(&settings.format).is_none() {
        return Err(format!(
            "format non pris en charge : {} (attendu : png ou jpeg)",
            settings.format
        ));
    }
    let valeur = serde_json::to_value(&settings).map_err(|e| e.to_string())?;
    merge_settings_json(&state.settings_path, &valeur)
}

#[tauri::command]
fn default_output_dir() -> String {
    core_default_output_dir().to_string_lossy().into_owned()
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
        let mode = resolve_mode_from_settings(&state);
        match capture_with_mode(state.provider.as_ref(), mode, &options) {
            Ok(result) => {
                eprintln!("capture enregistrée : {}", result.file_path);
                refresh_tray_menu(app, &i18n::I18n::load());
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
                    name.starts_with("capture-")
                        && (name.ends_with(".png") || name.ends_with(".jpg"))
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

/// Reconstruit le menu du tray pour refléter les dernières captures enregistrées.
fn refresh_tray_menu(app: &AppHandle, i18n: &i18n::I18n) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let update = app
            .try_state::<AppState>()
            .and_then(|state| state.update.lock().ok().and_then(|u| u.clone()));
        match build_menu(app, i18n, update.as_ref()) {
            Ok(menu) => {
                if let Err(e) = tray.set_menu(Some(menu)) {
                    eprintln!("mise à jour du menu tray : {e}");
                }
            }
            Err(e) => eprintln!("construction du menu tray : {e}"),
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
        .unwrap_or(false);
    let default_mode = app
        .try_state::<AppState>()
        .map(|state| resolve_mode_from_settings(&state))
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
    let toggle_updates = CheckMenuItem::with_id(
        app,
        "toggle-updates",
        i18n.t("tray.check_updates"),
        true,
        check_updates,
        None::<&str>,
    )?;
    let separator_bottom = PredefinedMenuItem::separator(app)?;
    let open_dir_item =
        MenuItem::with_id(app, "open_dir", i18n.t("tray.open_dir"), true, None::<&str>)?;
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

    // Miniatures cliquables des dernières captures enregistrées.
    let mut recent_items: Vec<IconMenuItem<tauri::Wry>> = Vec::new();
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
    let sep_recent = PredefinedMenuItem::separator(app)?;
    let sep_dir = PredefinedMenuItem::separator(app)?;
    let sep_quit = PredefinedMenuItem::separator(app)?;

    let mut items: Vec<&dyn IsMenuItem<tauri::Wry>> = vec![
        &capture_item,
        &settings_item,
        &separator_top,
        &toggle_updates,
    ];
    if let Some(item) = &download_item {
        items.push(item);
    }
    items.push(&separator_bottom);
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
        .inner_size(460.0, 520.0)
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

    TrayIconBuilder::with_id(TRAY_ID)
        .icon_templated(tauri::include_image!("icons/tray-template.png"))
        .tooltip("mwl-shot")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "capture" => {
                if let Some(state) = app.try_state::<AppState>() {
                    let options = options_from_settings(&state);
                    let mode = resolve_mode_from_settings(&state);
                    match capture_with_mode(state.provider.as_ref(), mode, &options) {
                        Ok(result) => {
                            eprintln!(
                                "{}",
                                i18n.tf("capture.saved", &[("path", result.file_path.clone())])
                            );
                            refresh_tray_menu(app, &i18n);
                        }
                        Err(e) => {
                            let msg = i18n.tf("capture.error", &[("error", e.to_string())]);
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
            _ if event.id().as_ref().starts_with(RECENT_ID_PREFIX) => {
                if let Some(state) = app.try_state::<AppState>() {
                    let id = event.id().as_ref();
                    let path = std::path::Path::new(&id[RECENT_ID_PREFIX.len()..]);
                    if let Err(e) = state.provider.open_in_file_manager(path) {
                        eprintln!("ouverture de la capture : {e}");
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

/// Demande à la première ouverture si l'utilisateur souhaite activer les mises à
/// jour automatiques, en expliquant que l'activation entraîne le téléchargement du
/// fichier depuis le GitHub du projet. Enregistre le choix dans les réglages (la
/// pop-up ne sera plus reposée) et renvoie la valeur effective de `check_updates`.
///
/// Refus ou fermeture de la pop-up : les mises à jour restent désactivées.
///
/// Bloque le thread appelant (pop-up native) : à appeler depuis un thread
/// d'arrière-plan, jamais depuis le thread principal.
fn demander_consentement_mises_a_jour(app: &AppHandle, settings: &mut Settings) -> bool {
    let i18n = i18n::I18n::load();
    let accord = app
        .dialog()
        .message(i18n.t("update.prompt.message"))
        .title(i18n.t("update.prompt.title"))
        .buttons(MessageDialogButtons::YesNo)
        .blocking_show();
    settings.check_updates = accord;
    settings.update_prompt_seen = true;
    accord
}

/// Vérifie en arrière-plan la dernière release GitHub et notifie si elle est plus récente.
///
/// Les mises à jour automatiques sont désactivées par défaut : aucun contrôle
/// réseau n'a lieu sans accord explicite de l'utilisateur (pop-up de première
/// ouverture, ou case « Vérifier les mises à jour » du tray).
fn spawn_update_check(app: AppHandle) {
    std::thread::spawn(move || {
        let mut settings_a_persister: Option<Settings> = None;
        let check_updates = match app.try_state::<AppState>() {
            Some(state) => {
                let mut settings = state.settings.lock().unwrap();
                if settings.update_prompt_seen {
                    settings.check_updates
                } else {
                    let accord = demander_consentement_mises_a_jour(&app, &mut settings);
                    settings_a_persister = Some(settings.clone());
                    accord
                }
            }
            None => false,
        };
        if let Some(settings) = settings_a_persister {
            persist_settings(&app, &settings);
            refresh_tray_menu(&app, &i18n::I18n::load());
        }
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
        if let Some(tray) = app.tray_by_id(TRAY_ID) {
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
    // Mode par défaut lu depuis la variable d'environnement au démarrage ;
    // il sera re-lu depuis les réglages à chaque reconstruction du menu.
    let default_mode = capture_core::resolve_default_mode();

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
