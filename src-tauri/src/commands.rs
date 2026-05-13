use serde::{Deserialize, Serialize};
use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::{timeout, Duration},
};
use url::Url;

use crate::activity::{
    load_activity_center_payload_for_state, ActivityCenterPayload, ActivityProgressPayload,
};
use crate::activity_events::{
    model_download_job_id, now_ts, ActivityEventKind, ActivityEventPayload, ActivityEventStage,
    ActivityEventStatus,
};
use crate::ai::{rig_chat_config_from_settings, RigChatConfig, RigRepoAnalyzer};
use crate::app_state::{AppState, MountedAccountState};
use crate::error::{AppError, AppResult, CommandError};
use crate::github::{
    create_login_session, GitHubClient, GitHubOAuthClient, SyncRequestResult, SyncSupervisor,
};
use crate::job_events::JobEventPayload;
pub use crate::search::ai_finder::{
    AiFinderCandidatePayload, AiFinderInput, AiFinderPayload, AiFinderReasonGroupPayload,
};
use crate::search::fastembed_store::is_supported_fastembed_model;
use crate::search::local_embedding_runtime::{
    local_embedding_cache_dir_from_data_dir, local_embedding_data_dir,
};
use crate::search::local_model_manager::{
    delete_local_model_cache_for_app_data_dir, install_local_model,
    local_model_statuses_for_app_data_dir, supported_local_models_for_app_data_dir,
};
use crate::search::{
    ai_finder::run_ai_finder_payload_for_account,
    build_vector_store_from_embedding_model_with_local_embedding_data_dir,
    embedding_index_job::{
        start_or_resume_unified_embedding_index_job, unified_embedding_index_job_id,
    },
    embedding_index_readiness::{
        embedding_index_readiness, promote_active_embedding_model_if_strictly_ready,
    },
    VectorStore,
};
use crate::storage::repositories::AccountRow;
pub use crate::storage::repositories::RepositoryListInput;
use crate::storage::repositories::{ensure_account_storage_initialized, RepositoryBrowseRow};
use crate::storage::search::{VectorIndexStatus, VectorIndexStatusRow};
use crate::storage::{
    AppSettings, Db, JobCenterFilter, JobInput, JobKind, JobStage, JobStatus, JobUpdateInput,
    SettingsInput,
};
use crate::system::storage_usage::{calculate_storage_usage_async, StorageUsageSnapshot};
use crate::tasks::repository_analysis_job::{
    ensure_repository_analysis_job_item, has_unfinished_repository_analysis_job_item,
};

const JOB_WORKER_STALE_AFTER_SECONDS: i64 = 300;
const GITHUB_CALLBACK_HOST: &str = "127.0.0.1";
const GITHUB_CALLBACK_PATH: &str = "/github/oauth/callback";
const GITHUB_LOGIN_TIMEOUT_SECS: u64 = 300;

