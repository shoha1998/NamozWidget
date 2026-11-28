//! Windows desktop integration: frameless widget window, position memory and
//! on-screen clamping, size presets, always-on-top, system tray, close-to-tray.

use crate::i18n;
use crate::settings::Settings;
use crate::state::AppState;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, Runtime, WebviewWindow, Window, WindowEvent, Wry};

pub const MAIN: &str = "main";
const TRAY_ID: &str = "namoz-tray";
const MARGIN: i32 = 24;

pub fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

/// Logical window size for each widget size preset. The UI scales with it.
pub fn size_for(preset: &str) -> (f64, f64) {
    match preset {
        "small" => (300.0, 530.0),
        "large" => (390.0, 690.0),
        _ => (340.0, 600.0),
    }
}

pub fn apply_window_settings(app: &AppHandle, s: &Settings) {
    let Some(w) = main_window(app) else { return };
    let (width, height) = size_for(&s.widget_size);
    let _ = w.set_size(LogicalSize::new(width, height));
    let _ = w.set_always_on_top(s.always_on_top);
    // With minimize-to-tray the tray icon is the entry point, so keep the
    // taskbar clean; otherwise show a normal taskbar button.
    #[cfg(not(target_os = "macos"))]
    let _ = w.set_skip_taskbar(s.minimize_to_tray);
    #[cfg(target_os = "macos")]
    {
        // macOS has no taskbar. With minimize-to-tray the widget behaves like a
        // menu-bar utility (no Dock icon); otherwise it is a regular Dock app.
        let policy = if s.minimize_to_tray { tauri::ActivationPolicy::Accessory } else { tauri::ActivationPolicy::Regular };
        if let Err(e) = app.set_activation_policy(policy) {
            log::warn!("could not set activation policy: {e}");
        }
        // A floating widget that is "always on top" should also follow the user
        // across desktop Spaces (including next to full-screen apps).
        let _ = w.set_visible_on_all_workspaces(s.always_on_top);
    }
}

/// Pure geometry: is a window at (x, y, w, h) reachable on any of the given
/// work areas? Requires the top drag strip to be visible on one monitor.
pub fn is_reachable(x: i32, y: i32, w: i32, areas: &[(i32, i32, i32, i32)]) -> bool {
    areas.iter().any(|&(ax, ay, aw, ah)| {
        let visible_w = (x + w).min(ax + aw) - x.max(ax);
        visible_w >= 80 && y >= ay - 4 && y <= ay + ah - 48
    })
}

fn work_areas<R: Runtime>(w: &WebviewWindow<R>) -> Vec<(i32, i32, i32, i32)> {
    w.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let a = m.work_area();
            (a.position.x, a.position.y, a.size.width as i32, a.size.height as i32)
        })
        .collect()
}

/// Default spot: top-right corner of the primary monitor's work area.
fn default_position(w: &WebviewWindow) -> Option<PhysicalPosition<i32>> {
    let m = w.primary_monitor().ok().flatten().or_else(|| w.current_monitor().ok().flatten())?;
    let a = m.work_area();
    // Use the configured size: outer_size() can be stale right after set_size.
    let preset = w.app_handle().state::<AppState>().settings().widget_size;
    let scale = m.scale_factor();
    let width = (size_for(&preset).0 * scale) as i32;
    let margin = (MARGIN as f64 * scale) as i32;
    Some(PhysicalPosition::new(a.position.x + a.size.width as i32 - width - margin, a.position.y + margin))
}

pub fn restore_position(app: &AppHandle, s: &Settings) {
    let Some(w) = main_window(app) else { return };
    let saved = match (s.remember_position, s.window_x, s.window_y) {
        (true, Some(x), Some(y)) => Some(PhysicalPosition::new(x, y)),
        _ => None,
    };
    let size = w.outer_size().map(|s| s.width as i32).unwrap_or(340);
    let pos = match saved {
        Some(p) if is_reachable(p.x, p.y, size, &work_areas(&w)) => Some(p),
        _ => default_position(&w),
    };
    if let Some(p) = pos {
        let _ = w.set_position(p);
    }
}

/// Bring the widget back if a monitor was disconnected or the resolution changed.
pub fn ensure_on_screen(app: &AppHandle) {
    let Some(w) = main_window(app) else { return };
    if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
        return;
    }
    let (Ok(pos), Ok(size)) = (w.outer_position(), w.outer_size()) else { return };
    let areas = work_areas(&w);
    if !areas.is_empty() && !is_reachable(pos.x, pos.y, size.width as i32, &areas) {
        log::info!("widget was off-screen at {},{}; moving it back", pos.x, pos.y);
        if let Some(p) = default_position(&w) {
            let _ = w.set_position(p);
        }
    }
}

