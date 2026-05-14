import { useState } from "react";

import { saveSettings, testChatModel } from "../lib/api";
import { getErrorMessage } from "../lib/errors";
import type { SaveSettingsInput, SettingsPayload } from "../types";

type MessageDescriptor = {
  key: string;
  values?: Record<string, number | string>;
};

type StatusMessage = MessageDescriptor | string | null;

type UseAiSettingsActionsInput = {
  onCurrentStage: (message: MessageDescriptor) => void;
  onRefreshActivityCenter: () => Promise<unknown>;
  onSettingsChanged: (settings: SettingsPayload) => void;
  onStatusMessage: (message: StatusMessage) => void;
  tauriRuntime: boolean;
};

export function useAiSettingsActions({
  onCurrentStage,
  onRefreshActivityCenter,
  onSettingsChanged,
  onStatusMessage,
  tauriRuntime,
}: UseAiSettingsActionsInput) {
  const [isSavingAiSettings, setIsSavingAiSettings] = useState(false);
  const [isTestingChat, setIsTestingChat] = useState(false);

  async function handleSaveAiSettings(input: SaveSettingsInput) {
    if (!tauriRuntime) {
      onStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    setIsSavingAiSettings(true);
    onCurrentStage({ key: "app.savingAiSettings" });
    onStatusMessage(null);
    try {
      const nextSettings = await saveSettings(input);
      onSettingsChanged(nextSettings);
      void onRefreshActivityCenter();
      onCurrentStage({ key: "app.aiSettingsSaved" });
    } catch (error) {
      onStatusMessage(getErrorMessage(error));
    } finally {
      setIsSavingAiSettings(false);
    }
  }

  async function handleTestChatConnection() {
    if (!tauriRuntime) {
      onStatusMessage({ key: "app.syncDesktopOnly" });
      return;
    }

    setIsTestingChat(true);
    onCurrentStage({ key: "app.testingChatConnection" });
    onStatusMessage(null);
    try {
      const result = await testChatModel();
      onCurrentStage({
        key: "app.chatConnectionSucceeded",
        values: {
          provider: result.provider,
          model: result.model,
        },
      });
    } catch (error) {
      onCurrentStage({ key: "app.chatConnectionFailed" });
      onStatusMessage(getErrorMessage(error));
    } finally {
      setIsTestingChat(false);
    }
  }

  return {
    handleSaveAiSettings,
    handleTestChatConnection,
    isSavingAiSettings,
    isTestingChat,
  };
}
