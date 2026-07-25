import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, expect, test, vi } from "vitest";

import type { GitHubDeviceLoginState } from "../types";
import { GitHubDeviceLoginDialog } from "./GitHubDeviceLoginDialog";

const session = {
  session_id: "opaque-session-id",
  user_code: "ABCD-EFGH",
  verification_uri: "https://github.com/login/device",
  expires_at_ts: 1_900_000_000,
  interval_seconds: 5,
  browser_opened: true,
};

const waitingState: GitHubDeviceLoginState = { status: "waiting", session };
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("shows the code and supports copy, browser reopen, and Escape", async () => {
  const user = userEvent.setup();
  const writeText = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  const onClose = vi.fn();
  const onOpenBrowser = vi.fn();
  render(
    <GitHubDeviceLoginDialog
      state={waitingState}
      onClose={onClose}
      onOpenBrowser={onOpenBrowser}
    />,
  );

  expect(screen.getByRole("dialog")).toBeInTheDocument();
  expect(screen.getByText("ABCD-EFGH")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Copy code" }));
  expect(writeText).toHaveBeenCalledWith("ABCD-EFGH");
  expect(screen.getByText("Code copied")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Open GitHub" }));
  expect(onOpenBrowser).toHaveBeenCalledWith(session.verification_uri);
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("reports copy failure and browser-open fallback", async () => {
  const user = userEvent.setup();
  vi.spyOn(navigator.clipboard, "writeText").mockRejectedValue(new Error("blocked"));
  render(
    <GitHubDeviceLoginDialog
      state={{ status: "waiting", session: { ...session, browser_opened: false } }}
      onClose={vi.fn()}
      onOpenBrowser={vi.fn()}
    />,
  );

  expect(screen.getByText("GitHub did not open automatically.")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Copy code" }));
  expect(screen.getByText("Could not copy the code")).toBeInTheDocument();
});

test("resets copy feedback when a new session replaces the previous one", async () => {
  const user = userEvent.setup();
  vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue(undefined);
  const view = render(
    <GitHubDeviceLoginDialog state={waitingState} onClose={vi.fn()} onOpenBrowser={vi.fn()} />,
  );
  await user.click(screen.getByRole("button", { name: "Copy code" }));
  expect(screen.getByText("Code copied")).toBeInTheDocument();

  view.rerender(
    <GitHubDeviceLoginDialog
      state={{
        status: "waiting",
        session: { ...session, session_id: "second-session", user_code: "WXYZ-1234" },
      }}
      onClose={vi.fn()}
      onOpenBrowser={vi.fn()}
    />,
  );

  expect(screen.queryByText("Code copied")).not.toBeInTheDocument();
  expect(screen.getByText("WXYZ-1234")).toBeInTheDocument();
});

test("explicit cancel invokes close once", async () => {
  const user = userEvent.setup();
  const onClose = vi.fn();
  const view = render(
    <GitHubDeviceLoginDialog state={waitingState} onClose={onClose} onOpenBrowser={vi.fn()} />,
  );

  await user.click(screen.getByRole("button", { name: "Cancel" }));
  expect(onClose).toHaveBeenCalledTimes(1);
  view.unmount();
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("waiting unmount cancels once while terminal unmount only restores focus", async () => {
  const trigger = document.createElement("button");
  document.body.append(trigger);
  trigger.focus();
  const onClose = vi.fn();
  const view = render(
    <GitHubDeviceLoginDialog state={waitingState} onClose={onClose} onOpenBrowser={vi.fn()} />,
  );
  view.unmount();
  await Promise.resolve();
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(trigger).toHaveFocus();

  const terminalClose = vi.fn();
  const terminal = render(
    <GitHubDeviceLoginDialog
      state={{ status: "expired", session }}
      onClose={terminalClose}
      onOpenBrowser={vi.fn()}
    />,
  );
  terminal.unmount();
  await Promise.resolve();
  expect(terminalClose).not.toHaveBeenCalled();
  trigger.remove();
});

test("traps forward and reverse focus inside the dialog", async () => {
  const user = userEvent.setup();
  render(
    <GitHubDeviceLoginDialog state={waitingState} onClose={vi.fn()} onOpenBrowser={vi.fn()} />,
  );
  const close = screen.getByRole("button", { name: "Close" });
  const cancel = screen.getByRole("button", { name: "Cancel" });
  expect(close).toHaveFocus();

  await user.keyboard("{Shift>}{Tab}{/Shift}");
  expect(cancel).toHaveFocus();
  await user.tab();
  expect(close).toHaveFocus();
});

test.each([
  [{ status: "success", session, github_login: "octo" }, "GitHub account octo connected"],
  [{ status: "cancelled", session }, "Authorization cancelled"],
  [{ status: "expired", session }, "Authorization expired"],
  [{ status: "denied", session }, "Authorization denied"],
  [
    { status: "failed", session, reason: "device_flow_disabled" },
    "Device Flow is disabled for this GitHub OAuth app",
  ],
] as const)("renders terminal state", (state, message) => {
  render(
    <GitHubDeviceLoginDialog
      state={state as GitHubDeviceLoginState}
      onClose={vi.fn()}
      onOpenBrowser={vi.fn()}
    />,
  );
  expect(screen.getByText(message)).toBeInTheDocument();
});
