import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { AiFinderPanel } from "../components/AiFinderPanel";
import i18n from "../i18n";
import type { AiFinderInput, AiFinderPayload } from "../types";

const clarificationPayload: AiFinderPayload = {
  needs_clarification: true,
  clarification_question: "Should this prioritize desktop apps or web tooling?",
  candidates: [],
};

const candidatesPayload: AiFinderPayload = {
  needs_clarification: false,
  clarification_question: null,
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
      match_reasons: ["Targets desktop apps", "Uses web technology"],
      score: 0.92,
    },
  ],
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => {
  cleanup();
});

test("runs a query, asks for one clarification, then renders candidates", async () => {
  const user = userEvent.setup();
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValueOnce(clarificationPayload)
    .mockResolvedValueOnce(candidatesPayload);

  render(
    <AiFinderPanel
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={vi.fn()}
    />,
  );

  await user.type(
    screen.getByRole("textbox", { name: "Describe what you want to build or research" }),
    "I need a framework for a small desktop app",
  );
  await user.click(screen.getByRole("button", { name: "Find repositories" }));

  expect(runFinder).toHaveBeenCalledWith({
    query: "I need a framework for a small desktop app",
  });
  expect(
    await screen.findByText("Should this prioritize desktop apps or web tooling?"),
  ).toBeInTheDocument();

  await user.type(screen.getByRole("textbox", { name: "Clarification answer" }), "Desktop apps");
  await user.click(screen.getByRole("button", { name: "Continue search" }));

  expect(runFinder).toHaveBeenLastCalledWith({
    query: "I need a framework for a small desktop app",
    clarification_answer: "Desktop apps",
  });
  expect(await screen.findByRole("heading", { name: "tauri-apps/tauri" })).toBeInTheDocument();
  expect(screen.getByText("Targets desktop apps")).toBeInTheDocument();
  expect(screen.getByText("Uses web technology")).toBeInTheDocument();
  expect(screen.getByText("Score 92%")).toBeInTheDocument();
});

test("selecting an AI candidate passes its repository id to the caller", async () => {
  const user = userEvent.setup();
  const runFinder = vi
    .fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue(candidatesPayload);
  const selectCandidate = vi.fn<(repositoryId: number) => void>();

  render(
    <AiFinderPanel
      isRuntimeAvailable
      onRunFinder={runFinder}
      onSelectCandidate={selectCandidate}
    />,
  );

  await user.type(
    screen.getByRole("textbox", { name: "Describe what you want to build or research" }),
    "desktop framework",
  );
  await user.click(screen.getByRole("button", { name: "Find repositories" }));
  await user.click(await screen.findByRole("button", { name: "Open tauri-apps/tauri" }));

  expect(selectCandidate).toHaveBeenCalledWith(42);
});

test("renders zh-CN finder copy for desktop-only preview", async () => {
  await i18n.changeLanguage("zh-CN");

  render(
    <AiFinderPanel
      isRuntimeAvailable={false}
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
    />,
  );

  expect(
    screen.getByRole("textbox", {
      name: "\u63cf\u8ff0\u4f60\u60f3\u6784\u5efa\u6216\u7814\u7a76\u7684\u5185\u5bb9",
    }),
  ).toBeInTheDocument();
  expect(
    screen.getByRole("button", { name: "\u67e5\u627e\u4ed3\u5e93" }),
  ).toBeDisabled();
  expect(
    screen.getByText("AI \u627e\u9879\u76ee\u529f\u80fd\u4ec5\u5728 Tauri \u684c\u9762\u5e94\u7528\u4e2d\u53ef\u7528\u3002"),
  ).toBeInTheDocument();
});
