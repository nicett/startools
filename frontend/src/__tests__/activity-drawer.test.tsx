import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ActivityDrawer } from "../components/ActivityDrawer";
import i18n from "../i18n";
import type { ActivityCenterPayload } from "../types";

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
      action: { label: "Open task center", target: "task_center", filter: "running" },
      updated_at_ts: 1_745_411_700,
    },
  ],
  updated_at_ts: 1_745_411_700,
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => cleanup());

test("renders waiting explanation and action buttons", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  const onClose = vi.fn();

  render(
    <ActivityDrawer
      open
      payload={payload}
      onClose={onClose}
      onNavigate={onNavigate}
    />,
  );

  expect(screen.getByRole("dialog", { name: /background activity/i })).toBeInTheDocument();
  expect(screen.getAllByText("Vector index").length).toBeGreaterThan(0);
  expect(screen.getByText(/Current search index/i)).toBeInTheDocument();
  expect(screen.getByText(/intfloat\/multilingual-e5-small/i)).toBeInTheDocument();
  expect(screen.getByText(/Waiting for repository analysis/i)).toBeInTheDocument();
  expect(screen.getAllByText("0 / 706").length).toBeGreaterThan(0);

  await user.click(screen.getByRole("button", { name: "Open task center" }));
  expect(onNavigate).toHaveBeenCalledWith("task_center", "running");
});

test("does not render when closed", () => {
  render(
    <ActivityDrawer
      open={false}
      payload={payload}
      onClose={vi.fn()}
      onNavigate={vi.fn()}
    />,
  );
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});
