use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

pub const JOB_EVENT_NAME: &str = "job:event";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct JobEventPayload {
    pub job_id: String,
    pub item_id: Option<String>,
    pub kind: String,
    pub status: String,
    pub stage: String,
    pub title: String,
    pub message: String,
    pub current: Option<i64>,
    pub total: Option<i64>,
    pub failed: Option<i64>,
    pub target_type: Option<String>,
    pub target_id: Option<String>,
    pub target_label: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub error: Option<String>,
    pub updated_at_ts: i64,
}

pub trait JobEventSink: Send + Sync {
    fn emit_job_event(&self, payload: JobEventPayload);
}

#[derive(Default)]
pub struct NoopJobEventSink;

impl JobEventSink for NoopJobEventSink {
    fn emit_job_event(&self, _payload: JobEventPayload) {}
}

#[derive(Clone)]
pub struct TauriJobEventSink {
    app_handle: AppHandle,
}

impl TauriJobEventSink {
    pub fn new(app_handle: AppHandle) -> Self {
        Self { app_handle }
    }
}

impl JobEventSink for TauriJobEventSink {
    fn emit_job_event(&self, payload: JobEventPayload) {
        if let Err(error) = self.app_handle.emit(JOB_EVENT_NAME, payload) {
            eprintln!("emit job event failed: {error}");
        }
    }
}
