import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test } from "vitest";
import { vi } from "vitest";

import { JobCenterPage } from "../components/JobCenterPage";
import i18n from "../i18n";
import type { JobCenterPayload } from "../types";

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => cleanup());

test("renders repository job item counts and failed item reasons", () => {
  const payload = {
    overview: {
      running_count: 1,
      failed_count: 0,
      completed_recent_count: 0,
    },
    items: [
      {
        job_id: "repository-analysis:1",
        kind: "repository_analysis",
        status: "waiting",
        stage: "analysis_waiting",
        title: "Repository analysis",
        message: "Repository analysis paused",
        progress: { completed: 9, total: 707, label: "9 / 707" },
        succeeded_count: 9,
        pending_count: 695,
        running_count: 0,
        failed_count: 3,
        details: [
          {
            item_id: "repository-analysis:1:repo:42",
            target_type: "repository",
            target_id: "42",
            target_label: "octo/failed-repo",
            status: "failed",
            stage: "analysis_failed",
            error: "model requires more system memory",
            updated_at_ts: 1_776_506_400,
          },
        ],
        error: "Paused after 3 repeated AI/configuration errors",
        updated_at_ts: 1_776_506_400,
      },
    ],
  } as unknown as JobCenterPayload;

  render(<JobCenterPage filter="all" payload={payload} onFilterChange={() => undefined} />);

  expect(screen.getByText("Succeeded 9")).toBeInTheDocument();
  expect(screen.getByText("Failed 3")).toBeInTheDocument();
  expect(screen.getByText("Pending 695")).toBeInTheDocument();
  expect(screen.getByText("octo/failed-repo")).toBeInTheDocument();
  expect(screen.getByText("model requires more system memory")).toBeInTheDocument();
});

test("offers retry for failed job items", async () => {
  const user = userEvent.setup();
  const onRetryFailedJobs = vi.fn();
  const payload = {
    overview: {
      running_count: 1,
      failed_count: 0,
      completed_recent_count: 0,
    },
    items: [
      {
        job_id: "repository-analysis:1",
        kind: "repository_analysis",
        status: "waiting",
        stage: "analysis_waiting",
        title: "Repository analysis",
        message: "Repository analysis paused",
        progress: { completed: 9, total: 707, label: "9 / 707" },
        succeeded_count: 9,
        pending_count: 695,
        running_count: 0,
        failed_count: 3,
        details: [],
        error: "network error",
        updated_at_ts: 1_776_506_400,
      },
    ],
  } as unknown as JobCenterPayload;

  render(
    <JobCenterPage
      filter="all"
      payload={payload}
      onFilterChange={() => undefined}
      onRetryFailedJobs={onRetryFailedJobs}
    />,
  );

  await user.click(screen.getByRole("button", { name: "Retry failed jobs" }));

  expect(onRetryFailedJobs).toHaveBeenCalledTimes(1);
});

test("failed filter includes active jobs with failed child details", () => {
  const payload = {
    overview: {
      running_count: 1,
      failed_count: 1,
      completed_recent_count: 0,
    },
    workers: [],
    failed_items: [],
    items: [
      {
        job_id: "repository-analysis:1",
        kind: "repository_analysis",
        status: "waiting",
        stage: "analysis_waiting",
        title: "Repository analysis",
        message: "Repository analysis paused",
        progress: { completed: 9, total: 707, label: "9 / 707" },
        succeeded_count: 9,
        pending_count: 695,
        running_count: 0,
        failed_count: 3,
        details: [
          {
            item_id: "repository-analysis:1:repo:42",
            job_id: "repository-analysis:1",
            kind: "repository_analysis",
            target_type: "repository",
            target_id: "42",
            target_label: "octo/failed-repo",
            status: "failed",
            stage: "analysis_failed",
            attempt_count: 1,
            payload_json: { repository_id: 42 },
            result_json: null,
            error: "model requires more system memory",
            updated_at_ts: 1_776_506_400,
          },
        ],
        error: "Paused after 3 repeated AI/configuration errors",
        updated_at_ts: 1_776_506_400,
      },
    ],
  } as unknown as JobCenterPayload;

  render(<JobCenterPage filter="failed" payload={payload} onFilterChange={() => undefined} />);

  expect(screen.getByText("Repository analysis")).toBeInTheDocument();
  expect(screen.getByText("octo/failed-repo")).toBeInTheDocument();
  expect(screen.getByText("model requires more system memory")).toBeInTheDocument();
});

test("renders human-readable job stages for active details", () => {
  const payload = {
    overview: {
      running_count: 1,
      failed_count: 0,
      completed_recent_count: 0,
    },
    items: [
      {
        job_id: "repository-analysis:1",
        kind: "repository_analysis",
        status: "running",
        stage: "analysis_running_llm",
        title: "Repository analysis",
        message: "Analyzing octo/current-repo",
        progress: { completed: 9, total: 707, label: "9 / 707" },
        succeeded_count: 9,
        pending_count: 697,
        running_count: 1,
        failed_count: 0,
        details: [
          {
            item_id: "repository-analysis:1:repo:99",
            target_type: "repository",
            target_id: "99",
            target_label: "octo/current-repo",
            status: "running",
            stage: "analysis_running_llm",
            error: null,
            updated_at_ts: 1_776_506_400,
          },
        ],
        error: null,
        updated_at_ts: 1_776_506_400,
      },
    ],
  } as unknown as JobCenterPayload;

  render(<JobCenterPage filter="running" payload={payload} onFilterChange={() => undefined} />);

  expect(screen.getAllByText("Running LLM analysis").length).toBeGreaterThanOrEqual(1);
  expect(screen.queryByText("analysis_running_llm")).not.toBeInTheDocument();
});
