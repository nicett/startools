import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { ProgressPanel } from "../components/ProgressPanel";

test("renders token and cost progress", () => {
  render(
    <ProgressPanel
      currentStage="Analyzing repositories"
      totalTokens={1500}
      estimatedCostUsd={0.006}
      failedTasksCount={2}
    />,
  );

  expect(screen.getByText("Analyzing repositories")).toBeInTheDocument();
  expect(screen.getByText("1,500")).toBeInTheDocument();
  expect(screen.getByText("$0.0060")).toBeInTheDocument();
});
