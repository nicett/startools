use std::sync::Arc;
use futures::future::join_all;
use tokio::time::{sleep, Duration};

use crate::{
    ai::{rig_chat_config_from_settings, RepoAnalyzer, RigRepoAnalyzer},
    analysis::analyze_repository,
    app_state::AppState,
    domain::{TaskKind, TaskStatus},
    error::{AppError, AppResult},
    search::{
        build_vector_store_from_settings, repository_indexer::build_repository_vector_index,
        VectorStore,
    },
    storage::{AppSettings, Db, StoredTask},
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

pub async fn run_next_repository_task(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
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

    run_claimed_repository_task(db, analyzer, vector_store, task)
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
    recover_tasks(&state.db).await?;

    loop {
        let settings = state.db.get_settings().await?;
        let analyzer = configured_analyzer(settings.as_ref())?;
        let vector_store =
            configured_vector_store(settings.as_ref(), &state.vector_db_path).await?;
        let supported_kinds =
            supported_repository_task_kinds(analyzer.is_some(), vector_store.is_some());
        let analyzer = analyzer.as_ref().map(|value| value as &dyn RepoAnalyzer);
        let vector_store = vector_store.as_ref().map(|value| value.as_ref());
        let claimed_tasks = claim_repository_tasks_up_to_limit(
            &state.db,
            &supported_kinds,
            REPOSITORY_TASK_CONCURRENCY,
        )
        .await;

        match claimed_tasks {
            Ok(batch) if batch.tasks.is_empty() => {
                sleep(TASK_WORKER_POLL_INTERVAL).await;
            }
            Ok(batch) => {
                let RepositoryTaskClaimBatch {
                    tasks,
                    claim_error,
                } = batch;
                let mut should_backoff = claim_error.is_some();
                if let Some(error) = claim_error {
                    eprintln!("repository task claim batch failed after partial claim: {error}");
                }

                for result in join_all(tasks.into_iter().map(|task| {
                    run_claimed_repository_task(&state.db, analyzer, vector_store, task)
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
                eprintln!("repository task worker iteration failed: {error}");
                sleep(TASK_WORKER_POLL_INTERVAL).await;
            }
        }
    }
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
    task: StoredTask,
) -> AppResult<TaskRunOutcome> {
    let result = match task.kind {
        TaskKind::AnalyzeRepo => {
            let analyzer = analyzer.ok_or_else(|| {
                AppError::Config(
                    "repository analyzer is unavailable for AnalyzeRepo tasks".to_string(),
                )
            })?;
            let repository_id = repository_id_from_task(&task)?;
            analyze_repository(db, analyzer, repository_id).await
        }
        TaskKind::BuildRepoVectorIndex => {
            let vector_store = vector_store.ok_or_else(|| {
                AppError::Config(
                    "vector store is unavailable for BuildRepoVectorIndex tasks".to_string(),
                )
            })?;
            let repository_id = repository_id_from_task(&task)?;
            build_repository_vector_index(db, vector_store, repository_id).await
        }
        other => Err(AppError::Storage(format!(
            "run_claimed_repository_task does not support task kind {:?}",
            other
        ))),
    };

    match result {
        Ok(()) => {
            db.mark_task_succeeded(task.id).await?;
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
            Ok(TaskRunOutcome {
                task_id: task.id,
                kind: task.kind,
                status: TaskStatus::Failed,
                error: Some(message),
            })
        }
    }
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
