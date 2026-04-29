import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ActivityIndicator } from "../components/ActivityIndicator";
import i18n from "../i18n";
import type { ActivityCenterPayload } from "../types";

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
  expect(button).toHaveClass("border-amber-300");
  expect(button).not.toHaveClass("border-red-300");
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
