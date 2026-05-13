import { expect, test } from "vitest";

import { getErrorMessage } from "./errors";

test("extracts user-facing messages from common thrown values", () => {
  expect(getErrorMessage("plain failure")).toBe("plain failure");
  expect(getErrorMessage(new Error("error failure"))).toBe("error failure");
  expect(getErrorMessage({ message: "object failure" })).toBe("object failure");
  expect(getErrorMessage({ message: "   " })).toBe("An unexpected error occurred.");
  expect(getErrorMessage(null)).toBe("An unexpected error occurred.");
});
