use async_trait::async_trait;
use futures::future::join_all;
use serde_json::Value;
use std::sync::Arc;
use tokio::time::{sleep, Duration};

use crate::{
    activity_events::{
        now_ts, repo_task_job_id, ActivityEventKind, ActivityEventPayload, ActivityEventSink,
        ActivityEventStage, ActivityEventStatus, NoopActivityEventSink,
    },
    ai::{rig_chat_config_from_settings, RepoAnalyzer, RigRepoAnalyzer},
    analysis::analyze_repository_with_embedding_index_options,
    app_state::AppState,
    domain::{TaskKind, TaskStatus},
    error::{AppError, AppResult},
    github::{GitHubClient, GitHubRepository},
    job_events::{JobEventSink, NoopJobEventSink},
    search::{
        build_vector_store_from_settings,
        embedding_index_job::{
            run_next_unified_embedding_index_item, start_or_resume_unified_embedding_index_job,
            unified_embedding_index_job_id,
        },
        embedding_index_readiness::promote_active_embedding_model_if_strictly_ready,
        repository_indexer::build_repository_vector_index_for_model,
        VectorStore,
    },
    storage::{
        search::{RepoEmbeddingStatusInput, RepoEmbeddingStatusKind},
        AppSettings, Db, JobItemUpdateInput, JobKind, JobStage, JobStatus, JobUpdateInput,
        RepositoryInput, StoredTask,
    },
    tasks::repository_analysis_job::{
        emit_repository_analysis_job_event, mark_repository_analysis_job_item_failed,
        mark_repository_analysis_job_item_running, mark_repository_analysis_job_item_succeeded,
    },
};

pub trait TaskHandler: Send + Sync {
    fn can_handle(&self, task: &StoredTask) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRunOutcome {
    pub task_id: i64,
    pub kind: TaskKind,
    pub status: TaskStatus,
    pub error: Option<String>,
}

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

#[doc(hidden)]
#[derive(Debug, Default)]
pub struct RepositoryTaskClaimBatch {
    pub tasks: Vec<StoredTask>,
    pub claim_error: Option<String>,
}

const TASK_WORKER_POLL_INTERVAL: Duration = Duration::from_secs(2);
#[doc(hidden)]
pub const REPOSITORY_TASK_CONCURRENCY: usize = 2;

pub async fn recover_tasks(db: &Db) -> AppResult<u64> {
    db.recover_interrupted_tasks().await
}

pub async fn recover_repository_job_items(db: &Db) -> AppResult<u64> {
    let embedding = db
        .recover_interrupted_job_items(JobKind::EmbeddingIndex)
        .await?;
    let repository_analysis = db
        .recover_interrupted_job_items(JobKind::RepositoryAnalysis)
        .await?;
    Ok(embedding + repository_analysis)
}

pub async fn convert_legacy_repository_tasks_to_job_items(db: &Db) -> AppResult<u64> {
    let rows = sqlx::query_as::<_, (i64, String, String)>(
        r#"SELECT id, kind, payload_json
        FROM tasks
        WHERE status IN ('pending', 'running', 'failed')
          AND kind IN ('analyze_repo', 'build_repo_vector_index')
        ORDER BY id ASC"#,
    )
    .fetch_all(db.pool())
    .await
    .map_err(|err| AppError::Storage(format!("load legacy repository tasks: {err}")))?;

    let mut converted_count = 0_u64;
    for (task_id, kind, payload_json) in rows {
        let payload: Value = serde_json::from_str(&payload_json).map_err(|err| {
            AppError::Storage(format!("parse legacy task {task_id} payload: {err}"))
        })?;
        let Some(repository_id) = payload.get("repository_id").and_then(Value::as_i64) else {
            db.mark_legacy_task_converted(task_id).await?;
            continue;
        };
        let Some(repository) = db.get_repository(repository_id).await? else {
            db.mark_legacy_task_converted(task_id).await?;
            continue;
        };

        match kind.as_str() {
            "analyze_repo" => {
                crate::tasks::repository_analysis_job::ensure_repository_analysis_job_item(
                    db,
                    repository.account_id,
                    repository_id,
                )
                .await?;
                converted_count += 1;
            }
            "build_repo_vector_index" => {
                let provider = payload
                    .get("embedding_provider")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty());
                let model = payload
                    .get("embedding_model")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|value| !value.is_empty());
                if let (Some(provider), Some(model)) = (provider, model) {
                    start_or_resume_unified_embedding_index_job(
                        db,
                        repository.account_id,
                        provider,
                        model,
                        None,
                        None,
                    )
                    .await?;
                    converted_count += 1;
                }
            }
            _ => {}
        }

