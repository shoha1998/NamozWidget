//! "Start with Windows". Registers the app in the *current user's* Run key
//! (HKCU\Software\Microsoft\Windows\CurrentVersion\Run). Current-user mode is
//! forced so that running the app elevated never creates a machine-wide entry
//! that would start the widget for every account on the PC.

use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use tauri::AppHandle;

fn launcher(app: &AppHandle) -> Option<AutoLaunch> {
    let exe = std::env::current_exe().ok()?;
    let mut b = AutoLaunchBuilder::new();
    b.set_app_name(&app.package_info().name)
        .set_app_path(&exe.display().to_string())
        .set_args(&["--autostart"]);
    #[cfg(windows)]
    b.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
    match b.build() {
        Ok(l) => Some(l),
        Err(e) => {
            log::error!("autostart unavailable: {e}");
            None
        }
    }
}

/// Enable or disable autostart. Enabling again refreshes the stored path
/// (e.g. after an update moved the executable).
pub fn apply(app: &AppHandle, enabled: bool) {
    let Some(l) = launcher(app) else { return };
    if enabled {
        match l.enable() {
            Ok(()) => log::info!("autostart enabled for the current user"),
            Err(e) => log::error!("failed to enable autostart: {e}"),
        }
    } else if l.is_enabled().unwrap_or(false) {
        match l.disable() {
            Ok(()) => log::info!("autostart disabled"),
            Err(e) => log::error!("failed to disable autostart: {e}"),
        }
    }
}

pub fn is_enabled(app: &AppHandle) -> bool {
    launcher(app).and_then(|l| l.is_enabled().ok()).unwrap_or(false)
}
