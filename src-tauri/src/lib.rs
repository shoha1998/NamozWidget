//! Namoz Widget — Rust backend entry point.

mod autostart;
mod commands;
mod core;
mod error;
mod i18n;
mod location;
mod notifier;
mod prayer;
mod schedule;
mod settings;
mod state;
mod window;

use notifier::NotificationLog;
use prayer::PrayerService;
use settings::SettingsStore;
use state::{AppState, Retry, Status};
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{App, Manager};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};

fn setup(app: &mut App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let path = app.path();
    let config_dir = path.app_config_dir()?;
    let cache_dir = path.app_cache_dir()?;
    let data_dir = path.app_data_dir()?;
    for d in [&config_dir, &cache_dir, &data_dir] {
        std::fs::create_dir_all(d)?;
    }
    log::info!(
        "Namoz Widget {} starting (args: {:?})",
        app.package_info().version,
        std::env::args().skip(1).collect::<Vec<_>>()
    );

    let client = reqwest::Client::builder()
        .user_agent(concat!("NamozWidget/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(20))
        .build()?;

    let store = SettingsStore::new(&config_dir);
    let mut settings = store.load();
    if !settings.first_run_done {
        log::info!("first run: applying defaults (autostart on)");
        settings.first_run_done = true;
        let _ = store.save(&settings);
    }

    app.manage(AppState {
        settings: Mutex::new(settings.clone()),
        store,
        snapshot: Mutex::new(None),
        status: Mutex::new(Status { loading: true, ..Default::default() }),
        prayer: PrayerService::new(cache_dir, client.clone()),
        client,
        notifications: Mutex::new(NotificationLog::load(data_dir.join("notifications.json"))),
        refresh_lock: tokio::sync::Mutex::new(()),
        retry: Mutex::new(Retry::default()),
        detected_this_session: AtomicBool::new(false),
        move_counter: AtomicU64::new(0),
        tray_tooltip: Mutex::new(String::new()),
        last_daily_maintenance: Mutex::new(String::new()),
    });

    // Windows startup: keep the Run-key entry in sync with the setting.
    autostart::apply(&handle, settings.autostart);

    window::apply_window_settings(&handle, &settings);
    window::restore_position(&handle, &settings);
    if let Some(w) = window::main_window(&handle) {
        w.show()?;
    }
    window::create_tray(&handle)?;
    core::start(handle);
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch just reveals the running widget.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show_window(app);
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: Some("namoz-widget".into()) }),
                ])
                .level(log::LevelFilter::Info)
                .max_file_size(1_000_000)
                .rotation_strategy(RotationStrategy::KeepOne)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .setup(setup)
        .on_window_event(window::on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::get_snapshot,
            commands::get_status,
            commands::save_settings,
            commands::refresh_now,
            commands::detect_location,
            commands::search_city,
            commands::set_manual_location,
            commands::close_widget,
            commands::minimize_widget,
            commands::quit_app,
            commands::test_notification,
            commands::app_info,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Namoz Widget")
        .run(|_app, _event| {
            // macOS: clicking the Dock icon (when the widget is hidden) shows it.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                window::show_window(_app);
            }
        });
}
