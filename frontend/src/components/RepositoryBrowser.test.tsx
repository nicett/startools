import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import "../../src/i18n";
import i18n from "../i18n";
import type { RepositoryListItem } from "../types";
import { RepositoryBrowser } from "./RepositoryBrowser";

const sampleRepositories: RepositoryListItem[] = [
  {
    id: 1,
    full_name: "tauri-apps/tauri",
    description: "Desktop apps",
    primary_language: "Rust",
    topics: ["desktop", "rust"],
    starred_at: "2026-04-01T09:00:00Z",
    pushed_at: "2026-04-15T10:00:00Z",
    archived: false,
    analysis_status: "ready",
    quality_score: 91,
    risk_level: "low",
    ai_summary_snippet: "Desktop framework",
  },
  {
    id: 2,
    full_name: "vercel/next.js",
    description: "React framework",
    primary_language: "TypeScript",
    topics: ["react", "web"],
    starred_at: "2026-04-02T09:00:00Z",
    pushed_at: "2026-04-16T10:00:00Z",
    archived: false,
    analysis_status: "pending",
    quality_score: null,
    risk_level: null,
    ai_summary_snippet: null,
  },
];

describe("RepositoryBrowser date filters", () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(async () => {
    await i18n.changeLanguage("en");
  });

  it("emits ISO date filters for starred and recently active inputs", () => {
    const onInputChange = vi.fn();

    render(
      <RepositoryBrowser
        repositories={[]}
        total={0}
        onInputChange={onInputChange}
        onOpenRepository={() => undefined}
      />,
    );

    fireEvent.change(screen.getByLabelText("Starred from"), {
      target: { value: "2026-04-01" },
    });
    fireEvent.change(screen.getByLabelText("Starred to"), {
      target: { value: "2026-04-30" },
    });
    fireEvent.change(screen.getByLabelText("Active since"), {
      target: { value: "2026-04-10" },
    });

    expect(onInputChange).toHaveBeenLastCalledWith({
      query: null,
      analysis_status: "all",
      languages: [],
      topics: [],
      starred_from: "2026-04-01T00:00:00Z",
      starred_to: "2026-04-30T23:59:59Z",
      pushed_after: "2026-04-10T00:00:00Z",
      archived: null,
      sort: "default",
    });
  });

  it("clears date filters through the active filter bar", async () => {
    const user = userEvent.setup();
    const onInputChange = vi.fn();

    render(
      <RepositoryBrowser
        repositories={[]}
        total={0}
        onInputChange={onInputChange}
        onOpenRepository={() => undefined}
      />,
    );

    fireEvent.change(screen.getByLabelText("Starred from"), {
      target: { value: "2026-04-01" },
    });
    fireEvent.change(screen.getByLabelText("Starred to"), {
      target: { value: "2026-04-30" },
    });
    fireEvent.change(screen.getByLabelText("Active since"), {
      target: { value: "2026-04-10" },
    });

    await user.click(screen.getByRole("button", { name: "Clear all" }));

    expect(onInputChange).toHaveBeenLastCalledWith({
      query: null,
      analysis_status: "all",
      languages: [],
      topics: [],
      starred_from: null,
      starred_to: null,
      pushed_after: null,
      archived: null,
      sort: "default",
    });
    expect(screen.getByLabelText("Starred from")).toHaveValue("");
    expect(screen.getByLabelText("Starred to")).toHaveValue("");
    expect(screen.getByLabelText("Active since")).toHaveValue("");
  });

  it("uses searchable topic filter instead of rendering every topic by default", async () => {
    const user = userEvent.setup();
    const onInputChange = vi.fn();
    const repositories = [
      ...sampleRepositories,
      {
        ...sampleRepositories[0],
        id: 3,
        full_name: "octo/large-topic-set",
        topics: ["database", "desktop", "graphics", "machine-learning", "rust"],
      },
    ];

    render(
      <RepositoryBrowser
        repositories={repositories}
        total={repositories.length}
        onInputChange={onInputChange}
        onOpenRepository={() => undefined}
      />,
    );

    expect(screen.queryByRole("button", { name: "machine-learning" })).not.toBeInTheDocument();

    await user.type(screen.getByRole("searchbox", { name: "Search topics" }), "machine");
    await user.click(screen.getByRole("button", { name: "machine-learning" }));

    expect(onInputChange).toHaveBeenLastCalledWith(
      expect.objectContaining({
        topics: ["machine-learning"],
      }),
    );
    expect(
      screen.getAllByRole("button", { name: "Remove topic machine-learning" }).length,
    ).toBeGreaterThan(0);
  });
});
