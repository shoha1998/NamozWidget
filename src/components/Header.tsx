import { useI18n } from "../i18n";
import { pad2, zonedParts } from "../lib/time";
import type { Lang, Location, Snapshot } from "../types";
import { CloseIcon, GearIcon, MinusIcon, PinIcon } from "./Icons";
import { LanguageMenu } from "./LanguageMenu";
import { Logo } from "./Logo";

interface Props {
  snapshot: Snapshot | null;
  location: Location | null;
  now: number;
  onLanguage: (l: Lang) => void;
  onSettings: () => void;
  onMinimize: () => void;
  onClose: () => void;
}

export function Header({ snapshot, location, now, onLanguage, onSettings, onMinimize, onClose }: Props) {
  const { t } = useI18n();
  const tz = snapshot?.timezone ?? Intl.DateTimeFormat().resolvedOptions().timeZone;
  const p = zonedParts(now, tz);
  const gregorian = `${t(`weekday.${p.weekday}` as never)}, ${p.day} ${t(`month.${p.month}` as never)} ${p.year}`;
  const h = snapshot?.today.hijri;
  const hijri = h && h.day > 0 ? `${h.day} ${t(`hijri.${h.month}` as never)} ${h.year} ${t("hijriSuffix")}` : null;
  const loc = location;

  return (
    <header className="header">
      <div className="topbar">
        <div className="brand">
          <Logo size={20} />
          <span className="brand-name">NAMOZ WIDGET</span>
        </div>
        <div className="top-actions">
          <LanguageMenu onChange={onLanguage} />
          <button className="icon-btn no-drag" title={t("tip.settings")} aria-label={t("tip.settings")} onClick={onSettings}>
            <GearIcon />
          </button>
          <button className="icon-btn no-drag" title={t("tip.minimize")} aria-label={t("tip.minimize")} onClick={onMinimize}>
            <MinusIcon />
          </button>
          <button className="icon-btn close no-drag" title={t("tip.close")} aria-label={t("tip.close")} onClick={onClose}>
            <CloseIcon />
          </button>
        </div>
      </div>
      <div className="meta">
        <div className={`city ${loc?.source ?? ""}`} title={loc ? t(`loc.${loc.source}` as never) : ""}>
          <PinIcon width={13} height={13} />
          <span className="city-name">{loc ? loc.name : "—"}</span>
          {loc?.country && <span className="country">{loc.country}</span>}
        </div>
        <div className="dates">
          <span>{gregorian}</span>
          {hijri && <span className="hijri">{hijri}</span>}
        </div>
      </div>
      <span className="sr-only">{`${pad2(p.hour)}:${pad2(p.minute)}`}</span>
    </header>
  );
}
