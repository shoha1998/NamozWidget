//! Native 5-minute reminders. Runs in the Rust process, so reminders fire
//! whether the widget is visible, hidden or only in the system tray. Sent
//! reminders are persisted, so restarts and sleep/wake never cause duplicates.

use crate::error::AppResult;
use crate::i18n;
use crate::schedule::{due_reminders, DaySchedule};
use crate::settings::{write_atomic, Settings};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri_plugin_notification::NotificationExt;

#[derive(Debug, Default, Serialize, Deserialize)]
struct LogFile {
    sent: BTreeSet<String>,
}

pub struct NotificationLog {
    path: PathBuf,
    pub sent: BTreeSet<String>,
}

impl NotificationLog {
    pub fn load(path: PathBuf) -> Self {
        let sent = fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str::<LogFile>(&t).ok())
            .map(|f| f.sent)
            .unwrap_or_default();
        NotificationLog { path, sent }
    }

    pub fn save(&self) -> AppResult<()> {
        write_atomic(&self.path, &serde_json::to_vec(&LogFile { sent: self.sent.clone() })?)
    }

    /// Drop entries older than `oldest_date` (YYYY-MM-DD); keys are "date:id".
    pub fn prune(&mut self, oldest_date: &str) {
        self.sent.retain(|k| k.as_str() >= oldest_date);
    }
}

pub fn show(app: &AppHandle, title: &str, body: &str) -> AppResult<()> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| crate::error::AppError::Other(format!("notification failed: {e}")))
}

/// Send any reminders that are due right now. Returns the number sent.
pub fn process(app: &AppHandle, log: &mut NotificationLog, settings: &Settings, days: &[&DaySchedule], now_ms: i64) -> usize {
    if !settings.notifications_enabled {
        return 0;
    }
    let due = due_reminders(now_ms, days, &settings.notify, &log.sent);
    let mut count = 0;
    for (key, id) in due {
        // Record first: a failing notification backend must not cause a
        // retry storm of duplicates every tick.
        log.sent.insert(key.clone());
        if let Err(e) = log.save() {
            log::error!("failed to persist notification log: {e}");
        }
        let body = i18n::notification_body(&settings.language, &id);
        match show(app, i18n::notification_title(&settings.language), &body) {
            Ok(()) => {
                log::info!("reminder sent: {key}");
                count += 1;
            }
            Err(e) => log::error!("reminder {key} failed: {e}"),
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_persists_and_prunes() {
        let dir = std::env::temp_dir().join(format!("nw-notif-{}", std::process::id()));
        let path = dir.join("notifications.json");
        let mut l = NotificationLog::load(path.clone());
        l.sent.insert("2026-11-01:asr".into());
        l.sent.insert("2026-11-05:fajr".into());
        l.save().unwrap();
        let mut l2 = NotificationLog::load(path);
        assert!(l2.sent.contains("2026-11-01:asr"), "survives restart");
        l2.prune("2026-11-03");
        assert_eq!(l2.sent.len(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
