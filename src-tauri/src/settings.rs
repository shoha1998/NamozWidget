//! Persistent user settings, stored as JSON in the per-user config directory.
//! Writes are atomic (write temp file, then rename) so a crash or power loss
//! never leaves a half-written settings file.

use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Location {
    pub name: String,
    pub country: String,
    pub latitude: f64,
    pub longitude: f64,
    #[serde(default)]
    pub timezone: Option<String>,
    /// "auto" (IP geolocation), "manual" (user picked) or "fallback" (Tashkent default).
    pub source: String,
}

impl Location {
    pub fn tashkent_fallback() -> Self {
        Location {
            name: "Tashkent".into(),
            country: "Uzbekistan".into(),
            latitude: 41.2995,
            longitude: 69.2401,
            timezone: Some("Asia/Tashkent".into()),
            source: "fallback".into(),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.latitude.is_finite()
            && self.longitude.is_finite()
            && (-90.0..=90.0).contains(&self.latitude)
            && (-180.0..=180.0).contains(&self.longitude)
            && !(self.latitude == 0.0 && self.longitude == 0.0)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Adjustments {
    pub fajr: i32,
    pub sunrise: i32,
    pub dhuhr: i32,
    pub asr: i32,
    pub maghrib: i32,
    pub isha: i32,
}

impl Adjustments {
    pub fn get(&self, id: &str) -> i32 {
        match id {
            "fajr" => self.fajr,
            "sunrise" => self.sunrise,
            "dhuhr" => self.dhuhr,
            "asr" => self.asr,
            "maghrib" => self.maghrib,
            "isha" => self.isha,
            _ => 0,
        }
    }
    fn clamp(&mut self) {
        for v in [
            &mut self.fajr,
            &mut self.sunrise,
            &mut self.dhuhr,
            &mut self.asr,
            &mut self.maghrib,
            &mut self.isha,
        ] {
            *v = (*v).clamp(-60, 60);
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct NotifyToggles {
    pub fajr: bool,
    pub dhuhr: bool,
    pub asr: bool,
    pub maghrib: bool,
    pub isha: bool,
}

impl Default for NotifyToggles {
    fn default() -> Self {
        NotifyToggles { fajr: true, dhuhr: true, asr: true, maghrib: true, isha: true }
    }
}

impl NotifyToggles {
    pub fn get(&self, id: &str) -> bool {
        match id {
            "fajr" => self.fajr,
            "dhuhr" => self.dhuhr,
            "asr" => self.asr,
            "maghrib" => self.maghrib,
            "isha" => self.isha,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: String,
    pub auto_location: bool,
    pub location: Option<Location>,
    pub theme: String,
    pub widget_size: String,
    pub opacity: f64,
    /// AlAdhan calculation method id.
    pub method: u8,
    /// AlAdhan school: 1 = Hanafi, 0 = Shafi'i.
    pub school: u8,
    pub adjustments: Adjustments,
    pub time_format: String,
    pub notifications_enabled: bool,
    pub notify: NotifyToggles,
    pub autostart: bool,
    pub always_on_top: bool,
    pub remember_position: bool,
    pub minimize_to_tray: bool,
    pub window_x: Option<i32>,
    pub window_y: Option<i32>,
    pub first_run_done: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "uz".into(),
            auto_location: true,
            location: None,
            theme: "emerald".into(),
            widget_size: "medium".into(),
            opacity: 0.94,
            method: 3,
            school: 1,
            adjustments: Adjustments::default(),
            time_format: "24h".into(),
            notifications_enabled: true,
            notify: NotifyToggles::default(),
            autostart: true,
            always_on_top: false,
            remember_position: true,
            minimize_to_tray: true,
            window_x: None,
            window_y: None,
            first_run_done: false,
        }
    }
}

pub const VALID_METHODS: &[u8] = &[1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23];

impl Settings {
    /// Repair any out-of-range values (e.g. from a hand-edited file).
    pub fn sanitize(&mut self) {
        if !["uz", "ru", "en"].contains(&self.language.as_str()) {
            self.language = "uz".into();
        }
        if !["emerald", "midnight"].contains(&self.theme.as_str()) {
            self.theme = "emerald".into();
        }
        if !["small", "medium", "large"].contains(&self.widget_size.as_str()) {
            self.widget_size = "medium".into();
        }
        if !self.opacity.is_finite() {
            self.opacity = 0.94;
        }
        self.opacity = self.opacity.clamp(0.5, 1.0);
        if !VALID_METHODS.contains(&self.method) {
            self.method = 3;
        }
        if self.school > 1 {
            self.school = 1;
        }
        if !["24h", "12h"].contains(&self.time_format.as_str()) {
            self.time_format = "24h".into();
        }
        self.adjustments.clamp();
        if let Some(loc) = &self.location {
            if !loc.is_valid() {
                self.location = None;
            }
        }
    }

    /// The parameters that change the computed prayer schedule.
    pub fn calc_key_changed(&self, other: &Settings) -> bool {
        self.method != other.method
            || self.school != other.school
            || self.location != other.location
            || self.adjustments != other.adjustments
    }
}

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(config_dir: &Path) -> Self {
        SettingsStore { path: config_dir.join("settings.json") }
    }

    pub fn load(&self) -> Settings {
        match fs::read_to_string(&self.path) {
            Ok(text) => match serde_json::from_str::<Settings>(&text) {
                Ok(mut s) => {
                    s.sanitize();
                    s
                }
                Err(e) => {
                    log::error!("settings file is corrupt, using defaults: {e}");
                    let _ = fs::rename(&self.path, self.path.with_extension("json.bak"));
                    Settings::default()
                }
            },
            Err(_) => Settings::default(),
        }
    }

    pub fn save(&self, s: &Settings) -> AppResult<()> {
        write_atomic(&self.path, &serde_json::to_vec_pretty(s)?)
    }
}

pub fn write_atomic(path: &Path, data: &[u8]) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_requirements() {
        let s = Settings::default();
        assert_eq!(s.language, "uz");
        assert!(s.auto_location);
        assert!(s.autostart);
        assert!(s.notifications_enabled);
        assert_eq!(s.school, 1, "Hanafi must be the default Asr method");
        assert_eq!(s.theme, "emerald");
    }

    #[test]
    fn sanitize_repairs_bad_values() {
        let mut s = Settings { language: "de".into(), opacity: 5.0, method: 99, school: 7, ..Default::default() };
        s.adjustments.fajr = 500;
        s.location = Some(Location { latitude: 200.0, ..Location::tashkent_fallback() });
        s.sanitize();
        assert_eq!(s.language, "uz");
        assert_eq!(s.opacity, 1.0);
        assert_eq!(s.method, 3);
        assert_eq!(s.school, 1);
        assert_eq!(s.adjustments.fajr, 60);
        assert!(s.location.is_none());
    }

    #[test]
    fn roundtrip_and_partial_file() {
        let dir = std::env::temp_dir().join(format!("nw-settings-{}", std::process::id()));
        let store = SettingsStore::new(&dir);
        let mut s = Settings::default();
        s.language = "ru".into();
        store.save(&s).unwrap();
        assert_eq!(store.load(), s);
        // Older/partial files fill in defaults for missing fields.
        fs::write(dir.join("settings.json"), r#"{"language":"en"}"#).unwrap();
        let loaded = store.load();
        assert_eq!(loaded.language, "en");
        assert!(loaded.autostart);
        let _ = fs::remove_dir_all(dir);
    }
}
