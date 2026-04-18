import { render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import { ProgressPanel } from "../components/ProgressPanel";
import i18n from "../i18n";

beforeEach(async () => {
  await i18n.changeLanguage("zh-CN");
});

test("renders token and cost progress", () => {
  render(
    <ProgressPanel
      currentStage="Analyzing repositories"
      repositoriesCount={699}
      totalTokens={1500}
      estimatedCostUsd={0.006}
      failedTasksCount={2}
    />,
  );

  expect(screen.getByText("Analyzing repositories")).toBeInTheDocument();
  expect(screen.getByText("阶段")).toBeInTheDocument();
  expect(screen.getByText("已标星仓库")).toBeInTheDocument();
  expect(screen.getByText("Tokens")).toBeInTheDocument();
  expect(screen.getByText("预估费用")).toBeInTheDocument();
  expect(screen.getByText("失败任务")).toBeInTheDocument();
  expect(screen.getByText("699")).toBeInTheDocument();
  expect(screen.getByText("1,500")).toBeInTheDocument();
  expect(screen.getByText("$0.0060")).toBeInTheDocument();
});
