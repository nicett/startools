import { expect, test } from "@playwright/test";

test("renders the login workflow and reports desktop-only actions", async ({ page }) => {
  const pageErrors: Error[] = [];
  page.on("pageerror", (error) => pageErrors.push(error));

  await page.goto("/");
  await expect(page.getByRole("heading", { level: 1, name: "StarTools" })).toBeVisible();

  const language = page.getByRole("combobox");
  await language.selectOption("en");
  const loginButton = page.getByRole("button", { name: "Continue with GitHub" });
  await expect(loginButton).toBeEnabled();
  await loginButton.click();

  await expect(
    page.getByText("GitHub sign-in is only available in the Tauri desktop app."),
  ).toBeVisible();
  expect(pageErrors).toEqual([]);
});
