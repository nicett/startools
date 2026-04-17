import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { SearchResults } from "../components/SearchResults";

test("renders repository and collection results with match source", () => {
  render(
    <SearchResults
      results={[
        {
          id: "collection-1",
          entityType: "collection",
          title: "Rust Desktop Apps",
          summary: "Tauri projects",
          matchSource: "collection_summary",
        },
        {
          id: "repo-1",
          entityType: "repository",
          title: "tauri",
          summary: "Desktop framework",
          matchSource: "repo_analysis_summary",
        },
      ]}
    />,
  );

  expect(screen.getByText("Rust Desktop Apps")).toBeInTheDocument();
  expect(screen.getByText("Collection summary")).toBeInTheDocument();
  expect(screen.getByText("AI analysis")).toBeInTheDocument();
});

test("renders the empty search state", () => {
  render(<SearchResults results={[]} />);

  expect(screen.getByText("No semantic search results yet.")).toBeInTheDocument();
});