        db.mark_legacy_task_converted(task_id).await?;
    }

    Ok(converted_count)
}

pub async fn run_next_repository_task(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
) -> AppResult<Option<TaskRunOutcome>> {
    run_next_repository_task_with_refresher(db, analyzer, vector_store, None).await
}

pub async fn run_next_repository_task_with_refresher(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
) -> AppResult<Option<TaskRunOutcome>> {
    run_next_repository_task_with_activity_and_job_events(
        db,
        analyzer,
        vector_store,
        refresher,
        Arc::new(NoopActivityEventSink),
        Arc::new(NoopJobEventSink),
    )
    .await
}

pub async fn run_next_repository_task_with_events(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    event_sink: Arc<dyn ActivityEventSink>,
) -> AppResult<Option<TaskRunOutcome>> {
    run_next_repository_task_with_activity_and_job_events(
        db,
        analyzer,
        vector_store,
        refresher,
        event_sink,
        Arc::new(NoopJobEventSink),
    )
    .await
}

pub async fn run_next_repository_task_with_activity_and_job_events(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    activity_event_sink: Arc<dyn ActivityEventSink>,
    job_event_sink: Arc<dyn JobEventSink>,
) -> AppResult<Option<TaskRunOutcome>> {
    let supported_kinds =
        supported_repository_task_kinds(analyzer.is_some(), vector_store.is_some());
    if supported_kinds.is_empty() {
        return Ok(None);
    }

    let claim_batch = claim_repository_tasks_up_to_limit(db, &supported_kinds, 1).await?;
    let Some(task) = claim_batch.tasks.into_iter().next() else {
        return Ok(None);
    };

    run_claimed_repository_task_with_settings_db(
        db,
        db,
        analyzer,
        vector_store,
        refresher,
        task,
        activity_event_sink,
        job_event_sink,
    )
    .await
    .map(Some)
}

pub fn spawn_repository_task_worker(state: AppState) {
    tauri::async_runtime::spawn(async move {
        if let Err(error) = run_repository_task_worker(state).await {
            eprintln!("repository task worker stopped: {error}");
        }
    });
}

