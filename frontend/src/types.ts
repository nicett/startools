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
  last_synced_at: string | null;
}

export type TaskCenterFilter = "all" | "running" | "failed";

export interface TaskCenterOverview {
  running_count: number;
  pending_count: number;
  failed_count: number;
  completed_recent_count: number;
  active_stage_label: string;
}

export interface TaskCenterItem {
  task_id: number;
  task_kind: string;
  task_label: string;
  repository_id: number | null;
  repository_full_name: string | null;
  status: "pending" | "running" | "failed" | "succeeded" | "paused";
  updated_at: string;
  last_error: string | null;
}

export interface TaskCenterPayload {
  overview: TaskCenterOverview;
  items: TaskCenterItem[];
}

export interface SettingsPayload {
  github_configured: boolean;
  chat_provider: string | null;
  chat_model: string | null;
  chat_configured: boolean;
  chat_base_url: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  embedding_configured: boolean;
  embedding_base_url: string | null;
  input_price_per_million: number | null;
  output_price_per_million: number | null;
  local_credentials_notice: string;
}

export interface SaveSettingsInput {
  github_client_id?: string | null;
  github_client_secret?: string | null;
  github_token?: string | null;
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
  quality_score: number | null;
  activity_score: number | null;
  risk_level: string | null;
}

export interface AiFinderInput {
  query: string;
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
  sync: SyncStarsResult;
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
