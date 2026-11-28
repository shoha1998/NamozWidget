import { useEffect, useRef, useState } from "react";
import { LANGS, useI18n } from "../i18n";
import { translations } from "../i18n/translations";
import type { Lang } from "../types";

export function LanguageMenu({ onChange }: { onChange: (l: Lang) => void }) {
  const { lang, t } = useI18n();
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", close);
    return () => window.removeEventListener("mousedown", close);
  }, [open]);

  return (
    <div className="lang-menu no-drag" ref={ref}>
      <button className="lang-btn" title={t("tip.language")} aria-haspopup="listbox" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {lang.toUpperCase()}
      </button>
      {open && (
        <ul className="lang-list" role="listbox">
          {LANGS.map((l) => (
            <li key={l}>
              <button
                role="option"
                aria-selected={l === lang}
                className={l === lang ? "active" : ""}
                onClick={() => {
                  setOpen(false);
                  onChange(l);
                }}
              >
                <span className="code">{l.toUpperCase()}</span>
                {translations[l].langName}
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
