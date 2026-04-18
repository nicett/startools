import { invoke } from "@tauri-apps/api/core";
import type {
  AnalyzeRepositoryPayload,
  ChatTestPayload,
  DashboardPayload,
  GitHubLoginPayload,
  SaveSettingsInput,
  SettingsPayload,
  SyncStarsResult,
} from "../types";

export function hasTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function getDashboard(): Promise<DashboardPayload> {
  return invoke<DashboardPayload>("get_dashboard");
}

export function getSettings(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("get_settings");
}

export function saveSettings(input: SaveSettingsInput): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("save_settings", { input });
}

export function startGitHubLogin(): Promise<GitHubLoginPayload> {
  return invoke<GitHubLoginPayload>("start_github_login");
}

export function syncGitHubStars(): Promise<SyncStarsResult> {
  return invoke<SyncStarsResult>("sync_github_stars");
}

export function testChatModel(): Promise<ChatTestPayload> {
  return invoke<ChatTestPayload>("test_chat_model");
}

export function analyzeFirstStar(): Promise<AnalyzeRepositoryPayload> {
  return invoke<AnalyzeRepositoryPayload>("analyze_first_star");
}
