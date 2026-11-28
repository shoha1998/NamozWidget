//! Commands invoked from the React UI.

use crate::core;
use crate::error::{AppError, AppResult};
use crate::i18n;
use crate::location;
use crate::notifier;
use crate::prayer::Snapshot;
use crate::settings::{Location, Settings};
use crate::state::{AppState, Status};
use crate::window;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> Option<Snapshot> {
    state.snapshot()
}

#[tauri::command]
pub fn get_status(state: State<'_, AppState>) -> Status {
    state.status.lock().unwrap().clone()
}

pub fn apply_autostart(app: &AppHandle, enabled: bool) {
    let al = app.autolaunch();
    // Re-enabling refreshes the registered path (e.g. after an update).
    let r = if enabled { al.enable() } else { al.disable() };
    if let Err(e) = r {
        // Disabling when not registered reports an error on some platforms.
        if enabled {
            log::error!("failed to update autostart: {e}");
        }
    }
}

#[tauri::command]
pub async fn save_settings(app: AppHandle, settings: Settings) -> AppResult<Settings> {
    let st = app.state::<AppState>();
    let mut new = settings;
    new.sanitize();
    let old = {
        let mut g = st.settings.lock().unwrap();
        // Window position is owned by the backend; never let the UI overwrite it.
        new.window_x = g.window_x;
        new.window_y = g.window_y;
        new.first_run_done = true;
        let old = g.clone();
        *g = new.clone();
        old
    };
    st.save_settings(&new);

    if old.autostart != new.autostart {
        apply_autostart(&app, new.autostart);
    }
    if old.widget_size != new.widget_size || old.always_on_top != new.always_on_top || old.minimize_to_tray != new.minimize_to_tray {
        window::apply_window_settings(&app, &new);
        window::ensure_on_screen(&app);
    }
    if old.language != new.language {
        window::refresh_tray_menu(&app);
        *st.tray_tooltip.lock().unwrap() = String::new();
        core::update_tray(&app);
    }
    let _ = app.emit("settings-changed", new.clone());

    let switched_to_auto = new.auto_location && !old.auto_location;
    if new.calc_key_changed(&old) || switched_to_auto {
        let app2 = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = core::refresh(&app2, switched_to_auto, true).await;
        });
    }
    Ok(new)
}

#[tauri::command]
pub async fn refresh_now(app: AppHandle) -> AppResult<Snapshot> {
    core::refresh(&app, false, true).await
}

#[tauri::command]
pub async fn detect_location(app: AppHandle) -> AppResult<Snapshot> {
    {
        let st = app.state::<AppState>();
        let s = {
            let mut g = st.settings.lock().unwrap();
            g.auto_location = true;
            g.clone()
        };
        st.save_settings(&s);
        let _ = app.emit("settings-changed", s);
    }
    core::refresh(&app, true, true).await
}

#[tauri::command]
pub async fn search_city(app: AppHandle, query: String, lang: String) -> AppResult<Vec<Location>> {
    let st = app.state::<AppState>();
    location::search_city(&st.client, &query, &lang).await
}

#[tauri::command]
pub async fn set_manual_location(app: AppHandle, location: Location) -> AppResult<Snapshot> {
    let mut loc = location;
    loc.source = "manual".into();
    if !loc.is_valid() || loc.name.trim().is_empty() {
        return Err(AppError::Location("invalid location".into()));
    }
    {
        let st = app.state::<AppState>();
        let s = {
            let mut g = st.settings.lock().unwrap();
            g.auto_location = false;
            g.location = Some(loc);
            g.clone()
        };
        st.save_settings(&s);
        let _ = app.emit("settings-changed", s);
    }
    core::refresh(&app, false, true).await
}

#[tauri::command]
pub fn close_widget(app: AppHandle) {
    window::close_widget(&app);
}

#[tauri::command]
pub fn minimize_widget(app: AppHandle) {
    window::minimize_widget(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub fn test_notification(app: AppHandle) -> AppResult<()> {
    let lang = app.state::<AppState>().settings().language;
    notifier::show(&app, "Namoz Widget", i18n::test_notification_body(&lang))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    log_dir: String,
    data_dir: String,
    autostart_registered: bool,
}

#[tauri::command]
pub fn app_info(app: AppHandle) -> AppInfo {
    AppInfo {
        version: app.package_info().version.to_string(),
        log_dir: app.path().app_log_dir().map(|p| p.display().to_string()).unwrap_or_default(),
        data_dir: app.path().app_data_dir().map(|p| p.display().to_string()).unwrap_or_default(),
        autostart_registered: app.autolaunch().is_enabled().unwrap_or(false),
    }
}
