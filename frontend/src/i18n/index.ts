import i18n from "i18next";
import { initReactI18next } from "react-i18next";

import { detectPreferredLocale } from "./locale";
import { resources } from "./resources";

void i18n.use(initReactI18next).init({
  resources,
  lng: detectPreferredLocale(typeof navigator === "undefined" ? "en" : navigator.language),
  fallbackLng: "en",
  supportedLngs: ["en", "zh-CN"],
  interpolation: {
    escapeValue: false,
  },
  initAsync: false,
});

export default i18n;
