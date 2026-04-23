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
    topics: ["desktop", "tauri", "gui", "rust"],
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
    topics: ["react", "web", "ui"],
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

  it("renders intent recommendations before topic search and applies bounded topics as a distinct active filter", async () => {
    const user = userEvent.setup();
    const onInputChange = vi.fn();
    const repositories = [
      ...sampleRepositories,
      {
        ...sampleRepositories[0],
        id: 3,
        full_name: "shadcn-ui/ui",
        description: "Component system",
        primary_language: "TypeScript",
        topics: ["component-library", "design-system", "ui", "react"],
      },
      {
        ...sampleRepositories[0],
        id: 4,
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

    expect(screen.getByText("Recommended filters")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Desktop apps" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "UI and components" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "desktop" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "machine-learning" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Desktop apps" }));

    expect(onInputChange).toHaveBeenLastCalledWith(
      expect.objectContaining({
        topics: ["desktop", "tauri", "gui"],
      }),
    );
    expect(screen.getByRole("button", { name: "Remove intent Desktop apps" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Remove topic desktop" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Remove topic tauri" })).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Remove topic gui" })).not.toBeInTheDocument();
  });

  it("adds only missing intent topics and preserves unrelated selected topics", async () => {
    const user = userEvent.setup();
    const onInputChange = vi.fn();
    const repositories = [...sampleRepositories];

    render(
      <RepositoryBrowser
        repositories={repositories}
        total={repositories.length}
        onInputChange={onInputChange}
        onOpenRepository={() => undefined}
      />,
    );

    const topicSearch = screen.getByRole("searchbox", { name: "Search topics" });

    await user.type(topicSearch, "rust");
    await user.click(screen.getByRole("button", { name: "rust" }));
    await user.clear(topicSearch);
    await user.type(topicSearch, "desk");
    await user.click(screen.getByRole("button", { name: "desktop" }));
    await user.clear(topicSearch);

    await user.click(screen.getByRole("button", { name: "Desktop apps" }));

    expect(onInputChange).toHaveBeenLastCalledWith(
      expect.objectContaining({
        topics: ["rust", "desktop", "tauri", "gui"],
      }),
    );
    expect(screen.getAllByRole("button", { name: "Remove topic rust" }).length).toBeGreaterThan(0);
    expect(screen.getAllByRole("button", { name: "Remove topic desktop" }).length).toBeGreaterThan(0);
    expect(screen.getByRole("button", { name: "Remove intent Desktop apps" })).toBeInTheDocument();
  });

  it("shows repository counts on direct and assisted topic search candidates", async () => {
    const user = userEvent.setup();
    const repositories = [
      ...sampleRepositories,
      {
        ...sampleRepositories[1],
        id: 3,
        full_name: "chakra-ui/chakra-ui",
        description: "Component library",
        topics: ["component-library", "design-system", "ui", "react"],
      },
    ];

    render(
      <RepositoryBrowser
        repositories={repositories}
        total={repositories.length}
        onInputChange={() => undefined}
        onOpenRepository={() => undefined}
      />,
    );

    const topicSearch = screen.getByRole("searchbox", { name: "Search topics" });

    await user.type(topicSearch, "ui");

    expect(screen.getByRole("button", { name: "ui" })).toHaveTextContent("2");

    await user.clear(topicSearch);
    await user.type(topicSearch, "\u7ec4\u4ef6");

    expect(screen.getByRole("button", { name: "component-library" })).toHaveTextContent("1");
    expect(screen.getByRole("button", { name: "design-system" })).toHaveTextContent("1");
    expect(screen.getByRole("button", { name: "ui" })).toHaveTextContent("2");
  });

  it("uses Chinese topic hints to surface relevant English topics", async () => {
    const user = userEvent.setup();
    const onInputChange = vi.fn();
    const repositories = [
      ...sampleRepositories,
      {
        ...sampleRepositories[1],
        id: 3,
        full_name: "chakra-ui/chakra-ui",
        description: "Component library",
        topics: ["component-library", "design-system", "ui", "react"],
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

    await user.type(screen.getByRole("searchbox", { name: "Search topics" }), "组件");

    expect(screen.getByText("Helpful matches")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "component-library" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "design-system" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "ui" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "design-system" }));

    expect(onInputChange).toHaveBeenLastCalledWith(
      expect.objectContaining({
        topics: ["design-system"],
      }),
    );
    expect(
      screen.getAllByRole("button", { name: "Remove topic design-system" }).length,
    ).toBeGreaterThan(0);
  });

  it("clears the topic search state when clearing all filters", async () => {
    const user = userEvent.setup();
    const onInputChange = vi.fn();
    const repositories = [
      ...sampleRepositories,
      {
        ...sampleRepositories[1],
        id: 3,
        full_name: "chakra-ui/chakra-ui",
        description: "Component library",
        topics: ["component-library", "design-system", "ui", "react"],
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

    const topicSearch = screen.getByRole("searchbox", { name: "Search topics" });

    await user.type(topicSearch, "\u7ec4\u4ef6");
    await user.click(screen.getByRole("button", { name: "design-system" }));

    expect(screen.getByText("Helpful matches")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Clear all" }));

    expect(topicSearch).toHaveValue("");
    expect(screen.queryByText("Helpful matches")).not.toBeInTheDocument();
    expect(screen.getByText("Recommended filters")).toBeInTheDocument();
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
  });
});
