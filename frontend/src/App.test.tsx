import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("renders the StarTools shell with a truthful empty collections state", () => {
    render(<App />);

    expect(screen.getByRole("heading", { name: "StarTools" })).toBeInTheDocument();
    expect(screen.getByText("No AI collections yet")).toBeInTheDocument();
    expect(
      screen.getByText("Nothing generated yet. Run repository analysis to create your first group."),
    ).toBeInTheDocument();
    expect(screen.queryByText("Generating AI collections")).not.toBeInTheDocument();
  });
});
