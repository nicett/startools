import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import i18n from "../i18n";
import { SettingsPage } from "../components/SettingsPage";

beforeEach(async () => {
  await i18n.changeLanguage("zh-CN");
});

afterEach(() => {
  cleanup();
});

test("renders local credentials notice", () => {
  render(
    <SettingsPage
      settings={{
        github_configured: false,
        chat_model: null,
        embedding_model: null,
        local_credentials_notice: "Credentials are stored locally on this machine.",
      }}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      onLocaleChange={() => undefined}
      onSignInWithGitHub={() => undefined}
      onSyncStars={() => undefined}
    />,
  );

  expect(screen.getByText("凭据仅保存在当前设备本地，不会上传到应用后端。")).toBeInTheDocument();
});

test("renders configured model values", () => {
  render(
    <SettingsPage
      settings={{
        github_configured: true,
        chat_model: "gpt-5-mini",
        embedding_model: "text-embedding-3-large",
        local_credentials_notice: "Credentials are stored locally on this machine.",
      }}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      onLocaleChange={() => undefined}
      onSignInWithGitHub={() => undefined}
      onSyncStars={() => undefined}
    />,
  );

  expect(screen.getByText("已连接")).toBeInTheDocument();
  expect(screen.getByText("gpt-5-mini")).toBeInTheDocument();
  expect(screen.getByText("text-embedding-3-large")).toBeInTheDocument();
});

test("renders localized actions and locale switcher", async () => {
  const user = userEvent.setup();
  const handleLocaleChange = vi.fn();

  render(
    <SettingsPage
      settings={{
        github_configured: false,
        chat_model: null,
        embedding_model: null,
        local_credentials_notice: "Credentials are stored locally on this machine.",
      }}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      onLocaleChange={handleLocaleChange}
      onSignInWithGitHub={() => undefined}
      onSyncStars={() => undefined}
    />,
  );

  expect(screen.queryByLabelText("GitHub Client ID")).not.toBeInTheDocument();
  expect(screen.queryByLabelText("GitHub Client Secret")).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Save OAuth App" })).not.toBeInTheDocument();
  expect(screen.getByRole("button", { name: "连接 GitHub" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "同步 Star" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "简中" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "English" })).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "English" }));

  expect(handleLocaleChange).toHaveBeenCalledWith("en");
});
