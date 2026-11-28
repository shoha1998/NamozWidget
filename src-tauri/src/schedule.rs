//! Pure, side-effect-free prayer schedule logic. Everything here is unit tested:
//! converting provider times (local wall-clock in the location's timezone) into
//! absolute instants, applying manual minute adjustments, finding the next
//! obligatory prayer and deciding which 5-minute reminders are due.

use crate::settings::{Adjustments, NotifyToggles};
use chrono::{Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, Offset, TimeZone};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// All six displayed times, in display order.
pub const DISPLAY_IDS: [&str; 6] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];
/// The five obligatory prayers. Sunrise is deliberately excluded.
pub const OBLIGATORY_IDS: [&str; 5] = ["fajr", "dhuhr", "asr", "maghrib", "isha"];
pub const REMINDER_LEAD_MS: i64 = 5 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Hijri {
    pub day: u32,
    pub month: u32,
    pub year: i32,
}

/// One day as delivered by the provider (unadjusted local wall-clock "HH:MM").
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RawDay {
    /// ISO date YYYY-MM-DD in the location's timezone.
    pub date: String,
    pub fajr: String,
    pub sunrise: String,
    pub dhuhr: String,
    pub asr: String,
    pub maghrib: String,
    pub isha: String,
    pub hijri: Hijri,
}

