import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { RepositoryDetailPage } from "../components/RepositoryDetailPage";
import i18n from "../i18n";
import type { RepositoryDetailPayload } from "../types";

const repository: RepositoryDetailPayload = {
  id: 42,
  github_id: 123456,
  name: "tauri",
  full_name: "tauri-apps/tauri",
  owner_login: "tauri-apps",
  description: "Build smaller desktop apps with web technology.",
  topics: ["desktop", "rust", "tauri"],
  primary_language: "Rust",
  license: "MIT",
  visibility: "public",
  archived: false,
  disabled: false,
  is_fork: false,
  default_branch: "dev",
  homepage: "https://tauri.app",
  html_url: "https://github.com/tauri-apps/tauri",
  stars: 85000,
  watchers: 86000,
  forks: 2600,
  open_issues_count: 900,
  size: 400000,
  starred_at: "2026-04-01T09:00:00Z",
  created_at: "2019-05-01T09:00:00Z",
  updated_at: "2026-04-10T09:00:00Z",
  pushed_at: "2026-04-15T10:00:00Z",
  has_issues: true,
  has_discussions: true,
  has_wiki: false,
  has_pages: true,
  analysis_status: "ready",
  ai_summary: "Strong fit for desktop application research.",
  quality_score: 91,
  activity_score: 88,
  risk_level: "low",
  analysis_updated_at_ts: 1_776_800_123,
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

test("renders repository basics, AI analysis, GitHub metadata, and links", () => {
  const openExternalUrl = vi.fn();
  render(
    <RepositoryDetailPage
      repository={repository}
      isAnalyzing={false}
      onAnalyze={vi.fn()}
      onBack={vi.fn()}
      onOpenExternalUrl={openExternalUrl}
    />,
  );

  expect(screen.getByRole("heading", { name: "tauri-apps/tauri" })).toBeInTheDocument();
  expect(screen.getByText("Build smaller desktop apps with web technology.")).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "Repository basics" })).toBeInTheDocument();
  expect(screen.getByText("Rust")).toBeInTheDocument();
  expect(screen.getByText("MIT")).toBeInTheDocument();

  expect(screen.getByRole("heading", { name: "AI analysis" })).toBeInTheDocument();
  expect(screen.getByText("Strong fit for desktop application research.")).toBeInTheDocument();
  expect(screen.getByText("91")).toBeInTheDocument();
  expect(screen.getByText("low")).toBeInTheDocument();
  expect(screen.getByText("Last analyzed")).toBeInTheDocument();
  expect(
    screen.getByText(
      new Intl.DateTimeFormat("en-US", {
        dateStyle: "medium",
        timeStyle: "short",
      }).format(new Date(1_776_800_123 * 1000)),
    ),
  ).toBeInTheDocument();

  expect(screen.getByRole("heading", { name: "GitHub metadata" })).toBeInTheDocument();
  expect(screen.getByText("85,000")).toBeInTheDocument();
  expect(screen.getByText("2,600")).toBeInTheDocument();
  expect(screen.getByText("900")).toBeInTheDocument();

  expect(screen.getByRole("button", { name: "Open GitHub" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Open homepage" })).toBeInTheDocument();
  expect(openExternalUrl).not.toHaveBeenCalled();
});

test("opens external repository links through the provided opener", async () => {
  const user = userEvent.setup();
  const openExternalUrl = vi.fn();

  render(
    <RepositoryDetailPage
      repository={repository}
      isAnalyzing={false}
      onAnalyze={vi.fn()}
      onBack={vi.fn()}
      onOpenExternalUrl={openExternalUrl}
    />,
  );

  await user.click(screen.getByRole("button", { name: "Open GitHub" }));
  await user.click(screen.getByRole("button", { name: "Open homepage" }));

  expect(openExternalUrl).toHaveBeenNthCalledWith(1, "https://github.com/tauri-apps/tauri");
  expect(openExternalUrl).toHaveBeenNthCalledWith(2, "https://tauri.app");
});

test("supports back navigation and repository analysis", async () => {
  const user = userEvent.setup();
  const analyze = vi.fn<() => Promise<void>>().mockResolvedValue(undefined);
  const back = vi.fn();

  render(
    <RepositoryDetailPage
      repository={repository}
      isAnalyzing={false}
      onAnalyze={analyze}
      onBack={back}
      onOpenExternalUrl={vi.fn()}
    />,
  );

  await user.click(screen.getByRole("button", { name: "Analyze repository" }));
  await user.click(screen.getByRole("button", { name: "Back to results" }));

  expect(analyze).toHaveBeenCalledTimes(1);
  expect(back).toHaveBeenCalledTimes(1);
});

test("renders null repository detail values safely", () => {
  render(
    <RepositoryDetailPage
      repository={{
        ...repository,
        description: null,
        topics: [],
        primary_language: null,
        license: null,
        visibility: null,
        default_branch: null,
        homepage: null,
        size: null,
        starred_at: null,
        created_at: null,
        updated_at: null,
        pushed_at: null,
        ai_summary: null,
        quality_score: null,
        activity_score: null,
        risk_level: null,
      }}
      isAnalyzing={false}
      onAnalyze={vi.fn()}
      onBack={vi.fn()}
      onOpenExternalUrl={vi.fn()}
    />,
  );

  expect(screen.getByText("No description")).toBeInTheDocument();
  expect(screen.getAllByText("None").length).toBeGreaterThan(0);
  expect(screen.getAllByText("Unknown").length).toBeGreaterThan(0);
  expect(screen.queryByRole("button", { name: "Open homepage" })).not.toBeInTheDocument();
});

test("hides the homepage action when the stored homepage is blank", () => {
  render(
    <RepositoryDetailPage
      repository={{
        ...repository,
        homepage: "   ",
      }}
      isAnalyzing={false}
      onAnalyze={vi.fn()}
      onBack={vi.fn()}
      onOpenExternalUrl={vi.fn()}
    />,
  );

  expect(screen.queryByRole("button", { name: "Open homepage" })).not.toBeInTheDocument();
});

test("renders zh-CN repository detail copy", async () => {
  await i18n.changeLanguage("zh-CN");

  render(
    <RepositoryDetailPage
      repository={repository}
      isAnalyzing={false}
      onAnalyze={vi.fn()}
      onBack={vi.fn()}
      onOpenExternalUrl={vi.fn()}
    />,
  );

  expect(
    screen.getByRole("button", { name: "\u8fd4\u56de\u7ed3\u679c" }),
  ).toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "\u6253\u5f00 GitHub" }),
  ).toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "\u6253\u5f00\u4e3b\u9875" }),
  ).toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "\u5206\u6790\u4ed3\u5e93" }),
  ).toBeInTheDocument();
  expect(
    screen.getByRole("heading", { name: "\u4ed3\u5e93\u57fa\u7840\u4fe1\u606f" }),
  ).toBeInTheDocument();
  expect(
    screen.getByRole("heading", { name: "GitHub \u5143\u6570\u636e" }),
  ).toBeInTheDocument();
});
