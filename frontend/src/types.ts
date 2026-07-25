export interface CollectionSummary {
  id: number;
  title: string;
  description: string;
  repositoryCount: number;
  coreTechnologies: string[];
  bestFor: string;
  riskSignal: string;
  updatedAt: string;
}

export type RepositoryAnalysisStatus = "ready" | "pending";

export type RepositorySort =
  | "default"
  | "recently_starred"
  | "recently_active"
  | "star_count"
  | "name"
  | "ai_quality"
  | "ai_risk";

export interface DashboardPayload {
  collections_count: number;
  repositories_count: number;
  failed_tasks_count: number;
  running_repositories_count: number;
  pending_repositories_count: number;
  failed_repositories_count: number;
  recent_completed_tasks_count: number;
  total_tokens: number;
  estimated_cost_usd: number;
  github_login: string | null;
  last_synced_at_ts: number | null;
}

export type ActivityStatus = "idle" | "pending" | "running" | "waiting" | "completed" | "failed";
export type ActivityKind = "sync" | "analysis" | "embedding_index" | "model_download";
export type ActivitySeverity = "info" | "success" | "warning" | "error";
export type ActivityActionTarget = "settings";

export interface ActivityProgress {
  completed: number;
  total: number;
  label: string;
}

export interface ActivityAction {
  label: string;
  target: ActivityActionTarget;
  filter: string | null;
}

export interface ActivityItem {
  id: string;
  kind: ActivityKind;
  title: string;
  status: ActivityStatus;
  detail: string;
  progress: ActivityProgress | null;
  severity: ActivitySeverity;
  action: ActivityAction | null;
  updated_at_ts: number | null;
}

export interface ActivitySummary {
  active_count: number;
  failed_count: number;
  primary_label: string | null;
  primary_progress: ActivityProgress | null;
}

export interface ActivityEmbeddingSummary {
  desired_model: string | null;
  active_model: string | null;
  search_model: string | null;
  active_search_available: boolean;
  search_unavailable_reason: EmbeddingSearchUnavailableReason | null;
  pending_promotion: boolean;
  progress: ActivityProgress | null;
}

export interface ActivityCenterPayload {
  summary: ActivitySummary;
  embedding?: ActivityEmbeddingSummary | null;
  items: ActivityItem[];
  updated_at_ts: number;
}

export type JobStatus = "pending" | "running" | "waiting" | "succeeded" | "failed" | "cancelled";
export type JobCenterPageFilter = "all" | "running" | "waiting" | "failed" | "completed";
export type JobKind =
  | "sync_stars"
  | "model_download"
  | "repository_analysis"
  | "embedding_index"
  | "maintenance";

export interface JobCenterOverview {
  running_count: number;
  failed_count: number;
  completed_recent_count: number;
}

export interface JobCenterItem {
  job_id: string;
  kind: JobKind;
  status: JobStatus;
  stage: string;
  title: string;
  message: string | null;
  progress: ActivityProgress | null;
  succeeded_count: number;
  pending_count: number;
  running_count: number;
  failed_count: number;
  details: JobCenterDetail[];
  events?: JobCenterEvent[];
  error: string | null;
  updated_at_ts: number;
}

export interface JobCenterEvent {
  id: number;
  job_id: string;
  item_id: string | null;
  kind: JobKind;
  status: JobStatus;
  stage: string;
  message: string | null;
  current_count: number | null;
  total_count: number | null;
  error: string | null;
  created_at_ts: number;
}

export interface JobCenterDetail {
  item_id: string;
  job_id: string;
  kind: JobKind;
  target_type: string;
  target_id: string;
  target_label: string | null;
  status: JobStatus;
  stage: string;
  attempt_count: number;
  payload_json: unknown;
  result_json: unknown | null;
  error: string | null;
  updated_at_ts: number;
}

export interface JobWorkerSummary {
  key: JobKind;
  kind: JobKind;
  label: string;
  status: JobStatus | "idle";
  stage: string;
  current_item: JobCenterDetail | null;
  completed_count: number;
  total_count: number;
  queued_count: number;
  pending_count: number;
  running_count: number;
  failed_count: number;
  succeeded_count: number;
  last_updated_at: number | null;
  updated_at_ts: number | null;
  stale_after_seconds: number;
}

export interface JobCenterPayload {
  overview: JobCenterOverview;
  workers: JobWorkerSummary[];
  failed_items: JobCenterDetail[];
  items: JobCenterItem[];
}

