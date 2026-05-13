import type { AppLocale } from "../i18n/locale";

function intlLocale(locale: AppLocale | string) {
  return locale === "zh-CN" ? "zh-CN" : "en-US";
}

export function formatUnixTimestamp(
  timestamp: number | null | undefined,
  locale: AppLocale,
  fallback = "",
): string {
  if (timestamp === null || timestamp === undefined || !Number.isFinite(timestamp)) {
    return fallback;
  }

  const date = new Date(timestamp * 1000);
  if (Number.isNaN(date.getTime())) {
    return fallback;
  }

  return new Intl.DateTimeFormat(intlLocale(locale), {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(date);
}

export function formatUnixTimestampWithSeconds(
  timestamp: number | null | undefined,
  locale: AppLocale,
  fallback = "",
): string {
  if (timestamp === null || timestamp === undefined || !Number.isFinite(timestamp)) {
    return fallback;
  }

  const date = new Date(timestamp * 1000);
  if (Number.isNaN(date.getTime())) {
    return fallback;
  }

  return new Intl.DateTimeFormat(intlLocale(locale), {
    dateStyle: "medium",
    timeStyle: "medium",
  }).format(date);
}

export function formatBytes(bytes: number, locale: AppLocale) {
  if (bytes < 1024) {
    return `${bytes} B`;
  }

  const units = ["KB", "MB", "GB", "TB"];
  const formatter = new Intl.NumberFormat(intlLocale(locale), {
    minimumFractionDigits: 0,
    maximumFractionDigits: 1,
  });
  let value = bytes;
  let unitIndex = -1;

  while (value >= 1024 && unitIndex < units.length - 1) {
    value /= 1024;
    unitIndex += 1;
  }

  return `${formatter.format(value)} ${units[unitIndex]}`;
}

export function formatDate(
  value: string | null | undefined,
  locale: AppLocale | string,
  fallback = "-",
): string {
  if (!value) {
    return fallback;
  }

  const date = new Date(value);
  if (Number.isNaN(date.getTime())) {
    return value;
  }

  return new Intl.DateTimeFormat(intlLocale(locale), {
    dateStyle: "medium",
  }).format(date);
}

export function formatDateOnly(value: string | null | undefined, fallback: string): string {
  if (!value) {
    return fallback;
  }

  return value.slice(0, 10);
}
