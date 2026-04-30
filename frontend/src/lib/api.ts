import { invoke } from "@tauri-apps/api/core";
import type {
  ActivityCenterPayload,
  AiFinderInput,
  AiFinderPayload,
  AnalyzeRepositoryPayload,
  ChatTestPayload,
  DashboardPayload,
  GitHubLoginPayload,
  JobCenterPayload,
  JobStartPayload,
  LocalEmbeddingModelInstallProgressPayload,
  LocalEmbeddingModelsPayload,
  RepositoryDetailPayload,
  RepositoryListInput,
  RepositoryListPayload,
  SaveSettingsInput,
  SettingsPayload,
  SyncCenterPayload,
  SyncRequestPayload,
  SyncStarsResult,
  TaskCenterFilter,
  TaskMaintenancePayload,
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

export function getJobCenter(filter?: string): Promise<JobCenterPayload> {
  return invoke<JobCenterPayload>("get_job_center", {
    input: {
      filter: filter ?? null,
    },
  });
}

export function clearFailedRepositoryTasks(): Promise<TaskMaintenancePayload> {
  return invoke<TaskMaintenancePayload>("clear_failed_repository_tasks");
}

export function retryFailedRepositoryTasks(): Promise<TaskMaintenancePayload> {
  return invoke<TaskMaintenancePayload>("retry_failed_repository_tasks");
}

export function getActivityCenter(): Promise<ActivityCenterPayload> {
  return invoke<ActivityCenterPayload>("get_activity_center");
}

export function getSettings(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("get_settings");
}

export function getLocalEmbeddingModels(): Promise<LocalEmbeddingModelsPayload> {
  return invoke<LocalEmbeddingModelsPayload>("get_local_embedding_models");
}

export function getLocalEmbeddingModelInstallProgress(
  modelId: string,
): Promise<LocalEmbeddingModelInstallProgressPayload> {
  return invoke<LocalEmbeddingModelInstallProgressPayload>(
    "get_local_embedding_model_install_progress",
    { modelId },
  );
}

export function saveSettings(input: SaveSettingsInput): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("save_settings", { input });
}

export function startGitHubLogin(): Promise<GitHubLoginPayload> {
  return invoke<GitHubLoginPayload>("start_github_login");
}

export function signOutCurrentAccount(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("sign_out_current_account");
}

export function purgeCurrentAccountAndSignOut(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("purge_current_account_and_sign_out");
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

export function installLocalEmbeddingModel(modelId: string): Promise<LocalEmbeddingModelsPayload> {
  return invoke<LocalEmbeddingModelsPayload>("install_local_embedding_model", { modelId });
}

export function startModelDownload(modelId: string): Promise<JobStartPayload> {
  return invoke<JobStartPayload>("start_model_download", { modelId });
}

export function deleteLocalEmbeddingModel(modelId: string): Promise<LocalEmbeddingModelsPayload> {
  return invoke<LocalEmbeddingModelsPayload>("delete_local_embedding_model", { modelId });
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

export function openExternalUrl(url: string): Promise<void> {
  return invoke<void>("open_external_url", { url });
}
