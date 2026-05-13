import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ActivityDrawer } from "../components/ActivityDrawer";
import { BackgroundJobsDrawer } from "../components/BackgroundJobsDrawer";
import i18n from "../i18n";
import type { ActivityCenterPayload, JobCenterPayload } from "../types";

const payload: ActivityCenterPayload = {
  summary: {
    active_count: 1,
    failed_count: 0,
    primary_label: "Vector index",
    primary_progress: null,
  },
  embedding: {
    desired_model: "intfloat/multilingual-e5-base",
    active_model: "intfloat/multilingual-e5-small",
    search_model: "intfloat/multilingual-e5-small",
    active_search_available: true,
    search_unavailable_reason: null,
    pending_promotion: true,
    progress: { completed: 0, total: 706, label: "0 / 706" },
  },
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
    {
      id: "analysis",
      kind: "analysis",
      title: "Repository analysis",
      status: "running",
      detail: "2 running, 34 pending",
      progress: null,
      severity: "info",
      action: { label: "Open settings", target: "settings", filter: null },
      updated_at_ts: 1_745_411_700,
    },
  ],
  updated_at_ts: 1_745_411_700,
};

const jobPayload: JobCenterPayload = {
  overview: {
    running_count: 1,
    failed_count: 0,
    completed_recent_count: 4,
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

test("renders embedding summary without legacy activity action cards", () => {
  const onClose = vi.fn();

  render(
    <ActivityDrawer
      open
      payload={payload}
      onClose={onClose}
    />,
  );

  expect(screen.getByRole("dialog", { name: /background activity/i })).toBeInTheDocument();
  expect(screen.getByText(/Current search index/i)).toBeInTheDocument();
  expect(screen.getByText(/intfloat\/multilingual-e5-small/i)).toBeInTheDocument();
  expect(screen.getByText("0 / 706")).toBeInTheDocument();
  expect(screen.queryByText(/Waiting for repository analysis/i)).not.toBeInTheDocument();
  expect(screen.queryByText("Repository analysis")).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Open settings" })).not.toBeInTheDocument();
});

test("prefers job center items over legacy activity items", () => {
  render(
    <ActivityDrawer
      open
      jobPayload={jobPayload}
      payload={payload}
      onClose={vi.fn()}
    />,
  );

  expect(screen.getAllByText("Vector index").length).toBeGreaterThan(0);
  expect(screen.getByText("Generating embedding for tauri-apps/tauri")).toBeInTheDocument();
  expect(screen.getByText("3 / 10")).toBeInTheDocument();
  expect(screen.queryByText(/Waiting for repository analysis/i)).not.toBeInTheDocument();
  expect(screen.queryByText("0 / 706")).not.toBeInTheDocument();
});

test("does not show legacy task items when loaded job center is idle", () => {
  render(
    <ActivityDrawer
      open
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
      onClose={vi.fn()}
    />,
  );

  expect(screen.queryByText(/Waiting for repository analysis/i)).not.toBeInTheDocument();
  expect(screen.getByText(/Current search index/i)).toBeInTheDocument();
});

test("renders sync star jobs with localized kind label", () => {
  render(
    <ActivityDrawer
      open
      jobPayload={{
        overview: {
          running_count: 1,
          failed_count: 0,
          completed_recent_count: 0,
        },
        workers: [],
        failed_items: [],
        items: [
          {
            job_id: "sync:1",
            kind: "sync_stars",
            status: "running",
            stage: "sync_discovering",
            title: "Star sync",
            message: "Syncing starred repositories",
            progress: null,
            succeeded_count: 0,
            pending_count: 0,
            running_count: 0,
            failed_count: 0,
            details: [],
            error: null,
            updated_at_ts: 1_745_411_702,
          },
        ],
      }}
      payload={null}
      onClose={vi.fn()}
    />,
  );

  expect(screen.getByText("Star sync")).toBeInTheDocument();
  expect(screen.getByText("Sync")).toBeInTheDocument();
  expect(screen.queryByText("sync_stars")).not.toBeInTheDocument();
});

test("renders failed job details from job center", () => {
  render(
    <ActivityDrawer
      open
      jobPayload={{
        overview: {
          running_count: 0,
          failed_count: 1,
          completed_recent_count: 4,
        },
        workers: [],
        failed_items: [],
        items: [
          {
            ...jobPayload.items[0],
            status: "failed",
            message: "Vector write failed",
            progress: null,
            failed_count: 1,
            error: "vector write failed",
          },
        ],
      }}
      payload={null}
      onClose={vi.fn()}
    />,
  );

  expect(screen.getByText("vector write failed")).toBeInTheDocument();
  expect(screen.getByText("Failed")).toBeInTheDocument();
});

test("does not render when closed", () => {
  render(
    <ActivityDrawer
      open={false}
      payload={payload}
      onClose={vi.fn()}
    />,
  );
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("activity drawer keeps keyboard focus inside and closes on Escape", async () => {
  const user = userEvent.setup();
  const onClose = vi.fn();

  render(
    <>
      <button type="button">Before drawer</button>
      <ActivityDrawer open payload={payload} onClose={onClose} />
      <button type="button">After drawer</button>
    </>,
  );

  const closeButton = screen.getByRole("button", { name: /close/i });
  expect(closeButton).toHaveFocus();

  await user.tab();
  expect(closeButton).toHaveFocus();

  await user.tab({ shift: true });
  expect(closeButton).toHaveFocus();

  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledTimes(1);
});

test("background jobs drawer keeps keyboard focus inside and closes on Escape", async () => {
  const user = userEvent.setup();
  const onClose = vi.fn();

  render(
    <>
      <button type="button">Before drawer</button>
      <BackgroundJobsDrawer
        currentLocale="en"
        isOpen
        onClose={onClose}
        onOpenJobCenter={vi.fn()}
        payload={jobPayload}
      />
      <button type="button">After drawer</button>
    </>,
  );

  const closeButton = screen.getByRole("button", { name: /close/i });
  const openCenterButton = screen.getByRole("button", { name: /open background jobs/i });
  expect(closeButton).toHaveFocus();

  await user.tab();
  expect(openCenterButton).toHaveFocus();

  await user.tab();
  expect(closeButton).toHaveFocus();

  await user.tab({ shift: true });
  expect(openCenterButton).toHaveFocus();

  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledTimes(1);
});
