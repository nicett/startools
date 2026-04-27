import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { SyncCenter } from "../components/SyncCenter";
import i18n from "../i18n";
import type { SyncCenterPayload } from "../types";

function expectedLocalTimeWithSeconds(timestamp: number) {
  return new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "medium",
  }).format(new Date(timestamp * 1000));
}

const payload: SyncCenterPayload = {
  current: {
    id: 21,
    trigger_source: "manual",
    status: "running",
    stage: "fetching_stars",
    pages_fetched: 2,
    starred_seen: 40,
    repositories_upserted: 8,
    repositories_unstarred: 1,
    repositories_metadata_updated: 3,
    analysis_tasks_enqueued: 5,
    starred_added: 4,
    error_message: null,
    started_at_ts: 1_776_819_600,
    finished_at_ts: null,
    changes: [
      {
        repository_id: 101,
        github_id: 1001,
        repository_full_name: "tauri-apps/tauri",
        change_kind: "metadata_updated",
        change_summary: "Refreshed stars and topics metadata.",
      },
    ],
  },
  latest: {
    id: 20,
    trigger_source: "startup",
    status: "succeeded",
    stage: "completed",
    pages_fetched: 4,
    starred_seen: 68,
    repositories_upserted: 12,
    repositories_unstarred: 2,
    repositories_metadata_updated: 5,
    analysis_tasks_enqueued: 9,
    starred_added: 7,
    error_message: null,
    started_at_ts: 1_776_796_200,
    finished_at_ts: 1_776_797_100,
    changes: [
      {
        repository_id: 202,
        github_id: 2002,
        repository_full_name: "rust-lang/cargo",
        change_kind: "starred_added",
        change_summary: "Added to starred repositories after sync.",
      },
      {
        repository_id: 303,
        github_id: 3003,
        repository_full_name: "zed-industries/zed",
        change_kind: "metadata_updated",
        change_summary: "Updated description and activity summary.",
      },
    ],
  },
  history: [
    {
      id: 19,
      trigger_source: "manual",
      status: "failed",
      stage: "reconciling",
      pages_fetched: 1,
      starred_seen: 18,
      repositories_upserted: 2,
      repositories_unstarred: 0,
      repositories_metadata_updated: 1,
      analysis_tasks_enqueued: 1,
      starred_added: 1,
      error_message: "GitHub rate limit exceeded.",
      started_at_ts: 1_776_762_000,
      finished_at_ts: 1_776_762_240,
      changes: [
        {
          repository_id: 404,
          github_id: 4004,
          repository_full_name: "openai/codex",
          change_kind: "starred_removed",
          change_summary: "Removed from starred repositories after unstar.",
        },
      ],
    },
  ],
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

test("renders running state and disables sync button while loading", () => {
  render(
    <SyncCenter
      payload={payload}
      isLoading={true}
      errorMessage={null}
      onRequestSync={vi.fn()}
    />,
  );

  expect(screen.getByText("Sync center")).toBeInTheDocument();
  expect(screen.getByText("Running")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Syncing..." })).toBeDisabled();
});

test("renders running state and disables sync button when current run is active", () => {
  render(
    <SyncCenter
      payload={{
        ...payload,
        current: {
          id: payload.current!.id,
          trigger_source: payload.current!.trigger_source,
          status: "running",
          stage: payload.current!.stage,
          pages_fetched: payload.current!.pages_fetched,
          starred_seen: payload.current!.starred_seen,
          repositories_upserted: payload.current!.repositories_upserted,
          repositories_unstarred: payload.current!.repositories_unstarred,
          repositories_metadata_updated: payload.current!.repositories_metadata_updated,
          analysis_tasks_enqueued: payload.current!.analysis_tasks_enqueued,
          starred_added: payload.current!.starred_added,
          error_message: payload.current!.error_message,
          started_at_ts: payload.current!.started_at_ts,
          finished_at_ts: payload.current!.finished_at_ts,
          changes: payload.current!.changes,
        },
      }}
      isLoading={false}
      errorMessage={null}
      onRequestSync={vi.fn()}
    />,
  );

  expect(screen.getByRole("button", { name: "Syncing..." })).toBeDisabled();
});

test("expands latest and history details to show repository changes", async () => {
  const user = userEvent.setup();

  render(
    <SyncCenter
      payload={payload}
      isLoading={false}
      errorMessage={null}
      onRequestSync={vi.fn()}
    />,
  );

  await user.click(screen.getByText("Latest run"));
  expect(screen.getByText(expectedLocalTimeWithSeconds(1_776_796_200))).toBeInTheDocument();
  expect(screen.getByText(expectedLocalTimeWithSeconds(1_776_797_100))).toBeInTheDocument();
  expect(screen.queryByText("2026-04-21T18:30:00Z")).not.toBeInTheDocument();
  expect(screen.getByText("rust-lang/cargo")).toBeInTheDocument();
  expect(screen.getByText("Added to starred repositories after sync.")).toBeInTheDocument();
  expect(screen.getByText("zed-industries/zed")).toBeInTheDocument();
  expect(screen.getByText("Updated description and activity summary.")).toBeInTheDocument();

  await user.click(screen.getByText("History run 19"));
  expect(screen.getByText(expectedLocalTimeWithSeconds(1_776_762_000))).toBeInTheDocument();
  expect(screen.getByText(expectedLocalTimeWithSeconds(1_776_762_240))).toBeInTheDocument();
  expect(screen.getByText("openai/codex")).toBeInTheDocument();
  expect(screen.getByText("Removed from starred repositories after unstar.")).toBeInTheDocument();
});

test("shows history run start and end time range before expanding", () => {
  render(
    <SyncCenter
      payload={payload}
      isLoading={false}
      errorMessage={null}
      onRequestSync={vi.fn()}
    />,
  );

  const range = `${expectedLocalTimeWithSeconds(1_776_762_000)} --- ${expectedLocalTimeWithSeconds(1_776_762_240)}`;
  expect(screen.getByText(range)).toBeInTheDocument();
  expect(screen.queryByText("openai/codex")).not.toBeInTheDocument();
  expect(screen.queryByText("GitHub rate limit exceeded.")).not.toBeInTheDocument();
});
