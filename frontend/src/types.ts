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

export interface DashboardPayload {
  collections_count: number;
  repositories_count: number;
  failed_tasks_count: number;
  total_tokens: number;
  estimated_cost_usd: number;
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