export interface JobStartPayload {
  job_id: string;
  accepted: boolean;
  status: JobStatus;
  message: string;
}

export interface JobMaintenancePayload {
  affected_count: number;
}

export interface RetryJobItemsInput {
  item_ids: string[];
}

export interface JobEventPayload {
  job_id: string;
  item_id: string | null;
  kind: JobKind;
  status: JobStatus;
  stage: string;
  title: string;
  message: string;
  current: number | null;
  total: number | null;
  failed: number | null;
  target_type: string | null;
  target_id: string | null;
  target_label: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  error: string | null;
  updated_at_ts: number;
}

export type ActivityEventKind =
  | "sync_stars"
  | "repository_analysis"
  | "embedding_index"
  | "model_download";

export type ActivityEventStatus =
  | "pending"
  | "running"
  | "waiting"
  | "completed"
  | "failed"
  | "retrying";

export type ActivityEventStage =
  | "sync_discovering"
  | "sync_fetching_metadata"
  | "sync_enqueueing_analysis"
  | "analysis_fetching_readme"
  | "analysis_running_llm"
  | "analysis_saving_result"
  | "embedding_generating"
  | "embedding_writing_lancedb"
  | "embedding_index_ready"
  | "model_download_starting"
  | "model_download_downloading"
  | "model_download_finished";

export interface ActivityEventPayload {
  job_id: string;
  kind: ActivityEventKind;
  status: ActivityEventStatus;
  stage: ActivityEventStage;
  title: string;
  message: string;
  current: number | null;
  total: number | null;
  repository_id: number | null;
  repository_full_name: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  error: string | null;
  updated_at_ts: number;
}

export interface SettingsPayload {
  github_configured: boolean;
  github_authorization_state: GitHubAuthorizationState;
  chat_provider: string | null;
  chat_model: string | null;
  chat_api_key_set: boolean;
  embedding_api_key_set: boolean;
  chat_configured: boolean;
  chat_base_url: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  embedding_configured: boolean;
  local_embedding_ready: boolean;
  embedding_base_url: string | null;
  active_embedding_provider: string | null;
  active_embedding_model: string | null;
  input_price_per_million: number | null;
  output_price_per_million: number | null;
  local_credentials_notice: string;
  storage_usage: StorageUsagePayload;
  vector_index: VectorIndexPayload;
  embedding_search: EmbeddingSearchPayload;
}

export type VectorIndexStatus =
  | "missing"
  | "ready"
  | "rebuilding"
  | "pending"
  | "running"
  | "completed"
  | "failed";

export interface VectorIndexPayload {
  status: VectorIndexStatus;
  embedding_provider: string | null;
  embedding_model: string | null;
  indexed_repositories: number;
  total_repositories: number;
  last_error: string | null;
}

export type EmbeddingSearchUnavailableReason =
  | "no_active_embedding_model"
  | "active_model_not_installed"
  | "active_index_missing"
  | "active_index_building"
  | "active_index_failed"
  | "active_index_unavailable";

export interface EmbeddingSearchPayload {
  desired_provider: string | null;
  desired_model: string | null;
  active_provider: string | null;
  active_model: string | null;
  desired_index: VectorIndexPayload;
  active_index: VectorIndexPayload;
  active_search_available: boolean;
  search_provider: string | null;
  search_model: string | null;
  search_unavailable_reason: EmbeddingSearchUnavailableReason | null;
  pending_promotion: boolean;
}

export interface LocalEmbeddingModel {
  id: string;
  label: string;
  recommended: boolean;
  installed: boolean;
  downloaded_bytes: number;
  total_bytes: number | null;
  selected: boolean;
}

export interface LocalEmbeddingModelsPayload {
  provider: string;
  selected_model: string | null;
  cache_dir: string;
  models: LocalEmbeddingModel[];
}

export interface LocalEmbeddingModelInstallProgressPayload {
  model_id: string;
  installed: boolean;
  downloaded_bytes: number;
  total_bytes: number | null;
}

export interface StorageUsagePayload {
  sqlite_bytes: number;
  vector_bytes: number;
  total_bytes: number;
  calculated_at: number;
}

export interface SaveSettingsInput {
  chat_provider?: string | null;
  chat_base_url?: string | null;
  chat_api_key?: string | null;
  chat_model?: string | null;
  embedding_provider?: string | null;
  embedding_base_url?: string | null;
  embedding_api_key?: string | null;
  embedding_model?: string | null;
  input_price_per_million?: number | null;
  output_price_per_million?: number | null;
}

