import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { RepositoryBrowser } from "../components/RepositoryBrowser";
import i18n from "../i18n";
import type { RepositoryListInput, RepositoryListItem } from "../types";

const repositories: RepositoryListItem[] = [
  {
    id: 1,
    full_name: "tauri-apps/tauri",
    description: "Build smaller desktop apps with web technology.",
    primary_language: "Rust",
    topics: ["desktop", "tauri"],
    starred_at: "2026-04-01T09:00:00Z",
    pushed_at: "2026-04-15T10:00:00Z",
    archived: false,
    analysis_status: "ready",
    quality_score: 91,
    risk_level: "low",
    ai_summary_snippet: "Strong fit for desktop application research.",
  },
  {
    id: 2,
    full_name: "vitejs/vite",
    description: "Next generation frontend tooling.",
    primary_language: "TypeScript",
    topics: ["frontend", "build-tool"],
    starred_at: "2026-03-20T08:00:00Z",
    pushed_at: "2026-04-16T12:00:00Z",
    archived: false,
    analysis_status: "pending",
    quality_score: null,
    risk_level: null,
    ai_summary_snippet: null,
  },
];

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

test("renders repository browser table by default and switches to card view", async () => {
  const user = userEvent.setup();

  render(
    <RepositoryBrowser
      repositories={repositories}
      total={repositories.length}
      onInputChange={vi.fn()}
      onOpenRepository={vi.fn()}
    />,
  );

  expect(screen.getByRole("table", { name: "Repository results" })).toBeInTheDocument();
  expect(screen.getByRole("columnheader", { name: "Repository" })).toBeInTheDocument();
  expect(screen.getByText("tauri-apps/tauri")).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Cards" }));

  expect(screen.queryByRole("table", { name: "Repository results" })).not.toBeInTheDocument();
  expect(screen.getByRole("list", { name: "Repository cards" })).toBeInTheDocument();
  expect(screen.getByText("Strong fit for desktop application research.")).toBeInTheDocument();
});

test("renders language and topic filters and shows removable active chips", async () => {
  const user = userEvent.setup();

  render(
    <RepositoryBrowser
      repositories={repositories}
      total={repositories.length}
      onInputChange={vi.fn()}
      onOpenRepository={vi.fn()}
    />,
  );

  await user.click(screen.getByRole("button", { name: "Rust" }));
  await user.type(screen.getByRole("searchbox", { name: "Search topics" }), "desktop");
  await user.click(screen.getByRole("button", { name: "desktop" }));

  expect(screen.getByRole("button", { name: "Remove language Rust" })).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Remove topic desktop" }).length).toBeGreaterThan(0);

  await user.click(screen.getByRole("button", { name: "Remove language Rust" }));

  expect(screen.queryByRole("button", { name: "Remove language Rust" })).not.toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Remove topic desktop" }).length).toBeGreaterThan(0);
});

test("updates browse input state when query, filters, and sort change", async () => {
  const user = userEvent.setup();
  const handleInputChange = vi.fn<(input: RepositoryListInput) => void>();

  render(
    <RepositoryBrowser
      repositories={repositories}
      total={repositories.length}
      onInputChange={handleInputChange}
      onOpenRepository={vi.fn()}
    />,
  );

  await user.type(screen.getByRole("searchbox", { name: "Search repositories" }), "desktop");
  await user.selectOptions(screen.getByLabelText("Analysis status"), "ready");
  await user.click(screen.getByRole("button", { name: "Rust" }));
  await user.type(screen.getByRole("searchbox", { name: "Search topics" }), "desktop");
  await user.click(screen.getByRole("button", { name: "desktop" }));
  await user.click(screen.getByRole("checkbox", { name: "Archived only" }));
  await user.selectOptions(screen.getByLabelText("Sort repositories"), "recently_active");

  expect(handleInputChange).toHaveBeenLastCalledWith({
    query: "desktop",
    analysis_status: "ready",
    languages: ["Rust"],
    topics: ["desktop"],
    starred_from: null,
    starred_to: null,
    pushed_after: null,
    archived: true,
    sort: "recently_active",
  });
});

test("keeps known language and topic options after results narrow", async () => {
  const user = userEvent.setup();
  const { rerender } = render(
    <RepositoryBrowser
      repositories={repositories}
      total={repositories.length}
      onInputChange={vi.fn()}
      onOpenRepository={vi.fn()}
    />,
  );

  await user.click(screen.getByRole("button", { name: "Rust" }));

  rerender(
    <RepositoryBrowser
      repositories={[repositories[0]]}
      total={1}
      onInputChange={vi.fn()}
      onOpenRepository={vi.fn()}
    />,
  );

  expect(screen.getByRole("button", { name: "TypeScript" })).toBeInTheDocument();
  await user.type(screen.getByRole("searchbox", { name: "Search topics" }), "front");
  expect(screen.getByRole("button", { name: "frontend" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Remove language Rust" })).toBeInTheDocument();
});
