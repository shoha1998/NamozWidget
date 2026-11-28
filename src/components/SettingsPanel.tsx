import { useEffect, useState } from "react";
import { I18nProvider, LANGS, useI18n } from "../i18n";
import { translations } from "../i18n/translations";
import { api, errorCode } from "../services/api";
import type { AppInfo, Lang, ObligatoryId, PrayerId, Settings, Snapshot } from "../types";
import { CitySearch } from "./CitySearch";
import { Field, Section, Segmented, Stepper, Toggle } from "./Controls";
import { BellIcon, CloseIcon, CrosshairIcon, PinIcon } from "./Icons";

// AlAdhan calculation methods (ids are the provider's).
export const METHODS: { id: number; name: string }[] = [
  { id: 3, name: "Muslim World League" },
  { id: 14, name: "Spiritual Administration of Muslims of Russia" },
  { id: 13, name: "Diyanet İşleri Başkanlığı, Turkey" },
  { id: 1, name: "University of Islamic Sciences, Karachi" },
  { id: 2, name: "ISNA (North America)" },
  { id: 4, name: "Umm Al-Qura University, Makkah" },
  { id: 5, name: "Egyptian General Authority of Survey" },
  { id: 7, name: "Institute of Geophysics, Tehran" },
  { id: 8, name: "Gulf Region" },
  { id: 9, name: "Kuwait" },
  { id: 10, name: "Qatar" },
  { id: 11, name: "Majlis Ugama Islam Singapura" },
  { id: 12, name: "Union Organization Islamic de France" },
  { id: 15, name: "Moonsighting Committee Worldwide" },
  { id: 16, name: "Dubai" },
  { id: 17, name: "JAKIM, Malaysia" },
  { id: 18, name: "Tunisia" },
  { id: 19, name: "Algeria" },
  { id: 20, name: "KEMENAG, Indonesia" },
  { id: 21, name: "Morocco" },
  { id: 22, name: "Comunidade Islâmica de Lisboa" },
  { id: 23, name: "Ministry of Awqaf, Jordan" },
];

const ADJ_IDS: PrayerId[] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];
const NOTIFY_IDS: ObligatoryId[] = ["fajr", "dhuhr", "asr", "maghrib", "isha"];

interface Props {
  settings: Settings;
  snapshot: Snapshot | null;
  onClose: () => void;
  onSaved: (s: Settings) => void;
}

export function SettingsPanel(props: Props) {
  const [draft, setDraft] = useState<Settings>(props.settings);
  // The panel previews the language being chosen immediately.
  return (
    <I18nProvider lang={draft.language}>
      <Panel {...props} draft={draft} setDraft={setDraft} />
    </I18nProvider>
  );
}

