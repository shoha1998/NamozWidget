//! Shared application state managed by Tauri.

use crate::notifier::NotificationLog;
use crate::prayer::{PrayerService, Snapshot};
use crate::settings::{Location, Settings, SettingsStore};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Mutex;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub loading: bool,
    /// The last network attempt failed (showing cached data, if any).
    pub offline: bool,
    /// Machine-readable code of the last error, translated by the UI.
    pub last_error: Option<String>,
    /// The location currently in use (known even if no schedule could be built).
    pub location: Option<Location>,
}

#[derive(Debug, Default)]
pub struct Retry {
    pub next_at: i64,
    pub failures: u32,
}

impl Retry {
    pub fn schedule(&mut self, now: i64) {
        const DELAYS_S: [i64; 5] = [60, 120, 300, 600, 900];
        let d = DELAYS_S[(self.failures as usize).min(DELAYS_S.len() - 1)];
        self.failures += 1;
        self.next_at = now + d * 1000;
    }
    pub fn reset(&mut self) {
        self.failures = 0;
        self.next_at = 0;
    }
}

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub store: SettingsStore,
    pub snapshot: Mutex<Option<Snapshot>>,
    pub status: Mutex<Status>,
    pub prayer: PrayerService,
    pub client: reqwest::Client,
    pub notifications: Mutex<NotificationLog>,
    pub refresh_lock: tokio::sync::Mutex<()>,
    pub retry: Mutex<Retry>,
    pub detected_this_session: AtomicBool,
    pub move_counter: AtomicU64,
    pub tray_tooltip: Mutex<String>,
    pub last_daily_maintenance: Mutex<String>,
}

impl AppState {
    pub fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
    pub fn snapshot(&self) -> Option<Snapshot> {
        self.snapshot.lock().unwrap().clone()
    }
    pub fn save_settings(&self, s: &Settings) {
        if let Err(e) = self.store.save(s) {
            log::error!("failed to save settings: {e}");
        }
    }
}
