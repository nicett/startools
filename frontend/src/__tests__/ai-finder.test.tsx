import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { AiFinderPanel } from "../components/AiFinderPanel";
import i18n from "../i18n";
import type { AiFinderInput, AiFinderPayload, EmbeddingSearchPayload } from "../types";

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

const activeSearchReady: EmbeddingSearchPayload = {
  desired_provider: "local-fastembed",
  desired_model: "intfloat/multilingual-e5-small",
  active_provider: "local-fastembed",
  active_model: "intfloat/multilingual-e5-small",
  desired_index: {
    status: "completed",
    embedding_provider: "local-fastembed",
    embedding_model: "intfloat/multilingual-e5-small",
    indexed_repositories: 12,
    total_repositories: 12,
    last_error: null,
  },
  active_index: {
    status: "completed",
    embedding_provider: "local-fastembed",
    embedding_model: "intfloat/multilingual-e5-small",
    indexed_repositories: 12,
    total_repositories: 12,
    last_error: null,
  },
  active_search_available: true,
  search_provider: "local-fastembed",
  search_model: "intfloat/multilingual-e5-small",
  search_unavailable_reason: null,
  pending_promotion: false,
};

const activeIndexBuilding: EmbeddingSearchPayload = {
  ...activeSearchReady,
  active_index: {
    status: "running",
    embedding_provider: "local-fastembed",
    embedding_model: "intfloat/multilingual-e5-small",
    indexed_repositories: 4,
    total_repositories: 10,
    last_error: null,
  },
  active_search_available: false,
  search_provider: null,
  search_model: null,
  search_unavailable_reason: "active_index_building",
};

const activeModelNotInstalled: EmbeddingSearchPayload = {
  ...activeSearchReady,
  active_search_available: false,
  search_provider: null,
  search_model: null,
  search_unavailable_reason: "active_model_not_installed",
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
      localEmbeddingReady
      localEmbeddingSelected={false}
      embeddingSearch={activeSearchReady}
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
    locale: "en",
  });
  expect(await screen.findByText("Semantic match: Rust desktop framework")).toBeInTheDocument();
  expect(screen.getAllByText("Semantic retrieval mode").length).toBeGreaterThan(0);
  expect(
    screen.getByText("Current search model: intfloat/multilingual-e5-small"),
  ).toBeInTheDocument();
  expect(screen.getByRole("heading", { name: "tauri-apps/tauri" })).toBeInTheDocument();
  expect(screen.getByText("description mentions 'desktop'")).toBeInTheDocument();
  expect(screen.getByText("Strong fit for desktop application research.")).toBeInTheDocument();
  expect(screen.getByText("Score 92%")).toBeInTheDocument();
});

test("disables AI Finder when active search index is building", () => {
  const runFinder = vi.fn<(input: AiFinderInput) => Promise<AiFinderPayload>>();

  render(
    <AiFinderPanel
      embeddingConfigured
      localEmbeddingReady
      localEmbeddingSelected={false}
      vectorIndexStatus="rebuilding"
      vectorIndexLabel="4 / 10"
      embeddingSearch={activeIndexBuilding}
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  expect(screen.getByRole("button", { name: "Find project" })).toBeDisabled();
  expect(screen.queryByText(/Basic retrieval mode/i)).not.toBeInTheDocument();
  expect(
    screen.getByText(/AI search is unavailable: the active vector index is still building/i),
  ).toBeInTheDocument();
});

test("normalizes the submitted locale to the supported app locale boundary", async () => {
  const user = userEvent.setup();
  await i18n.changeLanguage("en");
  const originalLanguage = i18n.language;
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue(semanticCandidatesPayload);

  Object.defineProperty(i18n, "language", {
    configurable: true,
    value: "zh",
  });

  try {
    render(
      <AiFinderPanel
        embeddingConfigured
        localEmbeddingReady
        localEmbeddingSelected={false}
        embeddingSearch={activeSearchReady}
        isRuntimeAvailable
        onRunFinder={runFinder}
        onSelectCandidate={vi.fn()}
        repositoryCount={12}
      />,
    );

    await user.type(screen.getByRole("textbox"), "desktop framework");
    await user.click(screen.getByRole("button", { name: "Find project" }));

    expect(runFinder).toHaveBeenCalledWith({
      query: "desktop framework",
      locale: "zh-CN",
    });
  } finally {
    Object.defineProperty(i18n, "language", {
      configurable: true,
      value: originalLanguage,
    });
  }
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
      localEmbeddingReady
      localEmbeddingSelected={false}
      embeddingSearch={activeSearchReady}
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
      localEmbeddingReady={false}
      localEmbeddingSelected={false}
      embeddingSearch={activeSearchReady}
      isRuntimeAvailable
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
      repositoryCount={0}
    />,
  );

  expect(screen.getByText("Sync GitHub stars first")).toBeInTheDocument();
  expect(
    screen.getByText("AI Search searches the repositories already synced to this machine."),
  ).toBeInTheDocument();
});

