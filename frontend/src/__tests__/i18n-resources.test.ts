import { describe, expect, test } from "vitest";

import i18n from "../i18n";

describe("i18n resources", () => {
  test("uses readable Chinese background job labels", () => {
    expect(i18n.t("tasks.title", { lng: "zh-CN" })).toBe("后台作业");
    expect(i18n.t("tasks.openCenter", { lng: "zh-CN" })).toBe("打开后台作业");
    expect(i18n.t("tasks.statuses.running", { lng: "zh-CN" })).toBe("运行中");
    expect(i18n.t("tasks.noError", { lng: "zh-CN" })).toBe("无");
  });
});
