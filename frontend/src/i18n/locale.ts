export type AppLocale = "zh-CN" | "en";

const LOCALE_STORAGE_KEY = "startools.locale";

export function normalizeLocale(input?: string | null): AppLocale {
  return input?.toLowerCase().startsWith("zh") ? "zh-CN" : "en";
}

export function detectPreferredLocale(systemLocale?: string | null): AppLocale {
  const savedLocale =
    typeof window === "undefined" ? null : window.localStorage.getItem(LOCALE_STORAGE_KEY);

  return normalizeLocale(savedLocale ?? systemLocale ?? "en");
}

export function persistLocale(locale: AppLocale) {
  if (typeof window !== "undefined") {
    window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
  }
}
