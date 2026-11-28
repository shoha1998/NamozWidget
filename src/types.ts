// Mirrors the Rust types serialized over IPC (camelCase).

export type Lang = "uz" | "ru" | "en";
export type PrayerId = "fajr" | "sunrise" | "dhuhr" | "asr" | "maghrib" | "isha";
export type ObligatoryId = Exclude<PrayerId, "sunrise">;

export interface Location {
  name: string;
  country: string;
  latitude: number;
  longitude: number;
  timezone?: string | null;
  source: "auto" | "manual" | "fallback";
}

export type Adjustments = Record<PrayerId, number>;
export type NotifyToggles = Record<ObligatoryId, boolean>;

export interface Settings {
  language: Lang;
  autoLocation: boolean;
  location: Location | null;
  theme: "emerald" | "midnight";
  widgetSize: "small" | "medium" | "large";
  opacity: number;
  method: number;
  school: 0 | 1;
  adjustments: Adjustments;
  timeFormat: "24h" | "12h";
  notificationsEnabled: boolean;
  notify: NotifyToggles;
  autostart: boolean;
  alwaysOnTop: boolean;
  rememberPosition: boolean;
  minimizeToTray: boolean;
  windowX: number | null;
  windowY: number | null;
  firstRunDone: boolean;
}

export interface Hijri {
  day: number;
  month: number;
  year: number;
}

export interface PrayerEntry {
  id: PrayerId;
  time: string; // "HH:MM" local to the location
  epochMs: number;
  obligatory: boolean;
}

export interface DaySchedule {
  date: string; // YYYY-MM-DD
  hijri: Hijri;
  prayers: PrayerEntry[];
}

export interface Snapshot {
  location: Location;
  timezone: string;
  method: number;
  school: number;
  today: DaySchedule;
  yesterday: DaySchedule | null;
  tomorrow: DaySchedule | null;
  source: "online" | "cache";
  fetchedAt: number;
  builtAt: number;
}

export interface Status {
  loading: boolean;
  offline: boolean;
  lastError: string | null;
  location?: Location | null;
}

export interface AppInfo {
  version: string;
  logDir: string;
  dataDir: string;
  autostartRegistered: boolean;
  platform: string; // "windows" | "macos" | "linux"
  autostartBlocked: string | null;
}

export interface AppErrorPayload {
  code: string;
  message: string;
}
