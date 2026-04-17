import { afterEach, describe, expect, test, vi } from "vitest";

import i18n from "../i18n";
import { detectPreferredLocale, normalizeLocale, persistLocale } from "../i18n/locale";

afterEach(() => {
  window.localStorage.clear();
  vi.restoreAllMocks();
});

describe("normalizeLocale", () => {
  test("maps all zh variants to simplified chinese", () => {
    expect(normalizeLocale("zh-CN")).toBe("zh-CN");
    expect(normalizeLocale("zh-TW")).toBe("zh-CN");
    expect(normalizeLocale("zh-HK")).toBe("zh-CN");
  });

  test("maps all non-zh locales to english", () => {
    expect(normalizeLocale("en-US")).toBe("en");
    expect(normalizeLocale("ja-JP")).toBe("en");
    expect(normalizeLocale(undefined)).toBe("en");
  });
});

describe("detectPreferredLocale", () => {
  test("prefers saved locale over system locale", () => {
    persistLocale("en");

    expect(detectPreferredLocale("zh-CN")).toBe("en");
  });

  test("falls back to normalized system locale when nothing is saved", () => {
    expect(detectPreferredLocale("zh-MO")).toBe("zh-CN");
    expect(detectPreferredLocale("fr-FR")).toBe("en");
  });
});

test("initializes i18n with a supported locale", () => {
  expect(["zh-CN", "en"]).toContain(i18n.language);
});
