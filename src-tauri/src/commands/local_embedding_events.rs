use crate::{
    activity_events::now_ts,
    job_events::JobEventPayload,
    storage::{JobKind, JobStage, JobStatus},
};

pub(super) fn model_download_unified_job_id(model_id: &str) -> String {
    format!(
        "model-download:{}",
        model_id.trim().replace(['/', '\\'], "__")
    )
}

pub(super) fn model_download_lock_key(model_id: &str) -> String {
    format!(
        "model_download:{}",
        model_id.trim().replace(['/', '\\'], "__")
    )
}

pub(super) struct ModelDownloadJobEventInput<'a> {
    pub(super) job_id: &'a str,
    pub(super) model_id: &'a str,
    pub(super) status: JobStatus,
    pub(super) stage: JobStage,
    pub(super) message: String,
    pub(super) current: Option<i64>,
    pub(super) total: Option<i64>,
    pub(super) failed: Option<i64>,
    pub(super) error: Option<String>,
}

pub(super) fn model_download_job_event_payload(
    input: ModelDownloadJobEventInput<'_>,
) -> JobEventPayload {
    let model_id = input.model_id.to_string();
    JobEventPayload {
        job_id: input.job_id.to_string(),
        item_id: None,
        kind: JobKind::ModelDownload.as_str().to_string(),
        status: input.status.as_str().to_string(),
        stage: input.stage.as_str().to_string(),
        title: "Model download".to_string(),
        message: input.message,
        current: input.current,
        total: input.total,
        failed: input.failed,
        target_type: Some("local_embedding_model".to_string()),
        target_id: Some(model_id.clone()),
        target_label: Some(model_id.clone()),
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some(model_id),
        error: input.error,
        updated_at_ts: now_ts(),
    }
}
