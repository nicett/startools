use serde::{Deserialize, Serialize};

use crate::activity::ActivityProgressPayload;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardPayload {
    pub collections_count: i64,
    pub repositories_count: i64,
    pub failed_tasks_count: i64,
    pub running_repositories_count: i64,
    pub pending_repositories_count: i64,
    pub failed_repositories_count: i64,
    pub recent_completed_tasks_count: i64,
    pub total_tokens: i64,
    pub estimated_cost_usd: f64,
    pub github_login: Option<String>,
    pub last_synced_at_ts: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GitHubAuthorizationState {
    Disconnected,
    Connected,
    ReauthorizationRequired,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsPayload {
    pub github_configured: bool,
    pub github_authorization_state: GitHubAuthorizationState,
    pub chat_provider: Option<String>,
    pub chat_model: Option<String>,
    pub chat_api_key_set: bool,
    pub embedding_api_key_set: bool,
    pub chat_configured: bool,
    pub chat_base_url: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub embedding_configured: bool,
    pub local_embedding_ready: bool,
    pub embedding_base_url: Option<String>,
    pub active_embedding_provider: Option<String>,
    pub active_embedding_model: Option<String>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
    pub local_credentials_notice: String,
    pub storage_usage: StorageUsagePayload,
    pub vector_index: VectorIndexPayload,
    pub embedding_search: EmbeddingSearchPayload,
}

#[derive(Clone, Default, Deserialize)]
pub struct SettingsPatchInput {
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub chat_provider: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub chat_base_url: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub chat_api_key: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub chat_model: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub embedding_provider: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub embedding_base_url: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub embedding_api_key: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub embedding_model: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub input_price_per_million: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub output_price_per_million: Option<Option<f64>>,
}

fn deserialize_optional_patch<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorIndexPayload {
    pub status: String,
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub indexed_repositories: i64,
    pub total_repositories: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingSearchPayload {
    pub desired_provider: Option<String>,
    pub desired_model: Option<String>,
    pub active_provider: Option<String>,
    pub active_model: Option<String>,
    pub desired_index: VectorIndexPayload,
    pub active_index: VectorIndexPayload,
    pub active_search_available: bool,
    pub search_provider: Option<String>,
    pub search_model: Option<String>,
    pub search_unavailable_reason: Option<String>,
    pub pending_promotion: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageUsagePayload {
    pub sqlite_bytes: u64,
    pub vector_bytes: u64,
    pub total_bytes: u64,
    pub calculated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultPayload {
    pub entity_type: String,
    pub entity_id: i64,
    pub title: String,
    pub summary: String,
    pub match_source: String,
    pub score: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GitHubLoginPayload {
    pub github_login: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitHubDeviceLoginStartPayload {
    pub session_id: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_at_ts: i64,
    pub interval_seconds: u64,
    pub browser_opened: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitHubDeviceLoginCancelPayload {
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatTestPayload {
    pub provider: String,
    pub model: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalEmbeddingModelPayload {
    pub id: String,
    pub label: String,
    pub recommended: bool,
    pub installed: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalEmbeddingModelsPayload {
    pub provider: String,
    pub selected_model: Option<String>,
    pub cache_dir: String,
    pub models: Vec<LocalEmbeddingModelPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalEmbeddingModelInstallProgressPayload {
    pub model_id: String,
    pub installed: bool,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobStartPayload {
    pub job_id: String,
    pub accepted: bool,
    pub status: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeRepositoryPayload {
    pub analyzed: bool,
    pub repository_id: Option<i64>,
    pub repository_full_name: Option<String>,
    pub summary: Option<String>,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub dashboard: DashboardPayload,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterInput {
    pub filter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterPayload {
    pub overview: JobCenterOverviewPayload,
    pub workers: Vec<JobWorkerSummaryPayload>,
    pub failed_items: Vec<JobCenterDetailPayload>,
    pub items: Vec<JobCenterItemPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterOverviewPayload {
    pub running_count: i64,
    pub failed_count: i64,
    pub completed_recent_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobWorkerSummaryPayload {
    pub key: String,
    pub kind: String,
    pub label: String,
    pub status: String,
    pub stage: String,
    pub current_item: Option<JobCenterDetailPayload>,
    pub completed_count: i64,
    pub total_count: i64,
    pub queued_count: i64,
    pub pending_count: i64,
    pub running_count: i64,
    pub failed_count: i64,
    pub succeeded_count: i64,
    pub last_updated_at: Option<i64>,
    pub updated_at_ts: Option<i64>,
    pub stale_after_seconds: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterItemPayload {
    pub job_id: String,
    pub kind: String,
    pub status: String,
    pub stage: String,
    pub title: String,
    pub message: Option<String>,
    pub progress: Option<ActivityProgressPayload>,
    pub succeeded_count: i64,
    pub pending_count: i64,
    pub running_count: i64,
    pub failed_count: i64,
    pub details: Vec<JobCenterDetailPayload>,
    pub events: Vec<JobCenterEventPayload>,
    pub error: Option<String>,
    pub updated_at_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterEventPayload {
    pub id: i64,
    pub job_id: String,
    pub item_id: Option<String>,
    pub kind: String,
    pub status: String,
    pub stage: String,
    pub message: Option<String>,
    pub current_count: Option<i64>,
    pub total_count: Option<i64>,
    pub error: Option<String>,
    pub created_at_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterDetailPayload {
    pub item_id: String,
    pub job_id: String,
    pub kind: String,
    pub target_type: String,
    pub target_id: String,
    pub target_label: Option<String>,
    pub status: String,
    pub stage: String,
    pub attempt_count: i64,
    pub payload_json: serde_json::Value,
    pub result_json: Option<serde_json::Value>,
    pub error: Option<String>,
    pub updated_at_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobMaintenancePayload {
    pub affected_count: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RetryJobItemsInput {
    pub item_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRequestPayload {
    pub accepted: bool,
    pub current_run_id: Option<i64>,
    pub job_id: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryListPayload {
    pub total: i64,
    pub repositories: Vec<RepositoryListItemPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryListItemPayload {
    pub id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub topics: Vec<String>,
    pub starred_at: Option<String>,
    pub pushed_at: Option<String>,
    pub archived: bool,
    pub analysis_status: String,
    pub quality_score: Option<i64>,
    pub risk_level: Option<String>,
    pub ai_summary_snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RepositoryDetailPayload {
    pub id: i64,
    pub github_id: i64,
    pub name: String,
    pub full_name: String,
    pub owner_login: String,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub primary_language: Option<String>,
    pub license: Option<String>,
    pub visibility: Option<String>,
    pub archived: bool,
    pub disabled: bool,
    pub is_fork: bool,
    pub default_branch: Option<String>,
    pub homepage: Option<String>,
    pub html_url: String,
    pub stars: i64,
    pub watchers: i64,
    pub forks: i64,
    pub open_issues_count: i64,
    pub size: Option<i64>,
    pub starred_at: Option<String>,
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    pub pushed_at: Option<String>,
    pub has_issues: bool,
    pub has_discussions: bool,
    pub has_wiki: bool,
    pub has_pages: bool,
    pub analysis_status: String,
    pub ai_summary: Option<String>,
    pub analysis_updated_at_ts: Option<i64>,
    pub quality_score: Option<i64>,
    pub activity_score: Option<i64>,
    pub risk_level: Option<String>,
}

impl SettingsPayload {
    pub fn empty() -> Self {
        Self {
            github_configured: false,
            github_authorization_state: GitHubAuthorizationState::Disconnected,
            chat_provider: None,
            chat_model: None,
            chat_api_key_set: false,
            embedding_api_key_set: false,
            chat_configured: false,
            chat_base_url: None,
            embedding_provider: None,
            embedding_model: None,
            embedding_configured: false,
            local_embedding_ready: false,
            embedding_base_url: None,
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
            local_credentials_notice: "Credentials are stored locally on this machine and are not uploaded to an application backend.".to_string(),
            storage_usage: StorageUsagePayload::empty(),
            vector_index: VectorIndexPayload::missing(None, None),
            embedding_search: EmbeddingSearchPayload::empty(),
        }
    }
}
