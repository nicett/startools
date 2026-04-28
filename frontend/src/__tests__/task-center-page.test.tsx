import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { TaskCenterPage } from "../components/TaskCenterPage";
import i18n from "../i18n";
import type { TaskCenterPayload } from "../types";

function expectedLocalTime(timestamp: number) {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(timestamp * 1000));
}

const payload: TaskCenterPayload = {
  overview: {
    running_count: 3,
    pending_count: 5,
    failed_count: 2,
    completed_recent_count: 7,
    active_stage_label: "Running",
  },
  items: [
    {
      task_id: 11,
      task_kind: "analyze_repo",
      task_label: "Analyze Repository",
      task_detail: "Analyze repository: tauri-apps/tauri",
      repository_id: 101,
      repository_full_name: "tauri-apps/tauri",
      status: "running",
      updated_at_ts: 1_776_648_600,
      last_error: null,
    },
    {
      task_id: 12,
      task_kind: "build_repo_vector_index",
      task_label: "Build Index",
      task_detail: "Build index for: rust-lang/cargo",
      repository_id: 102,
      repository_full_name: "rust-lang/cargo",
      status: "failed",
      updated_at_ts: 1_776_647_400,
      last_error: "Task failed after retry limit.",
    },
  ],
};

const emptyPayload: TaskCenterPayload = {
  overview: {
    running_count: 0,
    pending_count: 0,
    failed_count: 0,
    completed_recent_count: 0,
    active_stage_label: "Idle",
  },
  items: [],
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

test("renders task center overview and task rows", () => {
  render(
    <TaskCenterPage
      filter="all"
      isLoading={false}
      errorMessage={null}
      payload={payload}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("Active stage: Running")).toBeInTheDocument();
  expect(screen.getByText("Running", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getByText("Pending", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getByText("Failed", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getByText("Recently Completed", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getByText("3", { selector: "dd" })).toBeInTheDocument();
  expect(screen.getByText("5", { selector: "dd" })).toBeInTheDocument();
  expect(screen.getByText("2", { selector: "dd" })).toBeInTheDocument();
  expect(screen.getByText("7", { selector: "dd" })).toBeInTheDocument();
  expect(screen.getByText("Task Type")).toBeInTheDocument();
  expect(screen.getByText("Details")).toBeInTheDocument();
  expect(screen.getByText("Analyze Repository")).toBeInTheDocument();
  expect(screen.getByText("Build Index")).toBeInTheDocument();
  expect(screen.getByText("tauri-apps/tauri")).toBeInTheDocument();
  expect(screen.getByText("Analyze repository: tauri-apps/tauri")).toBeInTheDocument();
  expect(screen.getByText("Build index for: rust-lang/cargo")).toBeInTheDocument();
  expect(screen.getByText(expectedLocalTime(1_776_648_600))).toBeInTheDocument();
  expect(screen.getByText(expectedLocalTime(1_776_647_400))).toBeInTheDocument();
  expect(screen.queryByText("2026-04-20T01:30:00Z")).not.toBeInTheDocument();
  expect(screen.getByText("Task failed after retry limit.")).toBeInTheDocument();
  expect(screen.queryByText("No repository")).not.toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: "Task Center" })).not.toBeInTheDocument();
});

test("renders idle empty state when payload has no items", () => {
  render(
    <TaskCenterPage
      filter="all"
      isLoading={false}
      errorMessage={null}
      payload={emptyPayload}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("Active stage: Idle")).toBeInTheDocument();
  expect(screen.getByText("Running", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getByText("Pending", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getByText("Failed", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getByText("Recently Completed", { selector: "dt" })).toBeInTheDocument();
  expect(screen.getAllByText("0", { selector: "dd" })).toHaveLength(4);
  expect(screen.getByText("No tasks yet")).toBeInTheDocument();
  expect(
    screen.getByText("Sync GitHub stars or run repository analysis to populate the queue."),
  ).toBeInTheDocument();
});

test("calls filter change when task center filter buttons are clicked", async () => {
  const user = userEvent.setup();
  const onFilterChange = vi.fn();

  render(
    <TaskCenterPage
      filter="all"
      isLoading={false}
      errorMessage={null}
      payload={payload}
      onFilterChange={onFilterChange}
    />,
  );

  await user.click(screen.getByRole("button", { name: "Running" }));
  await user.click(screen.getByRole("button", { name: "Failed" }));

  expect(onFilterChange).toHaveBeenCalledWith("running");
  expect(onFilterChange).toHaveBeenCalledWith("failed");
});

test("shows failed task actions and calls handlers", async () => {
  const user = userEvent.setup();
  const onRetryFailedTasks = vi.fn();
  const onClearFailedTasks = vi.fn();

  render(
    <TaskCenterPage
      filter="failed"
      isLoading={false}
      errorMessage={null}
      payload={payload}
      onFilterChange={vi.fn()}
      onRetryFailedTasks={onRetryFailedTasks}
      onClearFailedTasks={onClearFailedTasks}
    />,
  );

  await user.click(screen.getByRole("button", { name: "Retry failed tasks" }));
  await user.click(screen.getByRole("button", { name: "Clear failed records" }));

  expect(onRetryFailedTasks).toHaveBeenCalledTimes(1);
  expect(onClearFailedTasks).toHaveBeenCalledTimes(1);
});

test("renders loading, error, and no payload states", () => {
  const { rerender } = render(
    <TaskCenterPage
      filter="all"
      isLoading={true}
      errorMessage={null}
      payload={null}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("Loading task center...")).toBeInTheDocument();

  rerender(
    <TaskCenterPage
      filter="all"
      isLoading={false}
      errorMessage="Failed to load task center data."
      payload={null}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("Failed to load task center data.")).toBeInTheDocument();

  rerender(
    <TaskCenterPage
      filter="all"
      isLoading={false}
      errorMessage={null}
      payload={null}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("No task data available yet.")).toBeInTheDocument();
});

test("renders zh-CN copy for overview and filters", async () => {
  await i18n.changeLanguage("zh-CN");

  render(
    <TaskCenterPage
      filter="all"
      isLoading={false}
      errorMessage={null}
      payload={payload}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByRole("button", { name: "全部" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "运行中" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "失败" })).toBeInTheDocument();
  expect(screen.getByText("最近完成", { selector: "dt" })).toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: "任务中心" })).not.toBeInTheDocument();
});

test("renders zh-CN idle empty state copy", async () => {
  await i18n.changeLanguage("zh-CN");

  render(
    <TaskCenterPage
      filter="all"
      isLoading={false}
      errorMessage={null}
      payload={emptyPayload}
      onFilterChange={vi.fn()}
    />,
  );

  expect(screen.getByText("当前阶段：空闲")).toBeInTheDocument();
  expect(screen.getByText("暂无任务")).toBeInTheDocument();
  expect(
    screen.getByText("同步 GitHub Star 或运行仓库分析后，后台任务会显示在这里。"),
  ).toBeInTheDocument();
});
