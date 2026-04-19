import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import "../../src/i18n";
import i18n from "../i18n";
import { RepositoryBrowser } from "./RepositoryBrowser";

describe("RepositoryBrowser date filters", () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(async () => {
    await i18n.changeLanguage("en");
  });

  it("emits ISO date filters for starred and recently active inputs", () => {
    const onInputChange = vi.fn();

    render(
      <RepositoryBrowser
        repositories={[]}
        total={0}
        onInputChange={onInputChange}
        onOpenRepository={() => undefined}
      />,
    );

    fireEvent.change(screen.getByLabelText("Starred from"), {
      target: { value: "2026-04-01" },
    });
    fireEvent.change(screen.getByLabelText("Starred to"), {
      target: { value: "2026-04-30" },
    });
    fireEvent.change(screen.getByLabelText("Active since"), {
      target: { value: "2026-04-10" },
    });

    expect(onInputChange).toHaveBeenLastCalledWith({
      query: null,
      analysis_status: "all",
      languages: [],
      topics: [],
      starred_from: "2026-04-01T00:00:00Z",
      starred_to: "2026-04-30T23:59:59Z",
      pushed_after: "2026-04-10T00:00:00Z",
      archived: null,
      sort: "default",
    });
  });

  it("clears date filters through the active filter bar", async () => {
    const user = userEvent.setup();
    const onInputChange = vi.fn();

    render(
      <RepositoryBrowser
        repositories={[]}
        total={0}
        onInputChange={onInputChange}
        onOpenRepository={() => undefined}
      />,
    );

    fireEvent.change(screen.getByLabelText("Starred from"), {
      target: { value: "2026-04-01" },
    });
    fireEvent.change(screen.getByLabelText("Starred to"), {
      target: { value: "2026-04-30" },
    });
    fireEvent.change(screen.getByLabelText("Active since"), {
      target: { value: "2026-04-10" },
    });

    await user.click(screen.getByRole("button", { name: "Clear all" }));

    expect(onInputChange).toHaveBeenLastCalledWith({
      query: null,
      analysis_status: "all",
      languages: [],
      topics: [],
      starred_from: null,
      starred_to: null,
      pushed_after: null,
      archived: null,
      sort: "default",
    });
    expect(screen.getByLabelText("Starred from")).toHaveValue("");
    expect(screen.getByLabelText("Starred to")).toHaveValue("");
    expect(screen.getByLabelText("Active since")).toHaveValue("");
  });
});
