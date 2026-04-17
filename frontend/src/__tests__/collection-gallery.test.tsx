import { render, screen } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import { CollectionGallery } from "../components/CollectionGallery";
import type { CollectionSummary } from "../types";

describe("CollectionGallery", () => {
  test("renders empty analysis state", () => {
    render(<CollectionGallery collections={[]} isAnalyzing={true} />);

    expect(screen.getByText("Generating AI collections")).toBeInTheDocument();
  });

  test("renders collection cards", () => {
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
  });
});
