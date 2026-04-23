import { expect, test } from "vitest";

import { formatBytes, formatUnixTimestamp } from "../lib/formatters";

test("formats unix timestamp seconds in the local timezone", () => {
  const timestamp = 1_776_796_200;
  const expected = new Intl.DateTimeFormat("en-US", {
    dateStyle: "medium",
    timeStyle: "short",
  }).format(new Date(timestamp * 1000));

  expect(formatUnixTimestamp(timestamp, "en")).toBe(expected);
  expect(formatUnixTimestamp(timestamp, "en")).not.toBe("2026-04-21T18:30:00Z");
});

test("formats byte counts with compact binary units", () => {
  expect(formatBytes(0, "en")).toBe("0 B");
  expect(formatBytes(1536, "en")).toBe("1.5 KB");
});
