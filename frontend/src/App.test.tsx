import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import App from "./App";

describe("App", () => {
  it("renders the StarTools shell", () => {
    render(<App />);

    expect(screen.getByRole("heading", { name: "StarTools" })).toBeInTheDocument();
    expect(screen.getByText("Generating AI collections")).toBeInTheDocument();
  });
});
