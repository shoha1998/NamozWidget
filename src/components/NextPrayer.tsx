import { useI18n } from "../i18n";
import { formatCountdown, formatHHMM, type NextInfo } from "../lib/prayerLogic";

export function NextPrayer({ info, format }: { info: NextInfo; format: "24h" | "12h" }) {
  const { t } = useI18n();
  const soon = info.remainingMs <= 5 * 60_000;
  return (
    <section className={`next-card ${soon ? "soon" : ""}`} aria-label={t("nextPrayer")}>
      <div className="next-head">
        <span className="label">{t("nextPrayer")}</span>
        {info.dayOffset === 1 && <span className="chip">{t("tomorrow")}</span>}
      </div>
      <div className="next-main">
        <span className="next-name">{t(`prayer.${info.entry.id}` as never)}</span>
        <span className="next-time" title={info.approximate ? t("approxTomorrow") : undefined}>
          {info.approximate && "≈ "}
          {formatHHMM(info.entry.time, format)}
        </span>
      </div>
      <div className="countdown-row">
        <span className="countdown">
          {formatCountdown(info.remainingMs)}
        </span>
        <span className="remaining">{soon ? t("fiveMinutes") : t("remaining")}</span>
      </div>
      <div className="progress" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(info.progress * 100)}>
        <div className="bar" style={{ width: `${(info.progress * 100).toFixed(2)}%` }} />
      </div>
    </section>
  );
}
