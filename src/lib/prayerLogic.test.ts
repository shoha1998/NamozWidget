import { describe, expect, it } from "vitest";
import { computeNext, formatCountdown, formatHHMM } from "./prayerLogic";
import { zonedParts } from "./time";
import type { DaySchedule, PrayerId, Snapshot } from "../types";
import { translations } from "../i18n/translations";

// Tashkent is UTC+5 all year.
const at = (date: string, hhmm: string) => Date.parse(`${date}T${hhmm}:00+05:00`);
const IDS: PrayerId[] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];

function day(date: string, times = ["05:21", "06:54", "12:07", "15:38", "17:19", "18:47"]): DaySchedule {
  return {
    date,
    hijri: { day: 21, month: 5, year: 1448 },
    prayers: IDS.map((id, i) => ({ id, time: times[i], epochMs: at(date, times[i]), obligatory: id !== "sunrise" })),
  };
}

function snap(partial: Partial<Snapshot> = {}): Snapshot {
  return {
    location: { name: "Tashkent", country: "Uzbekistan", latitude: 41.3, longitude: 69.24, timezone: "Asia/Tashkent", source: "auto" },
    timezone: "Asia/Tashkent",
    method: 3,
    school: 1,
    yesterday: day("2026-10-31"),
    today: day("2026-11-01"),
    tomorrow: day("2026-11-02", ["05:22", "06:55", "12:07", "15:37", "17:18", "18:46"]),
    source: "online",
    fetchedAt: 0,
    builtAt: 0,
    ...partial,
  };
}

describe("computeNext", () => {
  it("before Fajr: next is today's Fajr, progress measured from yesterday's Isha", () => {
    const n = computeNext(at("2026-11-01", "00:00"), snap());
    expect(n.entry.id).toBe("fajr");
    expect(n.dayOffset).toBe(0);
    expect(n.remainingMs).toBe((5 * 60 + 21) * 60_000);
    const span = at("2026-11-01", "05:21") - at("2026-10-31", "18:47");
    expect(n.progress).toBeCloseTo((at("2026-11-01", "00:00") - at("2026-10-31", "18:47")) / span, 6);
  });

  it("sunrise is never the next prayer", () => {
    expect(computeNext(at("2026-11-01", "06:00"), snap()).entry.id).toBe("dhuhr");
    expect(computeNext(at("2026-11-01", "07:00"), snap()).entry.id).toBe("dhuhr");
  });

  it("identifies each prayer in turn, switching exactly at the prayer time", () => {
    const s = snap();
    expect(computeNext(at("2026-11-01", "12:06"), s).entry.id).toBe("dhuhr");
    expect(computeNext(at("2026-11-01", "12:07"), s).entry.id).toBe("asr");
    expect(computeNext(at("2026-11-01", "16:00"), s).entry.id).toBe("maghrib");
    expect(computeNext(at("2026-11-01", "18:00"), s).entry.id).toBe("isha");
  });

  it("after Isha: tomorrow's Fajr, and the list shows tomorrow", () => {
    const n = computeNext(at("2026-11-01", "23:59"), snap());
    expect(n.entry.id).toBe("fajr");
    expect(n.entry.time).toBe("05:22");
    expect(n.dayOffset).toBe(1);
    expect(n.approximate).toBe(false);
    expect(n.displayDay.date).toBe("2026-11-02");
    expect(n.remainingMs).toBe((5 * 60 + 23) * 60_000);
  });

  it("flags an estimate when tomorrow's data is missing", () => {
    const n = computeNext(at("2026-11-01", "20:00"), snap({ tomorrow: null }));
    expect(n.approximate).toBe(true);
    expect(n.entry.epochMs).toBe(at("2026-11-02", "05:21"));
  });

  it("countdown decreases by one second per second", () => {
    const s = snap();
    const a = computeNext(at("2026-11-01", "15:00"), s).remainingMs;
    const b = computeNext(at("2026-11-01", "15:00") + 1000, s).remainingMs;
    expect(a - b).toBe(1000);
    expect(formatCountdown(a)).toBe("00:38:00");
  });
});

describe("formatting", () => {
  it("formats countdowns", () => {
    expect(formatCountdown(0)).toBe("00:00:00");
    expect(formatCountdown(3_723_000)).toBe("01:02:03");
    expect(formatCountdown(-5)).toBe("00:00:00");
  });
  it("formats 12h/24h", () => {
    expect(formatHHMM("05:21", "24h")).toBe("05:21");
    expect(formatHHMM("05:21", "12h")).toBe("5:21 AM");
    expect(formatHHMM("12:07", "12h")).toBe("12:07 PM");
    expect(formatHHMM("00:30", "12h")).toBe("12:30 AM");
    expect(formatHHMM("18:47", "12h")).toBe("6:47 PM");
  });
  it("computes wall-clock parts in the location timezone (midnight boundary)", () => {
    const p = zonedParts(Date.parse("2026-11-01T19:00:30Z"), "Asia/Tashkent");
    expect(p).toMatchObject({ year: 2026, month: 11, day: 2, hour: 0, minute: 0, second: 30, weekday: 1 });
  });
});

describe("translations", () => {
  it("every language defines every key, non-empty", () => {
    const keys = Object.keys(translations.en);
    for (const lang of ["uz", "ru", "en"] as const) {
      const dict = translations[lang] as Record<string, string>;
      expect(Object.keys(dict).sort()).toEqual([...keys].sort());
      for (const k of keys) expect(dict[k], `${lang}.${k}`).toBeTruthy();
    }
  });
  it("contains the required wording", () => {
    expect(translations.uz.nextPrayer).toBe("Keyingi namoz");
    expect(translations.ru.calcMethod).toBe("Метод расчёта");
    expect(translations.en.fiveMinutes).toBe("5 minutes until prayer");
    expect(translations.uz["prayer.isha"]).toBe("Xufton");
  });
});
