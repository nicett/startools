use crate::{
    error::AppResult,
    github::{SyncRequestResult, SyncSupervisor},
    storage::SyncTriggerSource,
};

use super::SyncRequestPayload;

fn sync_request_payload_from_result(result: SyncRequestResult) -> SyncRequestPayload {
    SyncRequestPayload {
        accepted: result.accepted,
        current_run_id: result.current_run_id,
        job_id: result
            .current_run_id
            .map(crate::activity_events::sync_job_id),
        message: result.message,
    }
}

pub(super) async fn request_sync_payload(
    supervisor: &SyncSupervisor,
    trigger_source: SyncTriggerSource,
) -> AppResult<SyncRequestPayload> {
    let result = supervisor.request_sync(trigger_source).await?;
    Ok(sync_request_payload_from_result(result))
}
