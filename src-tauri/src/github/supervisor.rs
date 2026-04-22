use std::sync::Arc;

use tokio::sync::Mutex;

use crate::{
    error::{AppError, AppResult},
    github::{sync_starred_repositories, GitHubClient},
    storage::{Db, NewSyncRun, SyncTriggerSource},
};

#[derive(Clone)]
pub struct SyncSupervisor {
    db: Db,
    state: Arc<Mutex<SyncSupervisorState>>,
}

#[derive(Debug, Default)]
struct SyncSupervisorState {
    current_run_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncRequestResult {
    pub accepted: bool,
    pub current_run_id: Option<i64>,
    pub message: String,
}

impl SyncSupervisor {
    pub fn new(db: Db) -> Self {
        Self {
            db,
            state: Arc::new(Mutex::new(SyncSupervisorState::default())),
        }
    }

    pub async fn recover_interrupted_runs(&self) -> AppResult<u64> {
        self.db.recover_interrupted_sync_runs().await
    }

    pub async fn request_sync(
        &self,
        trigger_source: SyncTriggerSource,
    ) -> AppResult<SyncRequestResult> {
        let mut state = self.state.lock().await;
        if let Some(run_id) = state.current_run_id {
            return Ok(SyncRequestResult {
                accepted: false,
                current_run_id: Some(run_id),
                message: "Sync is already running".to_string(),
            });
        }

        let settings = self
            .db
            .get_settings()
            .await?
            .ok_or_else(|| AppError::Config("GitHub is not configured".to_string()))?;
        let token = settings
            .github_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                AppError::Config("GitHub token is missing; sign in before syncing".to_string())
            })?
            .to_string();

        let run_id = self.db.create_sync_run(NewSyncRun { trigger_source }).await?;
        state.current_run_id = Some(run_id);
        drop(state);

        let db = self.db.clone();
        let supervisor = self.clone();
        tauri::async_runtime::spawn(async move {
            let client = GitHubClient::new(token);
            let result = sync_starred_repositories(&db, &client).await;
            match result {
                Ok(result) => {
                    let _ = db
                        .finish_sync_run_success(
                            run_id,
                            result.pages_fetched as i64,
                            result.starred_seen as i64,
                            result.repositories_upserted as i64,
                            result.repositories_unstarred as i64,
                            result.repositories_metadata_updated as i64,
                            result.analysis_tasks_enqueued as i64,
                        )
                        .await;
                    let _ = db.prune_sync_runs(100).await;
                }
                Err(error) => {
                    let _ = db.finish_sync_run_failed(run_id, &error.to_string()).await;
                }
            }
            supervisor.clear_current_run(run_id).await;
        });

        Ok(SyncRequestResult {
            accepted: true,
            current_run_id: Some(run_id),
            message: "Sync started".to_string(),
        })
    }

    async fn clear_current_run(&self, run_id: i64) {
        let mut state = self.state.lock().await;
        if state.current_run_id == Some(run_id) {
            state.current_run_id = None;
        }
    }

    #[cfg(test)]
    pub(crate) async fn set_current_run_id_for_test(&self, run_id: Option<i64>) {
        let mut state = self.state.lock().await;
        state.current_run_id = run_id;
    }
}
