use std::sync::Arc;

use tokio::sync::Mutex;

use crate::{
    activity_events::{
        now_ts, sync_job_id, ActivityEventKind, ActivityEventPayload, ActivityEventSink,
        ActivityEventStage, ActivityEventStatus, NoopActivityEventSink,
    },
    error::{AppError, AppResult},
    github::GitHubClient,
    job_events::{JobEventPayload, JobEventSink, NoopJobEventSink},
    storage::{
        secrets::secret_key_for, Db, InMemorySecretStore, JobInput, JobKind, JobStatus,
        JobUpdateInput, NewSyncRun, SecretStore, SyncTriggerSource,
    },
};

const SYNC_DISCOVERING_STAGE: &str = "sync_discovering";
const SYNC_ENQUEUEING_ANALYSIS_STAGE: &str = "sync_enqueueing_analysis";
const SYNC_FAILED_STAGE: &str = "sync_failed";
const SYNC_INTERRUPTED_STAGE: &str = "sync_interrupted";

#[derive(Clone)]
pub struct SyncSupervisor {
    controller_db: Db,
    account_db: Db,
    secret_store: Arc<dyn SecretStore>,
    state: Arc<Mutex<SyncSupervisorState>>,
    event_sink: Arc<dyn ActivityEventSink>,
    job_event_sink: Arc<dyn JobEventSink>,
}

#[derive(Debug, Default)]
struct SyncSupervisorState {
    current_run_id: Option<i64>,
    #[cfg(test)]
    user_api_base_override: Option<url::Url>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncRequestResult {
    pub accepted: bool,
    pub current_run_id: Option<i64>,
    pub message: String,
}

impl SyncSupervisor {
    pub fn new(db: Db) -> Self {
        Self::with_controller(db.clone(), db)
    }

    pub fn with_controller(controller_db: Db, account_db: Db) -> Self {
        Self::with_controller_and_events(
            controller_db,
            account_db,
            Arc::new(NoopActivityEventSink),
            Arc::new(NoopJobEventSink),
        )
    }

    pub fn with_controller_and_events(
        controller_db: Db,
        account_db: Db,
        event_sink: Arc<dyn ActivityEventSink>,
        job_event_sink: Arc<dyn JobEventSink>,
    ) -> Self {
        Self {
            controller_db,
            account_db,
            secret_store: InMemorySecretStore::shared(),
            state: Arc::new(Mutex::new(SyncSupervisorState::default())),
            event_sink,
            job_event_sink,
        }
    }

    pub fn with_event_sink(&self, event_sink: Arc<dyn ActivityEventSink>) -> Self {
        Self {
            controller_db: self.controller_db.clone(),
            account_db: self.account_db.clone(),
            secret_store: self.secret_store.clone(),
            state: self.state.clone(),
            event_sink,
            job_event_sink: self.job_event_sink.clone(),
        }
    }

    pub fn with_job_event_sink(&self, job_event_sink: Arc<dyn JobEventSink>) -> Self {
        Self {
            controller_db: self.controller_db.clone(),
            account_db: self.account_db.clone(),
            secret_store: self.secret_store.clone(),
            state: self.state.clone(),
            event_sink: self.event_sink.clone(),
            job_event_sink,
        }
    }

    pub fn with_secret_store(&self, secret_store: Arc<dyn SecretStore>) -> Self {
        Self {
            controller_db: self.controller_db.clone(),
            account_db: self.account_db.clone(),
            secret_store,
            state: self.state.clone(),
            event_sink: self.event_sink.clone(),
            job_event_sink: self.job_event_sink.clone(),
        }
    }

    pub async fn recover_interrupted_runs(&self) -> AppResult<u64> {
        let recovered = self.account_db.recover_interrupted_sync_runs().await?;
        self.account_db
            .cancel_running_jobs(
                JobKind::SyncStars,
                SYNC_INTERRUPTED_STAGE,
                "GitHub star sync was interrupted",
            )
            .await?;
        Ok(recovered)
    }

