import { useEffect, useMemo, useState, type MouseEvent } from "react";
import { Clock } from "./components/Clock";
import { Header } from "./components/Header";
import { NextPrayer } from "./components/NextPrayer";
import { PrayerList } from "./components/PrayerList";
import { SettingsPanel } from "./components/SettingsPanel";
import { StatusBar } from "./components/StatusBar";
import { useAppData } from "./hooks/useAppData";
import { useNow } from "./hooks/useNow";
import { I18nProvider, makeT } from "./i18n";
import { computeNext } from "./lib/prayerLogic";
import { api, events } from "./services/api";
import type { Lang } from "./types";

const INTERACTIVE = "button, input, select, textarea, a, label, .no-drag, .settings";

export default function App() {
  const { settings, setSettings, snapshot, status, refresh } = useAppData();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const now = useNow();

  useEffect(() => {
    const p = events.onOpenSettings(() => setSettingsOpen(true));
    return () => {
      p.then((f) => f());
    };
  }, []);

  const lang: Lang = settings?.language ?? "uz";
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  const info = useMemo(() => (snapshot ? computeNext(now, snapshot) : null), [now, snapshot]);

  const changeLanguage = async (l: Lang) => {
    if (!settings) return;
    setSettings({ ...settings, language: l }); // immediate
    try {
      setSettings(await api.saveSettings({ ...settings, language: l }));
    } catch (e) {
      console.error(e);
    }
  };

  // The whole widget is a drag handle, except interactive controls.
  const onMouseDown = (e: MouseEvent) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest(INTERACTIVE)) return;
    api.startDragging().catch(() => undefined);
  };

  const timeFormat = settings?.timeFormat ?? "24h";
  const t = makeT(lang);

  return (
    <I18nProvider lang={lang}>
      <div
        className="widget"
        data-theme={settings?.theme ?? "emerald"}
        data-size={settings?.widgetSize ?? "medium"}
        style={{ ["--alpha" as string]: settings?.opacity ?? 0.94 }}
        onMouseDown={onMouseDown}
        title=""
      >
        <div className="scale">
          <Header
            snapshot={snapshot}
            location={snapshot?.location ?? status.location ?? null}
            now={now}
            onLanguage={changeLanguage}
            onSettings={() => setSettingsOpen(true)}
            onMinimize={() => api.minimizeWidget()}
            onClose={() => api.closeWidget()}
          />
          <Clock now={now} timeZone={snapshot?.timezone ?? Intl.DateTimeFormat().resolvedOptions().timeZone} format={timeFormat} />

          {snapshot && info ? (
            <>
              <NextPrayer info={info} format={timeFormat} />
              <PrayerList info={info} now={now} format={timeFormat} />
            </>
          ) : (
            <div className="empty">
              {status.loading || !status.lastError ? (
                <>
                  <div className="spinner" />
                  <p>{t("loading")}</p>
                </>
              ) : (
                <>
                  <p>{t(`err.${status.lastError}` as never)}</p>
                  <button className="btn primary small" onClick={refresh}>
                    {t("retry")}
                  </button>
                </>
              )}
            </div>
          )}

          <StatusBar snapshot={snapshot} status={status} onRetry={refresh} />

          {settingsOpen && settings && (
            <SettingsPanel settings={settings} snapshot={snapshot} onClose={() => setSettingsOpen(false)} onSaved={setSettings} />
          )}
        </div>
      </div>
    </I18nProvider>
  );
}
