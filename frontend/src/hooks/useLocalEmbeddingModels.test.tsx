import { act, cleanup, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import type { LocalEmbeddingModelInstallProgressPayload } from "../types";
import { useLocalEmbeddingModels } from "./useLocalEmbeddingModels";

const apiMocks = vi.hoisted(() => ({
  deleteLocalEmbeddingModel: vi.fn(),
  getLocalEmbeddingModelInstallProgress: vi.fn(),
  getLocalEmbeddingModels: vi.fn(),
  getSettings: vi.fn(),
  saveSettings: vi.fn(),
  startModelDownload: vi.fn(),
}));

vi.mock("../lib/api", () => apiMocks);

beforeEach(() => {
  vi.useFakeTimers();
  apiMocks.getLocalEmbeddingModels.mockResolvedValue({
    provider: "local-fastembed",
    selected_model: null,
    cache_dir: "C:/cache",
    models: [],
  });
  apiMocks.startModelDownload.mockResolvedValue({
    job_id: "model-download:test",
    accepted: true,
    status: "running",
    message: "started",
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.clearAllMocks();
});

test("does not overlap local model progress polls", async () => {
  let resolveProgress!: (value: LocalEmbeddingModelInstallProgressPayload) => void;
  apiMocks.getLocalEmbeddingModelInstallProgress.mockImplementation(
    () =>
      new Promise<LocalEmbeddingModelInstallProgressPayload>((resolve) => {
        resolveProgress = resolve;
      }),
  );
  const onRefreshActivityCenter = vi.fn().mockResolvedValue(undefined);
  const onRefreshJobCenter = vi.fn().mockResolvedValue(undefined);
  const onSettingsChanged = vi.fn();
  const onStatusMessage = vi.fn();

  const { result } = renderHook(() =>
    useLocalEmbeddingModels({
      isDocumentVisible: true,
      isSettingsActive: true,
      onRefreshActivityCenter,
      onRefreshJobCenter,
      onSettingsChanged,
      onStatusMessage,
      tauriRuntime: true,
    }),
  );

  await act(async () => {
    await result.current.handleInstallLocalEmbeddingModel("test/model");
  });
  await act(async () => {
    await Promise.resolve();
  });
  expect(apiMocks.getLocalEmbeddingModelInstallProgress).toHaveBeenCalledTimes(1);

  await act(async () => {
    await vi.advanceTimersByTimeAsync(3_000);
  });
  expect(apiMocks.getLocalEmbeddingModelInstallProgress).toHaveBeenCalledTimes(1);

  resolveProgress({
    model_id: "test/model",
    installed: false,
    downloaded_bytes: 10,
    total_bytes: 100,
  });
  await act(async () => {
    await Promise.resolve();
    await vi.advanceTimersByTimeAsync(1_000);
  });
  expect(apiMocks.getLocalEmbeddingModelInstallProgress).toHaveBeenCalledTimes(2);
});

test("continues polling when installed-model refresh fails", async () => {
  const onRefreshActivityCenter = vi.fn().mockResolvedValue(undefined);
  const onRefreshJobCenter = vi.fn().mockResolvedValue(undefined);
  const onSettingsChanged = vi.fn();
  const onStatusMessage = vi.fn();
  apiMocks.getLocalEmbeddingModelInstallProgress.mockResolvedValue({
    model_id: "test/model",
    installed: true,
    downloaded_bytes: 100,
    total_bytes: 100,
  });
  apiMocks.getLocalEmbeddingModels
    .mockResolvedValueOnce({
      provider: "local-fastembed",
      selected_model: null,
      cache_dir: "C:/cache",
      models: [],
    })
    .mockRejectedValueOnce(new Error("temporary refresh failure"));

  const { result } = renderHook(() =>
    useLocalEmbeddingModels({
      isDocumentVisible: true,
      isSettingsActive: true,
      onRefreshActivityCenter,
      onRefreshJobCenter,
      onSettingsChanged,
      onStatusMessage,
      tauriRuntime: true,
    }),
  );
  await act(async () => {
    await result.current.handleInstallLocalEmbeddingModel("test/model");
    await Promise.resolve();
  });
  expect(apiMocks.getLocalEmbeddingModelInstallProgress).toHaveBeenCalledTimes(1);

  await act(async () => {
    await vi.advanceTimersByTimeAsync(1_000);
  });
  expect(apiMocks.getLocalEmbeddingModelInstallProgress).toHaveBeenCalledTimes(2);
});
