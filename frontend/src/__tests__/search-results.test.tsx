import { render, screen } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";

import i18n from "../i18n";
import { SearchResults } from "../components/SearchResults";

beforeEach(async () => {
  await i18n.changeLanguage("zh-CN");
});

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
  expect(screen.getByText("合集摘要")).toBeInTheDocument();
  expect(screen.getByText("AI 分析")).toBeInTheDocument();
  expect(screen.getByText("合集")).toBeInTheDocument();
  expect(screen.getByText("仓库")).toBeInTheDocument();
});

test("renders the empty search state", () => {
  render(<SearchResults results={[]} />);

  expect(screen.getByText("暂无语义搜索结果。")).toBeInTheDocument();
});
