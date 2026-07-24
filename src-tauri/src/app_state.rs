use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use parking_lot::RwLock;
use tokio::{
    sync::Notify,
    time::{timeout, Duration},
};

use crate::{
    activity_events::{ActivityEventPayload, ActivityEventSink, NoopActivityEventSink},
    error::AppResult,
    github::{GitHubDeviceLoginStore, SyncSupervisor},
    job_events::{JobEventPayload, JobEventSink, NoopJobEventSink},
    search::local_embedding_runtime::local_embedding_data_dir,
    storage::{Db, InMemorySecretStore, SecretStore},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountStoragePaths {
    pub sqlite_path: PathBuf,
    pub vector_path: PathBuf,
}

pub fn resolve_account_storage_paths(
    app_data_dir: &Path,
    storage_key: &str,
) -> AccountStoragePaths {
    let account_dir = app_data_dir.join("accounts").join(storage_key);
    AccountStoragePaths {
        sqlite_path: account_dir.join("app.sqlite"),
        vector_path: account_dir.join("vectors"),
    }
}

#[derive(Clone)]
pub struct MountedAccountState {
    pub account_id: i64,
    pub db: Db,
    pub sqlite_db_path: String,
    pub vector_db_path: String,
    pub sync_supervisor: SyncSupervisor,
}

impl MountedAccountState {
    pub fn new(
        controller_db: Db,
        account_id: i64,
        db: Db,
        sqlite_db_path: impl Into<String>,
        vector_db_path: impl Into<String>,
    ) -> Self {
        let sync_supervisor = SyncSupervisor::with_controller(controller_db, db.clone());
        Self {
            account_id,
            db,
            sqlite_db_path: sqlite_db_path.into(),
            vector_db_path: vector_db_path.into(),
            sync_supervisor,
        }
    }

    pub fn with_activity_event_sink(mut self, sink: Arc<dyn ActivityEventSink>) -> Self {
        self.sync_supervisor = self.sync_supervisor.with_event_sink(sink);
        self
    }

    pub fn with_job_event_sink(mut self, sink: Arc<dyn JobEventSink>) -> Self {
        self.sync_supervisor = self.sync_supervisor.with_job_event_sink(sink);
        self
    }

    pub fn with_secret_store(mut self, secret_store: Arc<dyn SecretStore>) -> Self {
        self.sync_supervisor = self.sync_supervisor.with_secret_store(secret_store);
        self
    }
}

#[derive(Clone)]
pub struct AppState {
    pub controller_db: Db,
    pub controller_db_path: String,
    pub secret_store: Arc<dyn SecretStore>,
    local_embedding_data_dir: Arc<PathBuf>,
    mounted_account: Arc<RwLock<Option<Arc<MountedAccountState>>>>,
    activity_event_sink: Arc<RwLock<Arc<dyn ActivityEventSink>>>,
    job_event_sink: Arc<RwLock<Arc<dyn JobEventSink>>>,
    task_worker_notify: Arc<Notify>,
    github_device_logins: GitHubDeviceLoginStore,
}

impl AppState {
    pub fn controller_only(controller_db: Db, controller_db_path: impl Into<String>) -> Self {
        Self::try_controller_only(controller_db, controller_db_path)
            .expect("resolve local embedding data directory")
    }

    pub fn try_controller_only(
        controller_db: Db,
        controller_db_path: impl Into<String>,
    ) -> AppResult<Self> {
        Ok(Self {
            controller_db,
            controller_db_path: controller_db_path.into(),
            secret_store: InMemorySecretStore::shared(),
            local_embedding_data_dir: Arc::new(default_local_embedding_data_dir()?),
            mounted_account: Arc::new(RwLock::new(None)),
            activity_event_sink: Arc::new(RwLock::new(Arc::new(NoopActivityEventSink))),
            job_event_sink: Arc::new(RwLock::new(Arc::new(NoopJobEventSink))),
            task_worker_notify: Arc::new(Notify::new()),
            github_device_logins: GitHubDeviceLoginStore::default(),
        })
    }

    pub fn with_mounted_account(
        controller_db: Db,
        controller_db_path: impl Into<String>,
        mounted_account: MountedAccountState,
    ) -> Self {
        Self::try_with_mounted_account(controller_db, controller_db_path, mounted_account)
            .expect("resolve local embedding data directory")
    }

    pub fn try_with_mounted_account(
        controller_db: Db,
        controller_db_path: impl Into<String>,
        mounted_account: MountedAccountState,
    ) -> AppResult<Self> {
        let secret_store = controller_db.secret_store();
        Ok(Self {
            controller_db,
            controller_db_path: controller_db_path.into(),
            secret_store: secret_store.clone(),
            local_embedding_data_dir: Arc::new(default_local_embedding_data_dir()?),
            mounted_account: Arc::new(RwLock::new(Some(Arc::new(
                mounted_account.with_secret_store(secret_store),
            )))),
            activity_event_sink: Arc::new(RwLock::new(Arc::new(NoopActivityEventSink))),
            job_event_sink: Arc::new(RwLock::new(Arc::new(NoopJobEventSink))),
            task_worker_notify: Arc::new(Notify::new()),
            github_device_logins: GitHubDeviceLoginStore::default(),
        })
    }

    pub fn with_local_embedding_data_dir(mut self, data_dir: impl Into<PathBuf>) -> Self {
        self.local_embedding_data_dir = Arc::new(data_dir.into());
        self
    }

    pub fn with_secret_store(mut self, secret_store: Arc<dyn SecretStore>) -> Self {
        self.secret_store = secret_store.clone();
        let mut mounted_account = self.mounted_account.write();
        if let Some(account) = mounted_account.take() {
            *mounted_account = Some(Arc::new((*account).clone().with_secret_store(secret_store)));
        }
        drop(mounted_account);
        self
    }

    pub fn local_embedding_data_dir(&self) -> PathBuf {
        (*self.local_embedding_data_dir).clone()
    }

    pub fn mounted_account(&self) -> Option<Arc<MountedAccountState>> {
        self.mounted_account.read().clone()
    }

    pub fn replace_mounted_account(&self, mounted_account: Option<MountedAccountState>) {
        let activity_sink = self.activity_event_sink();
        let job_sink = self.job_event_sink();
        let secret_store = self.secret_store.clone();
        let mounted_account = mounted_account.map(|account| {
            account
                .with_secret_store(secret_store)
                .with_activity_event_sink(activity_sink)
                .with_job_event_sink(job_sink)
        });
        *self.mounted_account.write() = mounted_account.map(Arc::new);
        self.notify_task_workers();
    }

    pub fn set_activity_event_sink(&self, sink: Arc<dyn ActivityEventSink>) {
        *self.activity_event_sink.write() = sink;
        let sink = self.activity_event_sink();
        let mut mounted_account = self.mounted_account.write();
        if let Some(account) = mounted_account.take() {
            *mounted_account = Some(Arc::new((*account).clone().with_activity_event_sink(sink)));
        }
    }

    pub fn activity_event_sink(&self) -> Arc<dyn ActivityEventSink> {
        self.activity_event_sink.read().clone()
    }

    pub fn emit_activity_event(&self, payload: ActivityEventPayload) {
        self.activity_event_sink().emit_activity_event(payload);
    }

    pub fn set_job_event_sink(&self, sink: Arc<dyn JobEventSink>) {
        *self.job_event_sink.write() = sink;
        let sink = self.job_event_sink();
        let mut mounted_account = self.mounted_account.write();
        if let Some(account) = mounted_account.take() {
            *mounted_account = Some(Arc::new((*account).clone().with_job_event_sink(sink)));
        }
    }

    pub fn job_event_sink(&self) -> Arc<dyn JobEventSink> {
        self.job_event_sink.read().clone()
    }

    pub fn emit_job_event(&self, payload: JobEventPayload) {
        self.job_event_sink().emit_job_event(payload);
    }

    pub fn notify_task_workers(&self) {
        self.task_worker_notify.notify_waiters();
    }

    pub async fn wait_for_task_worker_signal(&self, max_wait: Duration) {
        let _ = timeout(max_wait, self.task_worker_notify.notified()).await;
    }

    pub fn github_device_logins(&self) -> &GitHubDeviceLoginStore {
        &self.github_device_logins
    }
}

fn default_local_embedding_data_dir() -> AppResult<PathBuf> {
    local_embedding_data_dir()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{AppState, MountedAccountState};
    use crate::github::{GitHubDeviceCode, PendingGitHubLogin};
    use crate::storage::Db;
    use url::Url;

    #[test]
    fn app_state_uses_non_poisoning_locks() {
        let source = include_str!("app_state.rs");
        let poisoned_message_fragment = format!("lock {}", "poisoned");
        assert!(source.contains("parking_lot::RwLock"));
        assert!(!source.contains(&poisoned_message_fragment));
    }

    #[tokio::test]
    async fn mounted_account_returns_arc_handle() {
        let controller_db = Db::in_memory().await.unwrap();
        let account_db = Db::in_memory().await.unwrap();
        let mounted_account = MountedAccountState::new(
            controller_db.clone(),
            7,
            account_db,
            "account.sqlite",
            "vectors",
        );
        let state =
            AppState::with_mounted_account(controller_db, "controller.sqlite", mounted_account);

        let account = state.mounted_account().unwrap();
        let _: Arc<MountedAccountState> = account;
    }

    #[tokio::test]
    async fn task_worker_notify_wakes_waiters_before_timeout() {
        let controller_db = Db::in_memory().await.unwrap();
        let state = AppState::controller_only(controller_db, ":memory:");
        let waiter_state = state.clone();
        let waiter = tokio::spawn(async move {
            waiter_state
                .wait_for_task_worker_signal(std::time::Duration::from_secs(60))
                .await;
        });

        tokio::task::yield_now().await;
        state.notify_task_workers();

        let join_result = tokio::time::timeout(std::time::Duration::from_millis(50), waiter)
            .await
            .expect("task worker notify should wake without waiting for the full timeout");
        join_result.expect("task worker waiter should complete");
    }

    #[test]
    fn default_local_embedding_data_dir_has_no_relative_fallback() {
        let source = include_str!("app_state.rs");
        let relative_fallback = format!("PathBuf::from({:?})", "startools-data");
        assert!(!source.contains(&relative_fallback));
    }

    #[tokio::test]
    async fn github_device_login_app_state_clones_and_builders_share_store() {
        let controller_db = Db::in_memory().await.unwrap();
        let state = AppState::controller_only(controller_db, ":memory:");
        let cloned = state.clone();
        let built = state
            .clone()
            .with_local_embedding_data_dir("embedding-data");
        let pending = PendingGitHubLogin::from_device_code(
            GitHubDeviceCode {
                device_code: "memory-only-device-code".to_owned(),
                user_code: "ABCD-1234".to_owned(),
                verification_uri: "https://github.com/login/device".to_owned(),
                expires_in: 300,
                interval: 5,
            },
            Url::parse("https://github.com/login/device").unwrap(),
        )
        .unwrap();

        state.github_device_logins().install(pending.clone());

        assert!(Arc::ptr_eq(
            &cloned.github_device_logins().active().unwrap(),
            &pending
        ));
        assert!(Arc::ptr_eq(
            &built.github_device_logins().active().unwrap(),
            &pending
        ));
    }
}
