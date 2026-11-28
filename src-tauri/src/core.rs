//! Orchestration: resolving the location, (re)building the prayer snapshot,
//! and the background scheduler that handles date changes, retries, reminders
//! and tray updates independently of the webview.

use crate::error::{AppError, AppResult};
use crate::i18n;
use crate::location;
use crate::notifier;
use crate::prayer::Snapshot;
use crate::schedule::next_prayer;
use crate::settings::Location;
use crate::state::{AppState, Status};
use crate::window;
use chrono::{Duration as ChronoDuration, Utc};
use chrono_tz::Tz;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const TICK: Duration = Duration::from_secs(15);

fn set_status(app: &AppHandle, f: impl FnOnce(&mut Status)) {
    let st = app.state::<AppState>();
    let status = {
        let mut s = st.status.lock().unwrap();
        f(&mut s);
        s.clone()
    };
    let _ = app.emit("status-changed", status);
}

/// Detected location close to the saved one? Then keep the saved one, so IP
/// jitter does not invalidate the cache.
fn same_place(a: &Location, b: &Location) -> bool {
    (a.latitude - b.latitude).abs() < 0.05 && (a.longitude - b.longitude).abs() < 0.05
}

async fn resolve_location(app: &AppHandle, force_detect: bool) -> Location {
    let st = app.state::<AppState>();
    let s = st.settings();
    let saved = s.location.clone();
    if !s.auto_location {
        return saved.unwrap_or_else(Location::tashkent_fallback);
    }
    let needs_detect = force_detect || saved.is_none() || saved.as_ref().map(|l| l.source != "auto").unwrap_or(true);
    if !needs_detect {
        return saved.unwrap();
    }
    match location::detect(&st.client).await {
        Ok(detected) => {
            st.detected_this_session.store(true, Ordering::SeqCst);
            let chosen = match &saved {
                Some(old) if old.source == "auto" && same_place(old, &detected) => old.clone(),
                _ => detected,
            };
            let updated = {
                let mut g = st.settings.lock().unwrap();
                // The user may have switched to manual while we were detecting.
                if !g.auto_location {
                    return g.location.clone().unwrap_or_else(Location::tashkent_fallback);
                }
                g.location = Some(chosen.clone());
                g.clone()
            };
            st.save_settings(&updated);
            let _ = app.emit("settings-changed", updated);
            chosen
        }
        Err(e) => {
            log::warn!("automatic location failed: {e}");
            match saved {
                // Keep a previously detected location rather than jumping to Tashkent.
                Some(l) if l.source == "auto" => l,
                _ => Location::tashkent_fallback(),
            }
        }
    }
}

/// Rebuild the snapshot. `force_detect` re-runs IP geolocation, `force_fetch`
/// bypasses the failure rate-limit for API calls (used by the Refresh button).
pub async fn refresh(app: &AppHandle, force_detect: bool, force_fetch: bool) -> AppResult<Snapshot> {
    let st = app.state::<AppState>();
    let _guard = st.refresh_lock.lock().await;
    set_status(app, |s| s.loading = true);

    let loc = resolve_location(app, force_detect).await;
    let l2 = loc.clone();
    set_status(app, |s| s.location = Some(l2));
    let settings = st.settings();
    let result = st.prayer.snapshot(&settings, &loc, Utc::now(), force_fetch).await;
    let now = Utc::now().timestamp_millis();
    match result {
        Ok(snap) => {
            *st.snapshot.lock().unwrap() = Some(snap.clone());
            let offline_fallback = loc.source == "fallback" && settings.auto_location;
            {
                let mut r = st.retry.lock().unwrap();
                if offline_fallback || snap.tomorrow.is_none() {
                    r.schedule(now);
                } else {
                    r.reset();
                }
            }
            set_status(app, |s| {
                s.loading = false;
                s.offline = offline_fallback;
                s.last_error = None;
            });
            let _ = app.emit("snapshot-updated", snap.clone());
            update_tray(app);
            log::info!(
                "Prayer schedule ready: {} {} ({}), source={}",
                snap.location.name,
                snap.today.date,
                snap.timezone,
                snap.source
            );
            Ok(snap)
        }
        Err(e) => {
            log::error!("could not build prayer schedule: {e}");
            st.retry.lock().unwrap().schedule(now);
            let code = e.code().to_string();
            set_status(app, |s| {
                s.loading = false;
                s.offline = matches!(e, AppError::Network(_));
                s.last_error = Some(code);
            });
            Err(e)
        }
    }
}

