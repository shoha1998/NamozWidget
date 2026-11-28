//! Prayer time provider (AlAdhan API) with a persistent per-month cache.
//!
//! A whole month is fetched in one request and stored on disk, so the widget
//! works offline for the rest of the month and the API is contacted at most a
//! couple of times per month per location/method. Every response is validated
//! before it is cached or used; nothing is ever invented when data is missing.

use crate::error::{AppError, AppResult};
use crate::schedule::{build_day, parse_hhmm, DaySchedule, Hijri, RawDay};
use crate::settings::{write_atomic, Location, Settings};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;

const API_BASE: &str = "https://api.aladhan.com/v1/calendar";
const CACHE_VERSION: u32 = 1;
/// Minimum time between network attempts for the same month after a failure.
const RETRY_AFTER_FAILURE_MS: i64 = 3 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedMonth {
    pub version: u32,
    pub key: String,
    pub timezone: String,
    pub fetched_at: i64,
    pub days: Vec<RawDay>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub location: Location,
    pub timezone: String,
    pub method: u8,
    pub school: u8,
    pub today: DaySchedule,
    pub yesterday: Option<DaySchedule>,
    pub tomorrow: Option<DaySchedule>,
    /// "online" if fetched from the API during this build, otherwise "cache".
    pub source: String,
    pub fetched_at: i64,
    pub built_at: i64,
}

pub struct PrayerService {
    cache_dir: PathBuf,
    client: reqwest::Client,
    last_failure: Mutex<HashMap<String, i64>>,
}

pub fn cache_key(loc: &Location, method: u8, school: u8, year: i32, month: u32) -> String {
    format!("{:.4}_{:.4}_m{}_s{}_{}-{:02}", loc.latitude, loc.longitude, method, school, year, month)
}

// ---- AlAdhan response shapes (only the fields we use) ----
#[derive(Deserialize)]
struct ApiResponse {
    code: i64,
    data: serde_json::Value,
}
#[derive(Deserialize)]
struct ApiDay {
    timings: HashMap<String, String>,
    date: ApiDate,
    meta: ApiMeta,
}
#[derive(Deserialize)]
struct ApiDate {
    gregorian: ApiGregorian,
    hijri: ApiHijri,
}
#[derive(Deserialize)]
struct ApiGregorian {
    date: String, // DD-MM-YYYY
}
#[derive(Deserialize)]
struct ApiHijri {
    day: String,
    month: ApiHijriMonth,
    year: String,
}
#[derive(Deserialize)]
struct ApiHijriMonth {
    number: u32,
}
#[derive(Deserialize)]
struct ApiMeta {
    timezone: String,
}

/// Validate and convert a raw AlAdhan calendar response body.
pub fn parse_calendar(body: &str, key: &str, year: i32, month: u32) -> AppResult<CachedMonth> {
    let resp: ApiResponse =
        serde_json::from_str(body).map_err(|e| AppError::InvalidResponse(format!("not JSON: {e}")))?;
    if resp.code != 200 {
        return Err(AppError::Api(format!("API returned code {}: {}", resp.code, resp.data)));
    }
    let days: Vec<ApiDay> = serde_json::from_value(resp.data)
        .map_err(|e| AppError::InvalidResponse(format!("unexpected data shape: {e}")))?;
    if !(28..=31).contains(&days.len()) {
        return Err(AppError::InvalidResponse(format!("expected a month of days, got {}", days.len())));
    }
    let tz_name = days[0].meta.timezone.clone();
    tz_name
        .parse::<Tz>()
        .map_err(|_| AppError::InvalidResponse(format!("unknown timezone {tz_name}")))?;

    let mut out = Vec::with_capacity(days.len());
    for d in &days {
        let date = NaiveDate::parse_from_str(&d.date.gregorian.date, "%d-%m-%Y")
            .map_err(|_| AppError::InvalidResponse(format!("bad date {}", d.date.gregorian.date)))?;
        if date.year() != year || date.month() != month {
            return Err(AppError::InvalidResponse(format!("date {date} outside requested month")));
        }
        let get = |name: &str| -> AppResult<String> {
            let v = d
                .timings
                .get(name)
                .ok_or_else(|| AppError::InvalidResponse(format!("missing {name}")))?;
            let t = parse_hhmm(v).ok_or_else(|| AppError::InvalidResponse(format!("bad {name} time {v}")))?;
            Ok(t.format("%H:%M").to_string())
        };
        let hijri = Hijri {
            day: d.date.hijri.day.parse().unwrap_or(0),
            month: d.date.hijri.month.number,
            year: d.date.hijri.year.parse().unwrap_or(0),
        };
        out.push(RawDay {
            date: date.format("%Y-%m-%d").to_string(),
            fajr: get("Fajr")?,
            sunrise: get("Sunrise")?,
            dhuhr: get("Dhuhr")?,
            asr: get("Asr")?,
            maghrib: get("Maghrib")?,
            isha: get("Isha")?,
            hijri,
        });
    }
    Ok(CachedMonth {
        version: CACHE_VERSION,
        key: key.to_string(),
        timezone: tz_name,
        fetched_at: Utc::now().timestamp_millis(),
        days: out,
    })
}

