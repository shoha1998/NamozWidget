//! Launch at startup / login.
//!
//! * Windows: the *current user's* Run key
//!   (HKCU\Software\Microsoft\Windows\CurrentVersion\Run). Current-user mode is
//!   forced so that running the app elevated never creates a machine-wide entry
//!   that would start the widget for every account on the PC.
//! * macOS: a real Login Item via `SMAppService` (macOS 13+), falling back to a
//!   per-user LaunchAgent (~/Library/LaunchAgents) on older systems or if the
//!   registration is refused. No registry, no Apple Events.
//! * Linux (development only): an XDG autostart entry.

use tauri::AppHandle;

/// Why autostart cannot be registered from where the app is running, if so.
/// macOS: an app started from the DMG or from Gatekeeper's temporary
/// "App Translocation" copy has a path that disappears later.
pub fn blocked_reason() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    {
        if let Ok(exe) = std::env::current_exe() {
            let p = exe.display().to_string();
            if p.contains("/AppTranslocation/") || p.starts_with("/Volumes/") {
                return Some("notInApplications");
            }
        }
    }
    None
}

/// Enable or disable autostart. Called on every launch, so enabling again
/// refreshes the stored path (e.g. after an update or after the user moved
/// the app into /Applications).
pub fn apply(app: &AppHandle, enabled: bool) {
    #[cfg(target_os = "macos")]
    macos::apply(app, enabled);
    #[cfg(not(target_os = "macos"))]
    other::apply(app, enabled);
}

pub fn is_enabled(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    return macos::is_enabled(app);
    #[cfg(not(target_os = "macos"))]
    return other::is_enabled(app);
}

#[cfg(not(target_os = "macos"))]
mod other {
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
}

#[cfg(target_os = "macos")]
mod macos {
    use auto_launch::{AutoLaunch, AutoLaunchBuilder, MacOSLaunchMode};
    use tauri::AppHandle;

    /// Major macOS version (e.g. 14), 0 if unknown.
    fn major_version() -> u32 {
        std::process::Command::new("/usr/bin/sw_vers")
            .arg("-productVersion")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .and_then(|v| v.trim().split('.').next().and_then(|m| m.parse().ok()))
            .unwrap_or(0)
    }

    /// SMAppService (the modern Login Items API) exists from macOS 13.
    fn has_smappservice() -> bool {
        major_version() >= 13
    }

    fn launcher(app: &AppHandle, mode: MacOSLaunchMode) -> Option<AutoLaunch> {
        let exe = std::env::current_exe().ok()?;
        let mut b = AutoLaunchBuilder::new();
        b.set_app_name(&app.package_info().name)
            .set_app_path(&exe.display().to_string())
            .set_args(&["--autostart"])
            .set_macos_launch_mode(mode);
        match b.build() {
            Ok(l) => Some(l),
            Err(e) => {
                log::error!("autostart unavailable: {e}");
                None
            }
        }
    }

    fn remove_launch_agent(app: &AppHandle) {
        if let Some(l) = launcher(app, MacOSLaunchMode::LaunchAgent) {
            if l.is_enabled().unwrap_or(false) {
                if let Err(e) = l.disable() {
                    log::error!("failed to remove LaunchAgent: {e}");
                }
            }
        }
    }

    pub fn apply(app: &AppHandle, enabled: bool) {
        if !enabled {
            if has_smappservice() {
                if let Some(l) = launcher(app, MacOSLaunchMode::SMAppService) {
                    if l.is_enabled().unwrap_or(false) {
                        if let Err(e) = l.disable() {
                            log::error!("failed to remove login item: {e}");
                        }
                    }
                }
            }
            remove_launch_agent(app);
            log::info!("autostart disabled");
            return;
        }

        if let Some(reason) = super::blocked_reason() {
            log::warn!("autostart not registered ({reason}): move NamozWidget.app to /Applications");
            return;
        }

        if has_smappservice() {
            if let Some(l) = launcher(app, MacOSLaunchMode::SMAppService) {
                match l.enable() {
                    Ok(()) => {
                        log::info!("autostart enabled for the current user (login item, SMAppService)");
                        // Avoid a second launcher from an older registration.
                        remove_launch_agent(app);
                        return;
                    }
                    Err(e) => log::warn!("SMAppService login item refused ({e}); using a LaunchAgent"),
                }
            }
        }
        if let Some(l) = launcher(app, MacOSLaunchMode::LaunchAgent) {
            match l.enable() {
                Ok(()) => log::info!("autostart enabled for the current user (LaunchAgent)"),
                Err(e) => log::error!("failed to enable autostart: {e}"),
            }
        }
    }

    pub fn is_enabled(app: &AppHandle) -> bool {
        let login_item = has_smappservice()
            && launcher(app, MacOSLaunchMode::SMAppService)
                .and_then(|l| l.is_enabled().ok())
                .unwrap_or(false);
        login_item
            || launcher(app, MacOSLaunchMode::LaunchAgent)
                .and_then(|l| l.is_enabled().ok())
                .unwrap_or(false)
    }
}
