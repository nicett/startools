import { expect, test } from "vitest";

import { getErrorKind, getErrorMessage } from "./errors";

test("extracts user-facing messages from common thrown values", () => {
  expect(getErrorMessage("plain failure")).toBe("plain failure");
  expect(getErrorMessage(new Error("error failure"))).toBe("error failure");
  expect(getErrorMessage({ message: "object failure" })).toBe("object failure");
  expect(getErrorMessage({ message: "   " })).toBe("An unexpected error occurred.");
  expect(getErrorMessage(null)).toBe("An unexpected error occurred.");
});

test("extracts only string command error kinds", () => {
  expect(getErrorKind({ kind: "github_login_network" })).toBe("github_login_network");
  expect(getErrorKind({ kind: 42 })).toBeNull();
  expect(getErrorKind(new Error("failure"))).toBeNull();
  expect(getErrorKind(null)).toBeNull();
});