impl PrayerService {
    pub fn new(cache_dir: PathBuf, client: reqwest::Client) -> Self {
        PrayerService { cache_dir, client, last_failure: Mutex::new(HashMap::new()) }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.cache_dir.join(format!("prayer_{key}.json"))
    }

    fn load_cached(&self, key: &str) -> Option<CachedMonth> {
        let text = fs::read_to_string(self.path(key)).ok()?;
        let m: CachedMonth = serde_json::from_str(&text).ok()?;
        (m.version == CACHE_VERSION && m.key == key && !m.days.is_empty()).then_some(m)
    }

    async fn fetch(&self, loc: &Location, method: u8, school: u8, year: i32, month: u32) -> AppResult<CachedMonth> {
        let key = cache_key(loc, method, school, year, month);
        let url = format!("{API_BASE}/{year}/{month}");
        log::info!("fetching prayer times {key}");
        let resp = self
            .client
            .get(&url)
            .query(&[
                ("latitude", format!("{:.6}", loc.latitude)),
                ("longitude", format!("{:.6}", loc.longitude)),
                ("method", method.to_string()),
                ("school", school.to_string()),
            ])
            .send()
            .await?;
        let status = resp.status();
        let body = resp.text().await?;
        if !status.is_success() {
            return Err(AppError::Api(format!("HTTP {status}")));
        }
        let m = parse_calendar(&body, &key, year, month)?;
        if let Err(e) = write_atomic(&self.path(&key), &serde_json::to_vec(&m)?) {
            log::error!("failed to write prayer cache: {e}");
        }
        Ok(m)
    }

    /// Cached month if present; otherwise fetch it (rate-limited after failures
    /// unless `force`). Returns the month and whether it came from the network.
    pub async fn month(
        &self,
        loc: &Location,
        method: u8,
        school: u8,
        year: i32,
        month: u32,
        force: bool,
    ) -> AppResult<(CachedMonth, bool)> {
        let key = cache_key(loc, method, school, year, month);
        if let Some(m) = self.load_cached(&key) {
            return Ok((m, false));
        }
        let now = Utc::now().timestamp_millis();
        if !force {
            if let Some(t) = self.last_failure.lock().unwrap().get(&key) {
                if now - t < RETRY_AFTER_FAILURE_MS {
                    return Err(AppError::Network("waiting before retrying".into()));
                }
            }
        }
        match self.fetch(loc, method, school, year, month).await {
            Ok(m) => {
                self.last_failure.lock().unwrap().remove(&key);
                Ok((m, true))
            }
            Err(e) => {
                log::warn!("prayer fetch failed for {key}: {e}");
                self.last_failure.lock().unwrap().insert(key, now);
                Err(e)
            }
        }
    }

    /// Build the snapshot shown by the widget and used by the notifier.
    pub async fn snapshot(&self, s: &Settings, loc: &Location, now: DateTime<Utc>, force: bool) -> AppResult<Snapshot> {
        // The location's timezone decides which calendar day "today" is. Use the
        // geolocation hint first, then the provider's authoritative timezone.
        let mut tz: Tz = loc.timezone.as_deref().and_then(|t| t.parse().ok()).unwrap_or(chrono_tz::UTC);
        let mut today = now.with_timezone(&tz).date_naive();
        let (mut month, mut online) = self.month(loc, s.method, s.school, today.year(), today.month(), force).await?;
        if let Ok(real) = month.timezone.parse::<Tz>() {
            if real != tz {
                tz = real;
                let corrected = now.with_timezone(&tz).date_naive();
                if (corrected.year(), corrected.month()) != (today.year(), today.month()) {
                    let (m, o) = self.month(loc, s.method, s.school, corrected.year(), corrected.month(), force).await?;
                    month = m;
                    online |= o;
                }
                today = corrected;
            }
        }

        let tz_name = month.timezone.clone();
        let fetched_at = month.fetched_at;
        let mut months: HashMap<(i32, u32), CachedMonth> = HashMap::new();
        months.insert((today.year(), today.month()), month);

        fn get_day(m: &CachedMonth, iso: &str) -> Option<RawDay> {
            m.days.iter().find(|d| d.date == iso).cloned()
        }

        let today_iso = today.format("%Y-%m-%d").to_string();
        let raw_today = get_day(&months[&(today.year(), today.month())], &today_iso)
            .ok_or_else(|| AppError::InvalidResponse(format!("no data for {today_iso}")))?;
        let today_sched = build_day(&raw_today, tz, &s.adjustments)
            .ok_or_else(|| AppError::InvalidResponse(format!("invalid times for {today_iso}")))?;

        let neighbour = |date: NaiveDate| ((date.year(), date.month()), date.format("%Y-%m-%d").to_string());
        let (y_ym, y_iso) = neighbour(today - Duration::days(1));
        let (t_ym, t_iso) = neighbour(today + Duration::days(1));
        for ym in [y_ym, t_ym] {
            if !months.contains_key(&ym) {
                // Adjacent month: best effort, the widget still works without it.
                match self.month(loc, s.method, s.school, ym.0, ym.1, false).await {
                    Ok((m, o)) => {
                        online |= o;
                        months.insert(ym, m);
                    }
                    Err(e) => log::warn!("adjacent month {ym:?} unavailable: {e}"),
                }
            }
        }
        let sched = |ym: (i32, u32), iso: &str| {
            months
                .get(&ym)
                .and_then(|m| get_day(m, iso))
                .and_then(|r| build_day(&r, tz, &s.adjustments))
        };
        let yesterday = sched(y_ym, &y_iso);
        let tomorrow = sched(t_ym, &t_iso);

        Ok(Snapshot {
            location: loc.clone(),
            timezone: tz_name,
            method: s.method,
            school: s.school,
            today: today_sched,
            yesterday,
            tomorrow,
            source: if online { "online".into() } else { "cache".into() },
            fetched_at,
            built_at: now.timestamp_millis(),
        })
    }

