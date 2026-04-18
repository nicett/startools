import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it } from "vitest";

import App from "./App";
import i18n from "./i18n";

describe("App home shell", () => {
  afterEach(() => {
    cleanup();
  });

  beforeEach(async () => {
    window.localStorage.setItem("startools.locale", "en");
    await i18n.changeLanguage("en");
  });

  it("defaults to AI mode on the home shell", () => {
    render(<App />);

    expect(
      screen.getByRole("button", { name: "AI Find Project" }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByText("AI finder is coming next.")).toBeInTheDocument();
    expect(
      screen.getByText("This shell keeps the home screen ready for the guided finder flow."),
    ).toBeInTheDocument();
  });

  it("keeps settings hidden until opened from the shell", async () => {
    const user = userEvent.setup();

    render(<App />);

    expect(screen.queryByRole("heading", { name: "Settings" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Settings" }));

    expect(screen.getByRole("heading", { name: "Settings" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save AI Settings" })).toBeInTheDocument();
  });

  it("still allows locale switching from the top bar and settings view", async () => {
    const user = userEvent.setup();

    render(<App />);

    await user.click(screen.getByRole("button", { name: "\u7b80\u4f53\u4e2d\u6587" }));
    await user.click(screen.getByRole("button", { name: "\u8bbe\u7f6e" }));

    expect(
      screen.getByRole("heading", { name: "\u8bbe\u7f6e" }),
    ).toBeInTheDocument();
    expect(
      screen.getByRole("button", { name: "AI \u627e\u9879\u76ee" }),
    ).toHaveAttribute("aria-pressed", "true");
    expect(
      screen.getByText("AI \u627e\u9879\u76ee\u529f\u80fd\u5373\u5c06\u63a5\u5165\u3002"),
    ).toBeInTheDocument();
  });
});
