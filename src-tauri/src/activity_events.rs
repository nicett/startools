use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

pub const ACTIVITY_EVENT_NAME: &str = "activity:event";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActivityEventKind {
    SyncStars,
    RepositoryAnalysis,
    EmbeddingIndex,
    ModelDownload,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActivityEventStatus {
    Pending,
    Running,
    Waiting,
    Completed,
    Failed,
    Retrying,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActivityEventStage {
    SyncDiscovering,
    SyncFetchingMetadata,
    SyncEnqueueingAnalysis,
    AnalysisFetchingReadme,
    AnalysisRunningLlm,
    AnalysisSavingResult,
    EmbeddingGenerating,
    EmbeddingWritingLancedb,
    EmbeddingIndexReady,
    ModelDownloadStarting,
    ModelDownloadDownloading,
    ModelDownloadFinished,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityEventPayload {
    pub job_id: String,
    pub kind: ActivityEventKind,
    pub status: ActivityEventStatus,
    pub stage: ActivityEventStage,
    pub title: String,
    pub message: String,
    pub current: Option<i64>,
    pub total: Option<i64>,
    pub repository_id: Option<i64>,
    pub repository_full_name: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub error: Option<String>,
    pub updated_at_ts: i64,
}

pub trait ActivityEventSink: Send + Sync {
    fn emit_activity_event(&self, payload: ActivityEventPayload);
}

#[derive(Default)]
pub struct NoopActivityEventSink;

impl ActivityEventSink for NoopActivityEventSink {
    fn emit_activity_event(&self, _payload: ActivityEventPayload) {}
}

#[derive(Clone)]
pub struct TauriActivityEventSink {
    app_handle: AppHandle,
}

impl TauriActivityEventSink {
    pub fn new(app_handle: AppHandle) -> Self {
        Self { app_handle }
    }
}

impl ActivityEventSink for TauriActivityEventSink {
    fn emit_activity_event(&self, payload: ActivityEventPayload) {
        if let Err(error) = self.app_handle.emit(ACTIVITY_EVENT_NAME, payload) {
            eprintln!("emit activity event failed: {error}");
        }
    }
}

pub fn repo_task_job_id(task_id: i64) -> String {
    format!("repo-task:{task_id}")
}

pub fn sync_job_id(sync_run_id: i64) -> String {
    format!("sync:{sync_run_id}")
}

pub fn embedding_index_job_id(provider: &str, model: &str) -> String {
    format!("embedding-index:{provider}:{model}")
}

pub fn model_download_job_id(model_id: &str) -> String {
    format!("model-download:{}", model_id.trim())
}

pub fn now_ts() -> i64 {
    chrono::Utc::now().timestamp()
}
