import { describe, expect, test } from "vitest";

import i18n from "../i18n";
import resourcesSource from "../i18n/resources.ts?raw";

describe("i18n resources", () => {
  test("keeps resource definitions static and type-safe", () => {
    expect(resourcesSource).not.toContain(" as Record<");
    expect(resourcesSource).not.toMatch(/resources\[[^\]]+\]\.translation/);
  });

  test("keeps English progress and app status resources in English", () => {
    expect(i18n.t("progress.failures", { lng: "en" })).toBe("Failures");
    expect(i18n.t("app.retryFailedJobsStatus", { lng: "en", count: 2 })).toBe(
      "Requeued 2 failed jobs.",
    );
    expect(i18n.t("app.retrySelectedJobsStatus", { lng: "en", count: 3 })).toBe(
      "Requeued 3 selected jobs.",
    );
    expect(i18n.t("app.signedOut", { lng: "en" })).toBe("Signed out");
    expect(i18n.t("settings.purgeConfirmWord", { lng: "en" })).toBe("CONFIRM");
  });

  test("uses readable Chinese background job labels", () => {
    expect(i18n.t("tasks.title", { lng: "zh-CN" })).toBe("后台作业");
    expect(i18n.t("tasks.openCenter", { lng: "zh-CN" })).toBe("打开后台作业");
    expect(i18n.t("tasks.statuses.running", { lng: "zh-CN" })).toBe("运行中");
    expect(i18n.t("tasks.noError", { lng: "zh-CN" })).toBe("无");
  });
});
