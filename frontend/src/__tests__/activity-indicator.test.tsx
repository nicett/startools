import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ActivityIndicator } from "../components/ActivityIndicator";
import i18n from "../i18n";
import type { ActivityCenterPayload, JobCenterPayload } from "../types";

const payload: ActivityCenterPayload = {
  summary: {
    active_count: 2,
    failed_count: 1,
    primary_label: "Vector index",
    primary_progress: { completed: 0, total: 706, label: "0 / 706" },
  },
  embedding: null,
  items: [
    {
      id: "embedding-index",
      kind: "embedding_index",
      title: "Vector index",
      status: "waiting",
      detail:
        "Waiting for repository analysis. 706 repositories will be indexed automatically as analysis finishes.",
      progress: { completed: 0, total: 706, label: "0 / 706" },
      severity: "warning",
      action: { label: "Open settings", target: "settings", filter: null },
      updated_at_ts: null,
    },
  ],
  updated_at_ts: 1_745_411_700,
};

const jobPayload: JobCenterPayload = {
  overview: {
    running_count: 1,
    failed_count: 0,
    completed_recent_count: 0,
  },
  workers: [],
  failed_items: [],
  items: [
    {
      job_id: "embedding-index:1:local-fastembed:intfloat__multilingual-e5-base",
      kind: "embedding_index",
      status: "running",
      stage: "embedding_generating",
      title: "Vector index",
      message: "Generating embedding for tauri-apps/tauri",
      progress: { completed: 3, total: 10, label: "3 / 10" },
      succeeded_count: 3,
      pending_count: 7,
      running_count: 1,
      failed_count: 0,
      details: [],
      error: null,
      updated_at_ts: 1_745_411_701,
    },
  ],
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => cleanup());

test("renders active and failed counts with primary progress", () => {
  render(<ActivityIndicator payload={payload} onOpenActivityCenter={vi.fn()} />);

  expect(screen.getByRole("button", { name: /background activity/i })).toBeInTheDocument();
  expect(screen.getByText("2 active")).toBeInTheDocument();
  expect(screen.getByText("1 failed")).toBeInTheDocument();
  expect(screen.getByText("Vector index")).toBeInTheDocument();
  expect(screen.getByText("0 / 706")).toBeInTheDocument();
});

test("prefers job center progress over legacy activity payload", () => {
  render(
    <ActivityIndicator
      jobPayload={jobPayload}
      payload={payload}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  expect(screen.getByText("Vector index")).toBeInTheDocument();
  expect(screen.getByText("1 active")).toBeInTheDocument();
  expect(screen.queryByText("1 failed")).not.toBeInTheDocument();
  expect(screen.getByText("3 / 10")).toBeInTheDocument();
  expect(screen.queryByText("0 / 706")).not.toBeInTheDocument();
});

test("does not fall back to legacy activity when loaded job center is idle", () => {
  render(
    <ActivityIndicator
      jobPayload={{
        overview: {
          running_count: 0,
          failed_count: 0,
          completed_recent_count: 3,
        },
        workers: [],
        failed_items: [],
        items: [],
      }}
      payload={payload}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  expect(screen.queryByRole("button", { name: /background activity/i })).not.toBeInTheDocument();
});

test("renders failed job state without showing completed progress", () => {
  render(
    <ActivityIndicator
      jobPayload={{
        overview: {
          running_count: 0,
          failed_count: 1,
          completed_recent_count: 5,
        },
        workers: [],
        failed_items: [],
        items: [
          {
            ...jobPayload.items[0],
            status: "failed",
            progress: { completed: 10, total: 10, label: "10 / 10" },
            failed_count: 1,
            error: "vector write failed",
          },
        ],
      }}
      payload={null}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  expect(screen.getByText("1 failed")).toBeInTheDocument();
  expect(screen.queryByText("10 / 10")).not.toBeInTheDocument();
});

test("opens activity drawer from indicator", async () => {
  const user = userEvent.setup();
  const onOpenActivityCenter = vi.fn();
  render(<ActivityIndicator payload={payload} onOpenActivityCenter={onOpenActivityCenter} />);

  await user.click(screen.getByRole("button", { name: /background activity/i }));

  expect(onOpenActivityCenter).toHaveBeenCalledTimes(1);
});

test("hides the failed count when only active work needs attention", () => {
  render(
    <ActivityIndicator
      payload={{
        ...payload,
        summary: {
          ...payload.summary,
          active_count: 1,
          failed_count: 0,
        },
      }}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  expect(screen.getByText("1 active")).toBeInTheDocument();
  expect(screen.queryByText("0 failed")).not.toBeInTheDocument();
});

test("uses warning styling instead of error styling when failures coexist with active work", () => {
  render(
    <ActivityIndicator
      payload={{
        ...payload,
        summary: {
          ...payload.summary,
          active_count: 1,
          failed_count: 1,
        },
      }}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  const button = screen.getByRole("button", { name: /background activity/i });
  expect(button).toHaveClass("border-warning/40");
  expect(button).not.toHaveClass("border-destructive/40");
});

test("hides primary progress when there are only failed records and no active work", () => {
  render(
    <ActivityIndicator
      payload={{
        ...payload,
        summary: {
          ...payload.summary,
          active_count: 0,
          failed_count: 1,
          primary_progress: {
            completed: 1415,
            total: 1415,
            label: "1415 recent completed, 0 active",
          },
        },
      }}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  expect(screen.getByText("1 failed")).toBeInTheDocument();
  expect(screen.queryByText("1415 recent completed, 0 active")).not.toBeInTheDocument();
});

test("does not render when there is no active or failed activity", () => {
  render(
    <ActivityIndicator
      payload={{
        summary: {
          active_count: 0,
          failed_count: 0,
          primary_label: null,
          primary_progress: null,
        },
        embedding: null,
        items: [],
        updated_at_ts: 1_745_411_700,
      }}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  expect(screen.queryByRole("button", { name: /background activity/i })).not.toBeInTheDocument();
});
