import { useI18n } from "../i18n";
import type { Snapshot, Status } from "../types";
import { RefreshIcon, WarnIcon } from "./Icons";

export function StatusBar({ snapshot, status, onRetry }: { snapshot: Snapshot | null; status: Status; onRetry: () => void }) {
  const { t } = useI18n();
  let banner: string | null = null;
  const loc = snapshot?.location ?? status.location;
  if (loc?.source === "fallback") banner = t("fallbackBanner");
  else if (status.offline || status.lastError) banner = t("offlineBanner");

  if (banner) {
    return (
      <div className="status warn">
        <WarnIcon width={13} height={13} />
        <span>{banner}</span>
        <button className="link no-drag" onClick={onRetry} disabled={status.loading}>
          {t("retry")}
        </button>
      </div>
    );
  }
  return (
    <div className="status">
      <span>
        AlAdhan · {snapshot ? t(`source.${snapshot.source}` as never) : ""}
      </span>
      <button className={`icon-btn tiny no-drag ${status.loading ? "spin" : ""}`} title={t("refresh")} aria-label={t("refresh")} onClick={onRetry} disabled={status.loading}>
        <RefreshIcon width={12} height={12} />
      </button>
    </div>
  );
}