    pub async fn request_sync(
        &self,
        trigger_source: SyncTriggerSource,
    ) -> AppResult<SyncRequestResult> {
        let mut state = self.state.lock().await;
        #[cfg(test)]
        let user_api_base_override = state.user_api_base_override.clone();
        if let Some(run_id) = state.current_run_id {
            return Ok(SyncRequestResult {
                accepted: false,
                current_run_id: Some(run_id),
                message: "Sync is already running".to_string(),
            });
        }

        let settings = self
            .controller_db
            .get_settings_with_secrets(self.secret_store.as_ref())
            .await?
            .ok_or_else(|| AppError::Config("GitHub is not configured".to_string()))?;
        let account = self
            .controller_db
            .current_account()
            .await?
            .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
        let token = settings
            .github_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| {
                AppError::Config("GitHub token is missing; sign in before syncing".to_string())
            })?
            .to_string();
        let user = Self::github_client(
            token.clone(),
            #[cfg(test)]
            user_api_base_override.clone(),
        )
        .fetch_current_user()
        .await?;
        let identity_matches = if account.github_user_id > 0 {
            user.id == account.github_user_id
        } else {
            user.login == account.github_login
        };

        if !identity_matches {
            self.controller_db.clear_github_session().await?;
            self.secret_store
                .delete_secret(&secret_key_for(None, "github_token"))?;
            return Err(AppError::Config(
                "GitHub token does not match the active account".to_string(),
            ));
        }

        let run_id = self
            .account_db
            .create_sync_run(NewSyncRun {
                account_id: account.id,
                trigger_source,
            })
            .await?;
        let job_id = sync_job_id(run_id);
        self.account_db
            .upsert_job(JobInput {
                id: job_id.clone(),
                account_id: Some(account.id),
                kind: JobKind::SyncStars,
                status: JobStatus::Running,
                stage: SYNC_DISCOVERING_STAGE.to_string(),
                title: "Star sync".to_string(),
                message: Some("Syncing starred repositories".to_string()),
                current_count: 0,
                total_count: 0,
                failed_count: 0,
                payload_json: serde_json::json!({
                    "sync_run_id": run_id,
                    "trigger_source": format!("{trigger_source:?}"),
                }),
                result_json: None,
                error_message: None,
            })
            .await?;
        state.current_run_id = Some(run_id);
        drop(state);

        self.event_sink.emit_activity_event(ActivityEventPayload {
            job_id: job_id.clone(),
            kind: ActivityEventKind::SyncStars,
            status: ActivityEventStatus::Running,
            stage: ActivityEventStage::SyncDiscovering,
            title: "Star sync".to_string(),
            message: "Syncing starred repositories".to_string(),
            current: None,
            total: None,
            repository_id: None,
            repository_full_name: None,
            embedding_provider: None,
            embedding_model: None,
            error: None,
            updated_at_ts: now_ts(),
        });
        emit_sync_job_event(
            self.job_event_sink.as_ref(),
            &self.account_db,
            &job_id,
            None,
        )
        .await?;

