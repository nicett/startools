import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";

import { SettingsPage } from "../components/SettingsPage";

test("renders local credentials notice", () => {
  render(
    <SettingsPage
      settings={{
        github_configured: false,
        chat_model: null,
        embedding_model: null,
        local_credentials_notice: "Credentials are stored locally on this machine.",
      }}
    />,
  );

  expect(screen.getByText(/stored locally/)).toBeInTheDocument();
});

test("renders configured model values", () => {
  render(
    <SettingsPage
      settings={{
        github_configured: true,
        chat_model: "gpt-5-mini",
        embedding_model: "text-embedding-3-large",
        local_credentials_notice: "Credentials are stored locally on this machine.",
      }}
    />,
  );

  expect(screen.getByText("Configured")).toBeInTheDocument();
  expect(screen.getByText("gpt-5-mini")).toBeInTheDocument();
  expect(screen.getByText("text-embedding-3-large")).toBeInTheDocument();
});
