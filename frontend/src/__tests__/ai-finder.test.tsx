import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { AiFinderPanel } from "../components/AiFinderPanel";
import i18n from "../i18n";
import type { AiFinderInput, AiFinderPayload } from "../types";

const semanticCandidatesPayload: AiFinderPayload = {
  search_mode: "semantic",
  candidates: [
    {
      id: 42,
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
      primary_reason: "Semantic match: Rust desktop framework",
      reason_groups: [
        {
          kind: "semantic",
          reasons: ["semantic match from saved repository profile (93%)"],
        },
        {
          kind: "metadata",
          reasons: ["description mentions 'desktop'"],
        },
      ],
      score: 92,
    },
  ],
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

test("renders compact reasons and a selected candidate evidence panel", async () => {
  const user = userEvent.setup();
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue(semanticCandidatesPayload);

  render(
    <AiFinderPanel
      embeddingConfigured
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  await user.type(
    screen.getByRole("textbox", { name: "Describe the project you forgot" }),
    "rust desktop framework",
  );
  await user.click(screen.getByRole("button", { name: "Find project" }));

  expect(runFinder).toHaveBeenCalledWith({
    query: "rust desktop framework",
  });
  expect(await screen.findByText("Semantic match: Rust desktop framework")).toBeInTheDocument();
  expect(screen.getAllByText("Semantic retrieval mode").length).toBeGreaterThan(0);
  expect(screen.getByRole("heading", { name: "tauri-apps/tauri" })).toBeInTheDocument();
  expect(screen.getByText("description mentions 'desktop'")).toBeInTheDocument();
  expect(screen.getByText("Strong fit for desktop application research.")).toBeInTheDocument();
  expect(screen.getByText("Score 92%")).toBeInTheDocument();
});

test("opening repository details from the evidence panel passes its repository id to the caller", async () => {
  const user = userEvent.setup();
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue(semanticCandidatesPayload);
  const selectCandidate = vi.fn<(repositoryId: number) => void>();

  render(
    <AiFinderPanel
      embeddingConfigured
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={selectCandidate}
      repositoryCount={12}
    />,
  );

  await user.type(
    screen.getByRole("textbox", { name: "Describe the project you forgot" }),
    "desktop framework",
  );
  await user.click(screen.getByRole("button", { name: "Find project" }));
  await user.click(await screen.findByRole("button", { name: "Open repository details" }));

  expect(selectCandidate).toHaveBeenCalledWith(42);
});

test("shows the no-stars empty state without treating it as a failed search", async () => {
  render(
    <AiFinderPanel
      embeddingConfigured={false}
      isRuntimeAvailable
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
      repositoryCount={0}
    />,
  );

  expect(screen.getByText("Sync GitHub stars first")).toBeInTheDocument();
  expect(
    screen.getByText("AI Finder searches the repositories already synced to this machine."),
  ).toBeInTheDocument();
});

test("shows Chinese fallback note when query expansion was used", async () => {
  const user = userEvent.setup();
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue({
      search_mode: "semantic",
      query_expansion_used: true,
      expanded_query: "framework agnostic ui primitives components",
      candidates: semanticCandidatesPayload.candidates,
    });

  render(
    <AiFinderPanel
      embeddingConfigured
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  await user.type(screen.getByRole("textbox"), "无框架界面组件");
  await user.click(screen.getByRole("button", { name: /find project/i }));

  expect(
    await screen.findByText("English query expansion improved this Chinese search."),
  ).toBeInTheDocument();
});

test("renders zh-CN finder copy for desktop-only preview", async () => {
  await i18n.changeLanguage("zh-CN");

  render(
    <AiFinderPanel
      embeddingConfigured={false}
      isRuntimeAvailable={false}
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
      repositoryCount={0}
    />,
  );

  expect(
    screen.getByRole("textbox", {
      name: "\u63cf\u8ff0\u4f60\u5fd8\u8bb0\u7684\u9879\u76ee",
    }),
  ).toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "\u67e5\u627e\u9879\u76ee" }),
  ).toBeDisabled();
  expect(
    screen.getByText("AI \u627e\u9879\u76ee\u529f\u80fd\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002"),
  ).toBeInTheDocument();
});
