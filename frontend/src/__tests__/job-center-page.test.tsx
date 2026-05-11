import { cleanup, render, screen, within } from "@testing-library/react";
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

test("renders pipeline progress from analysis and vector jobs", () => {
  const payload = {
    overview: {
      running_count: 2,
      failed_count: 1,
      completed_recent_count: 0,
    },
    workers: [],
    failed_items: [],
    items: [
      {
        job_id: "repository-analysis:1",
        kind: "repository_analysis",
        status: "running",
        stage: "analysis_running_llm",
        title: "Repository analysis",
        message: "Analyzing octo/current-repo",
        progress: { completed: 296, total: 707, label: "296 / 707" },
        succeeded_count: 296,
        pending_count: 408,
        running_count: 1,
        failed_count: 3,
        details: [],
        error: null,
        updated_at_ts: 1_776_506_400,
      },
      {
        job_id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-small",
        kind: "embedding_index",
        status: "running",
        stage: "embedding_writing_index",
        title: "Vector index",
        message: "Writing vector index for vercel/next.js",
        progress: { completed: 219, total: 707, label: "219 / 707" },
        succeeded_count: 219,
        pending_count: 487,
        running_count: 1,
        failed_count: 0,
        details: [],
        error: null,
        updated_at_ts: 1_776_506_401,
      },
    ],
  } as unknown as JobCenterPayload;

  render(<JobCenterPage filter="all" payload={payload} onFilterChange={() => undefined} />);

  const pipeline = within(screen.getByRole("region", { name: "Workflow pipeline" }));
  expect(pipeline.getByText("Waiting for analysis")).toBeInTheDocument();
  expect(pipeline.getByText("408")).toBeInTheDocument();
  expect(pipeline.getByText("Analyzing")).toBeInTheDocument();
  expect(pipeline.getByText("1")).toBeInTheDocument();
  expect(pipeline.getByText("Waiting for vector index")).toBeInTheDocument();
  expect(pipeline.getByText("487")).toBeInTheDocument();
  expect(pipeline.getByText("Searchable")).toBeInTheDocument();
  expect(pipeline.getByText("219")).toBeInTheDocument();
  expect(pipeline.getByText("Failed")).toBeInTheDocument();
  expect(pipeline.getByText("3")).toBeInTheDocument();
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

test("renders recent job events in expanded job details", async () => {
  const user = userEvent.setup();
  const payload = {
    overview: {
      running_count: 1,
      failed_count: 0,
      completed_recent_count: 0,
    },
    workers: [],
    failed_items: [],
    items: [
      {
        job_id: "repository-analysis:1",
        kind: "repository_analysis",
        status: "running",
        stage: "analysis_running_llm",
        title: "Repository analysis",
        message: "Analyzing repositories",
        progress: { completed: 9, total: 707, label: "9 / 707" },
        succeeded_count: 9,
        pending_count: 697,
        running_count: 1,
        failed_count: 0,
        details: [],
        events: [
          {
            id: 1,
            job_id: "repository-analysis:1",
            item_id: "repository-analysis:1:repo:489",
            kind: "repository_analysis",
            status: "running",
            stage: "analysis_running_llm",
            message: "octo/current-repo is being analyzed by the LLM",
            current_count: 9,
            total_count: 707,
            error: null,
            created_at_ts: 1_776_506_400,
          },
          {
            id: 2,
            job_id: "repository-analysis:1",
            item_id: "repository-analysis:1:repo:489",
            kind: "repository_analysis",
            status: "failed",
            stage: "analysis_failed",
            message: "octo/current-repo timed out",
            current_count: 9,
            total_count: 707,
            error: "repository analysis timed out after 300 seconds",
            created_at_ts: 1_776_506_700,
          },
        ],
        error: null,
        updated_at_ts: 1_776_506_400,
      },
    ],
  } as unknown as JobCenterPayload;

  render(<JobCenterPage filter="running" payload={payload} onFilterChange={() => undefined} />);

  await user.click(screen.getByRole("button", { name: "Expand" }));

  expect(screen.getByText("Event history")).toBeInTheDocument();
  expect(screen.getAllByText("Running LLM analysis").length).toBeGreaterThanOrEqual(2);
  expect(screen.getByText("octo/current-repo is being analyzed by the LLM")).toBeInTheDocument();
  expect(screen.getByText("octo/current-repo timed out")).toBeInTheDocument();
  expect(screen.getByText("octo/current-repo timed out").compareDocumentPosition(
    screen.getByText("octo/current-repo is being analyzed by the LLM"),
  )).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  expect(screen.getAllByText("9 / 707").length).toBeGreaterThanOrEqual(1);
});

test("renders worker lanes with current repository and localized stage", () => {
  const payload = {
    overview: {
      running_count: 1,
      failed_count: 0,
      completed_recent_count: 0,
    },
    workers: [
      {
        key: "repository_analysis",
        kind: "repository_analysis",
        label: "Analysis Worker",
        status: "running",
        stage: "analysis_running_llm",
        current_item: {
          item_id: "repository-analysis:1:repo:99",
          job_id: "repository-analysis:1",
          kind: "repository_analysis",
          target_type: "repository",
          target_id: "99",
          target_label: "octo/current-repo",
          status: "running",
          stage: "analysis_running_llm",
          attempt_count: 1,
          payload_json: { repository_id: 99 },
          result_json: null,
          error: null,
          updated_at_ts: 1_776_506_400,
        },
        completed_count: 9,
        total_count: 707,
        queued_count: 697,
        pending_count: 697,
        running_count: 1,
        failed_count: 0,
        succeeded_count: 9,
        last_updated_at: 1_776_506_400,
        updated_at_ts: 1_776_506_400,
        stale_after_seconds: 120,
      },
    ],
    failed_items: [],
    items: [],
  } as unknown as JobCenterPayload;

  render(<JobCenterPage filter="all" payload={payload} onFilterChange={() => undefined} />);

  expect(screen.getByText("Analysis Worker")).toBeInTheDocument();
  expect(screen.getByText("octo/current-repo")).toBeInTheDocument();
  expect(screen.getByText("Running LLM analysis")).toBeInTheDocument();
  expect(screen.queryByText("analysis_running_llm")).not.toBeInTheDocument();
});
