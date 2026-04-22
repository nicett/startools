import { invoke } from "@tauri-apps/api/core";
import type {
  AiFinderInput,
  AiFinderPayload,
  AnalyzeRepositoryPayload,
  ChatTestPayload,
  DashboardPayload,
  GitHubLoginPayload,
  RepositoryDetailPayload,
  RepositoryListInput,
  RepositoryListPayload,
  SaveSettingsInput,
  SettingsPayload,
  SyncCenterPayload,
  SyncRequestPayload,
  SyncStarsResult,
  TaskCenterFilter,
  TaskCenterPayload,
} from "../types";

export function hasTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function getDashboard(): Promise<DashboardPayload> {
  return invoke<DashboardPayload>("get_dashboard");
}

export function getTaskCenter(filter?: TaskCenterFilter): Promise<TaskCenterPayload> {
  return invoke<TaskCenterPayload>("get_task_center", {
    input: {
      filter: filter ?? "all",
    },
  });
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

export function getSyncCenter(): Promise<SyncCenterPayload> {
  return invoke<SyncCenterPayload>("get_sync_center");
}

export function requestGitHubStarSync(): Promise<SyncRequestPayload> {
  return invoke<SyncRequestPayload>("request_github_star_sync");
}

export function testChatModel(): Promise<ChatTestPayload> {
  return invoke<ChatTestPayload>("test_chat_model");
}

export function analyzeFirstStar(): Promise<AnalyzeRepositoryPayload> {
  return invoke<AnalyzeRepositoryPayload>("analyze_first_star");
}

export function listRepositories(input: RepositoryListInput): Promise<RepositoryListPayload> {
  return invoke<RepositoryListPayload>("list_repositories", { input });
}

export function getRepositoryDetail(repositoryId: number): Promise<RepositoryDetailPayload> {
  return invoke<RepositoryDetailPayload>("get_repository_detail", { repositoryId });
}

export function runAiFinder(input: AiFinderInput): Promise<AiFinderPayload> {
  return invoke<AiFinderPayload>("run_ai_finder", { input });
}

export function analyzeRepository(repositoryId: number): Promise<AnalyzeRepositoryPayload> {
  return invoke<AnalyzeRepositoryPayload>("analyze_repository", { repositoryId });
}