export interface ChatTestPayload {
  provider: string;
  model: string;
  message: string;
}

export interface AnalyzeRepositoryPayload {
  analyzed: boolean;
  repository_id: number | null;
  repository_full_name: string | null;
  summary: string | null;
  quality_score: number | null;
  risk_level: string | null;
  dashboard: DashboardPayload;
  message: string;
}

export interface RepositoryListItem {
  id: number;
  full_name: string;
  description: string | null;
  primary_language: string | null;
  topics: string[];
  starred_at: string | null;
  pushed_at: string | null;
  archived: boolean;
  analysis_status: RepositoryAnalysisStatus;
  quality_score: number | null;
  risk_level: string | null;
  ai_summary_snippet: string | null;
}

export interface RepositoryListInput {
  query?: string | null;
  analysis_status?: RepositoryAnalysisStatus | "all" | null;
  languages: string[];
  topics: string[];
  starred_from?: string | null;
  starred_to?: string | null;
  pushed_after?: string | null;
  archived?: boolean | null;
  sort?: RepositorySort | null;
}

export interface RepositoryListPayload {
  total: number;
  repositories: RepositoryListItem[];
}

export interface RepositoryDetailPayload {
  id: number;
  github_id: number;
  name: string;
  full_name: string;
  owner_login: string;
  description: string | null;
  topics: string[];
  primary_language: string | null;
  license: string | null;
  visibility: string | null;
  archived: boolean;
  disabled: boolean;
  is_fork: boolean;
  default_branch: string | null;
  homepage: string | null;
  html_url: string;
  stars: number;
  watchers: number;
  forks: number;
  open_issues_count: number;
  size: number | null;
  starred_at: string | null;
  created_at: string | null;
  updated_at: string | null;
  pushed_at: string | null;
  has_issues: boolean;
  has_discussions: boolean;
  has_wiki: boolean;
  has_pages: boolean;
  analysis_status: RepositoryAnalysisStatus;
  ai_summary: string | null;
  analysis_updated_at_ts: number | null;
  quality_score: number | null;
  activity_score: number | null;
  risk_level: string | null;
}

export interface AiFinderInput {
  query: string;
  locale?: import("./i18n/locale").AppLocale;
}

export interface AiFinderReasonGroup {
  kind: string;
  reasons: string[];
}

export interface AiFinderCandidate extends RepositoryListItem {
  primary_reason: string;
  reason_groups: AiFinderReasonGroup[];
  score: number;
}

export interface AiFinderPayload {
  search_mode: string;
  candidates: AiFinderCandidate[];
  primary_path_locale?: import("./i18n/locale").AppLocale | null;
  query_expansion_used?: boolean;
  expanded_query?: string | null;
}

export interface SyncStarsResult {
  pages_fetched: number;
  starred_seen: number;
  repositories_upserted: number;
  repositories_unstarred: number;
  analysis_tasks_enqueued: number;
}

export interface GitHubLoginPayload {
  github_login: string;
}

export type GitHubAuthorizationState =
  | "disconnected"
  | "connected"
  | "reauthorization_required";

export interface GitHubDeviceLoginStartPayload {
  session_id: string;
  user_code: string;
  verification_uri: string;
  expires_at_ts: number;
  interval_seconds: number;
  browser_opened: boolean;
}

export interface GitHubDeviceLoginCancelPayload {
  cancelled: boolean;
}

export type GitHubDeviceLoginFailureReason =
  | "device_flow_disabled"
  | "invalid_client"
  | "network"
  | "storage"
  | "generic";

export type GitHubDeviceLoginState =
  | { status: "idle" }
  | { status: "waiting"; session: GitHubDeviceLoginStartPayload }
  | {
      status: "success";
      session: GitHubDeviceLoginStartPayload;
      github_login: string;
    }
  | { status: "cancelled"; session: GitHubDeviceLoginStartPayload }
  | { status: "expired" | "denied"; session: GitHubDeviceLoginStartPayload }
  | {
      status: "failed";
      session: GitHubDeviceLoginStartPayload;
      reason: GitHubDeviceLoginFailureReason;
    };

export interface SyncRequestPayload {
  accepted: boolean;
  current_run_id: number | null;
  job_id: string | null;
  message: string;
}

export interface SearchResultItem {
  id: string;
  entityType: "repository" | "collection";
  title: string;
  summary: string;
  matchSource:
    | "repo_analysis_summary"
    | "repo_readme_summary"
    | "collection_summary";
}
