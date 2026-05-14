use async_trait::async_trait;
use std::sync::Arc;
use tokio::time::{timeout, Duration};

use crate::{
    activity_events::ActivityEventSink,
    ai::{rig_chat_config_from_settings, RepoAnalyzer, RigRepoAnalyzer},
    analysis::analyze_repository,
    app_state::AppState,
    error::{AppError, AppResult},
    github::{GitHubClient, GitHubRepository},
    job_events::JobEventSink,
    search::{
        build_vector_store_from_settings,
        embedding_index_job::{
            run_next_unified_embedding_index_item, start_or_resume_unified_embedding_index_job,
        },
        embedding_index_readiness::promote_active_embedding_model_if_strictly_ready,
        VectorStore,
    },
    storage::{AppSettings, Db, JobKind, JobStatus, JobUpdateInput, RepositoryInput},
    tasks::repository_analysis_job::{
        emit_repository_analysis_job_event, mark_repository_analysis_job_item_failed,
        mark_repository_analysis_job_item_running, mark_repository_analysis_job_item_succeeded,
        repository_analysis_job_id,
    },
};

#[async_trait]
pub trait RepositoryMetadataRefresher: Send + Sync {
    async fn refresh_repository(&self, full_name: &str) -> AppResult<GitHubRepository>;
}

struct GitHubRepositoryRefresher {
    client: GitHubClient,
}

#[async_trait]
impl RepositoryMetadataRefresher for GitHubRepositoryRefresher {
    async fn refresh_repository(&self, full_name: &str) -> AppResult<GitHubRepository> {
        self.client.fetch_repository(full_name).await
    }
}

const TASK_WORKER_POLL_INTERVAL: Duration = Duration::from_secs(2);
const REPOSITORY_ANALYSIS_TIMEOUT: Duration = Duration::from_secs(300);
const ANALYSIS_WAITING_STAGE: &str = "analysis_waiting";
const REPEATED_SYSTEMIC_ERROR_PAUSE_THRESHOLD: usize = 3;

pub async fn recover_repository_job_items(db: &Db) -> AppResult<u64> {
    let embedding = db
        .recover_interrupted_job_items(JobKind::EmbeddingIndex)
        .await?;
    let repository_analysis = db
        .recover_interrupted_job_items(JobKind::RepositoryAnalysis)
        .await?;
    Ok(embedding + repository_analysis)
}

pub fn spawn_repository_analysis_worker(state: AppState) {
    tauri::async_runtime::spawn(async move {
        if let Err(error) = run_repository_analysis_worker(state).await {
            eprintln!("repository analysis worker stopped: {error}");
        }
    });
}

pub fn spawn_vector_index_worker(state: AppState) {
    tauri::async_runtime::spawn(async move {
        if let Err(error) = run_vector_index_worker(state).await {
            eprintln!("vector index worker stopped: {error}");
        }
    });
}

async fn run_repository_analysis_worker(state: AppState) -> AppResult<()> {
    if let Some(account) = state.mounted_account() {
        recover_repository_job_items(&account.db).await?;
    }

    loop {
        let Some(account) = state.mounted_account() else {
            state
                .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                .await;
            continue;
        };

        let settings = state
            .controller_db
            .get_settings_with_secrets(state.secret_store.as_ref())
            .await?;
        let analyzer = configured_analyzer(settings.as_ref())?;
        let analyzer = analyzer.as_ref().map(|value| value as &dyn RepoAnalyzer);

        match run_next_repository_analysis_job_item(
            &account.db,
            &state.controller_db,
            analyzer,
            None,
            state.activity_event_sink(),
            state.job_event_sink(),
        )
        .await
        {
            Ok(true) => {}
            Ok(false) => {
                state
                    .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                    .await;
            }
            Err(error) => {
                if !is_transient_database_lock(&error) {
                    eprintln!("repository analysis worker iteration failed: {error}");
                }
                state
                    .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                    .await;
            }
        }
    }
}

