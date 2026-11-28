import { useI18n } from "../i18n";
import { formatHHMM, type NextInfo } from "../lib/prayerLogic";
import { SunIcon } from "./Icons";

export function PrayerList({ info, now, format }: { info: NextInfo; now: number; format: "24h" | "12h" }) {
  const { t } = useI18n();
  const day = info.displayDay;
  return (
    <section className="list" aria-label={t("prayerTimes")}>
      <div className="list-head">
        <span>{t("prayerTimes")}</span>
        <span className="day">{info.dayOffset === 1 ? t("tomorrow") : t("today")}</span>
      </div>
      <ul>
        {day.prayers.map((p) => {
          const isNext = p.obligatory && (p.epochMs === info.entry.epochMs || (info.approximate && p.id === info.entry.id));
          const passed = !isNext && p.epochMs <= now;
          const cls = ["row", p.obligatory ? "" : "sunrise", isNext ? "next" : "", passed ? "passed" : ""].join(" ");
          return (
            <li key={p.id} className={cls} title={p.obligatory ? undefined : t("notAPrayer")}>
              <span className="dot">{p.obligatory ? <i /> : <SunIcon width={14} height={14} />}</span>
              <span className="name">{t(`prayer.${p.id}` as never)}</span>
              <span className="time">{formatHHMM(p.time, format)}</span>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
