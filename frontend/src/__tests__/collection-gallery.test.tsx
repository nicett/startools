import { render, screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { CollectionGallery } from "../components/CollectionGallery";
import type { CollectionSummary } from "../types";

describe("CollectionGallery", () => {
  test("renders empty analysis state", () => {
    render(<CollectionGallery collections={[]} isAnalyzing={true} />);

    expect(screen.getByText("Generating AI collections")).toBeInTheDocument();
    expect(
      screen.getByText("StarTools is syncing repositories and preparing AI-generated knowledge groups."),
    ).toBeInTheDocument();
  });

  test("renders empty complete state", () => {
    render(<CollectionGallery collections={[]} isAnalyzing={false} />);

    expect(screen.getByText("No AI collections yet")).toBeInTheDocument();
    expect(screen.getByText("Nothing generated yet. Run repository analysis to create your first group."))
      .toBeInTheDocument();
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
    expect(screen.getByText("12 repos")).toBeInTheDocument();
    expect(screen.getByText("Generated from your starred repositories.")).toBeInTheDocument();
    expect(screen.getByRole("list", { name: "Core technologies" })).toBeInTheDocument();
    expect(screen.getByText("Updated 2026-04-17")).toBeInTheDocument();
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

    expect(screen.getByText("Collections will update as analysis continues.")).toBeInTheDocument();
  });
});