pub fn update_tray(app: &AppHandle) {
    let st = app.state::<AppState>();
    let s = st.settings();
    let text = match st.snapshot() {
        Some(snap) => {
            let now = Utc::now().timestamp_millis();
            match next_prayer(now, &snap.today, snap.tomorrow.as_ref()) {
                Some(p) => format!(
                    "Namoz Widget — {}\n{}: {} {}",
                    snap.location.name,
                    i18n::tray_labels(&s.language).next,
                    i18n::prayer_name(&s.language, &p.id),
                    p.time
                ),
                None => format!("Namoz Widget — {}", snap.location.name),
            }
        }
        None => "Namoz Widget".to_string(),
    };
    let mut cur = st.tray_tooltip.lock().unwrap();
    if *cur != text {
        window::set_tray_tooltip(app, &text);
        *cur = text;
    }
}

async fn tick(app: &AppHandle) {
    let st = app.state::<AppState>();
    let now = Utc::now();
    let now_ms = now.timestamp_millis();
    let settings = st.settings();

    let snap = st.snapshot();
    let retry_due = {
        let r = st.retry.lock().unwrap();
        r.next_at != 0 && now_ms >= r.next_at
    };

    let Some(snap) = snap else {
        if retry_due {
            let _ = refresh(app, false, false).await;
        }
        return;
    };

    let tz: Tz = snap.timezone.parse().unwrap_or(chrono_tz::UTC);
    let local_today = now.with_timezone(&tz).date_naive().format("%Y-%m-%d").to_string();

    // Midnight / date change (also covers waking from sleep on a later day and
    // timezone or DST changes, since everything is computed from UTC instants).
    if local_today != snap.today.date {
        log::info!("date changed {} -> {local_today}, rebuilding schedule", snap.today.date);
        let _ = refresh(app, false, false).await;
    } else if retry_due {
        let detect = settings.auto_location && snap.location.source == "fallback";
        let _ = refresh(app, detect, false).await;
    }

    // Reminders, from the freshest snapshot.
    if let Some(snap) = st.snapshot() {
        let mut days = vec![&snap.today];
        if let Some(t) = &snap.tomorrow {
            days.push(t);
        }
        let mut log = st.notifications.lock().unwrap();
        notifier::process(app, &mut log, &settings, &days, now_ms);
    }

    update_tray(app);
    window::ensure_on_screen(app);

    // Once per day: prefetch next month near month end, prune old files.
    let do_daily = {
        let mut last = st.last_daily_maintenance.lock().unwrap();
        if *last != local_today {
            *last = local_today.clone();
            true
        } else {
            false
        }
    };
    if do_daily {
        if let Some(loc) = settings.location.clone() {
            st.prayer.prefetch_next_month(&settings, &loc, tz, now).await;
        }
        st.prayer.prune();
        let oldest = (now.with_timezone(&tz).date_naive() - ChronoDuration::days(3)).format("%Y-%m-%d").to_string();
        let mut log = st.notifications.lock().unwrap();
        log.prune(&oldest);
        let _ = log.save();
    }
}

pub fn start(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        // Fast first paint from the saved location / cache, then refine the
        // automatic location once per launch.
        let had_location = app.state::<AppState>().settings().location.is_some();
        let _ = refresh(&app, false, false).await;
        let s = app.state::<AppState>().settings();
        if s.auto_location && had_location {
            let _ = refresh(&app, true, false).await;
        }
        loop {
            tick(&app).await;
            tokio::time::sleep(TICK).await;
        }
    });
}
