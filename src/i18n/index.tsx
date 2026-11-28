import { createContext, useContext, useMemo, type ReactNode } from "react";
import type { Lang } from "../types";
import { translations, type TKey } from "./translations";

export type TFn = (key: TKey, vars?: Record<string, string | number>) => string;

export function makeT(lang: Lang): TFn {
  const dict = translations[lang] ?? translations.uz;
  return (key, vars) => {
    let s = dict[key] ?? translations.en[key] ?? key;
    if (vars) for (const [k, v] of Object.entries(vars)) s = s.replace(`{${k}}`, String(v));
    return s;
  };
}

const I18nContext = createContext<{ lang: Lang; t: TFn }>({ lang: "uz", t: makeT("uz") });

export function I18nProvider({ lang, children }: { lang: Lang; children: ReactNode }) {
  const value = useMemo(() => ({ lang, t: makeT(lang) }), [lang]);
  return <I18nContext.Provider value={value}>{children}</I18nContext.Provider>;
}

export const useI18n = () => useContext(I18nContext);
export const LANGS: Lang[] = ["uz", "ru", "en"];
