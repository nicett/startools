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