    /// Download next month ahead of time near the end of the month so the
    /// month change also works offline.
    pub async fn prefetch_next_month(&self, s: &Settings, loc: &Location, tz: Tz, now: DateTime<Utc>) {
        let today = now.with_timezone(&tz).date_naive();
        let next = today + Duration::days(4);
        if next.month() != today.month() {
            let _ = self.month(loc, s.method, s.school, next.year(), next.month(), false).await;
        }
    }

    /// Remove cache files not touched for 120 days.
    pub fn prune(&self) {
        let Ok(rd) = fs::read_dir(&self.cache_dir) else { return };
        let cutoff = std::time::SystemTime::now() - std::time::Duration::from_secs(120 * 86400);
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with("prayer_") {
                if let Ok(mt) = e.metadata().and_then(|m| m.modified()) {
                    if mt < cutoff {
                        let _ = fs::remove_file(e.path());
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_body(days: usize, code: i64) -> String {
        let mut arr = Vec::new();
        for d in 1..=days {
            arr.push(serde_json::json!({
                "timings": {"Fajr":"05:21 (+05)","Sunrise":"06:54 (+05)","Dhuhr":"12:07 (+05)","Asr":"15:38 (+05)","Sunset":"17:19 (+05)","Maghrib":"17:19 (+05)","Isha":"18:47 (+05)"},
                "date": {"gregorian":{"date": format!("{:02}-11-2026", d)}, "hijri":{"day":"21","month":{"number":5},"year":"1448"}},
                "meta": {"timezone":"Asia/Tashkent"}
            }));
        }
        serde_json::json!({"code": code, "status": "OK", "data": arr}).to_string()
    }

    #[test]
    fn parses_valid_calendar() {
        let m = parse_calendar(&sample_body(30, 200), "k", 2026, 11).unwrap();
        assert_eq!(m.days.len(), 30);
        assert_eq!(m.timezone, "Asia/Tashkent");
        assert_eq!(m.days[0].date, "2026-11-01");
        assert_eq!(m.days[0].fajr, "05:21");
        assert_eq!(m.days[0].hijri, Hijri { day: 21, month: 5, year: 1448 });
    }

    #[test]
    fn rejects_invalid_responses() {
        assert!(parse_calendar("<html>", "k", 2026, 11).is_err());
        assert!(parse_calendar(&sample_body(30, 400), "k", 2026, 11).is_err());
        assert!(parse_calendar(&sample_body(5, 200), "k", 2026, 11).is_err());
        assert!(parse_calendar(&sample_body(30, 200), "k", 2026, 12).is_err(), "wrong month");
        let broken = sample_body(30, 200).replacen("05:21 (+05)", "xx", 1);
        assert!(parse_calendar(&broken, "k", 2026, 11).is_err());
        let tz = sample_body(30, 200).replace("Asia/Tashkent", "Mars/Olympus");
        assert!(parse_calendar(&tz, "k", 2026, 11).is_err());
    }

    #[test]
    fn cache_key_is_stable() {
        let k = cache_key(&Location::tashkent_fallback(), 3, 1, 2026, 3);
        assert_eq!(k, "41.2995_69.2401_m3_s1_2026-03");
    }
}