function Panel({ settings, snapshot, onClose, onSaved, draft, setDraft }: Props & { draft: Settings; setDraft: (f: (s: Settings) => Settings) => void }) {
  const { t } = useI18n();
  const [info, setInfo] = useState<AppInfo | null>(null);
  const [busy, setBusy] = useState<"save" | "detect" | null>(null);
  const [toast, setToast] = useState<string | null>(null);

  useEffect(() => {
    api.appInfo().then(setInfo).catch(() => undefined);
  }, []);

  // Location may be updated by the backend (e.g. detection) while open.
  useEffect(() => {
    setDraft((d) => ({ ...d, location: settings.location, autoLocation: settings.autoLocation }));
  }, [settings.location, settings.autoLocation, setDraft]);

  useEffect(() => {
    if (!toast) return;
    const id = window.setTimeout(() => setToast(null), 2600);
    return () => window.clearTimeout(id);
  }, [toast]);

  const set = <K extends keyof Settings>(k: K, v: Settings[K]) => setDraft((d) => ({ ...d, [k]: v }));

  const save = async () => {
    setBusy("save");
    try {
      const saved = await api.saveSettings(draft);
      onSaved(saved);
      onClose();
    } catch (e) {
      setToast(t(`err.${errorCode(e)}` as never));
    } finally {
      setBusy(null);
    }
  };

  const detect = async () => {
    setBusy("detect");
    try {
      await api.detectLocation();
    } catch (e) {
      setToast(t(`err.${errorCode(e)}` as never));
    } finally {
      setBusy(null);
    }
  };

  const testNotif = async () => {
    try {
      await api.testNotification();
      setToast(t("testNotifSent"));
    } catch {
      setToast(t("testNotifFailed"));
    }
  };

  const loc = draft.location;
  const isMac = info?.platform === "macos";
  return (
    <div className="settings" role="dialog" aria-label={t("settings")}>
      <div className="settings-head">
        <h2>{t("settings")}</h2>
        <button className="icon-btn no-drag" title={t("close")} aria-label={t("close")} onClick={onClose}>
          <CloseIcon />
        </button>
      </div>

      <div className="settings-body">
        <Section title={t("sec.general")}>
          <Field label={t("language")}>
            <Segmented<Lang> value={draft.language} onChange={(v) => set("language", v)} options={LANGS.map((l) => ({ value: l, label: translations[l].langName }))} />
          </Field>

          <Field label={t("city")}>
            <div className={`current-city ${loc?.source ?? ""}`}>
              <PinIcon width={14} height={14} />
              <div>
                <div className="cc-name">{loc ? loc.name : "—"}</div>
                <div className="hint">{loc ? `${loc.country} · ${t(`loc.${loc.source}` as never)}` : ""}</div>
              </div>
            </div>
            <CitySearch onPick={(l) => setDraft((d) => ({ ...d, location: { ...l, source: "manual" }, autoLocation: false }))} />
          </Field>

          <Toggle checked={draft.autoLocation} onChange={(v) => set("autoLocation", v)} label={t("autoLocation")} hint={t("autoLocationHint")} />
          <button className="btn ghost small" disabled={busy === "detect"} onClick={detect}>
            <CrosshairIcon width={14} height={14} /> {busy === "detect" ? t("detecting") : t("detectNow")}
          </button>

          <Field label={t("theme")}>
            <Segmented value={draft.theme} onChange={(v) => set("theme", v)} options={[{ value: "emerald", label: t("theme.emerald") }, { value: "midnight", label: t("theme.midnight") }]} />
          </Field>
          <Field label={t("widgetSize")}>
            <Segmented
              value={draft.widgetSize}
              onChange={(v) => set("widgetSize", v)}
              options={[{ value: "small", label: t("size.small") }, { value: "medium", label: t("size.medium") }, { value: "large", label: t("size.large") }]}
            />
          </Field>
          <Field label={`${t("transparency")} · ${Math.round(draft.opacity * 100)}%`}>
            <input type="range" min={50} max={100} step={1} value={Math.round(draft.opacity * 100)} onChange={(e) => set("opacity", Number(e.target.value) / 100)} />
          </Field>
        </Section>

        <Section title={t("sec.prayer")}>
          <Field label={t("calcMethod")}>
            <select value={draft.method} onChange={(e) => set("method", Number(e.target.value))}>
              {METHODS.map((m) => (
                <option key={m.id} value={m.id}>
                  {m.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label={t("asrMethod")}>
            <Segmented<0 | 1> value={draft.school} onChange={(v) => set("school", v)} options={[{ value: 1, label: t("hanafi") }, { value: 0, label: t("shafii") }]} />
          </Field>
          <Field label={t("timeFormat")}>
            <Segmented value={draft.timeFormat} onChange={(v) => set("timeFormat", v)} options={[{ value: "24h", label: "24h" }, { value: "12h", label: "12h" }]} />
          </Field>
          <Field label={t("adjustments")} hint={t("adjustmentsHint")}>
            <div className="adjust-grid">
              {ADJ_IDS.map((id) => (
                <div key={id} className="adjust-row">
                  <span>{t(`prayer.${id}` as never)}</span>
                  <Stepper value={draft.adjustments[id]} onChange={(v) => set("adjustments", { ...draft.adjustments, [id]: v })} />
                </div>
              ))}
            </div>
          </Field>
          <p className="note">{t("accuracyNote")}</p>
        </Section>

        <Section title={t("sec.notifications")}>
          <Toggle checked={draft.notificationsEnabled} onChange={(v) => set("notificationsEnabled", v)} label={t("notifEnable")} hint={t("notifEnableHint")} />
          <Field label={t("notifPerPrayer")}>
            <div className="chips">
              {NOTIFY_IDS.map((id) => (
                <button
                  key={id}
                  disabled={!draft.notificationsEnabled}
                  className={`chip-toggle ${draft.notify[id] ? "on" : ""}`}
                  aria-pressed={draft.notify[id]}
                  onClick={() => set("notify", { ...draft.notify, [id]: !draft.notify[id] })}
                >
                  {t(`prayer.${id}` as never)}
                </button>
              ))}
            </div>
          </Field>
          <button className="btn ghost small" onClick={testNotif}>
            <BellIcon width={14} height={14} /> {t("testNotif")}
          </button>
          {isMac && <p className="note">{t("notifHint.mac")}</p>}
        </Section>

        <Section title={isMac ? t("sec.windows.mac") : t("sec.windows")}>
          <Toggle
            checked={draft.autostart}
            onChange={(v) => set("autostart", v)}
            label={isMac ? t("autostart.mac") : t("autostart")}
            hint={isMac && info?.autostartBlocked ? t("autostartMove.mac") : undefined}
          />
          <Toggle checked={draft.alwaysOnTop} onChange={(v) => set("alwaysOnTop", v)} label={t("alwaysOnTop")} />
          <Toggle checked={draft.rememberPosition} onChange={(v) => set("rememberPosition", v)} label={t("rememberPosition")} />
          <Toggle
            checked={draft.minimizeToTray}
            onChange={(v) => set("minimizeToTray", v)}
            label={isMac ? t("minimizeToTray.mac") : t("minimizeToTray")}
            hint={isMac ? t("minimizeToTrayHint.mac") : t("minimizeToTrayHint")}
          />
        </Section>

        <Section title={t("sec.about")}>
          <dl className="about">
            <dt>{t("version")}</dt>
            <dd>{info?.version ?? "—"}</dd>
            {snapshot && (
              <>
                <dt>{t("dataSource")}</dt>
                <dd>
                  AlAdhan · {t(`source.${snapshot.source}` as never)}
                </dd>
                <dt>{t("lastUpdated")}</dt>
                <dd>{new Date(snapshot.fetchedAt).toLocaleString()}</dd>
              </>
            )}
            <dt>{t("logFolder")}</dt>
            <dd className="path">{info?.logDir ?? "—"}</dd>
          </dl>
          <button className="btn danger small" onClick={() => api.quitApp()}>
            {t("quit")}
          </button>
        </Section>
      </div>

      <div className="settings-foot">
        <button className="btn ghost" onClick={onClose}>
          {t("close")}
        </button>
        <button className="btn primary" disabled={busy === "save"} onClick={save}>
          {t("save")}
        </button>
      </div>
      {toast && <div className="toast">{toast}</div>}
    </div>
  );
}
