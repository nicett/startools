use std::sync::{Arc, Mutex};

use startools_lib::{
    activity_events::{
        ActivityEventKind, ActivityEventPayload, ActivityEventSink, ActivityEventStage,
        ActivityEventStatus, ACTIVITY_EVENT_NAME,
    },
    app_state::AppState,
    storage::Db,
};

#[test]
fn activity_event_types_serialize_with_stable_snake_case_values() {
    assert_eq!(ACTIVITY_EVENT_NAME, "activity:event");
    assert_eq!(
        serde_json::to_value(ActivityEventKind::RepositoryAnalysis).unwrap(),
        "repository_analysis"
    );
    assert_eq!(
        serde_json::to_value(ActivityEventStatus::Running).unwrap(),
        "running"
    );
    assert_eq!(
        serde_json::to_value(ActivityEventStage::AnalysisRunningLlm).unwrap(),
        "analysis_running_llm"
    );
}

#[derive(Default)]
struct RecordingActivityEventSink {
    payloads: Mutex<Vec<ActivityEventPayload>>,
}

impl RecordingActivityEventSink {
    fn payloads(&self) -> Vec<ActivityEventPayload> {
        self.payloads
            .lock()
            .expect("activity event payload lock poisoned")
            .clone()
    }
}

impl ActivityEventSink for RecordingActivityEventSink {
    fn emit_activity_event(&self, payload: ActivityEventPayload) {
        self.payloads
            .lock()
            .expect("activity event payload lock poisoned")
            .push(payload);
    }
}

#[tokio::test]
async fn app_state_emits_activity_events_through_injected_sink() {
    let state = AppState::controller_only(
        Db::controller_in_memory().await.unwrap(),
        "controller.sqlite",
    );
    let sink = Arc::new(RecordingActivityEventSink::default());

    state.set_activity_event_sink(sink.clone());
    state.emit_activity_event(ActivityEventPayload {
        job_id: "repo-task:42".to_string(),
        kind: ActivityEventKind::RepositoryAnalysis,
        status: ActivityEventStatus::Running,
        stage: ActivityEventStage::AnalysisRunningLlm,
        title: "Analyzing tauri-apps/tauri".to_string(),
        message: "Running LLM analysis".to_string(),
        current: Some(1),
        total: Some(3),
        repository_id: Some(123),
        repository_full_name: Some("tauri-apps/tauri".to_string()),
        embedding_provider: None,
        embedding_model: None,
        error: None,
        updated_at_ts: 1_777_444_800,
    });

    let payloads = sink.payloads();
    assert_eq!(payloads.len(), 1);
    assert_eq!(payloads[0].job_id, "repo-task:42");
    assert_eq!(payloads[0].kind, ActivityEventKind::RepositoryAnalysis);
    assert_eq!(payloads[0].status, ActivityEventStatus::Running);
    assert_eq!(payloads[0].stage, ActivityEventStage::AnalysisRunningLlm);
}