async fn run_repository_task_worker(state: AppState) -> AppResult<()> {
    if let Some(account) = state.mounted_account() {
        recover_tasks(&account.db).await?;
        recover_repository_job_items(&account.db).await?;
    }

    loop {
        let Some(account) = state.mounted_account() else {
            sleep(TASK_WORKER_POLL_INTERVAL).await;
            continue;
        };

        let settings = state.controller_db.get_settings().await?;
        let analyzer = configured_analyzer(settings.as_ref())?;
        let vector_store =
            configured_vector_store(settings.as_ref(), &account.vector_db_path).await?;
        if let (Some((embedding_provider, embedding_model)), Some(vector_store)) = (
            embedding_key_from_settings(settings.as_ref()),
            vector_store.as_ref(),
        ) {
            match run_next_unified_embedding_index_item(
                &account.db,
                vector_store.as_ref(),
                account.account_id,
                &embedding_provider,
                &embedding_model,
                Some(state.job_event_sink()),
            )
            .await
            {
                Ok(true) => continue,
                Ok(false) => {}
                Err(error) => {
                    eprintln!("embedding index job item execution failed: {error}");
                    sleep(TASK_WORKER_POLL_INTERVAL).await;
                    continue;
                }
            }
        }
        let supported_kinds =
            supported_repository_task_kinds(analyzer.is_some(), vector_store.is_some());
        let analyzer = analyzer.as_ref().map(|value| value as &dyn RepoAnalyzer);
        let vector_store = vector_store.as_ref().map(|value| value.as_ref());
        let claimed_tasks = claim_repository_tasks_up_to_limit(
            &account.db,
            &supported_kinds,
            REPOSITORY_TASK_CONCURRENCY,
        )
        .await;

        match claimed_tasks {
            Ok(batch) if batch.tasks.is_empty() => {
                sleep(TASK_WORKER_POLL_INTERVAL).await;
            }
            Ok(batch) => {
                let RepositoryTaskClaimBatch { tasks, claim_error } = batch;
                let mut should_backoff = claim_error.is_some();
                if let Some(error) = claim_error {
                    eprintln!("repository task claim batch failed after partial claim: {error}");
                }

                let activity_event_sink = state.activity_event_sink();
                let job_event_sink = state.job_event_sink();
                for result in join_all(tasks.into_iter().map(|task| {
                    let activity_event_sink = activity_event_sink.clone();
                    let job_event_sink = job_event_sink.clone();
                    run_claimed_repository_task_with_settings_db(
                        &account.db,
                        &state.controller_db,
                        analyzer,
                        vector_store,
                        None,
                        task,
                        activity_event_sink,
                        job_event_sink,
                    )
                }))
                .await
                {
                    match result {
                        Ok(result) => {
                            if let Some(error) = result.error {
                                eprintln!(
                                    "repository task {} ({:?}) failed: {}",
                                    result.task_id, result.kind, error
                                );
                            }
                        }
                        Err(error) => {
                            eprintln!("repository task execution failed: {error}");
                            should_backoff = true;
                        }
                    }
                }

                if should_backoff {
                    sleep(TASK_WORKER_POLL_INTERVAL).await;
                }
            }
            Err(error) => {
                if !is_transient_database_lock(&error) {
                    eprintln!("repository task worker iteration failed: {error}");
                }
                sleep(TASK_WORKER_POLL_INTERVAL).await;
            }
        }
    }
}

fn is_transient_database_lock(error: &AppError) -> bool {
    let message = error.to_string().to_ascii_lowercase();
    message.contains("database is locked") || message.contains("code: 5")
}

#[doc(hidden)]
pub async fn claim_repository_tasks_up_to_limit(
    db: &Db,
    supported_kinds: &[TaskKind],
    limit: usize,
) -> AppResult<RepositoryTaskClaimBatch> {
    let limit = limit.min(REPOSITORY_TASK_CONCURRENCY);
    if supported_kinds.is_empty() || limit == 0 {
        return Ok(RepositoryTaskClaimBatch::default());
    }

    let mut claimed_tasks = Vec::with_capacity(limit);
    let mut claim_error = None;
    while claimed_tasks.len() < limit {
        match db.claim_next_task_of_kinds(supported_kinds).await {
            Ok(Some(task)) => claimed_tasks.push(task),
            Ok(None) => break,
            Err(error) => {
                if claimed_tasks.is_empty() {
                    return Err(error);
                }
                claim_error = Some(error.to_string());
                break;
            }
        }
    }

    Ok(RepositoryTaskClaimBatch {
        tasks: claimed_tasks,
        claim_error,
    })
}

#[doc(hidden)]
pub async fn run_claimed_repository_task(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    task: StoredTask,
) -> AppResult<TaskRunOutcome> {
    run_claimed_repository_task_with_settings_db(
        db,
        db,
        analyzer,
        vector_store,
        refresher,
        task,
        Arc::new(NoopActivityEventSink),
        Arc::new(NoopJobEventSink),
    )
    .await
}

