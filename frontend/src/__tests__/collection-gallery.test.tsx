import { render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, test } from "vitest";

import { CollectionGallery } from "../components/CollectionGallery";
import i18n from "../i18n";
import type { CollectionSummary } from "../types";

beforeEach(async () => {
  await i18n.changeLanguage("zh-CN");
});

describe("CollectionGallery", () => {
  test("renders empty analysis state", () => {
    render(<CollectionGallery collections={[]} isAnalyzing={true} />);

    expect(screen.getByText("正在生成 AI 合集")).toBeInTheDocument();
    expect(
      screen.getByText("StarTools 正在同步仓库，并准备 AI 生成的知识分组。"),
    ).toBeInTheDocument();
  });

  test("renders empty complete state", () => {
    render(<CollectionGallery collections={[]} isAnalyzing={false} />);

    expect(screen.getByText("尚无 AI 合集")).toBeInTheDocument();
    expect(
      screen.getByText("目前还没有生成内容。运行仓库分析后即可创建你的第一个分组。"),
    ).toBeInTheDocument();
  });

  test("renders collection cards and complete status copy", () => {
    const collections: CollectionSummary[] = [
      {
        id: 1,
        title: "Rust Desktop Apps",
        description: "Projects for building desktop apps with Rust.",
        repositoryCount: 12,
        coreTechnologies: ["Rust", "Tauri"],
        bestFor: "Desktop app development",
        riskSignal: "Low",
        updatedAt: "2026-04-17",
      },
    ];

    render(<CollectionGallery collections={collections} isAnalyzing={false} />);

    expect(screen.getByText("Rust Desktop Apps")).toBeInTheDocument();
    expect(screen.getByText("12 个仓库")).toBeInTheDocument();
    expect(screen.getByText("基于你的 Star 仓库生成。")).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "核心技术" })).toBeInTheDocument();
    expect(screen.getByText("更新于 2026-04-17")).toBeInTheDocument();
    expect(screen.getByText("适合场景")).toBeInTheDocument();
    expect(screen.getByText("风险")).toBeInTheDocument();
  });

  test("renders analyzing status copy when collections already exist", () => {
    const collections: CollectionSummary[] = [
      {
        id: 1,
        title: "Rust Desktop Apps",
        description: "Projects for building desktop apps with Rust.",
        repositoryCount: 12,
        coreTechnologies: ["Rust", "Tauri"],
        bestFor: "Desktop app development",
        riskSignal: "Low",
        updatedAt: "2026-04-17",
      },
    ];

    render(<CollectionGallery collections={collections} isAnalyzing={true} />);

    expect(screen.getByText("分析继续进行时，合集会持续更新。")).toBeInTheDocument();
  });
});