        let controller_db = self.controller_db.clone();
        let account_db = self.account_db.clone();
        let event_sink = self.event_sink.clone();
        let job_event_sink = self.job_event_sink.clone();
        let supervisor = self.clone();
        tauri::async_runtime::spawn(async move {
            let client = Self::github_client(
                token,
                #[cfg(test)]
                user_api_base_override,
            );
            let result = super::sync::sync_starred_repositories_with_controller(
                &account_db,
                &controller_db,
                &client,
            )
            .await;
            match result {
                Ok(result) => {
                    let _ = account_db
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
                    let current = result.repositories_upserted as i64
                        + result.repositories_metadata_updated as i64;
                    let total = result.starred_seen as i64;
                    let _ = account_db
                        .update_job(JobUpdateInput {
                            id: job_id.clone(),
                            status: JobStatus::Succeeded,
                            stage: SYNC_ENQUEUEING_ANALYSIS_STAGE.to_string(),
                            message: Some("GitHub star sync completed".to_string()),
                            current_count: Some(current),
                            total_count: Some(total),
                            failed_count: Some(0),
                            result_json: Some(serde_json::json!({
                                "pages_fetched": result.pages_fetched,
                                "starred_seen": result.starred_seen,
                                "repositories_upserted": result.repositories_upserted,
                                "repositories_unstarred": result.repositories_unstarred,
                                "repositories_metadata_updated": result.repositories_metadata_updated,
                                "analysis_tasks_enqueued": result.analysis_tasks_enqueued,
                            })),
                            error_message: None,
                        })
                        .await;
                    let _ = account_db.prune_sync_runs(100).await;
                    event_sink.emit_activity_event(ActivityEventPayload {
                        job_id: job_id.clone(),
                        kind: ActivityEventKind::SyncStars,
                        status: ActivityEventStatus::Completed,
                        stage: ActivityEventStage::SyncEnqueueingAnalysis,
                        title: "Star sync".to_string(),
                        message: "GitHub star sync completed".to_string(),
                        current: Some(current),
                        total: Some(total),
                        repository_id: None,
                        repository_full_name: None,
                        embedding_provider: None,
                        embedding_model: None,
                        error: None,
                        updated_at_ts: now_ts(),
                    });
                    let _ =
                        emit_sync_job_event(job_event_sink.as_ref(), &account_db, &job_id, None)
                            .await;
                }
                Err(error) => {
                    let error_message = error.to_string();
                    let _ = account_db
                        .finish_sync_run_failed(run_id, &error_message)
                        .await;
                    let _ = account_db
                        .update_job(JobUpdateInput {
                            id: job_id.clone(),
                            status: JobStatus::Failed,
                            stage: SYNC_FAILED_STAGE.to_string(),
                            message: Some("GitHub star sync failed".to_string()),
                            current_count: None,
                            total_count: None,
                            failed_count: Some(1),
                            result_json: None,
                            error_message: Some(error_message.clone()),
                        })
                        .await;
                    event_sink.emit_activity_event(ActivityEventPayload {
                        job_id: job_id.clone(),
                        kind: ActivityEventKind::SyncStars,
                        status: ActivityEventStatus::Failed,
                        stage: ActivityEventStage::SyncDiscovering,
                        title: "Star sync".to_string(),
                        message: "GitHub star sync failed".to_string(),
                        current: None,
                        total: None,
                        repository_id: None,
                        repository_full_name: None,
                        embedding_provider: None,
                        embedding_model: None,
                        error: Some(error_message),
                        updated_at_ts: now_ts(),
                    });
                    let _ = emit_sync_job_event(
                        job_event_sink.as_ref(),
                        &account_db,
                        &job_id,
                        Some(error.to_string()),
                    )
                    .await;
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

    fn github_client(
        token: String,
        #[cfg(test)] user_api_base_override: Option<url::Url>,
    ) -> GitHubClient {
        #[cfg(test)]
        if let Some(api_base) = user_api_base_override {
            return GitHubClient::with_base_url(token, api_base);
        }

        GitHubClient::new(token)
    }

    #[cfg(test)]
    pub(crate) async fn set_current_run_id_for_test(&self, run_id: Option<i64>) {
        let mut state = self.state.lock().await;
        state.current_run_id = run_id;
    }

    #[cfg(test)]
    pub(crate) async fn set_user_api_base_override_for_test(&self, api_base: Option<url::Url>) {
        let mut state = self.state.lock().await;
        state.user_api_base_override = api_base;
    }

    #[cfg(test)]
    pub(crate) async fn wait_until_idle_for_test(&self, max_wait: std::time::Duration) -> bool {
        tokio::time::timeout(max_wait, async {
            loop {
                if self.state.lock().await.current_run_id.is_none() {
                    return;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        })
        .await
        .is_ok()
    }
}

async fn emit_sync_job_event(
    event_sink: &dyn JobEventSink,
    db: &Db,
    job_id: &str,
    error: Option<String>,
) -> AppResult<()> {
    let Some(job) = db.job_by_id(job_id).await? else {
        return Ok(());
    };

    event_sink.emit_job_event(JobEventPayload {
        job_id: job.id,
        item_id: None,
        kind: JobKind::SyncStars.as_str().to_string(),
        status: job.status.as_str().to_string(),
        stage: job.stage,
        title: job.title,
        message: job
            .message
            .unwrap_or_else(|| "Syncing starred repositories".to_string()),
        current: Some(job.current_count),
        total: Some(job.total_count),
        failed: Some(job.failed_count),
        target_type: None,
        target_id: None,
        target_label: None,
        embedding_provider: None,
        embedding_model: None,
        error: error.or(job.error_message),
        updated_at_ts: job.updated_at_ts,
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::SyncSupervisor;
    use crate::{
        activity_events::{
            ActivityEventKind, ActivityEventPayload, ActivityEventSink, ActivityEventStage,
            ActivityEventStatus,
        },
        error::AppError,
        job_events::{JobEventPayload, JobEventSink},
        storage::{Db, JobInput, JobKind, JobStatus, NewSyncRun, SettingsInput, SyncTriggerSource},
    };
    use std::{
        io::{Read, Write},
        net::{SocketAddr, TcpListener, TcpStream},
        sync::{Arc, Mutex},
        thread,
        time::Duration,
    };
    use url::Url;

    #[derive(Default)]
    struct RecordingSink {
        events: Mutex<Vec<ActivityEventPayload>>,
    }

    impl RecordingSink {
        fn events(&self) -> Vec<ActivityEventPayload> {
            self.events.lock().unwrap().clone()
        }
    }

    impl ActivityEventSink for RecordingSink {
        fn emit_activity_event(&self, payload: ActivityEventPayload) {
            self.events.lock().unwrap().push(payload);
        }
    }

    #[derive(Default)]
    struct RecordingJobSink {
        events: Mutex<Vec<JobEventPayload>>,
    }

    impl RecordingJobSink {
        fn events(&self) -> Vec<JobEventPayload> {
            self.events.lock().unwrap().clone()
        }
    }

    impl JobEventSink for RecordingJobSink {
        fn emit_job_event(&self, payload: JobEventPayload) {
            self.events.lock().unwrap().push(payload);
        }
    }

    struct TestServer {
        addr: SocketAddr,
        base_url: Url,
        handle: thread::JoinHandle<()>,
        request_count: usize,
    }

    impl TestServer {
        fn spawn(responses: Vec<String>) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let request_count = responses.len();
            let base_url = Url::parse(&format!("http://{addr}")).unwrap();
            let handle = thread::spawn(move || {
                for body in responses {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut buffer = [0; 4096];
                    let _ = stream.read(&mut buffer).unwrap();
                    let response = format!(
                        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    stream.write_all(response.as_bytes()).unwrap();
                }
            });

            Self {
                addr,
                base_url,
                handle,
                request_count,
            }
        }

        fn url(&self) -> Url {
            self.base_url.clone()
        }
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            for _ in 0..self.request_count {
                if let Ok(mut stream) =
                    TcpStream::connect_timeout(&self.addr, Duration::from_millis(50))
                {
                    let _ = stream.write_all(
                        b"GET /__drain HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n",
                    );
                    let _ = stream.set_read_timeout(Some(Duration::from_millis(50)));
                    let mut buffer = [0; 128];
                    let _ = stream.read(&mut buffer);
                }
            }
            let handle = std::mem::replace(&mut self.handle, thread::spawn(|| {}));
            handle.join().unwrap();
        }
    }

    #[tokio::test]
    async fn request_sync_clears_session_when_token_user_does_not_match_active_account() {
        let db = Db::in_memory().await.unwrap();
        let account_id = db
            .upsert_account("expected-user", "stored-token")
            .await
            .unwrap();
        db.upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("persisted-token".to_string()),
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

        let server = TestServer::spawn(vec![r#"{"id":2,"login":"different-user"}"#.to_string()]);
        let supervisor = SyncSupervisor::new(db.clone()).with_secret_store(db.secret_store());
        supervisor
            .set_user_api_base_override_for_test(Some(server.url()))
            .await;

        let err = supervisor
            .request_sync(SyncTriggerSource::Manual)
            .await
            .unwrap_err();

        assert!(matches!(err, AppError::Config(_)));
        assert!(err
            .to_string()
            .contains("GitHub token does not match the active account"));

        let settings = db.get_settings().await.unwrap().unwrap();
        assert_eq!(settings.github_token, None);
        assert_eq!(settings.active_account_id, None);

        let sync_runs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sync_runs")
            .fetch_one(db.pool())
            .await
            .unwrap();
        assert_eq!(sync_runs, 0);
    }

    #[tokio::test]
    async fn request_sync_accepts_renamed_login_when_github_user_id_matches() {
        let db = Db::in_memory().await.unwrap();
        let account_id = db
            .upsert_account_identity(99, "old-login", "stored-token")
            .await
            .unwrap();
        db.upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("persisted-token".to_string()),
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

        let server = TestServer::spawn(vec![
            r#"{"id":99,"login":"renamed-user"}"#.to_string(),
            r#"{"id":99,"login":"renamed-user"}"#.to_string(),
            "[]".to_string(),
        ]);
        let supervisor = SyncSupervisor::new(db.clone()).with_secret_store(db.secret_store());
        supervisor
            .set_user_api_base_override_for_test(Some(server.url()))
            .await;

        let result = supervisor
            .request_sync(SyncTriggerSource::Manual)
            .await
            .unwrap();
        assert!(result.accepted);

        for _ in 0..50 {
            let current_run_count: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM sync_runs WHERE status = 'running'")
                    .fetch_one(db.pool())
                    .await
                    .unwrap();
            if current_run_count == 0 {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }

        let settings = db.get_settings().await.unwrap().unwrap();
        assert_eq!(settings.github_token.as_deref(), Some("persisted-token"));
        assert_eq!(settings.active_account_id, Some(account_id));

        let account = db.current_account().await.unwrap().unwrap();
        assert_eq!(account.github_user_id, 99);
        assert_eq!(account.github_login, "renamed-user");
    }

    #[tokio::test]
    async fn request_sync_emits_activity_event_when_run_is_accepted() {
        let db = Db::in_memory().await.unwrap();
        let account_id = db
            .upsert_account_identity(99, "octo", "stored-token")
            .await
            .unwrap();
        db.upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("persisted-token".to_string()),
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

        let server = TestServer::spawn(vec![r#"{"id":99,"login":"octo"}"#.to_string()]);
        let sink = Arc::new(RecordingSink::default());
        let supervisor = SyncSupervisor::new(db.clone())
            .with_secret_store(db.secret_store())
            .with_event_sink(sink.clone() as Arc<dyn ActivityEventSink>);
        supervisor
            .set_user_api_base_override_for_test(Some(server.url()))
            .await;

        let result = supervisor
            .request_sync(SyncTriggerSource::Manual)
            .await
            .unwrap();

        assert!(result.accepted);
        let events = sink.events();
        assert!(events.iter().any(|event| {
            event.kind == ActivityEventKind::SyncStars
                && event.status == ActivityEventStatus::Running
                && event.stage == ActivityEventStage::SyncDiscovering
        }));
    }

    #[tokio::test]
    async fn request_sync_creates_and_emits_sync_job_when_run_is_accepted() {
        let db = Db::in_memory().await.unwrap();
        let account_id = db
            .upsert_account_identity(99, "octo", "stored-token")
            .await
            .unwrap();
        db.upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("persisted-token".to_string()),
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

        let server = TestServer::spawn(vec![r#"{"id":99,"login":"octo"}"#.to_string()]);
        let sink = Arc::new(RecordingJobSink::default());
        let supervisor = SyncSupervisor::new(db.clone())
            .with_secret_store(db.secret_store())
            .with_job_event_sink(sink.clone() as Arc<dyn JobEventSink>);
        supervisor
            .set_user_api_base_override_for_test(Some(server.url()))
            .await;

        let result = supervisor
            .request_sync(SyncTriggerSource::Manual)
            .await
            .unwrap();

        assert!(result.accepted);
        let job_id = format!("sync:{}", result.current_run_id.unwrap());
        let job = db.job_by_id(&job_id).await.unwrap().unwrap();
        assert_eq!(job.kind, JobKind::SyncStars);
        assert_eq!(job.status, JobStatus::Running);
        assert_eq!(job.stage, "sync_discovering");

        let events = sink.events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].job_id, job_id);
        assert_eq!(events[0].kind, "sync_stars");
        assert_eq!(events[0].status, "running");
        assert_eq!(events[0].stage, "sync_discovering");
    }

    #[tokio::test]
    async fn request_sync_marks_sync_job_succeeded_when_background_sync_finishes() {
        let db = Db::in_memory().await.unwrap();
        let account_id = db
            .upsert_account_identity(99, "octo", "stored-token")
            .await
            .unwrap();
        db.upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("persisted-token".to_string()),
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

        let server = TestServer::spawn(vec![
            r#"{"id":99,"login":"octo"}"#.to_string(),
            r#"{"id":99,"login":"octo"}"#.to_string(),
            "[]".to_string(),
        ]);
        let sink = Arc::new(RecordingJobSink::default());
        let supervisor = SyncSupervisor::new(db.clone())
            .with_secret_store(db.secret_store())
            .with_job_event_sink(sink.clone() as Arc<dyn JobEventSink>);
        supervisor
            .set_user_api_base_override_for_test(Some(server.url()))
            .await;

        let result = supervisor
            .request_sync(SyncTriggerSource::Manual)
            .await
            .unwrap();
        let job_id = format!("sync:{}", result.current_run_id.unwrap());

        for _ in 0..50 {
            let job = db.job_by_id(&job_id).await.unwrap().unwrap();
            if job.status == JobStatus::Succeeded {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }

        let job = db.job_by_id(&job_id).await.unwrap().unwrap();
        assert_eq!(job.status, JobStatus::Succeeded);
        assert_eq!(job.stage, "sync_enqueueing_analysis");
        assert_eq!(job.total_count, 0);

        let events = sink.events();
        assert!(events.iter().any(|event| {
            event.job_id == job_id
                && event.kind == "sync_stars"
                && event.status == "succeeded"
                && event.stage == "sync_enqueueing_analysis"
        }));
    }

    #[tokio::test]
    async fn recover_interrupted_runs_cancels_running_sync_jobs() {
        let db = Db::in_memory().await.unwrap();
        let run_id = db
            .create_sync_run(NewSyncRun {
                account_id: 1,
                trigger_source: SyncTriggerSource::Manual,
            })
            .await
            .unwrap();
        let job_id = format!("sync:{run_id}");
        db.upsert_job(JobInput {
            id: job_id.clone(),
            account_id: Some(1),
            kind: JobKind::SyncStars,
            status: JobStatus::Running,
            stage: "sync_discovering".to_string(),
            title: "Star sync".to_string(),
            message: Some("Syncing starred repositories".to_string()),
            current_count: 0,
            total_count: 0,
            failed_count: 0,
            payload_json: serde_json::json!({ "sync_run_id": run_id }),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();
        let supervisor = SyncSupervisor::new(db.clone());

        let recovered = supervisor.recover_interrupted_runs().await.unwrap();

        assert_eq!(recovered, 1);
        let job = db.job_by_id(&job_id).await.unwrap().unwrap();
        assert_eq!(job.status, JobStatus::Cancelled);
        assert_eq!(job.stage, "sync_interrupted");
    }
}
