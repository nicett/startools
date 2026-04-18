import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import i18n from "./i18n";

describe("App", () => {
  beforeEach(async () => {
    window.localStorage.setItem("startools.locale", "zh-CN");
    await i18n.changeLanguage("zh-CN");
  });

  it("renders the StarTools shell in simplified chinese and can switch to english", async () => {
    const user = userEvent.setup();

    render(<App />);

    expect(screen.getByRole("heading", { name: "StarTools" })).toBeInTheDocument();
    expect(screen.getByText("GitHub Star AI 管理器")).toBeInTheDocument();
    expect(screen.getByText("尚无 AI 合集")).toBeInTheDocument();
    expect(
      screen.getByText("目前还没有生成内容。运行仓库分析后即可创建你的第一个分组。"),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "保存 AI 设置" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "测试对话连接" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "English" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "English" }));

    expect(screen.getByText("GitHub Star AI Manager")).toBeInTheDocument();
    expect(screen.getByText("No AI collections yet")).toBeInTheDocument();
    expect(screen.queryByText("尚无 AI 合集")).not.toBeInTheDocument();
  });
});