async fn run_vector_index_worker(state: AppState) -> AppResult<()> {
    loop {
        let Some(account) = state.mounted_account() else {
            state
                .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                .await;
            continue;
        };

        let settings = state
            .controller_db
            .get_settings_with_secrets(state.secret_store.as_ref())
            .await?;
        let Some((embedding_provider, embedding_model)) =
            embedding_key_from_settings(settings.as_ref())
        else {
            state
                .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                .await;
            continue;
        };
        let Some(vector_store) =
            configured_vector_store(settings.as_ref(), &account.vector_db_path).await?
        else {
            state
                .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                .await;
            continue;
        };

        match run_next_vector_index_job(
            &account.db,
            &state.controller_db,
            account.account_id,
            vector_store.as_ref(),
            &embedding_provider,
            &embedding_model,
            None,
            state.job_event_sink(),
        )
        .await
        {
            Ok(true) => {}
            Ok(false) => {
                state
                    .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                    .await;
            }
            Err(error) => {
                if !is_transient_database_lock(&error) {
                    eprintln!("vector index worker iteration failed: {error}");
                }
                state
                    .wait_for_task_worker_signal(TASK_WORKER_POLL_INTERVAL)
                    .await;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub async fn run_next_vector_index_job<V: VectorStore + ?Sized>(
    db: &Db,
    settings_db: &Db,
    account_id: i64,
    vector_store: &V,
    embedding_provider: &str,
    embedding_model: &str,
    embedding_dim: Option<i64>,
    job_event_sink: Arc<dyn JobEventSink>,
) -> AppResult<bool> {
    let completed = start_or_resume_unified_embedding_index_job(
        db,
        account_id,
        embedding_provider,
        embedding_model,
        embedding_dim,
        Some(job_event_sink.clone()),
    )
    .await?;
    if completed {
        return Ok(false);
    }

    let processed = run_next_unified_embedding_index_item(
        db,
        vector_store,
        account_id,
        embedding_provider,
        embedding_model,
        Some(job_event_sink),
    )
    .await?;

    if processed
        && db
            .repo_ids_requiring_embedding(embedding_provider, embedding_model)
            .await?
            .is_empty()
    {
        promote_active_embedding_model_if_strictly_ready(
            settings_db,
            db,
            embedding_provider,
            embedding_model,
        )
        .await?;
    }

    Ok(processed)
}

fn is_transient_database_lock(error: &AppError) -> bool {
    let message = error.to_string().to_ascii_lowercase();
    message.contains("database is locked") || message.contains("code: 5")
}

pub async fn run_next_repository_analysis_job_item(
    db: &Db,
    settings_db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    activity_event_sink: Arc<dyn ActivityEventSink>,
    job_event_sink: Arc<dyn JobEventSink>,
) -> AppResult<bool> {
    run_next_repository_analysis_job_item_with_timeout(
        db,
        settings_db,
        analyzer,
        refresher,
        activity_event_sink,
        job_event_sink,
        REPOSITORY_ANALYSIS_TIMEOUT,
    )
    .await
}

pub async fn run_next_repository_analysis_job_item_with_timeout(
    db: &Db,
    settings_db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    _activity_event_sink: Arc<dyn ActivityEventSink>,
    job_event_sink: Arc<dyn JobEventSink>,
    analysis_timeout: Duration,
) -> AppResult<bool> {
    let Some(analyzer) = analyzer else {
        return Ok(false);
    };
    let Some((account_id, job_id)) = next_repository_analysis_job(db).await? else {
        return Ok(false);
    };
    let Some(item) = db.claim_next_job_item(&job_id).await? else {
        return Ok(false);
    };
    let repository_id = item.target_id.parse::<i64>().map_err(|err| {
        AppError::Storage(format!(
            "repository analysis job item {} has invalid target_id '{}': {err}",
            item.id, item.target_id
        ))
    })?;
    let repository_label = item
        .target_label
        .clone()
        .unwrap_or_else(|| format!("repository {repository_id}"));
    let analyzer_label = format!("{}/{}", analyzer.provider(), analyzer.model());

    mark_repository_analysis_job_item_running(db, account_id, repository_id).await?;
    emit_repository_analysis_job_event(
        job_event_sink.as_ref(),
        db,
        account_id,
        repository_id,
        None,
    )
    .await?;

    let result = match timeout(
        analysis_timeout,
        execute_repository_analysis_for_repository(
            db,
            settings_db,
            analyzer,
            refresher,
            repository_id,
            false,
        ),
    )
    .await
    {
        Ok(result) => result,
        Err(_) => Err(AppError::Ai(format!(
            "repository analysis timed out after {} seconds while analyzing {} with {}",
            analysis_timeout.as_secs(),
            repository_label,
            analyzer_label
        ))),
    };

    match result {
        Ok(()) => {
            mark_repository_analysis_job_item_succeeded(db, account_id, repository_id).await?;
            emit_repository_analysis_job_event(
                job_event_sink.as_ref(),
                db,
                account_id,
                repository_id,
                None,
            )
            .await?;
        }
        Err(error) => {
            let message = error.to_string();
            mark_repository_analysis_job_item_failed(db, account_id, repository_id, &message)
                .await?;
            if should_pause_repository_analysis_after_error(&error)
                && repeated_failed_item_error_count(
                    db,
                    &repository_analysis_job_id(account_id),
                    &message,
                )
                .await?
                    >= REPEATED_SYSTEMIC_ERROR_PAUSE_THRESHOLD
            {
                pause_repository_analysis_job_after_repeated_error(db, account_id, &message)
                    .await?;
            }
            emit_repository_analysis_job_event(
                job_event_sink.as_ref(),
                db,
                account_id,
                repository_id,
                Some(message.clone()),
            )
            .await?;
        }
    }

    Ok(true)
}

async fn next_repository_analysis_job(db: &Db) -> AppResult<Option<(i64, String)>> {
    let row = sqlx::query_as::<_, (i64, String)>(
        r#"SELECT account_id, id
        FROM jobs
        WHERE kind = 'repository_analysis'
          AND status IN ('pending', 'running')
          AND account_id IS NOT NULL
          AND EXISTS (
            SELECT 1 FROM job_items
            WHERE job_items.job_id = jobs.id
              AND job_items.status = 'pending'
          )
        ORDER BY updated_at_ts ASC, id ASC
        LIMIT 1"#,
    )
    .fetch_optional(db.pool())
    .await
    .map_err(|err| AppError::Storage(format!("find repository analysis job: {err}")))?;

    Ok(row)
}

fn should_pause_repository_analysis_after_error(error: &AppError) -> bool {
    matches!(error, AppError::Ai(_) | AppError::Config(_))
}

async fn repeated_failed_item_error_count(
    db: &Db,
    job_id: &str,
    error_message: &str,
) -> AppResult<usize> {
    let count = db
        .job_items_for_job(job_id)
        .await?
        .into_iter()
        .filter(|item| {
            item.status == JobStatus::Failed && item.error_message.as_deref() == Some(error_message)
        })
        .count();
    Ok(count)
}

async fn pause_repository_analysis_job_after_repeated_error(
    db: &Db,
    account_id: i64,
    error_message: &str,
) -> AppResult<()> {
    let job_id = repository_analysis_job_id(account_id);
    let counts = db.job_item_counts(&job_id).await?;
    db.update_job(JobUpdateInput {
        id: job_id,
        status: JobStatus::Waiting,
        stage: ANALYSIS_WAITING_STAGE.to_string(),
        message: Some("Repository analysis paused".to_string()),
        current_count: Some(counts.succeeded_count),
        total_count: Some(counts.total_count),
        failed_count: Some(counts.failed_count),
        result_json: None,
        error_message: Some(format!(
            "Paused after {REPEATED_SYSTEMIC_ERROR_PAUSE_THRESHOLD} repeated AI/configuration errors: {error_message}"
        )),
    })
    .await
}

async fn execute_repository_analysis_for_repository(
    db: &Db,
    settings_db: &Db,
    analyzer: &dyn RepoAnalyzer,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    repository_id: i64,
    refresh_repository_metadata: bool,
) -> AppResult<()> {
    if refresh_repository_metadata {
        refresh_repository_metadata_for_analysis(db, settings_db, repository_id, refresher).await?;
    }
    analyze_repository(db, analyzer, repository_id).await
}

async fn refresh_repository_metadata_for_analysis(
    db: &Db,
    settings_db: &Db,
    repository_id: i64,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
) -> AppResult<()> {
    let existing = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let fetched = if let Some(refresher) = refresher {
        refresher.refresh_repository(&existing.full_name).await?
    } else {
        let token = settings_db
            .github_token_for_account(existing.account_id)
            .await?
            .ok_or_else(|| {
                AppError::Config(format!(
                    "GitHub token is unavailable for account {}",
                    existing.account_id
                ))
            })?;
        let refresher = GitHubRepositoryRefresher {
            client: GitHubClient::new(token),
        };
        refresher.refresh_repository(&existing.full_name).await?
    };

    if fetched.id != existing.github_id {
        return Err(AppError::GitHub(format!(
            "GitHub repository refresh returned id {}, expected {}",
            fetched.id, existing.github_id
        )));
    }

    db.upsert_repository(RepositoryInput {
        account_id: existing.account_id,
        github_id: fetched.id,
        name: fetched.name,
        full_name: fetched.full_name,
        owner_login: fetched.owner.login,
        owner_type: fetched.owner.owner_type,
        description: fetched.description,
        topics: fetched.topics,
        language: fetched.language,
        license: fetched.license.map(|license| license.spdx_id),
        visibility: fetched.visibility,
        archived: fetched.archived,
        disabled: fetched.disabled,
        is_fork: fetched.fork,
        default_branch: fetched.default_branch,
        homepage: fetched.homepage,
        stargazers_count: fetched.stargazers_count,
        watchers_count: fetched.watchers_count,
        forks_count: fetched.forks_count,
        open_issues_count: fetched.open_issues_count,
        size: fetched.size,
        starred_at: existing.starred_at,
        created_at: Some(fetched.created_at),
        updated_at: Some(fetched.updated_at),
        pushed_at: fetched.pushed_at,
        has_issues: fetched.has_issues,
        has_discussions: fetched.has_discussions,
        has_wiki: fetched.has_wiki,
        has_pages: fetched.has_pages,
        html_url: fetched.html_url,
        is_starred: existing.is_starred,
    })
    .await?;

    Ok(())
}

fn embedding_key_from_settings(settings: Option<&AppSettings>) -> Option<(String, String)> {
    let settings = settings?;
    let provider = settings
        .embedding_provider
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())?;
    let model = settings
        .embedding_model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())?;

    Some((provider.to_string(), model.to_string()))
}

fn configured_analyzer(settings: Option<&AppSettings>) -> AppResult<Option<RigRepoAnalyzer>> {
    let Some(settings) = settings else {
        return Ok(None);
    };

    let provider_ready = is_non_empty(settings.chat_provider.as_deref());
    let model_ready = is_non_empty(settings.chat_model.as_deref());
    let provider = settings.chat_provider.as_deref().unwrap_or_default().trim();
    let credentials_ready = provider == "ollama" || is_non_empty(settings.chat_api_key.as_deref());

    if !provider_ready || !model_ready || !credentials_ready {
        return Ok(None);
    }

    let config = rig_chat_config_from_settings(settings)?;
    Ok(Some(RigRepoAnalyzer::new(config)))
}

async fn configured_vector_store(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    build_vector_store_from_settings(settings, vector_db_path).await
}

fn is_non_empty(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|value| !value.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{configured_analyzer, is_transient_database_lock};
    use crate::error::AppError;
    use crate::storage::AppSettings;

    #[test]
    fn database_locked_storage_errors_are_transient_worker_errors() {
        assert!(is_transient_database_lock(&AppError::Storage(
            "error returned from database: (code: 5) database is locked".to_string(),
        )));
        assert!(!is_transient_database_lock(&AppError::Storage(
            "missing repository".to_string(),
        )));
    }

    #[test]
    fn configured_analyzer_allows_ollama_without_api_key() {
        let settings = AppSettings {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: Some(1),
            chat_provider: Some("ollama".to_string()),
            chat_base_url: Some("http://localhost:11434".to_string()),
            chat_api_key: None,
            chat_model: Some("qwen3.6:27b".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        };

        assert!(configured_analyzer(Some(&settings)).unwrap().is_some());
    }

    #[test]
    fn configured_analyzer_requires_api_key_for_non_ollama_provider() {
        let settings = AppSettings {
            github_client_id: None,
            github_client_secret: None,
            github_token: None,
            active_account_id: Some(1),
            chat_provider: Some("openai".to_string()),
            chat_base_url: None,
            chat_api_key: Some("  ".to_string()),
            chat_model: Some("gpt-4.1-mini".to_string()),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        };

        assert!(configured_analyzer(Some(&settings)).unwrap().is_none());
    }
}