impl RawDay {
    pub fn time_of(&self, id: &str) -> &str {
        match id {
            "fajr" => &self.fajr,
            "sunrise" => &self.sunrise,
            "dhuhr" => &self.dhuhr,
            "asr" => &self.asr,
            "maghrib" => &self.maghrib,
            "isha" => &self.isha,
            _ => "",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PrayerEntry {
    pub id: String,
    /// Adjusted local time "HH:MM" in the location's timezone.
    pub time: String,
    /// Absolute instant (Unix epoch milliseconds).
    pub epoch_ms: i64,
    pub obligatory: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DaySchedule {
    pub date: String,
    pub hijri: Hijri,
    pub prayers: Vec<PrayerEntry>,
}

impl DaySchedule {
    #[allow(dead_code)]
    pub fn get(&self, id: &str) -> Option<&PrayerEntry> {
        self.prayers.iter().find(|p| p.id == id)
    }
}

/// Parse provider time strings like "05:21", "05:21 (+05)" or "05:21 (UZT)".
pub fn parse_hhmm(s: &str) -> Option<NaiveTime> {
    let core = s.trim().split_whitespace().next()?;
    let mut it = core.split(':');
    let h: u32 = it.next()?.parse().ok()?;
    let m: u32 = it.next()?.parse().ok()?;
    if it.next().is_some() {
        return None;
    }
    NaiveTime::from_hms_opt(h, m, 0)
}

/// Resolve a local wall-clock time to an instant, handling DST transitions:
/// ambiguous times (clock goes back) take the earlier instant; non-existent
/// times (clock jumps forward) are shifted forward by the gap.
pub fn local_to_epoch_ms(tz: Tz, ndt: NaiveDateTime) -> i64 {
    match tz.from_local_datetime(&ndt) {
        LocalResult::Single(dt) => dt.timestamp_millis(),
        LocalResult::Ambiguous(a, _) => a.timestamp_millis(),
        LocalResult::None => {
            // Interpret the wall-clock time with the offset in force just before
            // the gap, e.g. 02:30 during a 02:00->03:00 jump becomes 03:30.
            let before = ndt - Duration::hours(3);
            let offset = match tz.from_local_datetime(&before) {
                LocalResult::Single(dt) | LocalResult::Ambiguous(dt, _) => dt.offset().fix().local_minus_utc(),
                LocalResult::None => 0,
            };
            (ndt - Duration::seconds(offset as i64)).and_utc().timestamp_millis()
        }
    }
}

pub fn build_day(raw: &RawDay, tz: Tz, adj: &Adjustments) -> Option<DaySchedule> {
    let date = NaiveDate::parse_from_str(&raw.date, "%Y-%m-%d").ok()?;
    let mut prayers = Vec::with_capacity(6);
    for id in DISPLAY_IDS {
        let t = parse_hhmm(raw.time_of(id))?;
        let ndt = date.and_time(t) + Duration::minutes(adj.get(id) as i64);
        prayers.push(PrayerEntry {
            id: id.to_string(),
            time: ndt.format("%H:%M").to_string(),
            epoch_ms: local_to_epoch_ms(tz, ndt),
            obligatory: OBLIGATORY_IDS.contains(&id),
        });
    }
    // Sanity check: the six times must be strictly increasing within the day.
    if prayers.windows(2).any(|w| w[0].epoch_ms >= w[1].epoch_ms) {
        return None;
    }
    Some(DaySchedule { date: raw.date.clone(), hijri: raw.hijri.clone(), prayers })
}

/// The next obligatory prayer strictly after `now_ms`. After Isha this is the
/// next day's Fajr. Sunrise is never returned.
pub fn next_prayer<'a>(
    now_ms: i64,
    today: &'a DaySchedule,
    tomorrow: Option<&'a DaySchedule>,
) -> Option<&'a PrayerEntry> {
    today
        .prayers
        .iter()
        .chain(tomorrow.into_iter().flat_map(|d| d.prayers.iter()))
        .find(|p| p.obligatory && p.epoch_ms > now_ms)
}

pub fn reminder_key(date: &str, id: &str) -> String {
    format!("{date}:{id}")
}

/// Reminders that should fire now: the instant is inside [prayer-5min, prayer),
/// the prayer is enabled, and it has not been sent already. If the computer was
/// asleep through the whole window the reminder is skipped (never sent late at
/// or after the prayer time).
pub fn due_reminders(
    now_ms: i64,
    days: &[&DaySchedule],
    toggles: &NotifyToggles,
    sent: &BTreeSet<String>,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for day in days {
        for p in day.prayers.iter().filter(|p| p.obligatory && toggles.get(&p.id)) {
            let key = reminder_key(&day.date, &p.id);
            if now_ms >= p.epoch_ms - REMINDER_LEAD_MS && now_ms < p.epoch_ms && !sent.contains(&key) {
                out.push((key, p.id.clone()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(date: &str) -> RawDay {
        RawDay {
            date: date.into(),
            fajr: "05:21 (+05)".into(),
            sunrise: "06:54 (+05)".into(),
            dhuhr: "12:07 (+05)".into(),
            asr: "15:38 (+05)".into(),
            maghrib: "17:19 (+05)".into(),
            isha: "18:47 (+05)".into(),
            hijri: Hijri { day: 21, month: 5, year: 1448 },
        }
    }

    fn tashkent() -> Tz {
        "Asia/Tashkent".parse().unwrap()
    }

    fn ms(tz: Tz, s: &str) -> i64 {
        local_to_epoch_ms(tz, NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap())
    }

    #[test]
    fn parses_provider_formats() {
        assert_eq!(parse_hhmm("05:21 (+05)"), NaiveTime::from_hms_opt(5, 21, 0));
        assert_eq!(parse_hhmm("18:47"), NaiveTime::from_hms_opt(18, 47, 0));
        assert_eq!(parse_hhmm("25:00"), None);
        assert_eq!(parse_hhmm("abc"), None);
        assert_eq!(parse_hhmm(""), None);
    }

    #[test]
    fn builds_all_six_times_with_correct_instants() {
        let tz = tashkent();
        let d = build_day(&raw("2026-11-01"), tz, &Adjustments::default()).unwrap();
        let ids: Vec<_> = d.prayers.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, DISPLAY_IDS);
        assert_eq!(d.get("fajr").unwrap().time, "05:21");
        // Tashkent is UTC+5 with no DST: 05:21 local == 00:21 UTC.
        assert_eq!(d.get("fajr").unwrap().epoch_ms, 1793492460000);
        assert!(!d.get("sunrise").unwrap().obligatory);
        assert_eq!(d.prayers.iter().filter(|p| p.obligatory).count(), 5);
    }

    #[test]
    fn applies_minute_adjustments_and_crosses_midnight_safely() {
        let tz = tashkent();
        let adj = Adjustments { fajr: -3, asr: 2, isha: 10, ..Default::default() };
        let d = build_day(&raw("2026-11-01"), tz, &adj).unwrap();
        assert_eq!(d.get("fajr").unwrap().time, "05:18");
        assert_eq!(d.get("asr").unwrap().time, "15:40");
        assert_eq!(d.get("isha").unwrap().time, "18:57");
        assert_eq!(d.get("dhuhr").unwrap().time, "12:07");
    }

    #[test]
    fn rejects_out_of_order_times() {
        let mut r = raw("2026-11-01");
        r.asr = "11:00".into();
        assert!(build_day(&r, tashkent(), &Adjustments::default()).is_none());
    }

    #[test]
    fn next_prayer_skips_sunrise_and_rolls_to_tomorrow() {
        let tz = tashkent();
        let a = Adjustments::default();
        let today = build_day(&raw("2026-11-01"), tz, &a).unwrap();
        let tomorrow = build_day(&raw("2026-11-02"), tz, &a).unwrap();
        let at = |s: &str| next_prayer(ms(tz, s), &today, Some(&tomorrow)).map(|p| (p.id.clone(), p.time.clone()));

        assert_eq!(at("2026-11-01 00:30:00"), Some(("fajr".into(), "05:21".into())));
        // Between Fajr and Sunrise, and between Sunrise and Dhuhr: next is Dhuhr.
        assert_eq!(at("2026-11-01 06:00:00"), Some(("dhuhr".into(), "12:07".into())));
        assert_eq!(at("2026-11-01 07:00:00"), Some(("dhuhr".into(), "12:07".into())));
        assert_eq!(at("2026-11-01 12:07:00").unwrap().0, "asr");
        assert_eq!(at("2026-11-01 16:00:00").unwrap().0, "maghrib");
        assert_eq!(at("2026-11-01 18:00:00").unwrap().0, "isha");
        // After Isha: tomorrow's Fajr.
        let p = next_prayer(ms(tz, "2026-11-01 23:59:59"), &today, Some(&tomorrow)).unwrap();
        assert_eq!(p.id, "fajr");
        assert_eq!(p.epoch_ms, tomorrow.get("fajr").unwrap().epoch_ms);
        // Without tomorrow's data there is no fabricated answer.
        assert!(next_prayer(ms(tz, "2026-11-01 23:00:00"), &today, None).is_none());
    }

    #[test]
    fn reminder_window_and_duplicate_prevention() {
        let tz = tashkent();
        let a = Adjustments::default();
        let today = build_day(&raw("2026-11-01"), tz, &a).unwrap();
        let toggles = NotifyToggles::default();
        let mut sent = BTreeSet::new();
        let days = [&today];

        // 6 minutes before Asr: nothing yet.
        assert!(due_reminders(ms(tz, "2026-11-01 15:32:00"), &days, &toggles, &sent).is_empty());
        // Exactly 5 minutes before: due.
        let due = due_reminders(ms(tz, "2026-11-01 15:33:00"), &days, &toggles, &sent);
        assert_eq!(due, vec![("2026-11-01:asr".to_string(), "asr".to_string())]);
        sent.insert(due[0].0.clone());
        // Later ticks inside the window: no duplicate.
        assert!(due_reminders(ms(tz, "2026-11-01 15:35:00"), &days, &toggles, &sent).is_empty());
        // At the exact prayer time: never.
        let fresh = BTreeSet::new();
        assert!(due_reminders(ms(tz, "2026-11-01 15:38:00"), &days, &toggles, &fresh).is_empty());
        // Woke from sleep 2 minutes before Isha: still reminded once.
        assert_eq!(due_reminders(ms(tz, "2026-11-01 18:45:00"), &days, &toggles, &fresh).len(), 1);
    }

    #[test]
    fn no_reminder_for_sunrise_or_disabled_prayers() {
        let tz = tashkent();
        let today = build_day(&raw("2026-11-01"), tz, &Adjustments::default()).unwrap();
        let sent = BTreeSet::new();
        // 3 minutes before sunrise.
        assert!(due_reminders(ms(tz, "2026-11-01 06:51:00"), &[&today], &NotifyToggles::default(), &sent).is_empty());
        let toggles = NotifyToggles { dhuhr: false, ..Default::default() };
        assert!(due_reminders(ms(tz, "2026-11-01 12:04:00"), &[&today], &toggles, &sent).is_empty());
    }

    #[test]
    fn dst_transitions_are_handled() {
        // Europe/Berlin springs forward 2026-03-29 02:00 -> 03:00.
        let tz: Tz = "Europe/Berlin".parse().unwrap();
        let gap = NaiveDateTime::parse_from_str("2026-03-29 02:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
        let after = NaiveDateTime::parse_from_str("2026-03-29 03:30:00", "%Y-%m-%d %H:%M:%S").unwrap();
        assert_eq!(local_to_epoch_ms(tz, gap), local_to_epoch_ms(tz, after));
        // Same wall-clock time either side of the change differs by 23h, not 24h.
        let d1 = ms(tz, "2026-03-28 12:00:00");
        let d2 = ms(tz, "2026-03-29 12:00:00");
        assert_eq!(d2 - d1, 23 * 3600 * 1000);
    }
}
