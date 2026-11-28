// Pure logic for the live widget state (next prayer, countdown, progress).
// The Rust backend supplies absolute instants; this only compares them to "now".
import type { DaySchedule, PrayerEntry, Snapshot } from "../types";

const DAY_MS = 86_400_000;

export interface NextInfo {
  entry: PrayerEntry;
  /** 0 = today, 1 = tomorrow */
  dayOffset: 0 | 1;
  /** true only if tomorrow's data is missing and we estimate from today. */
  approximate: boolean;
  remainingMs: number;
  /** 0..1 elapsed between the previous and the next obligatory prayer. */
  progress: number;
  /** Day whose schedule should be listed (tomorrow after Isha). */
  displayDay: DaySchedule;
}

const obligatory = (d: DaySchedule | null | undefined) => (d ? d.prayers.filter((p) => p.obligatory) : []);

export function computeNext(nowMs: number, snap: Snapshot): NextInfo {
  const today = obligatory(snap.today);
  let entry = today.find((p) => p.epochMs > nowMs);
  let dayOffset: 0 | 1 = 0;
  let approximate = false;

  if (!entry) {
    dayOffset = 1;
    const tFajr = obligatory(snap.tomorrow)[0];
    if (tFajr) {
      entry = tFajr;
    } else {
      // Tomorrow's data unavailable (e.g. offline at month end): estimate from
      // today's Fajr and clearly flag it as approximate.
      const f = today[0];
      entry = { ...f, epochMs: f.epochMs + DAY_MS };
      approximate = true;
    }
  }

  const passed = today.filter((p) => p.epochMs <= nowMs);
  let prevMs: number;
  if (passed.length) prevMs = passed[passed.length - 1].epochMs;
  else {
    const yIsha = obligatory(snap.yesterday).slice(-1)[0];
    prevMs = yIsha ? yIsha.epochMs : today[today.length - 1].epochMs - DAY_MS;
  }

  const remainingMs = Math.max(0, entry.epochMs - nowMs);
  const span = entry.epochMs - prevMs;
  const progress = span > 0 ? Math.min(1, Math.max(0, (nowMs - prevMs) / span)) : 0;
  const displayDay = dayOffset === 1 && snap.tomorrow ? snap.tomorrow : snap.today;
  return { entry, dayOffset, approximate, remainingMs, progress, displayDay };
}

export function formatCountdown(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  return [h, m, s].map((n) => String(n).padStart(2, "0")).join(":");
}

/** "HH:MM" -> "HH:MM" or "h:MM AM/PM". */
export function formatHHMM(hhmm: string, format: "24h" | "12h"): string {
  if (format === "24h") return hhmm;
  const [h, m] = hhmm.split(":").map(Number);
  const suffix = h < 12 ? "AM" : "PM";
  const h12 = h % 12 === 0 ? 12 : h % 12;
  return `${h12}:${String(m).padStart(2, "0")} ${suffix}`;
}
