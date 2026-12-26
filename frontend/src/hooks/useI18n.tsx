import React, { createContext, useContext, useEffect, useState } from "react";
import {
  DICTIONARIES,
  SUPPORTED_LOCALES,
  type LocaleKey,
  type Translations,
} from "../localization/translations";

interface I18nContextValue {
  locale: LocaleKey;
  setLocale: (loc: LocaleKey) => void;
  t: Translations;
  isRtl: boolean;
}

const I18nContext = createContext<I18nContextValue | undefined>(undefined);

function isSupportedLocale(val: string | null): val is LocaleKey {
  return Boolean(val && val in DICTIONARIES);
}

export function I18nProvider({ children }: { children: React.ReactNode }) {
  const [locale, setLocale] = useState<LocaleKey>(() => {
    const saved = localStorage.getItem("accounting_locale");
    return isSupportedLocale(saved) ? saved : "en";
  });

  const meta = SUPPORTED_LOCALES.find((l) => l.code === locale) ?? SUPPORTED_LOCALES[0];
  const isRtl = meta.rtl;
  const t = DICTIONARIES[locale];

  useEffect(() => {
    localStorage.setItem("accounting_locale", locale);
    document.documentElement.dir = isRtl ? "rtl" : "ltr";
    document.documentElement.lang = locale;
  }, [locale, isRtl]);

  return (
    <I18nContext.Provider value={{ locale, setLocale, t, isRtl }}>
      {children}
    </I18nContext.Provider>
  );
}

export function useI18n() {
  const ctx = useContext(I18nContext);
  if (!ctx) throw new Error("useI18n must be used within I18nProvider");
  return ctx;
}
