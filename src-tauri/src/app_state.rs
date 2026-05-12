use std::{
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use crate::{
    activity_events::{ActivityEventPayload, ActivityEventSink, NoopActivityEventSink},
    github::SyncSupervisor,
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
    mounted_account: Arc<RwLock<Option<MountedAccountState>>>,
    activity_event_sink: Arc<RwLock<Arc<dyn ActivityEventSink>>>,
    job_event_sink: Arc<RwLock<Arc<dyn JobEventSink>>>,
}

impl AppState {
    pub fn controller_only(controller_db: Db, controller_db_path: impl Into<String>) -> Self {
        Self {
            controller_db,
            controller_db_path: controller_db_path.into(),
            secret_store: InMemorySecretStore::shared(),
            local_embedding_data_dir: Arc::new(default_local_embedding_data_dir()),
            mounted_account: Arc::new(RwLock::new(None)),
            activity_event_sink: Arc::new(RwLock::new(Arc::new(NoopActivityEventSink))),
            job_event_sink: Arc::new(RwLock::new(Arc::new(NoopJobEventSink))),
        }
    }

    pub fn with_mounted_account(
        controller_db: Db,
        controller_db_path: impl Into<String>,
        mounted_account: MountedAccountState,
    ) -> Self {
        Self {
            controller_db,
            controller_db_path: controller_db_path.into(),
            secret_store: InMemorySecretStore::shared(),
            local_embedding_data_dir: Arc::new(default_local_embedding_data_dir()),
            mounted_account: Arc::new(RwLock::new(Some(mounted_account))),
            activity_event_sink: Arc::new(RwLock::new(Arc::new(NoopActivityEventSink))),
            job_event_sink: Arc::new(RwLock::new(Arc::new(NoopJobEventSink))),
        }
    }

    pub fn with_local_embedding_data_dir(mut self, data_dir: impl Into<PathBuf>) -> Self {
        self.local_embedding_data_dir = Arc::new(data_dir.into());
        self
    }

    pub fn with_secret_store(mut self, secret_store: Arc<dyn SecretStore>) -> Self {
        self.secret_store = secret_store.clone();
        let mut mounted_account = self
            .mounted_account
            .write()
            .expect("mounted account write lock poisoned");
        if let Some(account) = mounted_account.take() {
            *mounted_account = Some(account.with_secret_store(secret_store));
        }
        drop(mounted_account);
        self
    }

    pub fn local_embedding_data_dir(&self) -> PathBuf {
        (*self.local_embedding_data_dir).clone()
    }

    pub fn mounted_account(&self) -> Option<MountedAccountState> {
        self.mounted_account
            .read()
            .expect("mounted account read lock poisoned")
            .clone()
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
        *self
            .mounted_account
            .write()
            .expect("mounted account write lock poisoned") = mounted_account;
    }

    pub fn set_activity_event_sink(&self, sink: Arc<dyn ActivityEventSink>) {
        *self
            .activity_event_sink
            .write()
            .expect("activity event sink write lock poisoned") = sink;
        let sink = self.activity_event_sink();
        let mut mounted_account = self
            .mounted_account
            .write()
            .expect("mounted account write lock poisoned");
        if let Some(account) = mounted_account.take() {
            *mounted_account = Some(account.with_activity_event_sink(sink));
        }
    }

    pub fn activity_event_sink(&self) -> Arc<dyn ActivityEventSink> {
        self.activity_event_sink
            .read()
            .expect("activity event sink read lock poisoned")
            .clone()
    }

    pub fn emit_activity_event(&self, payload: ActivityEventPayload) {
        self.activity_event_sink().emit_activity_event(payload);
    }

    pub fn set_job_event_sink(&self, sink: Arc<dyn JobEventSink>) {
        *self
            .job_event_sink
            .write()
            .expect("job event sink write lock poisoned") = sink;
        let sink = self.job_event_sink();
        let mut mounted_account = self
            .mounted_account
            .write()
            .expect("mounted account write lock poisoned");
        if let Some(account) = mounted_account.take() {
            *mounted_account = Some(account.with_job_event_sink(sink));
        }
    }

    pub fn job_event_sink(&self) -> Arc<dyn JobEventSink> {
        self.job_event_sink
            .read()
            .expect("job event sink read lock poisoned")
            .clone()
    }

    pub fn emit_job_event(&self, payload: JobEventPayload) {
        self.job_event_sink().emit_job_event(payload);
    }
}

fn default_local_embedding_data_dir() -> PathBuf {
    local_embedding_data_dir().unwrap_or_else(|_| PathBuf::from("startools-data"))
}
