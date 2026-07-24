import { useEffect, useState } from "react";

import {
  deleteLocalEmbeddingModel,
  getLocalEmbeddingModelInstallProgress,
  getLocalEmbeddingModels,
  getSettings,
  saveSettings,
  startModelDownload,
} from "../lib/api";
import { getErrorMessage } from "../lib/errors";
import type {
  LocalEmbeddingModelInstallProgressPayload,
  LocalEmbeddingModelsPayload,
  SettingsPayload,
} from "../types";

type UseLocalEmbeddingModelsInput = {
  isDocumentVisible: boolean;
  isSettingsActive: boolean;
  onRefreshActivityCenter: () => Promise<unknown>;
  onRefreshJobCenter: () => Promise<unknown>;
  onSettingsChanged: (settings: SettingsPayload) => void;
  onStatusMessage: (message: string) => void;
  tauriRuntime: boolean;
};

export function useLocalEmbeddingModels({
  isDocumentVisible,
  isSettingsActive,
  onRefreshActivityCenter,
  onRefreshJobCenter,
  onSettingsChanged,
  onStatusMessage,
  tauriRuntime,
}: UseLocalEmbeddingModelsInput) {
  const [localEmbeddingModels, setLocalEmbeddingModels] =
    useState<LocalEmbeddingModelsPayload | null>(null);
  const [isInstallingLocalEmbeddingModel, setIsInstallingLocalEmbeddingModel] = useState(false);
  const [installingLocalEmbeddingModelId, setInstallingLocalEmbeddingModelId] = useState<
    string | null
  >(null);
  const [deletingLocalEmbeddingModelId, setDeletingLocalEmbeddingModelId] = useState<
    string | null
  >(null);
  const [localEmbeddingInstallProgress, setLocalEmbeddingInstallProgress] =
    useState<LocalEmbeddingModelInstallProgressPayload | null>(null);
  const [
    localEmbeddingInstallSpeedBytesPerSecond,
    setLocalEmbeddingInstallSpeedBytesPerSecond,
  ] = useState<number | null>(null);

  useEffect(() => {
    if (!isSettingsActive) {
      return;
    }

    if (!tauriRuntime) {
      setLocalEmbeddingModels(null);
      setIsInstallingLocalEmbeddingModel(false);
      setInstallingLocalEmbeddingModelId(null);
      setLocalEmbeddingInstallProgress(null);
      setLocalEmbeddingInstallSpeedBytesPerSecond(null);
      return;
    }

    let cancelled = false;

    void (async () => {
      try {
        const payload = await getLocalEmbeddingModels();
        if (!cancelled) {
          setLocalEmbeddingModels(payload);
        }
      } catch {
        if (!cancelled) {
          setLocalEmbeddingModels(null);
        }
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [isSettingsActive, tauriRuntime]);

  useEffect(() => {
    if (!tauriRuntime || !installingLocalEmbeddingModelId || !isDocumentVisible) {
      return;
    }

    let cancelled = false;
    const modelId = installingLocalEmbeddingModelId;
    let lastSample: { bytes: number; timestamp: number } | null = null;
    let timeoutId: number | null = null;

    async function pollInstallProgress() {
      let completed = false;
      try {
        const progress = await getLocalEmbeddingModelInstallProgress(modelId);
        if (cancelled) {
          return;
        }

        const now = Date.now();
        if (lastSample) {
          const elapsedSeconds = Math.max((now - lastSample.timestamp) / 1000, 0.001);
          setLocalEmbeddingInstallSpeedBytesPerSecond(
            Math.max(0, (progress.downloaded_bytes - lastSample.bytes) / elapsedSeconds),
          );
        }
        lastSample = {
          bytes: progress.downloaded_bytes,
          timestamp: now,
        };

        setLocalEmbeddingInstallProgress(progress);
        setLocalEmbeddingModels((current) =>
          current
            ? {
                ...current,
                models: current.models.map((model) =>
                  model.id === progress.model_id
                    ? {
                        ...model,
                        downloaded_bytes: progress.downloaded_bytes,
                        total_bytes: progress.total_bytes,
                        installed: progress.installed,
                      }
                    : model,
                ),
              }
            : current,
        );

        if (progress.installed) {
          const modelsPayload = await getLocalEmbeddingModels();
          await saveSettings({
            embedding_provider: "local-fastembed",
            embedding_model: progress.model_id,
          });
          const nextSettings = await getSettings();
          if (cancelled) {
            return;
          }
          completed = true;
          setLocalEmbeddingModels(modelsPayload);
          onSettingsChanged(nextSettings);
          setIsInstallingLocalEmbeddingModel(false);
          setInstallingLocalEmbeddingModelId(null);
          setLocalEmbeddingInstallProgress(null);
          setLocalEmbeddingInstallSpeedBytesPerSecond(null);
        }
      } catch {
        if (!cancelled) {
          setLocalEmbeddingInstallSpeedBytesPerSecond(null);
        }
      } finally {
        if (!cancelled && !completed) {
          timeoutId = window.setTimeout(() => {
            void pollInstallProgress();
          }, 1000);
        }
      }
    }

    void pollInstallProgress();

    return () => {
      cancelled = true;
      if (timeoutId !== null) {
        window.clearTimeout(timeoutId);
      }
    };
  }, [installingLocalEmbeddingModelId, isDocumentVisible, onSettingsChanged, tauriRuntime]);

  async function handleInstallLocalEmbeddingModel(modelId: string) {
    if (!tauriRuntime) {
      return;
    }

    setIsInstallingLocalEmbeddingModel(true);
    setInstallingLocalEmbeddingModelId(modelId);
    setLocalEmbeddingInstallProgress({
      model_id: modelId,
      installed: false,
      total_bytes: localEmbeddingModels?.models.find((model) => model.id === modelId)?.total_bytes ?? null,
      downloaded_bytes:
        localEmbeddingModels?.models.find((model) => model.id === modelId)?.downloaded_bytes ?? 0,
    });
    setLocalEmbeddingInstallSpeedBytesPerSecond(null);
    try {
      await startModelDownload(modelId);
      await Promise.all([onRefreshJobCenter(), onRefreshActivityCenter()]);
    } catch (error) {
      onStatusMessage(getErrorMessage(error));
      setIsInstallingLocalEmbeddingModel(false);
      setInstallingLocalEmbeddingModelId(null);
      setLocalEmbeddingInstallProgress(null);
      setLocalEmbeddingInstallSpeedBytesPerSecond(null);
    }
  }

  async function handleDeleteLocalEmbeddingModel(modelId: string) {
    if (!tauriRuntime) {
      return;
    }

    setDeletingLocalEmbeddingModelId(modelId);
    setLocalEmbeddingInstallProgress(null);
    setLocalEmbeddingInstallSpeedBytesPerSecond(null);
    try {
      const modelsPayload = await deleteLocalEmbeddingModel(modelId);
      const nextSettings = await getSettings();
      setLocalEmbeddingModels(modelsPayload);
      onSettingsChanged(nextSettings);
    } catch (error) {
      onStatusMessage(getErrorMessage(error));
    } finally {
      setDeletingLocalEmbeddingModelId(null);
    }
  }

  return {
    deletingLocalEmbeddingModelId,
    handleDeleteLocalEmbeddingModel,
    handleInstallLocalEmbeddingModel,
    installingLocalEmbeddingModelId,
    isInstallingLocalEmbeddingModel,
    localEmbeddingInstallProgress,
    localEmbeddingInstallSpeedBytesPerSecond,
    localEmbeddingModels,
  };
}