fn github_callback_url_for_port(port: u16) -> String {
    format!("http://{GITHUB_CALLBACK_HOST}:{port}{GITHUB_CALLBACK_PATH}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EmbeddedGitHubOAuthConfig {
    client_id: Option<&'static str>,
    client_secret: Option<&'static str>,
}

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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsPayload {
    pub github_configured: bool,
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
    pub github_client_id: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub github_client_secret: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub github_token: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_optional_patch")]
    pub active_account_id: Option<Option<i64>>,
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

#[derive(Debug, Clone, Deserialize)]
struct GitHubCallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
    accept_language: Option<String>,
}

impl SettingsPayload {
    pub fn empty() -> Self {
        Self {
            github_configured: false,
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

impl VectorIndexPayload {
    fn missing(embedding_provider: Option<String>, embedding_model: Option<String>) -> Self {
        Self {
            status: VectorIndexStatus::Missing.as_str().to_string(),
            embedding_provider,
            embedding_model,
            indexed_repositories: 0,
            total_repositories: 0,
            last_error: None,
        }
    }
}

impl EmbeddingSearchPayload {
    fn empty() -> Self {
        Self {
            desired_provider: None,
            desired_model: None,
            active_provider: None,
            active_model: None,
            desired_index: VectorIndexPayload::missing(None, None),
            active_index: VectorIndexPayload::missing(None, None),
            active_search_available: false,
            search_provider: None,
            search_model: None,
            search_unavailable_reason: Some("no_active_embedding_model".to_string()),
            pending_promotion: false,
        }
    }
}

impl From<VectorIndexStatusRow> for VectorIndexPayload {
    fn from(row: VectorIndexStatusRow) -> Self {
        Self {
            status: row.status.as_str().to_string(),
            embedding_provider: Some(row.embedding_provider),
            embedding_model: Some(row.embedding_model),
            indexed_repositories: row.indexed_repositories,
            total_repositories: row.total_repositories,
            last_error: row.last_error,
        }
    }
}

impl StorageUsagePayload {
    pub fn empty() -> Self {
        StorageUsageSnapshot {
            sqlite_bytes: 0,
            vector_bytes: 0,
            total_bytes: 0,
            calculated_at: chrono::Utc::now().timestamp(),
        }
        .into()
    }
}

impl From<StorageUsageSnapshot> for StorageUsagePayload {
    fn from(value: StorageUsageSnapshot) -> Self {
        Self {
            sqlite_bytes: value.sqlite_bytes,
            vector_bytes: value.vector_bytes,
            total_bytes: value.total_bytes,
            calculated_at: value.calculated_at,
        }
    }
}

pub async fn load_dashboard_payload(db: &Db) -> AppResult<DashboardPayload> {
    let usage = db.usage_totals().await?;
    let collections_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM collections")
        .fetch_one(db.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count collections: {err}")))?;
    let current_account = db.current_account().await?;
    let account_id = current_account.as_ref().map(|account| account.id);
    let progress_counts = db.dashboard_job_progress_counts(account_id).await?;
    let (github_login, repositories_count, last_synced_at_ts) = match current_account {
        Some(account) => {
            let repositories_count = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM repositories WHERE account_id = ?1 AND is_starred = 1",
            )
            .bind(account.id)
            .fetch_one(db.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!(
                    "count starred repositories for account {}: {err}",
                    account.id
                ))
            })?;

            (
                Some(account.github_login),
                repositories_count,
                account.last_synced_at_ts,
            )
        }
        None => (None, 0, None),
    };

    Ok(DashboardPayload {
        collections_count,
        repositories_count,
        failed_tasks_count: progress_counts.failed_repositories_count,
        running_repositories_count: progress_counts.running_repositories_count,
        pending_repositories_count: progress_counts.pending_repositories_count,
        failed_repositories_count: progress_counts.failed_repositories_count,
        recent_completed_tasks_count: progress_counts.recent_completed_tasks_count,
        total_tokens: usage.total_tokens,
        estimated_cost_usd: usage.estimated_cost_usd,
        github_login,
        last_synced_at_ts,
    })
}

pub async fn load_settings_payload(db: &Db) -> AppResult<SettingsPayload> {
    let _ = db.current_account().await?;
    build_settings_payload(
        db.get_settings().await?,
        StorageUsagePayload::empty(),
        None,
        Some(db),
    )
    .await
}

pub async fn load_settings_payload_with_storage_paths(
    db: &Db,
    sqlite_db_path: &str,
    vector_db_path: &str,
) -> AppResult<SettingsPayload> {
    let _ = db.current_account().await?;
    let settings = db.get_settings().await?;
    let storage_usage = calculate_storage_usage_async(sqlite_db_path, vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    build_settings_payload(settings, storage_usage, None, Some(db)).await
}

pub async fn load_settings_payload_with_storage_paths_and_local_embedding_data_dir(
    db: &Db,
    sqlite_db_path: &str,
    vector_db_path: &str,
    local_embedding_data_dir: &std::path::Path,
) -> AppResult<SettingsPayload> {
    let _ = db.current_account().await?;
    let settings = db.get_settings().await?;
    let storage_usage = calculate_storage_usage_async(sqlite_db_path, vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    build_settings_payload(
        settings,
        storage_usage,
        Some(local_embedding_data_dir),
        Some(db),
    )
    .await
}

async fn build_settings_payload(
    settings: Option<AppSettings>,
    storage_usage: StorageUsagePayload,
    local_embedding_data_dir_override: Option<&std::path::Path>,
    account_db: Option<&Db>,
) -> AppResult<SettingsPayload> {
    Ok(match settings {
        Some(settings) => {
            let github_configured = settings
                .github_token
                .as_deref()
                .map(str::trim)
                .is_some_and(|token| !token.is_empty())
                && settings.active_account_id.is_some();
            let chat_provider = settings
                .chat_provider
                .as_deref()
                .map(str::trim)
                .filter(|provider| !provider.is_empty());
            let chat_model = settings
                .chat_model
                .as_deref()
                .map(str::trim)
                .filter(|model| !model.is_empty());
            let chat_api_key_set = settings
                .chat_api_key
                .as_deref()
                .map(str::trim)
                .is_some_and(|key| !key.is_empty());
            let chat_configured = chat_provider.is_some()
                && chat_model.is_some()
                && (chat_provider == Some("ollama") || chat_api_key_set);
            let embedding_provider = settings
                .embedding_provider
                .as_deref()
                .map(str::trim)
                .filter(|provider| !provider.is_empty());
            let embedding_model = settings
                .embedding_model
                .as_deref()
                .map(str::trim)
                .filter(|model| !model.is_empty());
            let embedding_api_key_set = settings
                .embedding_api_key
                .as_deref()
                .map(str::trim)
                .is_some_and(|key| !key.is_empty());
            let embedding_configured = match embedding_provider {
                Some("local-fastembed") | Some("local_fastembed") => {
                    embedding_model.is_some_and(is_supported_fastembed_model)
                }
                Some("openai" | "openai-compatible" | "openai_compatible") => {
                    embedding_model.is_some() && embedding_api_key_set
                }
                Some(_) => false,
                None => false,
            };
            let local_embedding_ready = local_embedding_ready_for_catalog_model(
                embedding_provider,
                embedding_model,
                local_embedding_data_dir_override,
            )
            .await;
            let embedding_search = embedding_search_payload_for_settings(
                account_db,
                &settings,
                local_embedding_data_dir_override,
            )
            .await?;
            let vector_index = embedding_search.desired_index.clone();
            SettingsPayload {
                github_configured,
                chat_provider: settings.chat_provider,
                chat_model: settings.chat_model,
                chat_api_key_set,
                embedding_api_key_set,
                chat_configured,
                chat_base_url: settings.chat_base_url,
                embedding_provider: settings.embedding_provider,
                embedding_model: settings.embedding_model,
                embedding_configured,
                local_embedding_ready,
                embedding_base_url: settings.embedding_base_url,
                active_embedding_provider: settings.active_embedding_provider,
                active_embedding_model: settings.active_embedding_model,
                input_price_per_million: settings.input_price_per_million,
                output_price_per_million: settings.output_price_per_million,
                local_credentials_notice: SettingsPayload::empty().local_credentials_notice,
                storage_usage,
                vector_index,
                embedding_search,
            }
        }
        None => SettingsPayload {
            storage_usage,
            ..SettingsPayload::empty()
        },
    })
}

async fn vector_index_payload_for_settings(
    account_db: Option<&Db>,
    embedding_provider: Option<&str>,
    embedding_model: Option<&str>,
) -> AppResult<VectorIndexPayload> {
    let provider = embedding_provider.map(str::to_string);
    let model = embedding_model.map(str::to_string);
    let (Some(db), Some(provider_ref), Some(model_ref)) =
        (account_db, embedding_provider, embedding_model)
    else {
        return Ok(VectorIndexPayload::missing(provider, model));
    };

    match db
        .embedding_index_job_for_model(provider_ref, model_ref)
        .await?
    {
        Some(job) => {
            let (indexed_repositories, total_repositories) = if job.status.as_str() == "completed" {
                let counts = db
                    .embedding_dependency_counts(provider_ref, model_ref)
                    .await?;
                if counts.starred_total > 0 || counts.embedded_count > 0 {
                    (counts.embedded_count, counts.starred_total)
                } else {
                    (job.completed_count, job.total_count)
                }
            } else {
                (job.completed_count, job.total_count)
            };

            Ok(VectorIndexPayload {
                status: job.status.as_str().to_string(),
                embedding_provider: Some(job.embedding_provider),
                embedding_model: Some(job.embedding_model),
                indexed_repositories,
                total_repositories,
                last_error: job.error_message,
            })
        }
        None => Ok(VectorIndexPayload::missing(provider, model)),
    }
}

async fn embedding_search_payload_for_settings(
    account_db: Option<&Db>,
    settings: &AppSettings,
    local_embedding_data_dir_override: Option<&std::path::Path>,
) -> AppResult<EmbeddingSearchPayload> {
    let desired = embedding_key_from_settings(Some(settings));
    let active = active_embedding_key_from_settings(Some(settings));

    let desired_index = match desired.as_ref() {
        Some((provider, model)) => {
            vector_index_payload_for_settings(account_db, Some(provider), Some(model)).await?
        }
        None => VectorIndexPayload::missing(None, None),
    };
    let active_index = match active.as_ref() {
        Some((provider, model)) => {
            vector_index_payload_for_settings(account_db, Some(provider), Some(model)).await?
        }
        None => VectorIndexPayload::missing(None, None),
    };

    let active_model_installed = match active.as_ref() {
        Some((provider, model)) => {
            local_embedding_ready_for_catalog_model(
                Some(provider),
                Some(model),
                local_embedding_data_dir_override,
            )
            .await
        }
        None => false,
    };
    let active_is_local = active.as_ref().is_some_and(|(provider, _)| {
        matches!(provider.as_str(), "local-fastembed" | "local_fastembed")
    });
    let active_is_openai_compatible = active.as_ref().is_some_and(|(provider, _)| {
        matches!(
            provider.as_str(),
            "openai" | "openai-compatible" | "openai_compatible"
        )
    });
    let active_provider_supported = active_is_local || active_is_openai_compatible;
    let active_remote_missing_credentials =
        active_is_openai_compatible && non_empty(settings.embedding_api_key.as_deref()).is_none();
    let active_index_readiness = match (account_db, active.as_ref()) {
        (Some(db), Some((provider, model))) => {
            Some(embedding_index_readiness(db, provider, model).await?)
        }
        _ => None,
    };
    let active_index_ready =
        active_index_readiness.is_some_and(|state| state.is_search_available());

    let search_unavailable_reason = if active.is_none() {
        Some("no_active_embedding_model".to_string())
    } else if !active_provider_supported {
        Some("active_index_unavailable".to_string())
    } else if active_is_local && !active_model_installed {
        Some("active_model_not_installed".to_string())
    } else if active_remote_missing_credentials {
        Some("active_index_unavailable".to_string())
    } else if !active_index_ready {
        Some(
            active_index_unavailable_reason(active_index_readiness, active_index.status.as_str())
                .to_string(),
        )
    } else {
        None
    };

    let active_search_available = search_unavailable_reason.is_none();
    let (search_provider, search_model) = if active_search_available {
        active.clone().map_or((None, None), |(provider, model)| {
            (Some(provider), Some(model))
        })
    } else {
        (None, None)
    };
    let pending_promotion = desired.is_some() && active.is_some() && desired != active;

    Ok(EmbeddingSearchPayload {
        desired_provider: desired.as_ref().map(|(provider, _)| provider.clone()),
        desired_model: desired.as_ref().map(|(_, model)| model.clone()),
        active_provider: active.as_ref().map(|(provider, _)| provider.clone()),
        active_model: active.as_ref().map(|(_, model)| model.clone()),
        desired_index,
        active_index,
        active_search_available,
        search_provider,
        search_model,
        search_unavailable_reason,
        pending_promotion,
    })
}

fn active_index_unavailable_reason(
    readiness: Option<crate::search::embedding_index_readiness::EmbeddingIndexReadiness>,
    fallback_status: &str,
) -> &'static str {
    if let Some(readiness) = readiness {
        if !readiness.job_completed {
            return match fallback_status {
                "pending" | "running" | "rebuilding" => "active_index_building",
                "failed" => "active_index_failed",
                "missing" => "active_index_missing",
                _ => "active_index_unavailable",
            };
        }
        return match readiness.vector_index_status {
            Some(VectorIndexStatus::Ready)
                if readiness.has_pending_or_running_items || readiness.ready_to_index_count > 0 =>
            {
                "active_index_building"
            }
            Some(VectorIndexStatus::Ready) => "active_index_unavailable",
            Some(VectorIndexStatus::Rebuilding) => "active_index_building",
            Some(VectorIndexStatus::Failed) => "active_index_failed",
            Some(VectorIndexStatus::Missing) | None => {
                if readiness.has_pending_or_running_items || readiness.ready_to_index_count > 0 {
                    "active_index_building"
                } else {
                    "active_index_missing"
                }
            }
        };
    }

    match fallback_status {
        "missing" => "active_index_missing",
        "failed" => "active_index_failed",
        "pending" | "running" | "rebuilding" => "active_index_building",
        _ => "active_index_unavailable",
    }
}

async fn local_embedding_ready_for_catalog_model(
    embedding_provider: Option<&str>,
    embedding_model: Option<&str>,
    local_embedding_data_dir_override: Option<&std::path::Path>,
) -> bool {
    let Some(model_id) = embedding_model else {
        return false;
    };
    let Some(provider) = embedding_provider else {
        return false;
    };
    if !matches!(provider, "local-fastembed" | "local_fastembed")
        || !is_supported_fastembed_model(model_id)
    {
        return false;
    }

    let data_dir = match local_embedding_data_dir_override {
        Some(path) => path.to_path_buf(),
        None => match local_embedding_data_dir() {
            Ok(path) => path,
            Err(_) => return false,
        },
    };
    let cache_dir = local_embedding_cache_dir_from_data_dir(&data_dir);
    local_model_statuses_for_app_data_dir(&data_dir, &cache_dir)
        .await
        .map(|statuses| {
            statuses
                .into_iter()
                .any(|status| status.id == model_id && status.installed)
        })
        .unwrap_or(false)
}

fn sanitize_command_error(error: AppError, message: &str) -> CommandError {
    let mut error = CommandError::from(error);
    error.message = message.to_string();
    error
}

const PURGE_SYNC_RUNNING_MESSAGE: &str = "Cannot purge account while sync is still running";
const PURGE_REPOSITORY_JOBS_RUNNING_MESSAGE: &str =
    "Cannot purge account while repository jobs are still running";

fn sanitize_purge_command_error(error: AppError) -> CommandError {
    match error {
        AppError::Config(message)
            if message == PURGE_SYNC_RUNNING_MESSAGE
                || message == PURGE_REPOSITORY_JOBS_RUNNING_MESSAGE =>
        {
            CommandError {
                kind: "config".to_string(),
                message,
            }
        }
        other => sanitize_command_error(other, "Failed to purge account and sign out"),
    }
}

fn mounted_account(state: &AppState) -> Option<Arc<MountedAccountState>> {
    state.mounted_account()
}

fn account_db_required(state: &AppState) -> AppResult<Db> {
    mounted_account(state)
        .map(|account| account.db.clone())
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

fn sync_supervisor_required(state: &AppState) -> AppResult<SyncSupervisor> {
    mounted_account(state)
        .map(|account| account.sync_supervisor.clone())
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

fn mounted_storage_paths(state: &AppState) -> (String, String) {
    mounted_account(state)
        .map(|account| {
            (
                account.sqlite_db_path.clone(),
                account.vector_db_path.clone(),
            )
        })
        .unwrap_or_else(|| ("".to_string(), "".to_string()))
}

async fn mount_active_account_into_state(
    state: &AppState,
    app_data_dir: &std::path::Path,
) -> AppResult<()> {
    let account = current_account_required_from_controller(state).await?;
    let storage_paths =
        ensure_account_storage_initialized(app_data_dir, &account.github_user_id.to_string())
            .await?;
    let db = Db::connect(&storage_paths.sqlite_path).await?;
    state.replace_mounted_account(Some(MountedAccountState::new(
        state.controller_db.clone(),
        account.id,
        db,
        storage_paths.sqlite_path.to_string_lossy().into_owned(),
        storage_paths.vector_path.to_string_lossy().into_owned(),
    )));
    Ok(())
}

async fn current_account_required_from_controller(state: &AppState) -> AppResult<AccountRow> {
    state
        .controller_db
        .current_account()
        .await?
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

async fn load_dashboard_payload_for_state(state: &AppState) -> AppResult<DashboardPayload> {
    let current_account = state.controller_db.current_account().await?;
    let Some(account_db) = mounted_account(state).map(|account| account.db.clone()) else {
        let (github_login, last_synced_at_ts) = current_account
            .map(|account| (Some(account.github_login), account.last_synced_at_ts))
            .unwrap_or((None, None));
        return Ok(DashboardPayload {
            collections_count: 0,
            repositories_count: 0,
            failed_tasks_count: 0,
            running_repositories_count: 0,
            pending_repositories_count: 0,
            failed_repositories_count: 0,
            recent_completed_tasks_count: 0,
            total_tokens: 0,
            estimated_cost_usd: 0.0,
            github_login,
            last_synced_at_ts,
        });
    };

    let usage = account_db.usage_totals().await?;
    let collections_count = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM collections")
        .fetch_one(account_db.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count collections: {err}")))?;
    let account_id = current_account.as_ref().map(|account| account.id);
    let progress_counts = account_db.dashboard_job_progress_counts(account_id).await?;
    let (github_login, repositories_count, last_synced_at_ts) = match current_account {
        Some(account) => {
            let repositories_count = sqlx::query_scalar::<_, i64>(
                "SELECT COUNT(*) FROM repositories WHERE account_id = ?1 AND is_starred = 1",
            )
            .bind(account.id)
            .fetch_one(account_db.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!(
                    "count starred repositories for account {}: {err}",
                    account.id
                ))
            })?;

            (
                Some(account.github_login),
                repositories_count,
                account.last_synced_at_ts,
            )
        }
        None => (None, 0, None),
    };

    Ok(DashboardPayload {
        collections_count,
        repositories_count,
        failed_tasks_count: progress_counts.failed_repositories_count,
        running_repositories_count: progress_counts.running_repositories_count,
        pending_repositories_count: progress_counts.pending_repositories_count,
        failed_repositories_count: progress_counts.failed_repositories_count,
        recent_completed_tasks_count: progress_counts.recent_completed_tasks_count,
        total_tokens: usage.total_tokens,
        estimated_cost_usd: usage.estimated_cost_usd,
        github_login,
        last_synced_at_ts,
    })
}

async fn load_settings_payload_for_state(state: &AppState) -> AppResult<SettingsPayload> {
    let (sqlite_db_path, vector_db_path) = mounted_storage_paths(state);
    let _ = state.controller_db.current_account().await?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let storage_usage = calculate_storage_usage_async(&sqlite_db_path, &vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let mounted = mounted_account(state);
    build_settings_payload(
        settings,
        storage_usage,
        Some(local_embedding_data_dir.as_path()),
        mounted.as_ref().map(|account| &account.db),
    )
    .await
}

fn normalize_local_embedding_provider(provider: Option<&str>) -> String {
    match provider.map(str::trim) {
        Some("local-fastembed") | Some("local_fastembed") => "local-fastembed".to_string(),
        _ => "local-fastembed".to_string(),
    }
}

fn selected_local_embedding_model(settings: Option<&AppSettings>) -> Option<String> {
    let settings = settings?;
    match settings.embedding_provider.as_deref().map(str::trim) {
        Some("local-fastembed") | Some("local_fastembed") => settings
            .embedding_model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        _ => None,
    }
}

async fn local_embedding_models_payload_from_settings(
    settings: Option<&AppSettings>,
    app_data_dir: &std::path::Path,
    cache_dir: &std::path::Path,
) -> AppResult<LocalEmbeddingModelsPayload> {
    let supported_models = supported_local_models_for_app_data_dir(app_data_dir).await?;
    let statuses = local_model_statuses_for_app_data_dir(app_data_dir, cache_dir).await?;
    let supported_model_ids = supported_models
        .iter()
        .map(|model| model.id.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let selected_model = selected_local_embedding_model(settings)
        .filter(|model_id| supported_model_ids.contains(model_id.as_str()));
    let status_by_id = statuses
        .into_iter()
        .map(|status| (status.id.clone(), status))
        .collect::<std::collections::HashMap<_, _>>();

    Ok(LocalEmbeddingModelsPayload {
        provider: normalize_local_embedding_provider(
            settings.and_then(|value| value.embedding_provider.as_deref()),
        ),
        selected_model: selected_model.clone(),
        cache_dir: cache_dir.to_string_lossy().into_owned(),
        models: supported_models
            .into_iter()
            .map(|model| {
                let status = status_by_id.get(&model.id);
                LocalEmbeddingModelPayload {
                    id: model.id.clone(),
                    label: model.label.clone(),
                    recommended: model.recommended,
                    installed: status.is_some_and(|value| value.installed),
                    downloaded_bytes: status.map(|value| value.downloaded_bytes).unwrap_or(0),
                    total_bytes: model
                        .total_bytes
                        .or_else(|| status.and_then(|value| value.total_bytes)),
                    selected: selected_model.as_deref() == Some(model.id.as_str()),
                }
            })
            .collect(),
    })
}

fn local_embedding_cache_dir_for_state(state: &AppState) -> std::path::PathBuf {
    local_embedding_cache_dir_from_data_dir(&state.local_embedding_data_dir())
}

fn model_download_unified_job_id(model_id: &str) -> String {
    format!(
        "model-download:{}",
        model_id.trim().replace(['/', '\\'], "__")
    )
}

fn model_download_lock_key(model_id: &str) -> String {
    format!(
        "model_download:{}",
        model_id.trim().replace(['/', '\\'], "__")
    )
}

pub async fn get_local_embedding_models_payload_for_state(
    state: &AppState,
) -> AppResult<LocalEmbeddingModelsPayload> {
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    local_embedding_models_payload_from_settings(
        settings.as_ref(),
        &local_embedding_data_dir,
        &cache_dir,
    )
    .await
}

pub async fn get_local_embedding_model_install_progress_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<LocalEmbeddingModelInstallProgressPayload> {
    let model_id = model_id.trim();
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    let status = local_model_statuses_for_app_data_dir(&local_embedding_data_dir, &cache_dir)
        .await?
        .into_iter()
        .find(|status| status.id == model_id)
        .ok_or_else(|| {
            AppError::Config(format!("unsupported local embedding model '{model_id}'"))
        })?;

    Ok(LocalEmbeddingModelInstallProgressPayload {
        model_id: status.id,
        installed: status.installed,
        downloaded_bytes: status.downloaded_bytes,
        total_bytes: status.total_bytes,
    })
}

pub async fn install_local_embedding_model_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<LocalEmbeddingModelsPayload> {
    install_local_embedding_model_payload_with_installer(
        state,
        model_id,
        |model_id, local_embedding_data_dir, cache_dir| async move {
            install_local_model(&model_id, &local_embedding_data_dir, &cache_dir).await
        },
    )
    .await
}

async fn install_local_embedding_model_payload_with_installer<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<LocalEmbeddingModelsPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut,
    Fut: Future<Output = AppResult<()>>,
{
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    let model_id = model_id.trim().to_string();
    let job_id = model_download_job_id(&model_id);
    let embedding_provider = Some("local-fastembed".to_string());
    let embedding_model = Some(model_id.clone());

    state.emit_activity_event(ActivityEventPayload {
        job_id: job_id.clone(),
        kind: ActivityEventKind::ModelDownload,
        status: ActivityEventStatus::Running,
        stage: ActivityEventStage::ModelDownloadStarting,
        title: "Model download".to_string(),
        message: format!("Installing local embedding model {model_id}"),
        current: None,
        total: None,
        repository_id: None,
        repository_full_name: None,
        embedding_provider: embedding_provider.clone(),
        embedding_model: embedding_model.clone(),
        error: None,
        updated_at_ts: now_ts(),
    });

    let result = installer(
        model_id.clone(),
        local_embedding_data_dir.clone(),
        cache_dir.clone(),
    )
    .await;

    if let Err(error) = result {
        let error_message = error.to_string();
        state.emit_activity_event(ActivityEventPayload {
            job_id: job_id.clone(),
            kind: ActivityEventKind::ModelDownload,
            status: ActivityEventStatus::Failed,
            stage: ActivityEventStage::ModelDownloadDownloading,
            title: "Model download".to_string(),
            message: format!("Failed to install local embedding model {model_id}"),
            current: None,
            total: None,
            repository_id: None,
            repository_full_name: None,
            embedding_provider: embedding_provider.clone(),
            embedding_model: embedding_model.clone(),
            error: Some(error_message),
            updated_at_ts: now_ts(),
        });
        return Err(error);
    }

    state.emit_activity_event(ActivityEventPayload {
        job_id,
        kind: ActivityEventKind::ModelDownload,
        status: ActivityEventStatus::Completed,
        stage: ActivityEventStage::ModelDownloadFinished,
        title: "Model download".to_string(),
        message: format!("Installed local embedding model {model_id}"),
        current: None,
        total: None,
        repository_id: None,
        repository_full_name: None,
        embedding_provider,
        embedding_model,
        error: None,
        updated_at_ts: now_ts(),
    });

    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    local_embedding_models_payload_from_settings(
        settings.as_ref(),
        &local_embedding_data_dir,
        &cache_dir,
    )
    .await
}

#[doc(hidden)]
pub async fn install_local_embedding_model_payload_with_installer_for_test<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<LocalEmbeddingModelsPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut,
    Fut: Future<Output = AppResult<()>>,
{
    install_local_embedding_model_payload_with_installer(state, model_id, installer).await
}

pub async fn start_model_download_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<JobStartPayload> {
    start_model_download_payload_with_installer(
        state,
        model_id,
        |model_id, local_embedding_data_dir, cache_dir| async move {
            install_local_model(&model_id, &local_embedding_data_dir, &cache_dir).await
        },
    )
    .await
}

async fn start_model_download_payload_with_installer<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<JobStartPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<()>> + Send + 'static,
{
    let model_id = model_id.trim().to_string();
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    let status = local_model_statuses_for_app_data_dir(&local_embedding_data_dir, &cache_dir)
        .await?
        .into_iter()
        .find(|status| status.id == model_id)
        .ok_or_else(|| {
            AppError::Config(format!("unsupported local embedding model '{model_id}'"))
        })?;
    let total_count = status
        .total_bytes
        .map(|bytes| bytes.min(i64::MAX as u64) as i64)
        .unwrap_or(0);
    let current_count = status.downloaded_bytes.min(i64::MAX as u64) as i64;
    let job_id = model_download_unified_job_id(&model_id);
    let lock_key = model_download_lock_key(&model_id);
    let embedding_provider = Some("local-fastembed".to_string());
    let embedding_model = Some(model_id.clone());

    state
        .controller_db
        .upsert_job(JobInput {
            id: job_id.clone(),
            account_id: None,
            kind: JobKind::ModelDownload,
            status: JobStatus::Running,
            stage: JobStage::ModelDownloadStarting.as_str().to_string(),
            title: "Model download".to_string(),
            message: Some(format!("Installing local embedding model {model_id}")),
            current_count,
            total_count,
            failed_count: 0,
            payload_json: serde_json::json!({ "model_id": model_id.clone() }),
            result_json: None,
            error_message: None,
        })
        .await?;

    if !state
        .controller_db
        .try_acquire_job_lock(&lock_key, &job_id)
        .await?
    {
        return Ok(JobStartPayload {
            job_id,
            accepted: false,
            status: JobStatus::Running.as_str().to_string(),
            message: "Model download is already running.".to_string(),
        });
    }

    state.emit_job_event(JobEventPayload {
        job_id: job_id.clone(),
        item_id: None,
        kind: JobKind::ModelDownload.as_str().to_string(),
        status: JobStatus::Running.as_str().to_string(),
        stage: JobStage::ModelDownloadStarting.as_str().to_string(),
        title: "Model download".to_string(),
        message: format!("Installing local embedding model {model_id}"),
        current: Some(current_count),
        total: Some(total_count),
        failed: Some(0),
        target_type: Some("local_embedding_model".to_string()),
        target_id: Some(model_id.clone()),
        target_label: Some(model_id.clone()),
        embedding_provider: embedding_provider.clone(),
        embedding_model: embedding_model.clone(),
        error: None,
        updated_at_ts: now_ts(),
    });

    let db = state.controller_db.clone();
    let sink = state.job_event_sink();
    let background_job_id = job_id.clone();
    let background_lock_key = lock_key.clone();
    tauri::async_runtime::spawn(async move {
        let _ = db
            .update_job(JobUpdateInput {
                id: background_job_id.clone(),
                status: JobStatus::Running,
                stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
                message: Some(format!("Downloading local embedding model {model_id}")),
                current_count: None,
                total_count: None,
                failed_count: Some(0),
                result_json: None,
                error_message: None,
            })
            .await;
        sink.emit_job_event(JobEventPayload {
            job_id: background_job_id.clone(),
            item_id: None,
            kind: JobKind::ModelDownload.as_str().to_string(),
            status: JobStatus::Running.as_str().to_string(),
            stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
            title: "Model download".to_string(),
            message: format!("Downloading local embedding model {model_id}"),
            current: None,
            total: None,
            failed: Some(0),
            target_type: Some("local_embedding_model".to_string()),
            target_id: Some(model_id.clone()),
            target_label: Some(model_id.clone()),
            embedding_provider: embedding_provider.clone(),
            embedding_model: embedding_model.clone(),
            error: None,
            updated_at_ts: now_ts(),
        });

        let result = installer(model_id.clone(), local_embedding_data_dir, cache_dir).await;

        match result {
            Ok(()) => {
                let _ = db
                    .update_job(JobUpdateInput {
                        id: background_job_id.clone(),
                        status: JobStatus::Succeeded,
                        stage: JobStage::ModelDownloadFinished.as_str().to_string(),
                        message: Some(format!("Installed local embedding model {model_id}")),
                        current_count: None,
                        total_count: None,
                        failed_count: Some(0),
                        result_json: Some(serde_json::json!({ "model_id": model_id.clone() })),
                        error_message: None,
                    })
                    .await;
                sink.emit_job_event(JobEventPayload {
                    job_id: background_job_id.clone(),
                    item_id: None,
                    kind: JobKind::ModelDownload.as_str().to_string(),
                    status: JobStatus::Succeeded.as_str().to_string(),
                    stage: JobStage::ModelDownloadFinished.as_str().to_string(),
                    title: "Model download".to_string(),
                    message: format!("Installed local embedding model {model_id}"),
                    current: None,
                    total: None,
                    failed: Some(0),
                    target_type: Some("local_embedding_model".to_string()),
                    target_id: Some(model_id.clone()),
                    target_label: Some(model_id.clone()),
                    embedding_provider: embedding_provider.clone(),
                    embedding_model: embedding_model.clone(),
                    error: None,
                    updated_at_ts: now_ts(),
                });
            }
            Err(error) => {
                let error_message = error.to_string();
                let _ = db
                    .update_job(JobUpdateInput {
                        id: background_job_id.clone(),
                        status: JobStatus::Failed,
                        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
                        message: Some(format!(
                            "Failed to install local embedding model {model_id}"
                        )),
                        current_count: None,
                        total_count: None,
                        failed_count: Some(1),
                        result_json: None,
                        error_message: Some(error_message.clone()),
                    })
                    .await;
                sink.emit_job_event(JobEventPayload {
                    job_id: background_job_id.clone(),
                    item_id: None,
                    kind: JobKind::ModelDownload.as_str().to_string(),
                    status: JobStatus::Failed.as_str().to_string(),
                    stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
                    title: "Model download".to_string(),
                    message: format!("Failed to install local embedding model {model_id}"),
                    current: None,
                    total: None,
                    failed: Some(1),
                    target_type: Some("local_embedding_model".to_string()),
                    target_id: Some(model_id.clone()),
                    target_label: Some(model_id.clone()),
                    embedding_provider: embedding_provider.clone(),
                    embedding_model: embedding_model.clone(),
                    error: Some(error_message),
                    updated_at_ts: now_ts(),
                });
            }
        }

        let _ = db
            .release_job_lock(&background_lock_key, &background_job_id)
            .await;
    });

    Ok(JobStartPayload {
        job_id,
        accepted: true,
        status: JobStatus::Running.as_str().to_string(),
        message: "Model download started.".to_string(),
    })
}

#[doc(hidden)]
pub async fn start_model_download_payload_with_installer_for_test<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<JobStartPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<()>> + Send + 'static,
{
    start_model_download_payload_with_installer(state, model_id, installer).await
}

pub async fn delete_local_embedding_model_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<LocalEmbeddingModelsPayload> {
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    delete_local_model_cache_for_app_data_dir(model_id, &local_embedding_data_dir, &cache_dir)
        .await?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    local_embedding_models_payload_from_settings(
        settings.as_ref(),
        &local_embedding_data_dir,
        &cache_dir,
    )
    .await
}

pub async fn sign_out_current_account_payload(state: &AppState) -> AppResult<SettingsPayload> {
    state.controller_db.clear_github_session().await?;
    state
        .secret_store
        .delete_secret(&crate::storage::secrets::secret_key_for(
            None,
            "github_token",
        ))?;
    state.replace_mounted_account(None);
    load_settings_payload_for_state(state).await
}

async fn delete_account_storage_root(account_root: &std::path::Path) -> AppResult<()> {
    let account_root = account_root.to_path_buf();
    let mut last_error = None;
    for attempt in 0..5 {
        let deletion_path = account_root.clone();
        let delete_result =
            tokio::task::spawn_blocking(move || std::fs::remove_dir_all(deletion_path))
                .await
                .map_err(|err| {
                    AppError::Storage(format!("join account storage deletion task: {err}"))
                })?;
        match delete_result {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(err) if attempt < 4 => {
                last_error = Some(err);
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(err) => {
                return Err(AppError::Storage(format!("delete account storage: {err}")));
            }
        }
    }

    let err = last_error.expect("retry loop stores the last deletion error");
    Err(AppError::Storage(format!("delete account storage: {err}")))
}

pub async fn purge_current_account_and_sign_out_payload(
    state: &AppState,
) -> AppResult<SettingsPayload> {
    let current_account = current_account_required_from_controller(state).await?;
    let mounted = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    if mounted.db.has_running_sync(current_account.id).await? {
        return Err(AppError::Config(PURGE_SYNC_RUNNING_MESSAGE.to_string()));
    }
    if mounted
        .db
        .has_running_repository_jobs(current_account.id)
        .await?
    {
        return Err(AppError::Config(
            PURGE_REPOSITORY_JOBS_RUNNING_MESSAGE.to_string(),
        ));
    }

    let account_root = std::path::Path::new(&mounted.sqlite_db_path)
        .parent()
        .ok_or_else(|| AppError::Storage("resolve account root".to_string()))?
        .to_path_buf();

    // Release the mounted runtime handles before deleting the account directory on disk.
    state.replace_mounted_account(None);
    mounted.db.pool().close().await;
    drop(mounted);

    delete_account_storage_root(&account_root).await?;
    state
        .controller_db
        .delete_account_by_id(current_account.id)
        .await?;
    state
        .controller_db
        .clear_user_profile_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    load_settings_payload_for_state(state).await
}

pub async fn start_embedding_index_build_job_payload_for_state(
    state: &AppState,
) -> AppResult<JobStartPayload> {
    let _ = current_account_required_from_controller(state).await?;
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?
        .ok_or_else(|| AppError::Config("Embedding model is not configured".to_string()))?;
    let Some((provider, model)) = embedding_key_from_settings(Some(&settings)) else {
        return Err(AppError::Config(
            "Embedding model is not configured".to_string(),
        ));
    };

    let completed = start_or_resume_unified_embedding_index_job(
        &account.db,
        account.account_id,
        &provider,
        &model,
        None,
        Some(state.job_event_sink()),
    )
    .await?;

    if completed {
        promote_active_embedding_model_if_strictly_ready(
            &state.controller_db,
            &account.db,
            &provider,
            &model,
        )
        .await?;
    }

    Ok(JobStartPayload {
        job_id: unified_embedding_index_job_id(account.account_id, &provider, &model),
        accepted: true,
        status: if completed {
            JobStatus::Succeeded.as_str().to_string()
        } else {
            JobStatus::Running.as_str().to_string()
        },
        message: if completed {
            "Embedding index is ready.".to_string()
        } else {
            "Embedding index build started.".to_string()
        },
    })
}

pub async fn save_settings_payload_for_state(
    state: &AppState,
    input: SettingsInput,
) -> AppResult<SettingsPayload> {
    let previous = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let merged = normalize_settings_for_persist(merge_settings(previous.clone(), input));
    save_merged_settings_payload_for_state(state, previous, merged).await
}

pub async fn save_settings_patch_payload_for_state(
    state: &AppState,
    input: SettingsPatchInput,
) -> AppResult<SettingsPayload> {
    let previous = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let merged = normalize_settings_for_persist(merge_settings_patch(previous.clone(), input));
    save_merged_settings_payload_for_state(state, previous, merged).await
}

async fn save_merged_settings_payload_for_state(
    state: &AppState,
    previous: Option<AppSettings>,
    merged: SettingsInput,
) -> AppResult<SettingsPayload> {
    let (sqlite_db_path, vector_db_path) = mounted_storage_paths(state);
    let local_embedding_data_dir = state.local_embedding_data_dir();
    validate_local_embedding_settings_for_persist(&merged, &local_embedding_data_dir).await?;

    let embedding_changed =
        embedding_key_from_settings(previous.as_ref()) != embedding_key_from_input(&merged);
    let mounted = mounted_account(state);
    let target_embedding = embedding_key_from_input(&merged);

    state
        .controller_db
        .upsert_settings_with_secrets(merged, state.secret_store.as_ref())
        .await?;

    if embedding_changed {
        if let (Some(account), Some((provider, model))) = (mounted.as_ref(), target_embedding) {
            start_or_promote_embedding_index_job(state, account, &provider, &model).await?;
        }
    }

    let _ = state.controller_db.current_account().await?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let storage_usage = calculate_storage_usage_async(&sqlite_db_path, &vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    build_settings_payload(
        settings,
        storage_usage,
        Some(local_embedding_data_dir.as_path()),
        mounted.as_ref().map(|account| &account.db),
    )
    .await
}

fn embedding_key_from_settings(settings: Option<&AppSettings>) -> Option<(String, String)> {
    let settings = settings?;
    let provider = non_empty(settings.embedding_provider.as_deref())?;
    let model = non_empty(settings.embedding_model.as_deref())?;
    Some((provider.to_string(), model.to_string()))
}

fn active_embedding_key_from_settings(settings: Option<&AppSettings>) -> Option<(String, String)> {
    let settings = settings?;
    let provider = non_empty(settings.active_embedding_provider.as_deref())?;
    let model = non_empty(settings.active_embedding_model.as_deref())?;
    Some((provider.to_string(), model.to_string()))
}

fn embedding_key_from_input(input: &SettingsInput) -> Option<(String, String)> {
    let provider = non_empty(input.embedding_provider.as_deref())?;
    let model = non_empty(input.embedding_model.as_deref())?;
    Some((provider.to_string(), model.to_string()))
}

async fn start_or_promote_embedding_index_job(
    state: &AppState,
    account: &MountedAccountState,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<()> {
    let completed = start_or_resume_unified_embedding_index_job(
        &account.db,
        account.account_id,
        embedding_provider,
        embedding_model,
        None,
        Some(state.job_event_sink()),
    )
    .await?;
    if completed {
        promote_active_embedding_model_if_strictly_ready(
            &state.controller_db,
            &account.db,
            embedding_provider,
            embedding_model,
        )
        .await?;
    }

    Ok(())
}

async fn list_repositories_payload_for_state(
    state: &AppState,
    input: RepositoryListInput,
) -> AppResult<RepositoryListPayload> {
    let Some(account_db) = mounted_account(state).map(|account| account.db.clone()) else {
        return Ok(RepositoryListPayload {
            total: 0,
            repositories: vec![],
        });
    };
    let Some(account) = state.controller_db.current_account().await? else {
        return Ok(RepositoryListPayload {
            total: 0,
            repositories: vec![],
        });
    };
    let repositories = account_db
        .list_repositories(account.id, &input)
        .await?
        .into_iter()
        .map(RepositoryListItemPayload::from)
        .collect::<Vec<_>>();

    Ok(RepositoryListPayload {
        total: repositories.len() as i64,
        repositories,
    })
}

async fn get_repository_detail_payload_for_state(
    state: &AppState,
    repository_id: i64,
) -> AppResult<RepositoryDetailPayload> {
    let account = current_account_required_from_controller(state).await?;
    let repository_db = account_db_required(state)?;
    let repository = repository_db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let analysis = repository_db.get_repo_analysis(repository_id).await?;

    Ok(RepositoryDetailPayload {
        id: repository.id,
        github_id: repository.github_id,
        name: repository.name,
        full_name: repository.full_name,
        owner_login: repository.owner_login,
        description: repository.description,
        topics: repository.topics,
        primary_language: repository.language,
        license: repository.license,
        visibility: repository.visibility,
        archived: repository.archived.unwrap_or(false),
        disabled: repository.disabled.unwrap_or(false),
        is_fork: repository.is_fork.unwrap_or(false),
        default_branch: repository.default_branch,
        homepage: repository.homepage,
        html_url: repository.html_url,
        stars: repository.stargazers_count,
        watchers: repository.watchers_count,
        forks: repository.forks_count,
        open_issues_count: repository.open_issues_count.unwrap_or(0),
        size: repository.size,
        starred_at: repository.starred_at,
        created_at: repository.created_at,
        updated_at: repository.updated_at,
        pushed_at: repository.pushed_at,
        has_issues: repository.has_issues.unwrap_or(false),
        has_discussions: repository.has_discussions.unwrap_or(false),
        has_wiki: repository.has_wiki.unwrap_or(false),
        has_pages: repository.has_pages.unwrap_or(false),
        analysis_status: if analysis.is_some() {
            "ready".to_string()
        } else {
            "pending".to_string()
        },
        ai_summary: analysis.as_ref().map(|analysis| analysis.summary.clone()),
        analysis_updated_at_ts: analysis.as_ref().map(|analysis| analysis.updated_at_ts),
        quality_score: analysis.as_ref().map(|analysis| analysis.quality_score),
        activity_score: analysis.as_ref().map(|analysis| analysis.activity_score),
        risk_level: analysis.map(|analysis| analysis.risk_level),
    })
}

async fn analyze_repository_payload_for_state(
    state: &AppState,
    repository_id: i64,
) -> AppResult<AnalyzeRepositoryPayload> {
    let account = current_account_required_from_controller(state).await?;
    let repository_db = account_db_required(state)?;
    let repository = repository_db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let already_queued =
        has_unfinished_repository_analysis_job_item(&repository_db, account.id, repository.id)
            .await?;

    let message = if already_queued {
        "Repository analysis already queued."
    } else {
        ensure_repository_analysis_job_item(&repository_db, account.id, repository.id).await?;
        "Repository analysis queued."
    };

    Ok(AnalyzeRepositoryPayload {
        analyzed: false,
        repository_id: Some(repository.id),
        repository_full_name: Some(repository.full_name),
        summary: None,
        quality_score: None,
        risk_level: None,
        dashboard: load_dashboard_payload_for_state(state).await?,
        message: message.to_string(),
    })
}

pub async fn get_job_center_payload_for_state(
    state: &AppState,
    input: JobCenterInput,
) -> AppResult<JobCenterPayload> {
    let filter = match input.filter.as_deref() {
        Some("running") => JobCenterFilter::Running,
        Some("failed") => JobCenterFilter::Failed,
        _ => JobCenterFilter::All,
    };
    let controller_items = job_center_payload_items_for_db(&state.controller_db, filter).await?;
    let mut items = controller_items.items;
    let mut failed_items = controller_items.failed_items;
    if let Some(account) = state.mounted_account() {
        let mut account_items = job_center_payload_items_for_db(&account.db, filter).await?;
        items.append(&mut account_items.items);
        failed_items.append(&mut account_items.failed_items);
    }
    items.sort_by(|left, right| {
        job_status_sort_rank_str(&left.status)
            .cmp(&job_status_sort_rank_str(&right.status))
            .then_with(|| right.updated_at_ts.cmp(&left.updated_at_ts))
    });
    let running_count = items
        .iter()
        .filter(|item| matches!(item.status.as_str(), "pending" | "running" | "waiting"))
        .count() as i64;
    let failed_count = items.iter().map(|item| item.failed_count).sum();
    let completed_recent_count = items
        .iter()
        .filter(|item| item.status == "succeeded")
        .count() as i64;
    let workers = job_worker_summaries_from_items(&items);
    failed_items.sort_by(|left, right| right.updated_at_ts.cmp(&left.updated_at_ts));
    failed_items.truncate(100);
    items.truncate(100);

    Ok(JobCenterPayload {
        overview: JobCenterOverviewPayload {
            running_count,
            failed_count,
            completed_recent_count,
        },
        workers,
        failed_items,
        items,
    })
}

struct JobCenterItemsForDb {
    items: Vec<JobCenterItemPayload>,
    failed_items: Vec<JobCenterDetailPayload>,
}

async fn job_center_payload_items_for_db(
    db: &Db,
    filter: JobCenterFilter,
) -> AppResult<JobCenterItemsForDb> {
    let rows = db.job_center_rows(filter).await?;
    let mut items = Vec::with_capacity(rows.len());
    let mut failed_items = Vec::new();
    for row in rows {
        let events = db
            .job_events_for_job(&row.id, 50)
            .await?
            .into_iter()
            .map(|event| JobCenterEventPayload {
                id: event.id,
                job_id: event.job_id,
                item_id: event.item_id,
                kind: event.kind.as_str().to_string(),
                status: event.status.as_str().to_string(),
                stage: event.stage,
                message: event.message,
                current_count: event.current_count,
                total_count: event.total_count,
                error: event.error_message,
                created_at_ts: event.created_at_ts,
            })
            .collect::<Vec<_>>();
        let counts = db.job_item_counts(&row.id).await?;
        let has_item_counts = counts.total_count > 0;
        let current_count = if has_item_counts {
            counts.succeeded_count
        } else {
            row.current_count
        };
        let total_count = if has_item_counts {
            counts.total_count
        } else {
            row.total_count
        };
        let failed_count = if has_item_counts {
            counts.failed_count
        } else {
            row.failed_count
        };
        let mut details = db
            .job_items_for_job(&row.id)
            .await?
            .into_iter()
            .filter(|item| item.status != JobStatus::Succeeded)
            .collect::<Vec<_>>();
        details.sort_by(|left, right| {
            job_detail_status_sort_rank(left.status)
                .cmp(&job_detail_status_sort_rank(right.status))
                .then_with(|| right.updated_at_ts.cmp(&left.updated_at_ts))
        });
        let mut details = details
            .into_iter()
            .map(|item| JobCenterDetailPayload {
                item_id: item.id,
                job_id: item.job_id,
                kind: item.kind.as_str().to_string(),
                target_type: item.target_type,
                target_id: item.target_id,
                target_label: item.target_label,
                status: item.status.as_str().to_string(),
                stage: item.stage,
                attempt_count: item.attempt_count,
                payload_json: item.payload_json,
                result_json: item.result_json,
                error: item.error_message,
                updated_at_ts: item.updated_at_ts,
            })
            .collect::<Vec<_>>();
        failed_items.extend(
            details
                .iter()
                .filter(|detail| detail.status == "failed")
                .cloned(),
        );
        let running_detail = details
            .iter()
            .find(|detail| detail.status == "running")
            .cloned();
        details.truncate(50);
        if !details.iter().any(|detail| detail.status == "running") {
            if let Some(running_detail) = running_detail {
                if details.len() == 50 {
                    details.pop();
                }
                details.push(running_detail);
            }
        }

        items.push(JobCenterItemPayload {
            job_id: row.id,
            kind: row.kind.as_str().to_string(),
            status: row.status.as_str().to_string(),
            stage: row.stage,
            title: row.title,
            message: row.message,
            progress: Some(ActivityProgressPayload {
                completed: current_count,
                total: total_count,
                label: format!("{current_count} / {total_count}"),
            }),
            succeeded_count: current_count,
            pending_count: counts.pending_count,
            running_count: counts.running_count,
            failed_count,
            details,
            events,
            error: row.error_message,
            updated_at_ts: row.updated_at_ts,
        });
    }
    Ok(JobCenterItemsForDb {
        items,
        failed_items,
    })
}

fn job_worker_summaries_from_items(items: &[JobCenterItemPayload]) -> Vec<JobWorkerSummaryPayload> {
    [
        ("repository_analysis", "Analysis Worker"),
        ("embedding_index", "Vector Worker"),
    ]
    .into_iter()
    .filter_map(|(kind, label)| job_worker_summary_from_items(kind, label, items))
    .collect()
}

fn job_worker_summary_from_items(
    kind: &str,
    label: &str,
    items: &[JobCenterItemPayload],
) -> Option<JobWorkerSummaryPayload> {
    let matching_items = items
        .iter()
        .filter(|item| item.kind == kind)
        .collect::<Vec<_>>();
    if matching_items.is_empty() {
        return None;
    }

    let completed_count = matching_items.iter().map(|item| item.succeeded_count).sum();
    let total_count = matching_items
        .iter()
        .filter_map(|item| item.progress.as_ref())
        .map(|progress| progress.total)
        .sum();
    let pending_count = matching_items.iter().map(|item| item.pending_count).sum();
    let running_count = matching_items.iter().map(|item| item.running_count).sum();
    let failed_count = matching_items.iter().map(|item| item.failed_count).sum();
    let succeeded_count = matching_items.iter().map(|item| item.succeeded_count).sum();
    let updated_at_ts = matching_items.iter().map(|item| item.updated_at_ts).max();
    let current_item = matching_items
        .iter()
        .flat_map(|item| item.details.iter())
        .find(|detail| detail.status == "running")
        .cloned();
    let stage = current_item
        .as_ref()
        .map(|detail| detail.stage.clone())
        .or_else(|| {
            matching_items
                .iter()
                .max_by_key(|item| item.updated_at_ts)
                .map(|item| item.stage.clone())
        })
        .unwrap_or_default();
    let status = if matching_items.iter().any(|item| item.status == "running") || running_count > 0
    {
        "running"
    } else if matching_items
        .iter()
        .any(|item| matches!(item.status.as_str(), "pending" | "waiting"))
        || pending_count > 0
    {
        "waiting"
    } else if matching_items.iter().any(|item| item.status == "failed") || failed_count > 0 {
        "failed"
    } else {
        "idle"
    };

    Some(JobWorkerSummaryPayload {
        key: kind.to_string(),
        kind: kind.to_string(),
        label: label.to_string(),
        status: status.to_string(),
        stage,
        current_item,
        completed_count,
        total_count,
        queued_count: pending_count,
        pending_count,
        running_count,
        failed_count,
        succeeded_count,
        last_updated_at: updated_at_ts,
        updated_at_ts,
        stale_after_seconds: JOB_WORKER_STALE_AFTER_SECONDS,
    })
}

fn job_status_sort_rank_str(status: &str) -> i32 {
    match status {
        "running" => 0,
        "pending" => 1,
        "waiting" => 2,
        "failed" => 3,
        _ => 4,
    }
}

fn job_detail_status_sort_rank(status: JobStatus) -> i32 {
    match status {
        JobStatus::Failed => 0,
        JobStatus::Running => 1,
        JobStatus::Waiting => 2,
        JobStatus::Pending => 3,
        _ => 4,
    }
}

pub async fn clear_failed_jobs_payload_for_state(
    state: &AppState,
) -> AppResult<JobMaintenancePayload> {
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let job_count = account
        .db
        .cancel_failed_jobs("cleared_failed", "Cleared failed background job")
        .await?;
    Ok(JobMaintenancePayload {
        affected_count: job_count,
    })
}

pub async fn retry_failed_jobs_payload_for_state(
    state: &AppState,
) -> AppResult<JobMaintenancePayload> {
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let analysis_job_count = account
        .db
        .retry_failed_job_items(
            JobKind::RepositoryAnalysis,
            "analysis_pending",
            "analysis_running_llm",
            "Retrying repository analysis",
        )
        .await?;
    let embedding_job_count = account
        .db
        .retry_failed_job_items(
            JobKind::EmbeddingIndex,
            JobStage::EmbeddingPreparing.as_str(),
            JobStage::EmbeddingGenerating.as_str(),
            "Retrying vector index",
        )
        .await?;
    Ok(JobMaintenancePayload {
        affected_count: analysis_job_count + embedding_job_count,
    })
}

pub async fn retry_job_items_payload_for_state(
    state: &AppState,
    input: RetryJobItemsInput,
) -> AppResult<JobMaintenancePayload> {
    let Some(account) = mounted_account(state) else {
        return Ok(JobMaintenancePayload { affected_count: 0 });
    };
    let affected_count = account
        .db
        .retry_failed_job_items_by_ids(
            Some(account.account_id),
            &[JobKind::RepositoryAnalysis, JobKind::EmbeddingIndex],
            &input.item_ids,
        )
        .await?;
    Ok(JobMaintenancePayload { affected_count })
}

#[tauri::command]
pub async fn retry_failed_jobs(
    state: State<'_, AppState>,
) -> Result<JobMaintenancePayload, CommandError> {
    retry_failed_jobs_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to retry failed jobs"))
}

#[tauri::command]
pub async fn retry_job_items(
    state: State<'_, AppState>,
    input: RetryJobItemsInput,
) -> Result<JobMaintenancePayload, CommandError> {
    retry_job_items_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to retry selected jobs"))
}

#[tauri::command]
pub async fn clear_failed_jobs(
    state: State<'_, AppState>,
) -> Result<JobMaintenancePayload, CommandError> {
    clear_failed_jobs_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to clear failed jobs"))
}

pub async fn run_ai_finder_command_payload_for_state(
    state: &AppState,
    input: AiFinderInput,
) -> AppResult<AiFinderPayload> {
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let Some(settings_ref) = settings.as_ref() else {
        return Err(AppError::Config(
            "AI search is unavailable: no_active_embedding_model".to_string(),
        ));
    };
    let readiness = embedding_search_payload_for_settings(
        Some(&account.db),
        settings_ref,
        Some(&state.local_embedding_data_dir()),
    )
    .await?;
    if !readiness.active_search_available {
        let reason = readiness
            .search_unavailable_reason
            .unwrap_or_else(|| "active_index_unavailable".to_string());
        return Err(AppError::Config(format!(
            "AI search is unavailable: {reason}"
        )));
    }
    run_ai_finder_command_payload(
        &account.db,
        account.account_id,
        &account.vector_db_path,
        &state.local_embedding_data_dir(),
        settings,
        input,
    )
    .await
}

fn validate_external_url(url: &str) -> AppResult<Url> {
    let parsed =
        Url::parse(url).map_err(|err| AppError::Config(format!("Invalid external URL: {err}")))?;
    let lower_url = url.to_ascii_lowercase();
    if !lower_url.starts_with("http://") && !lower_url.starts_with("https://") {
        return Err(AppError::Config(
            "External URL must use an explicit http(s) network URL".to_string(),
        ));
    }

    match parsed.scheme() {
        "http" | "https" => {}
        scheme => Err(AppError::Config(format!(
            "Unsupported external URL scheme: {scheme}"
        )))?,
    }

    if parsed.host_str().is_none() {
        return Err(AppError::Config(
            "External URL must include a network host".to_string(),
        ));
    }

    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(AppError::Config(
            "External URL must not include credentials".to_string(),
        ));
    }

    Ok(parsed)
}

fn open_external_url_payload(app: &AppHandle, url: &str) -> AppResult<()> {
    let parsed = validate_external_url(url)?;
    app.opener()
        .open_url(parsed.as_str(), None::<&str>)
        .map_err(|err| AppError::Config(format!("Failed to open external URL: {err}")))
}

fn callback_locale(accept_language: Option<&str>) -> &'static str {
    if accept_language
        .unwrap_or_default()
        .to_ascii_lowercase()
        .contains("zh")
    {
        "zh-CN"
    } else {
        "en"
    }
}

fn github_callback_html(success: bool, accept_language: Option<&str>) -> &'static str {
    match (success, callback_locale(accept_language)) {
        (true, "zh-CN") => {
            "<html><body><h1>GitHub 登录完成</h1><p>可以返回 StarTools 继续操作。</p></body></html>"
        }
        (false, "zh-CN") => {
            "<html><body><h1>GitHub 登录失败</h1><p>请返回 StarTools 后重试。</p></body></html>"
        }
        (true, _) => {
            "<html><body><h1>GitHub login complete</h1><p>You can return to StarTools.</p></body></html>"
        }
        (false, _) => {
            "<html><body><h1>GitHub login failed</h1><p>Return to StarTools and try again.</p></body></html>"
        }
    }
}

fn embedded_github_oauth_config() -> EmbeddedGitHubOAuthConfig {
    EmbeddedGitHubOAuthConfig {
        client_id: non_empty(option_env!("STARTOOLS_GITHUB_CLIENT_ID")),
        client_secret: non_empty(option_env!("STARTOOLS_GITHUB_CLIENT_SECRET")),
    }
}

fn resolve_github_oauth_credentials(
    settings: Option<AppSettings>,
    embedded: EmbeddedGitHubOAuthConfig,
) -> Option<(String, String)> {
    if let (Some(client_id), Some(client_secret)) = (embedded.client_id, embedded.client_secret) {
        return Some((client_id.to_string(), client_secret.to_string()));
    }

    let settings = settings?;
    let client_id = non_empty(settings.github_client_id.as_deref())?;
    let client_secret = non_empty(settings.github_client_secret.as_deref())?;

    Some((client_id.to_string(), client_secret.to_string()))
}

pub async fn semantic_search_payloads(query: &str) -> AppResult<Vec<SearchResultPayload>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }

    Ok(vec![])
}

pub async fn semantic_search_payloads_for_state(
    state: &AppState,
    query: &str,
) -> AppResult<Vec<SearchResultPayload>> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }

    let finder = run_ai_finder_command_payload_for_state(
        state,
        AiFinderInput {
            query: query.to_string(),
            clarification_answer: None,
            locale: None,
        },
    )
    .await?;

    Ok(finder
        .candidates
        .into_iter()
        .map(|candidate| SearchResultPayload {
            entity_type: "repository".to_string(),
            entity_id: candidate.id,
            title: candidate.full_name,
            summary: candidate
                .ai_summary_snippet
                .unwrap_or(candidate.primary_reason),
            match_source: "repo_analysis_summary".to_string(),
            score: Some((candidate.score as f32 / 100.0).clamp(0.0, 1.0)),
        })
        .collect())
}

pub async fn save_settings_payload_with_storage_paths_and_local_embedding_data_dir(
    db: &Db,
    sqlite_db_path: &str,
    vector_db_path: &str,
    local_embedding_data_dir: &std::path::Path,
    input: SettingsInput,
) -> AppResult<SettingsPayload> {
    let merged = normalize_settings_for_persist(merge_settings(db.get_settings().await?, input));
    validate_local_embedding_settings_for_persist(&merged, local_embedding_data_dir).await?;
    db.upsert_settings(merged).await?;
    let _ = db.current_account().await?;
    let settings = db.get_settings().await?;
    let storage_usage = calculate_storage_usage_async(sqlite_db_path, vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    build_settings_payload(
        settings,
        storage_usage,
        Some(local_embedding_data_dir),
        Some(db),
    )
    .await
}

async fn validate_local_embedding_settings_for_persist(
    input: &SettingsInput,
    local_embedding_data_dir: &std::path::Path,
) -> AppResult<()> {
    let Some(provider) = input.embedding_provider.as_deref().map(str::trim) else {
        return Ok(());
    };
    if !matches!(provider, "local-fastembed" | "local_fastembed") {
        return Ok(());
    }

    let model_id = input
        .embedding_model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .ok_or_else(|| {
            AppError::Config(
                "local embedding model must be installed before it can be selected".to_string(),
            )
        })?;
    let cache_dir = local_embedding_cache_dir_from_data_dir(local_embedding_data_dir);
    let installed = local_model_statuses_for_app_data_dir(local_embedding_data_dir, &cache_dir)
        .await?
        .into_iter()
        .any(|status| status.id == model_id && status.installed);

    if installed {
        Ok(())
    } else {
        Err(AppError::Config(format!(
            "local embedding model '{model_id}' must be installed before it can be selected"
        )))
    }
}

async fn chat_config_from_state(state: &AppState) -> AppResult<RigChatConfig> {
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?
        .ok_or_else(|| AppError::Config("AI settings are not configured".to_string()))?;
    rig_chat_config_from_settings(&settings)
}

async fn vector_store_from_active_settings(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
    local_embedding_data_dir: &Path,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    let Some((provider, model)) = active_embedding_key_from_settings(settings) else {
        return Ok(None);
    };
    let embedding_base_url = settings.and_then(|settings| {
        settings
            .embedding_base_url
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    });
    let embedding_api_key = settings.and_then(|settings| {
        settings
            .embedding_api_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
    });

    build_vector_store_from_embedding_model_with_local_embedding_data_dir(
        &provider,
        &model,
        embedding_base_url,
        embedding_api_key,
        vector_db_path,
        local_embedding_data_dir,
    )
    .await
}

async fn run_ai_finder_command_payload(
    db: &Db,
    account_id: i64,
    vector_db_path: &str,
    local_embedding_data_dir: &Path,
    settings: Option<AppSettings>,
    input: AiFinderInput,
) -> AppResult<AiFinderPayload> {
    let vector_store = vector_store_from_active_settings(
        settings.as_ref(),
        vector_db_path,
        local_embedding_data_dir,
    )
    .await?;

    if let Some(vector_store) = vector_store.as_ref() {
        run_ai_finder_payload_for_account(db, account_id, input, Some(vector_store.as_ref())).await
    } else {
        run_ai_finder_payload_for_account(db, account_id, input, None).await
    }
}

async fn test_chat_model_payload(state: &AppState) -> AppResult<ChatTestPayload> {
    let config = chat_config_from_state(state).await?;
    let analyzer = RigRepoAnalyzer::new(config.clone());
    let message = analyzer.test_chat().await?;
    Ok(ChatTestPayload {
        provider: config.provider,
        model: config.model,
        message,
    })
}

impl From<RepositoryBrowseRow> for RepositoryListItemPayload {
    fn from(row: RepositoryBrowseRow) -> Self {
        Self {
            id: row.id,
            full_name: row.full_name,
            description: row.description,
            primary_language: row.primary_language,
            topics: row.topics,
            starred_at: row.starred_at,
            pushed_at: row.pushed_at,
            archived: row.archived,
            analysis_status: row.analysis_status,
            quality_score: row.quality_score,
            risk_level: row.risk_level,
            ai_summary_snippet: row.ai_summary_snippet,
        }
    }
}

pub async fn list_repositories_payload(
    db: &Db,
    input: RepositoryListInput,
) -> AppResult<RepositoryListPayload> {
    let Some(account) = db.current_account().await? else {
        return Ok(RepositoryListPayload {
            total: 0,
            repositories: vec![],
        });
    };
    let repositories = db
        .list_repositories(account.id, &input)
        .await?
        .into_iter()
        .map(RepositoryListItemPayload::from)
        .collect::<Vec<_>>();

    Ok(RepositoryListPayload {
        total: repositories.len() as i64,
        repositories,
    })
}

pub async fn get_repository_detail_payload(
    db: &Db,
    repository_id: i64,
) -> AppResult<RepositoryDetailPayload> {
    let account = current_account_required(db).await?;
    let repository = db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let analysis = db.get_repo_analysis(repository_id).await?;

    Ok(RepositoryDetailPayload {
        id: repository.id,
        github_id: repository.github_id,
        name: repository.name,
        full_name: repository.full_name,
        owner_login: repository.owner_login,
        description: repository.description,
        topics: repository.topics,
        primary_language: repository.language,
        license: repository.license,
        visibility: repository.visibility,
        archived: repository.archived.unwrap_or(false),
        disabled: repository.disabled.unwrap_or(false),
        is_fork: repository.is_fork.unwrap_or(false),
        default_branch: repository.default_branch,
        homepage: repository.homepage,
        html_url: repository.html_url,
        stars: repository.stargazers_count,
        watchers: repository.watchers_count,
        forks: repository.forks_count,
        open_issues_count: repository.open_issues_count.unwrap_or(0),
        size: repository.size,
        starred_at: repository.starred_at,
        created_at: repository.created_at,
        updated_at: repository.updated_at,
        pushed_at: repository.pushed_at,
        has_issues: repository.has_issues.unwrap_or(false),
        has_discussions: repository.has_discussions.unwrap_or(false),
        has_wiki: repository.has_wiki.unwrap_or(false),
        has_pages: repository.has_pages.unwrap_or(false),
        analysis_status: if analysis.is_some() {
            "ready".to_string()
        } else {
            "pending".to_string()
        },
        ai_summary: analysis.as_ref().map(|analysis| analysis.summary.clone()),
        analysis_updated_at_ts: analysis.as_ref().map(|analysis| analysis.updated_at_ts),
        quality_score: analysis.as_ref().map(|analysis| analysis.quality_score),
        activity_score: analysis.as_ref().map(|analysis| analysis.activity_score),
        risk_level: analysis.map(|analysis| analysis.risk_level),
    })
}

pub async fn analyze_repository_payload(
    db: &Db,
    repository_id: i64,
) -> AppResult<AnalyzeRepositoryPayload> {
    let account = current_account_required(db).await?;
    let repository = db
        .get_repository_for_account(account.id, repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let already_queued =
        has_unfinished_repository_analysis_job_item(db, repository.account_id, repository.id)
            .await?;

    let message = if already_queued {
        "Repository analysis already queued."
    } else {
        ensure_repository_analysis_job_item(db, repository.account_id, repository.id).await?;
        "Repository analysis queued."
    };

    Ok(AnalyzeRepositoryPayload {
        analyzed: false,
        repository_id: Some(repository.id),
        repository_full_name: Some(repository.full_name),
        summary: None,
        quality_score: None,
        risk_level: None,
        dashboard: load_dashboard_payload(db).await?,
        message: message.to_string(),
    })
}

async fn current_account_required(db: &Db) -> AppResult<crate::storage::repositories::AccountRow> {
    db.current_account()
        .await?
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

fn sync_request_payload_from_result(result: SyncRequestResult) -> SyncRequestPayload {
    SyncRequestPayload {
        accepted: result.accepted,
        current_run_id: result.current_run_id,
        job_id: result
            .current_run_id
            .map(crate::activity_events::sync_job_id),
        message: result.message,
    }
}

async fn request_sync_payload(
    supervisor: &SyncSupervisor,
    trigger_source: crate::storage::SyncTriggerSource,
) -> AppResult<SyncRequestPayload> {
    let result = supervisor.request_sync(trigger_source).await?;
    Ok(sync_request_payload_from_result(result))
}

async fn github_login_payload(app: &AppHandle, state: &AppState) -> AppResult<GitHubLoginPayload> {
    let app_data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|err| AppError::Config(format!("resolve app data directory: {err}")))?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let (client_id, client_secret) =
        resolve_github_oauth_credentials(settings, embedded_github_oauth_config()).ok_or_else(
            || AppError::Config("GitHub sign-in is unavailable in this build".to_string()),
        )?;

    let listener = TcpListener::bind((GITHUB_CALLBACK_HOST, 0))
        .await
        .map_err(|err| {
            AppError::Config(format!(
                "GitHub OAuth callback listener is unavailable: {err}"
            ))
        })?;
    let callback_port = listener
        .local_addr()
        .map_err(|err| {
            AppError::Config(format!(
                "GitHub OAuth callback listener address was unavailable: {err}"
            ))
        })?
        .port();
    let callback_url = github_callback_url_for_port(callback_port);
    let oauth_client = GitHubOAuthClient::new(client_id, client_secret, callback_url);
    let session = create_login_session();
    let authorize_url = oauth_client.authorize_url(&session.state, &session.code_challenge)?;

    app.opener()
        .open_url(authorize_url.as_str(), None::<&str>)
        .map_err(|err| {
            AppError::Config(format!("Failed to open GitHub login in browser: {err}"))
        })?;

    let (mut stream, callback) = accept_github_callback(listener).await?;
    let accept_language = callback.accept_language.clone();
    let outcome =
        finish_github_login(state, &app_data_dir, &oauth_client, &session, callback).await;

    let (status_code, body) = match &outcome {
        Ok(_) => (200, github_callback_html(true, accept_language.as_deref())),
        Err(_) => (400, github_callback_html(false, accept_language.as_deref())),
    };
    let _ = write_html_response(&mut stream, status_code, body).await;

    outcome
}

async fn finish_github_login(
    state: &AppState,
    app_data_dir: &std::path::Path,
    oauth_client: &GitHubOAuthClient,
    session: &crate::github::GitHubLoginSession,
    callback: GitHubCallbackQuery,
) -> AppResult<GitHubLoginPayload> {
    if let Some(error) = callback.error {
        let description = callback.error_description.unwrap_or_default();
        let message = if description.trim().is_empty() {
            format!("GitHub login failed: {error}")
        } else {
            format!("GitHub login failed: {error}: {description}")
        };
        return Err(AppError::GitHub(message));
    }

    let code = callback
        .code
        .as_deref()
        .filter(|code| !code.trim().is_empty())
        .ok_or_else(|| {
            AppError::GitHub("GitHub login failed: missing authorization code".to_string())
        })?;
    let callback_state = callback
        .state
        .as_deref()
        .filter(|state| !state.trim().is_empty())
        .ok_or_else(|| AppError::GitHub("GitHub login failed: missing state".to_string()))?;

    if callback_state != session.state {
        return Err(AppError::GitHub(
            "GitHub login failed: state validation failed".to_string(),
        ));
    }

    let access_token = oauth_client
        .exchange_code(code, &session.code_verifier)
        .await?;
    let client = GitHubClient::new(access_token.access_token.clone());
    let user = client.fetch_current_user().await?;
    let adopt_account_id = state
        .controller_db
        .current_account()
        .await?
        .filter(|account| account.github_user_id == 0)
        .map(|account| account.id);
    let account_id = state
        .controller_db
        .upsert_account_identity_with_adoption(
            user.id,
            &user.login,
            client.token(),
            adopt_account_id,
        )
        .await?;
    let _paths = ensure_account_storage_initialized(app_data_dir, &user.id.to_string()).await?;
    persist_settings_patch(
        state,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some(access_token.access_token),
            active_account_id: Some(account_id),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await?;
    mount_active_account_into_state(state, app_data_dir).await?;
    Ok(GitHubLoginPayload {
        github_login: user.login,
    })
}

async fn accept_github_callback(
    listener: TcpListener,
) -> AppResult<(tokio::net::TcpStream, GitHubCallbackQuery)> {
    let (mut stream, _) = timeout(
        Duration::from_secs(GITHUB_LOGIN_TIMEOUT_SECS),
        listener.accept(),
    )
    .await
    .map_err(|_| {
        AppError::GitHub("GitHub login timed out waiting for browser callback".to_string())
    })?
    .map_err(|err| AppError::GitHub(format!("GitHub callback failed: {err}")))?;

    let mut buffer = vec![0_u8; 8192];
    let bytes_read = timeout(Duration::from_secs(10), stream.read(&mut buffer))
        .await
        .map_err(|_| {
            AppError::GitHub("GitHub callback timed out while reading request".to_string())
        })?
        .map_err(|err| AppError::GitHub(format!("GitHub callback read failed: {err}")))?;

    let request = String::from_utf8_lossy(&buffer[..bytes_read]).to_string();
    let request_line = request
        .lines()
        .next()
        .ok_or_else(|| AppError::GitHub("GitHub callback was empty".to_string()))?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();

    if method != "GET" {
        return Err(AppError::GitHub(
            "GitHub callback used an unsupported method".to_string(),
        ));
    }

    let url = Url::parse(&format!("http://{GITHUB_CALLBACK_HOST}{target}"))
        .map_err(|err| AppError::GitHub(format!("GitHub callback URL was invalid: {err}")))?;
    if url.path() != GITHUB_CALLBACK_PATH {
        return Err(AppError::GitHub(
            "GitHub callback path did not match".to_string(),
        ));
    }

    let callback = GitHubCallbackQuery {
        code: url
            .query_pairs()
            .find(|(key, _)| key == "code")
            .map(|(_, value)| value.to_string()),
        state: url
            .query_pairs()
            .find(|(key, _)| key == "state")
            .map(|(_, value)| value.to_string()),
        error: url
            .query_pairs()
            .find(|(key, _)| key == "error")
            .map(|(_, value)| value.to_string()),
        error_description: url
            .query_pairs()
            .find(|(key, _)| key == "error_description")
            .map(|(_, value)| value.to_string()),
        accept_language: request
            .lines()
            .skip(1)
            .take_while(|line| !line.trim().is_empty())
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                if name.eq_ignore_ascii_case("accept-language") {
                    Some(value.trim().to_string())
                } else {
                    None
                }
            }),
    };

    Ok((stream, callback))
}

async fn write_html_response(
    stream: &mut tokio::net::TcpStream,
    status_code: u16,
    body: &str,
) -> AppResult<()> {
    let reason = match status_code {
        200 => "OK",
        400 => "Bad Request",
        _ => "OK",
    };
    let response = format!(
        "HTTP/1.1 {status_code} {reason}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|err| AppError::GitHub(format!("write GitHub callback response: {err}")))?;
    Ok(())
}

async fn persist_settings_patch(state: &AppState, patch: SettingsInput) -> AppResult<()> {
    let merged = normalize_settings_for_persist(merge_settings(
        state
            .controller_db
            .get_settings_with_secrets(state.secret_store.as_ref())
            .await?,
        patch,
    ));
    state
        .controller_db
        .upsert_settings_with_secrets(merged, state.secret_store.as_ref())
        .await
}

fn normalize_settings_for_persist(mut input: SettingsInput) -> SettingsInput {
    if input
        .github_token
        .as_deref()
        .is_some_and(|token| token.trim().is_empty())
    {
        input.github_token = Some(String::new());
        input.active_account_id = None;
    }

    input
}

fn empty_app_settings() -> AppSettings {
    AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }
}

fn patch_value<T>(patch: Option<Option<T>>, existing: Option<T>) -> Option<T> {
    match patch {
        Some(value) => value,
        None => existing,
    }
}

fn merge_settings(existing: Option<AppSettings>, patch: SettingsInput) -> SettingsInput {
    let existing = existing.unwrap_or_else(empty_app_settings);

    SettingsInput {
        github_client_id: patch.github_client_id.or(existing.github_client_id),
        github_client_secret: patch.github_client_secret.or(existing.github_client_secret),
        github_token: patch.github_token.or(existing.github_token),
        active_account_id: patch.active_account_id.or(existing.active_account_id),
        chat_provider: patch.chat_provider.or(existing.chat_provider),
        chat_base_url: patch.chat_base_url.or(existing.chat_base_url),
        chat_api_key: patch.chat_api_key.or(existing.chat_api_key),
        chat_model: patch.chat_model.or(existing.chat_model),
        embedding_provider: patch.embedding_provider.or(existing.embedding_provider),
        embedding_base_url: patch.embedding_base_url.or(existing.embedding_base_url),
        embedding_api_key: patch.embedding_api_key.or(existing.embedding_api_key),
        embedding_model: patch.embedding_model.or(existing.embedding_model),
        active_embedding_provider: existing.active_embedding_provider,
        active_embedding_model: existing.active_embedding_model,
        input_price_per_million: patch
            .input_price_per_million
            .or(existing.input_price_per_million),
        output_price_per_million: patch
            .output_price_per_million
            .or(existing.output_price_per_million),
    }
}

fn merge_settings_patch(existing: Option<AppSettings>, patch: SettingsPatchInput) -> SettingsInput {
    let existing = existing.unwrap_or_else(empty_app_settings);

    SettingsInput {
        github_client_id: patch_value(patch.github_client_id, existing.github_client_id),
        github_client_secret: patch_value(
            patch.github_client_secret,
            existing.github_client_secret,
        ),
        github_token: patch_value(patch.github_token, existing.github_token),
        active_account_id: patch_value(patch.active_account_id, existing.active_account_id),
        chat_provider: patch_value(patch.chat_provider, existing.chat_provider),
        chat_base_url: patch_value(patch.chat_base_url, existing.chat_base_url),
        chat_api_key: patch_value(patch.chat_api_key, existing.chat_api_key),
        chat_model: patch_value(patch.chat_model, existing.chat_model),
        embedding_provider: patch_value(patch.embedding_provider, existing.embedding_provider),
        embedding_base_url: patch_value(patch.embedding_base_url, existing.embedding_base_url),
        embedding_api_key: patch_value(patch.embedding_api_key, existing.embedding_api_key),
        embedding_model: patch_value(patch.embedding_model, existing.embedding_model),
        active_embedding_provider: existing.active_embedding_provider,
        active_embedding_model: existing.active_embedding_model,
        input_price_per_million: patch_value(
            patch.input_price_per_million,
            existing.input_price_per_million,
        ),
        output_price_per_million: patch_value(
            patch.output_price_per_million,
            existing.output_price_per_million,
        ),
    }
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

#[tauri::command]
pub async fn get_dashboard(state: State<'_, AppState>) -> Result<DashboardPayload, CommandError> {
    load_dashboard_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load dashboard data"))
}

#[tauri::command]
pub async fn get_job_center(
    state: State<'_, AppState>,
    input: JobCenterInput,
) -> Result<JobCenterPayload, CommandError> {
    get_job_center_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load job center"))
}

#[tauri::command]
pub async fn get_activity_center(
    state: State<'_, AppState>,
) -> Result<ActivityCenterPayload, CommandError> {
    load_activity_center_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load activity center"))
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsPayload, CommandError> {
    load_settings_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load settings"))
}

#[tauri::command]
pub async fn get_local_embedding_models(
    state: State<'_, AppState>,
) -> Result<LocalEmbeddingModelsPayload, CommandError> {
    get_local_embedding_models_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load local embedding models"))
}

#[tauri::command]
pub async fn get_local_embedding_model_install_progress(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelInstallProgressPayload, CommandError> {
    get_local_embedding_model_install_progress_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| {
            sanitize_command_error(
                error,
                "Failed to load local embedding model install progress",
            )
        })
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    input: SettingsPatchInput,
) -> Result<SettingsPayload, CommandError> {
    save_settings_patch_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to save settings"))
}

#[tauri::command]
pub async fn start_embedding_index_build(
    state: State<'_, AppState>,
) -> Result<JobStartPayload, CommandError> {
    start_embedding_index_build_job_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to start embedding index build"))
}

#[tauri::command]
pub async fn start_github_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<GitHubLoginPayload, CommandError> {
    github_login_payload(&app, &state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to sign in with GitHub"))
}

#[tauri::command]
pub async fn sign_out_current_account(
    state: State<'_, AppState>,
) -> Result<SettingsPayload, CommandError> {
    sign_out_current_account_payload(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to sign out"))
}

#[tauri::command]
pub async fn purge_current_account_and_sign_out(
    state: State<'_, AppState>,
) -> Result<SettingsPayload, CommandError> {
    purge_current_account_and_sign_out_payload(&state)
        .await
        .map_err(sanitize_purge_command_error)
}

#[tauri::command]
pub async fn sync_github_stars(
    state: State<'_, AppState>,
) -> Result<SyncRequestPayload, CommandError> {
    let supervisor = sync_supervisor_required(&state)
        .map_err(|error| sanitize_command_error(error, "Failed to sync GitHub stars"))?;
    request_sync_payload(&supervisor, crate::storage::SyncTriggerSource::Manual)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to sync GitHub stars"))
}

#[tauri::command]
pub async fn request_github_star_sync(
    state: State<'_, AppState>,
) -> Result<SyncRequestPayload, CommandError> {
    let supervisor = sync_supervisor_required(&state)
        .map_err(|error| sanitize_command_error(error, "Failed to request GitHub sync"))?;
    request_sync_payload(&supervisor, crate::storage::SyncTriggerSource::Manual)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to request GitHub sync"))
}

#[tauri::command]
pub async fn test_chat_model(state: State<'_, AppState>) -> Result<ChatTestPayload, CommandError> {
    test_chat_model_payload(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to test chat model"))
}

#[tauri::command]
pub async fn install_local_embedding_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelsPayload, CommandError> {
    install_local_embedding_model_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to install local embedding model"))
}

#[tauri::command]
pub async fn start_model_download(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<JobStartPayload, CommandError> {
    start_model_download_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to start model download"))
}

#[tauri::command]
pub async fn delete_local_embedding_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelsPayload, CommandError> {
    delete_local_embedding_model_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to delete local embedding model"))
}

#[tauri::command]
pub async fn analyze_repository(
    state: State<'_, AppState>,
    repository_id: i64,
) -> Result<AnalyzeRepositoryPayload, CommandError> {
    analyze_repository_payload_for_state(&state, repository_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to analyze repository"))
}

#[tauri::command]
pub async fn open_external_url(app: AppHandle, url: String) -> Result<(), CommandError> {
    open_external_url_payload(&app, &url)
        .map_err(|error| sanitize_command_error(error, "Failed to open external URL"))
}

#[tauri::command]
pub async fn list_repositories(
    state: State<'_, AppState>,
    input: RepositoryListInput,
) -> Result<RepositoryListPayload, CommandError> {
    list_repositories_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load repositories"))
}

#[tauri::command]
pub async fn get_repository_detail(
    state: State<'_, AppState>,
    repository_id: i64,
) -> Result<RepositoryDetailPayload, CommandError> {
    get_repository_detail_payload_for_state(&state, repository_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load repository detail"))
}

#[tauri::command]
pub async fn semantic_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SearchResultPayload>, CommandError> {
    semantic_search_payloads_for_state(&state, &query)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to search repositories"))
}

#[tauri::command]
pub async fn run_ai_finder(
    state: State<'_, AppState>,
    input: AiFinderInput,
) -> Result<AiFinderPayload, CommandError> {
    run_ai_finder_command_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to run AI finder"))
}

#[cfg(test)]
mod tests {
    use super::{
        callback_locale, github_callback_html, github_callback_url_for_port, load_settings_payload,
        load_settings_payload_for_state, merge_settings, merge_settings_patch, non_empty,
        request_sync_payload, resolve_github_oauth_credentials, sanitize_command_error,
        sanitize_purge_command_error, validate_external_url, EmbeddedGitHubOAuthConfig,
        SettingsPatchInput,
    };
    use crate::{
        app_state::{AppState, MountedAccountState},
        error::AppError,
        github::SyncSupervisor,
        storage::{AppSettings, Db, SettingsInput, SyncTriggerSource},
    };
    use std::{fs, path::PathBuf};
    use uuid::Uuid;

    fn unique_temp_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("startools-commands-{label}-{}", Uuid::new_v4()))
    }

    #[test]
    fn sanitize_command_error_preserves_kind_and_replaces_storage_details() {
        let error = sanitize_command_error(
            AppError::Storage("sqlite open failed at C:\\secret\\app.sqlite".to_string()),
            "Failed to load dashboard data",
        );

        assert_eq!(error.kind, "storage");
        assert_eq!(error.message, "Failed to load dashboard data");
        assert!(!error.message.contains("C:\\secret\\app.sqlite"));
        assert!(!error.message.contains("sqlite open failed"));
    }

    #[test]
    fn sanitize_command_error_preserves_kind_and_replaces_config_details() {
        let error = sanitize_command_error(
            AppError::Config("invalid base dir /private/backend/path".to_string()),
            "Failed to load settings",
        );

        assert_eq!(error.kind, "config");
        assert_eq!(error.message, "Failed to load settings");
        assert!(!error.message.contains("/private/backend/path"));
        assert!(!error.message.contains("invalid base dir"));
    }

    #[test]
    fn sanitize_purge_command_error_preserves_running_sync_message() {
        let error = sanitize_purge_command_error(AppError::Config(
            "Cannot purge account while sync is still running".to_string(),
        ));

        assert_eq!(error.kind, "config");
        assert_eq!(
            error.message,
            "Cannot purge account while sync is still running"
        );
    }

    #[test]
    fn sanitize_purge_command_error_preserves_running_repository_jobs_message() {
        let error = sanitize_purge_command_error(AppError::Config(
            "Cannot purge account while repository jobs are still running".to_string(),
        ));

        assert_eq!(error.kind, "config");
        assert_eq!(
            error.message,
            "Cannot purge account while repository jobs are still running"
        );
    }

    #[test]
    fn sanitize_purge_command_error_replaces_other_details() {
        let error = sanitize_purge_command_error(AppError::Storage(
            "delete account storage: C:\\secret\\account".to_string(),
        ));

        assert_eq!(error.kind, "storage");
        assert_eq!(error.message, "Failed to purge account and sign out");
        assert!(!error.message.contains("C:\\secret\\account"));
    }

    #[test]
    fn merge_settings_preserves_existing_values_when_patch_field_is_none() {
        let merged = merge_settings(
            Some(AppSettings {
                github_client_id: Some("Iv1.local".to_string()),
                github_client_secret: Some("ghs_local".to_string()),
                github_token: Some("gho_local".to_string()),
                active_account_id: Some(7),
                chat_provider: Some("openai-compatible".to_string()),
                chat_base_url: None,
                chat_api_key: None,
                chat_model: Some("gpt-test".to_string()),
                embedding_provider: None,
                embedding_base_url: None,
                embedding_api_key: None,
                embedding_model: None,
                active_embedding_provider: Some("local-fastembed".to_string()),
                active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
                input_price_per_million: None,
                output_price_per_million: None,
            }),
            SettingsInput {
                github_client_id: None,
                github_client_secret: None,
                github_token: Some("gho_new".to_string()),
                active_account_id: None,
                chat_provider: None,
                chat_base_url: None,
                chat_api_key: None,
                chat_model: None,
                embedding_provider: None,
                embedding_base_url: None,
                embedding_api_key: None,
                embedding_model: None,
                active_embedding_provider: Some("local-fastembed".to_string()),
                active_embedding_model: Some("BAAI/bge-m3".to_string()),
                input_price_per_million: None,
                output_price_per_million: None,
            },
        );

        assert_eq!(merged.github_client_id.as_deref(), Some("Iv1.local"));
        assert_eq!(merged.github_client_secret.as_deref(), Some("ghs_local"));
        assert_eq!(merged.github_token.as_deref(), Some("gho_new"));
        assert_eq!(merged.active_account_id, Some(7));
        assert_eq!(merged.chat_model.as_deref(), Some("gpt-test"));
        assert_eq!(
            merged.active_embedding_provider.as_deref(),
            Some("local-fastembed")
        );
        assert_eq!(
            merged.active_embedding_model.as_deref(),
            Some("intfloat/multilingual-e5-small")
        );
    }

    #[test]
    fn merge_settings_can_clear_optional_secret_fields() {
        let merged = merge_settings_patch(
            Some(AppSettings {
                github_client_id: None,
                github_client_secret: None,
                github_token: None,
                active_account_id: None,
                chat_provider: Some("openai-compatible".to_string()),
                chat_base_url: Some("https://chat.example.test/v1".to_string()),
                chat_api_key: Some("sk-chat".to_string()),
                chat_model: Some("gpt-test".to_string()),
                embedding_provider: Some("openai-compatible".to_string()),
                embedding_base_url: Some("https://embedding.example.test/v1".to_string()),
                embedding_api_key: Some("sk-embedding".to_string()),
                embedding_model: Some("text-embedding-test".to_string()),
                active_embedding_provider: None,
                active_embedding_model: None,
                input_price_per_million: Some(0.15),
                output_price_per_million: Some(0.6),
            }),
            SettingsPatchInput {
                chat_api_key: Some(None),
                embedding_api_key: Some(None),
                ..SettingsPatchInput::default()
            },
        );

        assert_eq!(merged.chat_api_key, None);
        assert_eq!(merged.embedding_api_key, None);
    }

    #[test]
    fn merge_settings_patch_preserves_existing_values_when_fields_are_omitted() {
        let merged = merge_settings_patch(
            Some(AppSettings {
                github_client_id: Some("Iv1.local".to_string()),
                github_client_secret: Some("ghs_local".to_string()),
                github_token: Some("gho_local".to_string()),
                active_account_id: Some(7),
                chat_provider: Some("openai-compatible".to_string()),
                chat_base_url: Some("https://chat.example.test/v1".to_string()),
                chat_api_key: Some("sk-chat".to_string()),
                chat_model: Some("gpt-test".to_string()),
                embedding_provider: Some("openai-compatible".to_string()),
                embedding_base_url: Some("https://embedding.example.test/v1".to_string()),
                embedding_api_key: Some("sk-embedding".to_string()),
                embedding_model: Some("text-embedding-test".to_string()),
                active_embedding_provider: Some("local-fastembed".to_string()),
                active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
                input_price_per_million: Some(0.15),
                output_price_per_million: Some(0.6),
            }),
            SettingsPatchInput::default(),
        );

        assert_eq!(merged.chat_api_key.as_deref(), Some("sk-chat"));
        assert_eq!(
            merged.chat_base_url.as_deref(),
            Some("https://chat.example.test/v1")
        );
        assert_eq!(merged.embedding_api_key.as_deref(), Some("sk-embedding"));
        assert_eq!(
            merged.embedding_base_url.as_deref(),
            Some("https://embedding.example.test/v1")
        );
        assert_eq!(merged.input_price_per_million, Some(0.15));
        assert_eq!(merged.output_price_per_million, Some(0.6));
    }

    #[test]
    fn settings_patch_command_input_deserializes_omitted_null_and_value_distinctly() {
        let omitted: SettingsPatchInput = serde_json::from_str("{}").unwrap();
        assert_eq!(omitted.chat_api_key, None);
        assert_eq!(omitted.chat_base_url, None);
        assert_eq!(omitted.input_price_per_million, None);

        let cleared: SettingsPatchInput = serde_json::from_str(
            r#"{"chat_api_key":null,"chat_base_url":null,"input_price_per_million":null}"#,
        )
        .unwrap();
        assert_eq!(cleared.chat_api_key, Some(None));
        assert_eq!(cleared.chat_base_url, Some(None));
        assert_eq!(cleared.input_price_per_million, Some(None));

        let set: SettingsPatchInput = serde_json::from_str(
            r#"{"chat_api_key":"sk","chat_base_url":"https://api.example.test/v1","input_price_per_million":0.15}"#,
        )
        .unwrap();
        assert_eq!(set.chat_api_key, Some(Some("sk".to_string())));
        assert_eq!(
            set.chat_base_url,
            Some(Some("https://api.example.test/v1".to_string()))
        );
        assert_eq!(set.input_price_per_million, Some(Some(0.15)));
    }

    #[test]
    fn validate_external_url_requires_network_url_without_credentials() {
        assert!(validate_external_url("https://github.com/tauri-apps/tauri").is_ok());
        assert!(validate_external_url("https:github.com/tauri-apps/tauri").is_err());
        assert!(validate_external_url("https://user@example.test/path").is_err());
        assert!(validate_external_url("https://user:secret@example.test/path").is_err());
        assert!(validate_external_url("mailto:security@example.test").is_err());
    }

    #[test]
    fn non_empty_trims_whitespace() {
        assert_eq!(non_empty(Some("  value  ")), Some("value"));
        assert_eq!(non_empty(Some("   ")), None);
        assert_eq!(non_empty(None), None);
    }

    #[test]
    fn embedded_oauth_config_overrides_stored_credentials() {
        let resolved = resolve_github_oauth_credentials(
            Some(AppSettings {
                github_client_id: Some("Iv1.local".to_string()),
                github_client_secret: Some("ghs_local".to_string()),
                github_token: None,
                active_account_id: None,
                chat_provider: None,
                chat_base_url: None,
                chat_api_key: None,
                chat_model: None,
                embedding_provider: None,
                embedding_base_url: None,
                embedding_api_key: None,
                embedding_model: None,
                active_embedding_provider: None,
                active_embedding_model: None,
                input_price_per_million: None,
                output_price_per_million: None,
            }),
            EmbeddedGitHubOAuthConfig {
                client_id: Some("Iv1.embedded"),
                client_secret: Some("ghs_embedded"),
            },
        );

        assert_eq!(
            resolved,
            Some(("Iv1.embedded".to_string(), "ghs_embedded".to_string()))
        );
    }

    #[test]
    fn stored_oauth_credentials_remain_fallback_when_embedded_values_are_missing() {
        let resolved = resolve_github_oauth_credentials(
            Some(AppSettings {
                github_client_id: Some("Iv1.local".to_string()),
                github_client_secret: Some("ghs_local".to_string()),
                github_token: None,
                active_account_id: None,
                chat_provider: None,
                chat_base_url: None,
                chat_api_key: None,
                chat_model: None,
                embedding_provider: None,
                embedding_base_url: None,
                embedding_api_key: None,
                embedding_model: None,
                active_embedding_provider: None,
                active_embedding_model: None,
                input_price_per_million: None,
                output_price_per_million: None,
            }),
            EmbeddedGitHubOAuthConfig {
                client_id: None,
                client_secret: None,
            },
        );

        assert_eq!(
            resolved,
            Some(("Iv1.local".to_string(), "ghs_local".to_string()))
        );
    }

    #[test]
    fn callback_locale_maps_all_zh_variants_to_simplified_chinese() {
        assert_eq!(callback_locale(Some("zh-HK,zh;q=0.9")), "zh-CN");
        assert_eq!(callback_locale(Some("zh-TW")), "zh-CN");
    }

    #[test]
    fn github_callback_url_uses_bound_listener_port() {
        assert_eq!(
            github_callback_url_for_port(49152),
            "http://127.0.0.1:49152/github/oauth/callback"
        );
    }

    #[test]
    fn commands_oauth_startup_does_not_use_fixed_callback_port() {
        let source = include_str!("commands.rs");
        assert!(!source.contains(&format!("{}{}", "GITHUB_CALLBACK_", "ADDR")));
        assert!(!source.contains(&format!("{}{}", ":38", "081")));
    }

    #[test]
    fn callback_html_uses_localized_copy() {
        let zh_success = github_callback_html(true, Some("zh-CN"));
        let en_failure = github_callback_html(false, Some("en-US,en;q=0.8"));

        assert!(zh_success.contains("GitHub 登录完成"));
        assert!(zh_success.contains("可以返回 StarTools"));
        assert!(en_failure.contains("GitHub login failed"));
        assert!(en_failure.contains("Return to StarTools and try again."));
    }

    #[tokio::test]
    async fn request_sync_payload_rejects_duplicate_manual_sync_requests() {
        let db = Db::in_memory().await.unwrap();
        let supervisor = SyncSupervisor::new(db);
        supervisor.set_current_run_id_for_test(Some(42)).await;

        let payload = request_sync_payload(&supervisor, SyncTriggerSource::Manual)
            .await
            .unwrap();

        assert!(!payload.accepted);
        assert_eq!(payload.current_run_id, Some(42));
        assert_eq!(payload.job_id.as_deref(), Some("sync:42"));
        assert_eq!(payload.message, "Sync is already running");
    }

    #[tokio::test]
    async fn settings_payload_reports_secret_presence_without_secret_values() {
        let db = Db::in_memory().await.unwrap();
        db.upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: None,
            chat_provider: Some("openai-compatible".to_string()),
            chat_base_url: Some("https://api.example.test/v1".to_string()),
            chat_api_key: Some("sk-live-secret".to_string()),
            chat_model: Some("gpt-test".to_string()),
            embedding_provider: Some("openai-compatible".to_string()),
            embedding_base_url: Some("https://api.example.test/v1".to_string()),
            embedding_api_key: Some("emb-secret".to_string()),
            embedding_model: Some("text-embedding-test".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();

        let payload = load_settings_payload(&db).await.unwrap();

        assert!(payload.chat_api_key_set);
        assert!(payload.embedding_api_key_set);
        let json = serde_json::to_string(&payload).unwrap();
        assert!(!json.contains("sk-live-secret"));
        assert!(!json.contains("emb-secret"));
    }

    #[tokio::test]
    async fn settings_storage_usage_reports_active_account_physical_sizes() {
        let controller_db = Db::controller_in_memory().await.unwrap();
        let account_db = Db::in_memory().await.unwrap();
        let sqlite_path = unique_temp_path("sqlite");
        let vector_path = unique_temp_path("vector");
        fs::create_dir_all(&vector_path).unwrap();
        fs::write(&sqlite_path, vec![0_u8; 512]).unwrap();
        fs::write(vector_path.join("part.bin"), vec![0_u8; 256]).unwrap();

        let account_id = controller_db
            .upsert_account_identity(1000001, "nicett", "token")
            .await
            .unwrap();
        controller_db
            .upsert_settings(SettingsInput {
                github_client_id: None,
                github_client_secret: None,
                github_token: Some("token".to_string()),
                active_account_id: Some(account_id),
                chat_provider: None,
                chat_base_url: None,
                chat_api_key: None,
                chat_model: None,
                embedding_provider: None,
                embedding_base_url: None,
                embedding_api_key: None,
                embedding_model: None,
                active_embedding_provider: None,
                active_embedding_model: None,
                input_price_per_million: None,
                output_price_per_million: None,
            })
            .await
            .unwrap();

        let state = AppState::with_mounted_account(
            controller_db.clone(),
            "controller.sqlite",
            MountedAccountState::new(
                controller_db,
                account_id,
                account_db,
                sqlite_path.to_string_lossy().into_owned(),
                vector_path.to_string_lossy().into_owned(),
            ),
        );

        let payload = load_settings_payload_for_state(&state).await.unwrap();

        assert_eq!(payload.storage_usage.sqlite_bytes, 512);
        assert_eq!(payload.storage_usage.vector_bytes, 256);
        assert_eq!(payload.storage_usage.total_bytes, 768);

        fs::remove_file(sqlite_path).unwrap();
        fs::remove_dir_all(vector_path).unwrap();
    }

    #[tokio::test]
    async fn mount_active_account_into_state_hot_swaps_controller_only_session() {
        let controller_db = Db::controller_in_memory().await.unwrap();
        let app_data_dir = unique_temp_path("hot-mount");
        let account_id = controller_db
            .upsert_account_identity(1000001, "nicett", "token")
            .await
            .unwrap();
        controller_db
            .upsert_settings(SettingsInput {
                github_client_id: None,
                github_client_secret: None,
                github_token: Some("token".to_string()),
                active_account_id: Some(account_id),
                chat_provider: None,
                chat_base_url: None,
                chat_api_key: None,
                chat_model: None,
                embedding_provider: None,
                embedding_base_url: None,
                embedding_api_key: None,
                embedding_model: None,
                active_embedding_provider: None,
                active_embedding_model: None,
                input_price_per_million: None,
                output_price_per_million: None,
            })
            .await
            .unwrap();

        let state = AppState::controller_only(controller_db.clone(), "controller.sqlite");

        assert!(state.mounted_account().is_none());

        super::mount_active_account_into_state(&state, &app_data_dir)
            .await
            .unwrap();

        let mounted = state.mounted_account().expect("mounted account");
        assert_eq!(mounted.account_id, account_id);
        assert!(mounted
            .sqlite_db_path
            .ends_with("accounts\\1000001\\app.sqlite"));
        assert!(mounted
            .vector_db_path
            .ends_with("accounts\\1000001\\vectors"));

        let _ = fs::remove_dir_all(&app_data_dir);
    }
}