test("shows the minimal fallback note only when query expansion was used", async () => {
  const user = userEvent.setup();
  await i18n.changeLanguage("zh-CN");
  const query = "\u65e0\u6846\u67b6 AI \u7ec4\u4ef6";
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue({
      search_mode: "semantic",
      query_expansion_used: true,
      expanded_query: "framework agnostic ui primitives components",
      primary_path_locale: "zh-CN",
      candidates: semanticCandidatesPayload.candidates,
    });

  render(
    <AiFinderPanel
      embeddingConfigured
      localEmbeddingReady
      localEmbeddingSelected={false}
      embeddingSearch={activeSearchReady}
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  await user.type(screen.getByRole("textbox"), query);
  await user.click(
    screen.getByRole("button", { name: "\u67e5\u627e\u9879\u76ee" }),
  );

  expect(runFinder).toHaveBeenCalledWith({
    query,
    locale: "zh-CN",
  });
  expect(
    await screen.findByText("\u82f1\u6587\u67e5\u8be2\u6269\u5c55\u63d0\u5347\u4e86\u8fd9\u6b21\u4e2d\u6587\u641c\u7d22\u7684\u53ec\u56de\u6548\u679c\u3002"),
  ).toBeInTheDocument();
});

test("hides the fallback note when semantic search returns direct matches", async () => {
  const user = userEvent.setup();
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue({
      search_mode: "semantic",
      query_expansion_used: false,
      expanded_query: null,
      primary_path_locale: "en",
      candidates: semanticCandidatesPayload.candidates,
    });

  render(
    <AiFinderPanel
      embeddingConfigured
      localEmbeddingReady
      localEmbeddingSelected={false}
      embeddingSearch={activeSearchReady}
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  await user.type(screen.getByRole("textbox"), "desktop framework");
  await user.click(screen.getByRole("button", { name: "Find project" }));

  expect(await screen.findByText("Semantic match: Rust desktop framework")).toBeInTheDocument();
  expect(screen.queryByText("English query expansion improved this Chinese search.")).toBeNull();
});

test("hides the fallback note when fallback ran on a non-Chinese primary path", async () => {
  const user = userEvent.setup();
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue({
      search_mode: "semantic",
      query_expansion_used: true,
      expanded_query: "framework agnostic ui primitives components",
      primary_path_locale: "en",
      candidates: semanticCandidatesPayload.candidates,
    });

  render(
    <AiFinderPanel
      embeddingConfigured
      localEmbeddingReady
      localEmbeddingSelected={false}
      embeddingSearch={activeSearchReady}
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  await user.type(screen.getByRole("textbox"), "ui primitives");
  await user.click(screen.getByRole("button", { name: "Find project" }));

  expect(await screen.findByText("Semantic match: Rust desktop framework")).toBeInTheDocument();
  expect(screen.queryByText("English query expansion improved this Chinese search.")).toBeNull();
});

test("renders zh-CN finder copy for desktop-only preview", async () => {
  await i18n.changeLanguage("zh-CN");

  render(
    <AiFinderPanel
      embeddingConfigured={false}
      localEmbeddingReady={false}
      localEmbeddingSelected={false}
      embeddingSearch={activeSearchReady}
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

test("shows local model install guidance when local semantic search is selected but not installed", async () => {
  render(
    <AiFinderPanel
      embeddingConfigured
      localEmbeddingReady={false}
      localEmbeddingSelected
      embeddingSearch={activeModelNotInstalled}
      isRuntimeAvailable
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  expect(
    screen.getByText(/AI search is unavailable: the active local embedding model is not installed/i),
  ).toBeInTheDocument();
  expect(screen.queryByText("Basic retrieval mode")).not.toBeInTheDocument();
});