pub async fn run_next_repository_analysis_job_item(
    db: &Db,
    settings_db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    _activity_event_sink: Arc<dyn ActivityEventSink>,
    job_event_sink: Arc<dyn JobEventSink>,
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

    mark_repository_analysis_job_item_running(db, account_id, repository_id).await?;
    emit_repository_analysis_job_event(
        job_event_sink.as_ref(),
        db,
        account_id,
        repository_id,
        None,
    )
    .await?;

    let result = execute_repository_analysis_for_repository(
        db,
        settings_db,
        analyzer,
        refresher,
        repository_id,
        false,
        false,
    )
    .await;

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
            emit_repository_analysis_job_event(
                job_event_sink.as_ref(),
                db,
                account_id,
                repository_id,
                Some(message.clone()),
            )
            .await?;
            return Err(AppError::Storage(message));
        }
    }

    Ok(true)
}

async fn next_repository_analysis_job(db: &Db) -> AppResult<Option<(i64, String)>> {
    let row = sqlx::query_as::<_, (i64, String)>(
        r#"SELECT account_id, id
        FROM jobs
        WHERE kind = 'repository_analysis'
          AND status IN ('pending', 'running', 'waiting')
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

async fn run_claimed_repository_task_with_settings_db(
    db: &Db,
    settings_db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    task: StoredTask,
    event_sink: Arc<dyn ActivityEventSink>,
    job_event_sink: Arc<dyn JobEventSink>,
) -> AppResult<TaskRunOutcome> {
    let vector_index_key = match task.kind {
        TaskKind::BuildRepoVectorIndex => vector_index_key_from_task(&task),
        _ => None,
    };
    let result = execute_repository_task(
        db,
        settings_db,
        analyzer,
        vector_store,
        refresher,
        &task,
        event_sink.as_ref(),
        job_event_sink.as_ref(),
    )
    .await;

    match result {
        Ok(()) => {
            db.mark_task_succeeded(task.id).await?;
            if task.kind == TaskKind::AnalyzeRepo {
                if let Some((account_id, repository_id)) =
                    repository_account_and_id_from_task(db, &task).await?
                {
                    mark_repository_analysis_job_item_succeeded(db, account_id, repository_id)
                        .await?;
                    emit_repository_analysis_job_event(
                        job_event_sink.as_ref(),
                        db,
                        account_id,
                        repository_id,
                        None,
                    )
                    .await?;
                }
            }
            if let Some((embedding_provider, embedding_model)) = vector_index_key.as_ref() {
                db.increment_vector_index_progress(embedding_provider, embedding_model)
                    .await?;
                db.increment_embedding_index_job_completed(embedding_provider, embedding_model)
                    .await?;
                update_unified_embedding_job_after_task_success(
                    db,
                    &task,
                    embedding_provider,
                    embedding_model,
                )
                .await?;
                if !db
                    .has_pending_or_running_vector_index_tasks(embedding_provider, embedding_model)
                    .await?
                    && db
                        .repo_ids_requiring_embedding(embedding_provider, embedding_model)
                        .await?
                        .is_empty()
                {
                    db.mark_vector_index_ready(embedding_provider, embedding_model)
                        .await?;
                    db.mark_embedding_index_job_completed(embedding_provider, embedding_model)
                        .await?;
                    promote_active_embedding_model_if_strictly_ready(
                        settings_db,
                        db,
                        embedding_provider,
                        embedding_model,
                    )
                    .await?;
                }
            }
            let (stage, message) = match task.kind {
                TaskKind::BuildRepoVectorIndex => (
                    ActivityEventStage::EmbeddingIndexReady,
                    "Repository vector index updated",
                ),
                _ => (
                    ActivityEventStage::AnalysisSavingResult,
                    "Repository analysis completed",
                ),
            };
            emit_repository_task_event(
                event_sink.as_ref(),
                &task,
                ActivityEventStatus::Completed,
                stage,
                message,
                None,
            );
            Ok(TaskRunOutcome {
                task_id: task.id,
                kind: task.kind,
                status: TaskStatus::Succeeded,
                error: None,
            })
        }
        Err(error) => {
            let message = error.to_string();
            db.mark_task_failed(task.id, &message).await?;
            if task.kind == TaskKind::AnalyzeRepo {
                if let Some((account_id, repository_id)) =
                    repository_account_and_id_from_task(db, &task).await?
                {
                    mark_repository_analysis_job_item_failed(
                        db,
                        account_id,
                        repository_id,
                        &message,
                    )
                    .await?;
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
            if let Some((embedding_provider, embedding_model)) = vector_index_key.as_ref() {
                db.mark_vector_index_failed(embedding_provider, embedding_model, &message)
                    .await?;
                db.mark_embedding_index_job_failed(embedding_provider, embedding_model, &message)
                    .await?;
                update_unified_embedding_job_after_task_failure(
                    db,
                    &task,
                    embedding_provider,
                    embedding_model,
                    &message,
                )
                .await?;
                if let Ok(repo_id) = repository_id_from_task(&task) {
                    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
                        repo_id,
                        embedding_provider: embedding_provider.to_string(),
                        embedding_model: embedding_model.to_string(),
                        embedding_dim: None,
                        embedding_text_hash: String::new(),
                        status: RepoEmbeddingStatusKind::Failed,
                        error_message: Some(message.clone()),
                    })
                    .await?;
                }
            }
            let stage = match task.kind {
                TaskKind::BuildRepoVectorIndex => ActivityEventStage::EmbeddingWritingLancedb,
                _ => ActivityEventStage::AnalysisRunningLlm,
            };
            emit_repository_task_event(
                event_sink.as_ref(),
                &task,
                ActivityEventStatus::Failed,
                stage,
                "Repository task failed",
                Some(&message),
            );
            Ok(TaskRunOutcome {
                task_id: task.id,
                kind: task.kind,
                status: TaskStatus::Failed,
                error: Some(message),
            })
        }
    }
}

async fn execute_repository_task(
    db: &Db,
    settings_db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    task: &StoredTask,
    event_sink: &dyn ActivityEventSink,
    job_event_sink: &dyn JobEventSink,
) -> AppResult<()> {
    match task.kind {
        TaskKind::AnalyzeRepo => {
            let analyzer = analyzer.ok_or_else(|| {
                AppError::Config(
                    "repository analyzer is unavailable for AnalyzeRepo tasks".to_string(),
                )
            })?;
            emit_repository_task_event(
                event_sink,
                task,
                ActivityEventStatus::Running,
                ActivityEventStage::AnalysisFetchingReadme,
                "Preparing repository context",
                None,
            );
            let repository_id = repository_id_from_task(task)?;
            if let Some(repository) = db.get_repository(repository_id).await? {
                mark_repository_analysis_job_item_running(db, repository.account_id, repository_id)
                    .await?;
                emit_repository_analysis_job_event(
                    job_event_sink,
                    db,
                    repository.account_id,
                    repository_id,
                    None,
                )
                .await?;
            }
            emit_repository_task_event(
                event_sink,
                task,
                ActivityEventStatus::Running,
                ActivityEventStage::AnalysisRunningLlm,
                "Running repository analysis",
                None,
            );
            execute_repository_analysis_for_repository(
                db,
                settings_db,
                analyzer,
                refresher,
                repository_id,
                bool_from_task(task, "force_vector_reindex"),
                bool_from_task(task, "refresh_repository_metadata"),
            )
            .await
        }
        TaskKind::BuildRepoVectorIndex => {
            let vector_store = vector_store.ok_or_else(|| {
                AppError::Config(
                    "vector store is unavailable for BuildRepoVectorIndex tasks".to_string(),
                )
            })?;
            let repository_id = repository_id_from_task(task)?;
            let embedding_provider = optional_string_from_task(task, "embedding_provider")
                .unwrap_or_else(|| "legacy".to_string());
            let embedding_model = optional_string_from_task(task, "embedding_model")
                .unwrap_or_else(|| "legacy".to_string());
            emit_repository_task_event(
                event_sink,
                task,
                ActivityEventStatus::Running,
                ActivityEventStage::EmbeddingGenerating,
                "Generating repository embedding",
                None,
            );
            build_repository_vector_index_for_model(
                db,
                vector_store,
                repository_id,
                &embedding_provider,
                &embedding_model,
                bool_from_task(task, "force"),
            )
            .await
        }
        other => Err(AppError::Storage(format!(
            "run_claimed_repository_task does not support task kind {:?}",
            other
        ))),
    }
}

async fn execute_repository_analysis_for_repository(
    db: &Db,
    settings_db: &Db,
    analyzer: &dyn RepoAnalyzer,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    repository_id: i64,
    force_vector_reindex: bool,
    refresh_repository_metadata: bool,
) -> AppResult<()> {
    if refresh_repository_metadata {
        refresh_repository_metadata_for_analysis(db, settings_db, repository_id, refresher).await?;
    }
    let desired_embedding_key = desired_embedding_key_from_settings_db(settings_db).await?;
    analyze_repository_with_embedding_index_options(
        db,
        analyzer,
        repository_id,
        force_vector_reindex,
        desired_embedding_key
            .as_ref()
            .map(|(provider, _)| provider.as_str()),
        desired_embedding_key
            .as_ref()
            .map(|(_, model)| model.as_str()),
    )
    .await
}

async fn update_unified_embedding_job_after_task_success(
    db: &Db,
    task: &StoredTask,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<()> {
    let Some((job_id, item_id)) =
        unified_embedding_job_and_item_id_for_task(db, task, embedding_provider, embedding_model)
            .await?
    else {
        return Ok(());
    };

    db.update_job_item(JobItemUpdateInput {
        id: item_id,
        status: JobStatus::Succeeded,
        stage: JobStage::EmbeddingReady.as_str().to_string(),
        result_json: Some(serde_json::json!({
            "repository_id": repository_id_from_task(task).ok()
        })),
        error_message: None,
    })
    .await?;

    refresh_unified_embedding_job_counts(db, &job_id, embedding_model).await
}

async fn update_unified_embedding_job_after_task_failure(
    db: &Db,
    task: &StoredTask,
    embedding_provider: &str,
    embedding_model: &str,
    error_message: &str,
) -> AppResult<()> {
    let Some((job_id, item_id)) =
        unified_embedding_job_and_item_id_for_task(db, task, embedding_provider, embedding_model)
            .await?
    else {
        return Ok(());
    };

    db.update_job_item(JobItemUpdateInput {
        id: item_id,
        status: JobStatus::Failed,
        stage: JobStage::EmbeddingWritingIndex.as_str().to_string(),
        result_json: None,
        error_message: Some(error_message.to_string()),
    })
    .await?;

    refresh_unified_embedding_job_counts(db, &job_id, embedding_model).await
}

async fn unified_embedding_job_and_item_id_for_task(
    db: &Db,
    task: &StoredTask,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<Option<(String, String)>> {
    let repo_id = repository_id_from_task(task)?;
    let Some(repository) = db.get_repository(repo_id).await? else {
        return Ok(None);
    };
    let job_id =
        unified_embedding_index_job_id(repository.account_id, embedding_provider, embedding_model);
    let target_id = repo_id.to_string();
    let item = db
        .job_items_for_job(&job_id)
        .await?
        .into_iter()
        .find(|item| item.target_type == "repository" && item.target_id == target_id);

    Ok(item.map(|item| (job_id, item.id)))
}

async fn repository_account_and_id_from_task(
    db: &Db,
    task: &StoredTask,
) -> AppResult<Option<(i64, i64)>> {
    let repository_id = repository_id_from_task(task)?;
    let Some(repository) = db.get_repository(repository_id).await? else {
        return Ok(None);
    };

    Ok(Some((repository.account_id, repository_id)))
}

async fn refresh_unified_embedding_job_counts(
    db: &Db,
    job_id: &str,
    embedding_model: &str,
) -> AppResult<()> {
    let counts = db.job_item_counts(job_id).await?;
    let status =
        if counts.failed_count > 0 && counts.pending_count == 0 && counts.running_count == 0 {
            JobStatus::Failed
        } else if counts.pending_count == 0 && counts.running_count == 0 {
            JobStatus::Succeeded
        } else {
            JobStatus::Running
        };
    let stage = match status {
        JobStatus::Succeeded => JobStage::EmbeddingReady,
        JobStatus::Failed => JobStage::EmbeddingWritingIndex,
        _ => JobStage::EmbeddingGenerating,
    };

    db.update_job(JobUpdateInput {
        id: job_id.to_string(),
        status,
        stage: stage.as_str().to_string(),
        message: Some(format!("Building vector index for {embedding_model}")),
        current_count: Some(counts.succeeded_count),
        total_count: Some(counts.total_count),
        failed_count: Some(counts.failed_count),
        result_json: None,
        error_message: None,
    })
    .await
}

fn emit_repository_task_event(
    sink: &dyn ActivityEventSink,
    task: &StoredTask,
    status: ActivityEventStatus,
    stage: ActivityEventStage,
    message: &str,
    error: Option<&str>,
) {
    let (kind, title) = match task.kind {
        TaskKind::AnalyzeRepo => (ActivityEventKind::RepositoryAnalysis, "Repository analysis"),
        TaskKind::BuildRepoVectorIndex => (ActivityEventKind::EmbeddingIndex, "Vector index"),
        _ => (ActivityEventKind::RepositoryAnalysis, "Repository task"),
    };

    sink.emit_activity_event(ActivityEventPayload {
        job_id: repo_task_job_id(task.id),
        kind,
        status,
        stage,
        title: title.to_string(),
        message: message.to_string(),
        current: None,
        total: None,
        repository_id: repository_id_from_task(task).ok(),
        repository_full_name: optional_string_from_task(task, "repository_full_name"),
        embedding_provider: optional_string_from_task(task, "embedding_provider"),
        embedding_model: optional_string_from_task(task, "embedding_model"),
        error: error.map(str::to_string),
        updated_at_ts: now_ts(),
    });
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

fn supported_repository_task_kinds(
    analyzer_available: bool,
    vector_store_available: bool,
) -> Vec<TaskKind> {
    let mut supported = Vec::with_capacity(2);
    if analyzer_available {
        supported.push(TaskKind::AnalyzeRepo);
    }
    if vector_store_available {
        supported.push(TaskKind::BuildRepoVectorIndex);
    }
    supported
}

fn repository_id_from_task(task: &StoredTask) -> AppResult<i64> {
    task.payload
        .get("repository_id")
        .and_then(|value| value.as_i64())
        .ok_or_else(|| {
            AppError::Storage(format!(
                "task {} payload is missing integer repository_id",
                task.id
            ))
        })
}

fn bool_from_task(task: &StoredTask, field: &str) -> bool {
    task.payload
        .get(field)
        .and_then(|value| value.as_bool())
        .unwrap_or(false)
}

fn optional_string_from_task(task: &StoredTask, field: &str) -> Option<String> {
    task.payload
        .get(field)
        .and_then(|value| value.as_str())
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn vector_index_key_from_task(task: &StoredTask) -> Option<(String, String)> {
    Some((
        optional_string_from_task(task, "embedding_provider")?,
        optional_string_from_task(task, "embedding_model")?,
    ))
}

async fn desired_embedding_key_from_settings_db(db: &Db) -> AppResult<Option<(String, String)>> {
    let Some(settings) = db.get_settings().await? else {
        return Ok(None);
    };
    let Some(provider) = settings
        .embedding_provider
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    let Some(model) = settings
        .embedding_model
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };

    Ok(Some((provider.to_string(), model.to_string())))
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

    if !is_non_empty(settings.chat_provider.as_deref())
        || !is_non_empty(settings.chat_api_key.as_deref())
        || !is_non_empty(settings.chat_model.as_deref())
    {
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
    use super::is_transient_database_lock;
    use crate::error::AppError;

    #[test]
    fn database_locked_storage_errors_are_transient_worker_errors() {
        assert!(is_transient_database_lock(&AppError::Storage(
            "error returned from database: (code: 5) database is locked".to_string(),
        )));
        assert!(!is_transient_database_lock(&AppError::Storage(
            "missing repository".to_string(),
        )));
    }
}
