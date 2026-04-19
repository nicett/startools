use tokio::time::{sleep, Duration};

use crate::{
    ai::{rig_chat_config_from_settings, RepoAnalyzer, RigRepoAnalyzer},
    analysis::analyze_repository,
    app_state::AppState,
    domain::{TaskKind, TaskStatus},
    error::{AppError, AppResult},
    search::{
        repository_indexer::build_repository_vector_index, LanceDbVectorStore, VectorStore,
        VectorStoreConfig,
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

const TASK_WORKER_POLL_INTERVAL: Duration = Duration::from_secs(2);

pub async fn recover_tasks(db: &Db) -> AppResult<u64> {
    db.recover_interrupted_tasks().await
}

pub async fn run_next_repository_task(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
) -> AppResult<Option<TaskRunOutcome>> {
    let supported_kinds = supported_repository_task_kinds(analyzer.is_some(), vector_store.is_some());
    if supported_kinds.is_empty() {
        return Ok(None);
    }

    let Some(task) = db.claim_next_task_of_kinds(&supported_kinds).await? else {
        return Ok(None);
    };

    let result = match task.kind {
        TaskKind::AnalyzeRepo => {
            let analyzer = analyzer.ok_or_else(|| {
                AppError::Config("repository analyzer is unavailable for AnalyzeRepo tasks".to_string())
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
            "run_next_repository_task does not support task kind {:?}",
            other
        ))),
    };

    match result {
        Ok(()) => {
            db.mark_task_succeeded(task.id).await?;
            Ok(Some(TaskRunOutcome {
                task_id: task.id,
                kind: task.kind,
                status: TaskStatus::Succeeded,
                error: None,
            }))
        }
        Err(error) => {
            let message = error.to_string();
            db.mark_task_failed(task.id, &message).await?;
            Ok(Some(TaskRunOutcome {
                task_id: task.id,
                kind: task.kind,
                status: TaskStatus::Failed,
                error: Some(message),
            }))
        }
    }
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
        let vector_store = configured_vector_store(settings.as_ref(), &state.vector_db_path)?;
        let outcome = run_next_repository_task(
            &state.db,
            analyzer.as_ref().map(|value| value as &dyn RepoAnalyzer),
            vector_store.as_ref().map(|value| value as &dyn VectorStore),
        )
        .await;

        match outcome {
            Ok(Some(result)) => {
                if let Some(error) = result.error {
                    eprintln!(
                        "repository task {} ({:?}) failed: {}",
                        result.task_id, result.kind, error
                    );
                }
            }
            Ok(None) => {
                sleep(TASK_WORKER_POLL_INTERVAL).await;
            }
            Err(error) => {
                eprintln!("repository task worker iteration failed: {error}");
                sleep(TASK_WORKER_POLL_INTERVAL).await;
            }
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

fn configured_vector_store(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
) -> AppResult<Option<LanceDbVectorStore>> {
    let Some(settings) = settings else {
        return Ok(None);
    };

    let provider = settings.embedding_provider.as_deref().map(str::trim);
    let api_key = settings.embedding_api_key.as_deref().map(str::trim);
    let model = settings.embedding_model.as_deref().map(str::trim);

    let (provider, api_key, model) = match (provider, api_key, model) {
        (Some(provider), Some(api_key), Some(model))
            if !provider.is_empty() && !api_key.is_empty() && !model.is_empty() =>
        {
            (provider, api_key, model)
        }
        _ => return Ok(None),
    };

    Ok(Some(LanceDbVectorStore::new(
        vector_db_path.to_string(),
        VectorStoreConfig {
            provider: provider.to_string(),
            base_url: settings
                .embedding_base_url
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned),
            api_key: api_key.to_string(),
            model: model.to_string(),
        },
    )))
}

fn is_non_empty(value: Option<&str>) -> bool {
    value.map(str::trim).is_some_and(|value| !value.is_empty())
}