pub fn show_window(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        ensure_on_screen(app);
    }
    refresh_tray_menu(app);
}

pub fn hide_window(app: &AppHandle) {
    if let Some(w) = main_window(app) {
        let _ = w.hide();
    }
    refresh_tray_menu(app);
}

pub fn toggle_window(app: &AppHandle) {
    let visible = main_window(app).and_then(|w| w.is_visible().ok()).unwrap_or(false);
    if visible {
        hide_window(app)
    } else {
        show_window(app)
    }
}

/// The widget's close button: to tray if enabled, otherwise quit.
pub fn close_widget(app: &AppHandle) {
    let to_tray = app.state::<AppState>().settings().minimize_to_tray;
    if to_tray {
        hide_window(app);
    } else {
        app.exit(0);
    }
}

pub fn minimize_widget(app: &AppHandle) {
    let to_tray = app.state::<AppState>().settings().minimize_to_tray;
    if to_tray {
        hide_window(app);
    } else if let Some(w) = main_window(app) {
        let _ = w.minimize();
    }
}

fn build_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let lang = app.state::<AppState>().settings().language;
    let l = i18n::tray_labels(&lang);
    let visible = main_window(app).and_then(|w| w.is_visible().ok()).unwrap_or(false);
    let toggle = MenuItem::with_id(app, "toggle", if visible { l.hide } else { l.show }, true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", l.settings, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", l.quit, true, None::<&str>)?;
    Menu::with_items(app, &[&toggle, &settings, &sep, &quit])
}

pub fn refresh_tray_menu(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        match build_menu(app) {
            Ok(menu) => {
                let _ = tray.set_menu(Some(menu));
            }
            Err(e) => log::error!("tray menu: {e}"),
        }
    }
}

pub fn set_tray_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("Namoz Widget")
        .menu(&build_menu(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => toggle_window(app),
            "settings" => {
                show_window(app);
                let _ = app.emit("open-settings", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                toggle_window(tray.app_handle());
            }
        });
    // macOS menu bar: a monochrome template image that adapts to light/dark bars.
    #[cfg(target_os = "macos")]
    let mut have_icon = match tauri::image::Image::from_bytes(include_bytes!("../icons/tray-macos.png")) {
        Ok(img) => {
            builder = builder.icon(img).icon_as_template(true);
            true
        }
        Err(e) => {
            log::warn!("template tray icon unavailable: {e}");
            false
        }
    };
    #[cfg(not(target_os = "macos"))]
    let mut have_icon = false;
    if !have_icon {
        if let Some(icon) = app.default_window_icon() {
            builder = builder.icon(icon.clone());
            have_icon = true;
        }
    }
    let _ = have_icon;
    builder.build(app)?;
    Ok(())
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != MAIN {
        return;
    }
    let app = window.app_handle().clone();
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            // Alt+F4 / system close follows the same close-to-tray rule.
            if app.state::<AppState>().settings().minimize_to_tray {
                api.prevent_close();
                hide_window(&app);
            } else {
                app.exit(0);
            }
        }
        WindowEvent::Moved(pos) => {
            let st = app.state::<AppState>();
            if !st.settings.lock().unwrap().remember_position || pos.x <= -30000 || pos.y <= -30000 {
                return; // -32000 is Windows' "minimized" placeholder position
            }
            {
                let mut s = st.settings.lock().unwrap();
                s.window_x = Some(pos.x);
                s.window_y = Some(pos.y);
            }
            // Debounce: save once dragging has stopped for 700 ms.
            let n = st.move_counter.fetch_add(1, Ordering::SeqCst) + 1;
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(700)).await;
                let st = app.state::<AppState>();
                if st.move_counter.load(Ordering::SeqCst) == n {
                    let s = st.settings();
                    st.save_settings(&s);
                }
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reachability() {
        let one = [(0, 0, 1920, 1040)];
        assert!(is_reachable(100, 100, 340, &one));
        assert!(is_reachable(1700, 0, 340, &one), "partly off the right edge is fine");
        assert!(!is_reachable(1900, 100, 340, &one), "only 20px visible");
        assert!(!is_reachable(100, 1030, 340, &one), "drag strip below the taskbar");
        assert!(!is_reachable(100, -200, 340, &one), "drag strip above the screen");
        assert!(!is_reachable(-5000, 100, 340, &one));
        let two = [(0, 0, 1920, 1040), (1920, 0, 2560, 1400)];
        assert!(is_reachable(3000, 900, 340, &two), "second monitor");
    }
}
