import { render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { ErrorBoundary } from "../components/ErrorBoundary";

function ThrowingChild() {
  throw new Error("render failed");
  return null;
}

afterEach(() => {
  vi.restoreAllMocks();
});

test("renders fallback content when a child throws during render", () => {
  vi.spyOn(console, "error").mockImplementation(() => undefined);

  render(
    <ErrorBoundary fallback={<div role="alert">Recovered from render failure</div>}>
      <ThrowingChild />
    </ErrorBoundary>,
  );

  expect(screen.getByRole("alert")).toHaveTextContent("Recovered from render failure");
});
