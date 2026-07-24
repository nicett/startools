import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { RepositoryListInput } from "../types";
import { useRepositoryBrowser } from "./useRepositoryBrowser";

const apiMocks = vi.hoisted(() => ({
  getRepositoryDetail: vi.fn(),
  listRepositories: vi.fn(),
}));

vi.mock("../lib/api", () => apiMocks);

beforeEach(() => {
  vi.useFakeTimers();
  apiMocks.listRepositories.mockResolvedValue({ total: 0, repositories: [] });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.clearAllMocks();
});

test("debounces repository query changes and requests only the latest value", async () => {
  const { result } = renderHook(() =>
    useRepositoryBrowser({
      isBrowseActive: true,
      runtimeUnavailableMessage: "Unavailable",
      tauriRuntime: true,
    }),
  );
  await act(async () => {
    await Promise.resolve();
  });
  expect(apiMocks.listRepositories).toHaveBeenCalledTimes(1);

  const input = (query: string): RepositoryListInput => ({
    query,
    analysis_status: "all",
    languages: [],
    topics: [],
    archived: null,
    sort: "default",
  });
  act(() => {
    result.current.handleBrowseInputChange(input("r"));
    result.current.handleBrowseInputChange(input("ru"));
    result.current.handleBrowseInputChange(input("rust"));
  });

  await act(async () => {
    await vi.advanceTimersByTimeAsync(249);
  });
  expect(apiMocks.listRepositories).toHaveBeenCalledTimes(1);

  await act(async () => {
    await vi.advanceTimersByTimeAsync(1);
  });
  expect(apiMocks.listRepositories).toHaveBeenCalledTimes(2);
  expect(apiMocks.listRepositories).toHaveBeenLastCalledWith(
    expect.objectContaining({ query: "rust" }),
  );
});
