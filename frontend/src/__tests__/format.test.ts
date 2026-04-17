import { expect, test } from "vitest";

import { formatTokens, formatUsd } from "../lib/format";

test("formats token counts with thousands separators", () => {
  expect(formatTokens(12500)).toBe("12,500");
});

test("formats usd values with currency style and four decimal places", () => {
  expect(formatUsd(0.006)).toBe("$0.0060");
});
