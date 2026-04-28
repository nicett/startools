# Background Job Events Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a lightweight Tauri activity event layer over existing sync, repository task, embedding index, and model download flows.

**Architecture:** SQLite remains the durable source of truth. A new backend `activity_events` module defines stable event payloads and emits transient `activity:event` messages through an injectable sink. The frontend keeps `get_activity_center` polling as fallback, but subscribes to `activity:event` and refreshes the aggregate activity payload quickly after events.

**Tech Stack:** Rust, Tauri v2, Serde, Tokio, Vitest, React, TypeScript, `@tauri-apps/api/event`.

---

## File Map

- Create `src-tauri/src/activity_events.rs`: event payload types, event constants, event sink trait, noop sink, Tauri sink, job id helpers.
- Modify `src-tauri/src/lib.rs`: register the module and install a Tauri event sink into `AppState`.
- Modify `src-tauri/src/app_state.rs`: store an injectable activity event sink and expose emit helpers.
- Modify `src-tauri/src/tasks/runner.rs`: emit repository analysis and vector index task lifecycle events.
- Modify `src-tauri/src/github/supervisor.rs`: emit sync lifecycle events.
- Modify `src-tauri/src/search/embedding_index_job.rs`: emit aggregate embedding index job start/resume/ready events.
- Modify `src-tauri/src/commands.rs`: emit model download lifecycle events around local model installation.
- Create `src-tauri/tests/activity_events_tests.rs`: event payload serialization and AppState sink tests.
- Modify `src-tauri/tests/task_runner_tests.rs`: repository task event sequence tests.
- Modify `src-tauri/src/github/supervisor.rs`: unit test for sync event emission using the existing `TestServer` fixture.
- Modify `frontend/src/types.ts`: add `ActivityEventPayload` and related string union types.
- Modify `frontend/src/App.tsx`: subscribe to `activity:event`, debounce activity refresh, retain polling fallback.
- Modify `frontend/src/App.test.tsx`: mock Tauri event listener and verify refresh-on-event behavior.
- Create `frontend/src/lib/activityEvents.ts`: small wrapper around `listen` to keep `App.tsx` readable.

---

### Task 1: Backend Event Types And Sink

**Files:**
- Create: `src-tauri/src/activity_events.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/app_state.rs`
- Test: `src-tauri/tests/activity_events_tests.rs`

- [ ] **Step 1: Write failing serialization and sink tests**

Create `src-tauri/tests/activity_events_tests.rs`:

```rust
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
fn activity_event_payload_serializes_stable_snake_case_names() {
    let payload = ActivityEventPayload {
        job_id: "repo-task:42".to_string(),
        kind: ActivityEventKind::RepositoryAnalysis,
        status: ActivityEventStatus::Running,
        stage: ActivityEventStage::AnalysisRunningLlm,
        title: "Repository analysis".to_string(),
        message: "Analyzing tauri-apps/tauri".to_string(),
        current: Some(3),
        total: Some(10),
        repository_id: Some(42),
        repository_full_name: Some("tauri-apps/tauri".to_string()),
        embedding_provider: None,
        embedding_model: None,
        error: None,
        updated_at_ts: 1_777_399_200,
    };

    let json = serde_json::to_value(&payload).unwrap();

    assert_eq!(ACTIVITY_EVENT_NAME, "activity:event");
    assert_eq!(json["kind"], "repository_analysis");
    assert_eq!(json["status"], "running");
    assert_eq!(json["stage"], "analysis_running_llm");
    assert_eq!(json["job_id"], "repo-task:42");
    assert_eq!(json["repository_full_name"], "tauri-apps/tauri");
}

#[derive(Default)]
struct RecordingSink {
    events: Mutex<Vec<ActivityEventPayload>>,
}

impl ActivityEventSink for RecordingSink {
    fn emit_activity_event(&self, payload: ActivityEventPayload) {
        self.events.lock().unwrap().push(payload);
    }
}

#[tokio::test]
async fn app_state_emits_activity_events_through_configured_sink() {
    let db = Db::controller_in_memory().await.unwrap();
    let state = AppState::controller_only(db, "controller.sqlite");
    let sink = Arc::new(RecordingSink::default());
    state.set_activity_event_sink(sink.clone());

    state.emit_activity_event(ActivityEventPayload {
        job_id: "sync:7".to_string(),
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
        updated_at_ts: 1,
    });

    let events = sink.events.lock().unwrap();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].job_id, "sync:7");
}
```

- [ ] **Step 2: Run tests and verify they fail**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test activity_events_tests -- --nocapture
```

Expected: compile fails because `activity_events` and `AppState::set_activity_event_sink` do not exist.

- [ ] **Step 3: Create the event module**

Create `src-tauri/src/activity_events.rs`:

```rust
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
```

- [ ] **Step 4: Register module and add sink storage to AppState**

Modify `src-tauri/src/lib.rs` near existing modules:

```rust
pub mod activity_events;
```

Modify `src-tauri/src/app_state.rs` imports:

```rust
use crate::{
    activity_events::{
        ActivityEventPayload, ActivityEventSink, NoopActivityEventSink,
    },
    github::SyncSupervisor,
    search::local_embedding_runtime::local_embedding_data_dir,
    storage::Db,
};
```

Add field to `AppState`:

```rust
activity_event_sink: Arc<RwLock<Arc<dyn ActivityEventSink>>>,
```

Initialize this field in both constructors:

```rust
activity_event_sink: Arc::new(RwLock::new(Arc::new(NoopActivityEventSink))),
```

Add methods:

```rust
pub fn set_activity_event_sink(&self, sink: Arc<dyn ActivityEventSink>) {
    *self
        .activity_event_sink
        .write()
        .expect("activity event sink write lock poisoned") = sink;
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
```

- [ ] **Step 5: Install Tauri event sink during setup**

Modify `src-tauri/src/lib.rs` imports:

```rust
use std::{fs, sync::Arc};

use activity_events::TauriActivityEventSink;
```

After `state` is constructed and before `let startup_state = state.clone();`, add:

```rust
state.set_activity_event_sink(Arc::new(TauriActivityEventSink::new(app.handle().clone())));
```

- [ ] **Step 6: Verify tests pass**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test activity_events_tests -- --nocapture
```

Expected: 2 tests pass.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/activity_events.rs src-tauri/src/app_state.rs src-tauri/src/lib.rs src-tauri/tests/activity_events_tests.rs
git commit -m "feat: add activity event payloads"
```

---

### Task 2: Repository Task Runner Events

**Files:**
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing task runner event test**

Add a recording sink helper to `src-tauri/tests/task_runner_tests.rs`:

```rust
use std::sync::{Arc, Mutex};
use startools_lib::activity_events::{
    ActivityEventPayload, ActivityEventSink, ActivityEventStage, ActivityEventStatus,
};

#[derive(Default)]
struct RecordingActivitySink {
    events: Mutex<Vec<ActivityEventPayload>>,
}

impl ActivityEventSink for RecordingActivitySink {
    fn emit_activity_event(&self, payload: ActivityEventPayload) {
        self.events.lock().unwrap().push(payload);
    }
}
```

Add a test near existing successful analysis task tests:

```rust
#[tokio::test]
async fn analysis_task_emits_activity_stage_events() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 777).await;
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: serde_json::json!({
            "repository_id": repository_id,
            "repository_full_name": "owner/repo-777",
            "force_vector_reindex": false
        }),
    })
    .await
    .unwrap();
    let sink = Arc::new(RecordingActivitySink::default());

    let outcome = run_next_repository_task_with_events(
        &db,
        Some(&MockAnalyzer),
        None,
        None,
        sink.clone(),
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let events = sink.events.lock().unwrap();
    assert!(events.iter().any(|event| {
        event.status == ActivityEventStatus::Running
            && event.stage == ActivityEventStage::AnalysisRunningLlm
    }));
    assert!(events.iter().any(|event| {
        event.status == ActivityEventStatus::Completed
            && event.message.contains("Repository analysis completed")
    }));
}
```

Use the existing `seed_repo(&db, 777).await` helper in `src-tauri/tests/task_runner_tests.rs`.

- [ ] **Step 2: Run test and verify it fails**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 analysis_task_emits_activity_stage_events -- --nocapture
```

Expected: compile fails because `run_next_repository_task_with_events` does not exist.

- [ ] **Step 3: Add event-enabled runner entry points**

Modify `src-tauri/src/tasks/runner.rs` imports:

```rust
use std::{sync::Arc, time::Duration};

use crate::activity_events::{
    repo_task_job_id, ActivityEventKind, ActivityEventPayload, ActivityEventSink,
    ActivityEventStage, ActivityEventStatus,
};
```

Add helper:

```rust
fn emit_repository_task_event(
    sink: &dyn ActivityEventSink,
    task: &StoredTask,
    status: ActivityEventStatus,
    stage: ActivityEventStage,
    message: impl Into<String>,
    error: Option<String>,
) {
    let repository_id = repository_id_from_task(task).ok();
    let repository_full_name = optional_string_from_task(task, "repository_full_name");
    let kind = match task.kind {
        TaskKind::AnalyzeRepo => ActivityEventKind::RepositoryAnalysis,
        TaskKind::BuildRepoVectorIndex => ActivityEventKind::EmbeddingIndex,
        _ => ActivityEventKind::RepositoryAnalysis,
    };
    sink.emit_activity_event(ActivityEventPayload {
        job_id: repo_task_job_id(task.id),
        kind,
        status,
        stage,
        title: match task.kind {
            TaskKind::AnalyzeRepo => "Repository analysis".to_string(),
            TaskKind::BuildRepoVectorIndex => "Vector index".to_string(),
            _ => "Repository task".to_string(),
        },
        message: message.into(),
        current: None,
        total: None,
        repository_id,
        repository_full_name,
        embedding_provider: optional_string_from_task(task, "embedding_provider"),
        embedding_model: optional_string_from_task(task, "embedding_model"),
        error,
        updated_at_ts: crate::activity_events::now_ts(),
    });
}
```

Add public event-enabled helper while preserving existing API:

```rust
pub async fn run_next_repository_task_with_events(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    refresher: Option<&dyn RepositoryMetadataRefresher>,
    event_sink: Arc<dyn ActivityEventSink>,
) -> AppResult<Option<TaskRunOutcome>> {
    let supported_kinds =
        supported_repository_task_kinds(analyzer.is_some(), vector_store.is_some());
    if supported_kinds.is_empty() {
        return Ok(None);
    }

    let claim_batch = claim_repository_tasks_up_to_limit(db, &supported_kinds, 1).await?;
    let Some(task) = claim_batch.tasks.into_iter().next() else {
        return Ok(None);
    };

    run_claimed_repository_task_with_settings_db(
        db,
        db,
        analyzer,
        vector_store,
        refresher,
        task,
        event_sink,
    )
    .await
    .map(Some)
}
```

Update existing `run_claimed_repository_task_with_settings_db` signature to accept `event_sink: Arc<dyn ActivityEventSink>`. Existing callers should pass `Arc::new(crate::activity_events::NoopActivityEventSink)`, except the spawned worker should pass `state.activity_event_sink()`.

- [ ] **Step 4: Emit analysis and vector index lifecycle events**

Inside `AnalyzeRepo` branch, emit before major stages:

```rust
emit_repository_task_event(
    event_sink.as_ref(),
    &task,
    ActivityEventStatus::Running,
    ActivityEventStage::AnalysisFetchingReadme,
    "Preparing repository context",
    None,
);
```

Emit before calling `analyze_repository_with_embedding_index_options`:

```rust
emit_repository_task_event(
    event_sink.as_ref(),
    &task,
    ActivityEventStatus::Running,
    ActivityEventStage::AnalysisRunningLlm,
    "Running repository analysis",
    None,
);
```

Inside `BuildRepoVectorIndex` branch, emit:

```rust
emit_repository_task_event(
    event_sink.as_ref(),
    &task,
    ActivityEventStatus::Running,
    ActivityEventStage::EmbeddingGenerating,
    "Generating repository embedding",
    None,
);
```

After successful result and before returning outcome, emit completed:

```rust
emit_repository_task_event(
    event_sink.as_ref(),
    &task,
    ActivityEventStatus::Completed,
    if vector_index_key.is_some() {
        ActivityEventStage::EmbeddingIndexReady
    } else {
        ActivityEventStage::AnalysisSavingResult
    },
    if vector_index_key.is_some() {
        "Repository vector index updated"
    } else {
        "Repository analysis completed"
    },
    None,
);
```

In error branch, emit failed:

```rust
emit_repository_task_event(
    event_sink.as_ref(),
    &task,
    ActivityEventStatus::Failed,
    if vector_index_key.is_some() {
        ActivityEventStage::EmbeddingWritingLancedb
    } else {
        ActivityEventStage::AnalysisRunningLlm
    },
    "Repository task failed",
    Some(message.clone()),
);
```

- [ ] **Step 5: Wire worker to real sink**

In `run_repository_task_worker`, pass `state.activity_event_sink()` to `run_claimed_repository_task_with_settings_db`.

Existing non-worker helpers pass noop:

```rust
Arc::new(crate::activity_events::NoopActivityEventSink)
```

- [ ] **Step 6: Verify repository task event tests pass**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 analysis_task_emits_activity_stage_events -- --nocapture
```

Expected: test passes.

- [ ] **Step 7: Run task runner regression tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test task_runner_tests -- --nocapture
```

Expected: existing task runner tests pass.

- [ ] **Step 8: Commit**

```powershell
git add src-tauri/src/tasks/runner.rs src-tauri/tests/task_runner_tests.rs
git commit -m "feat: emit repository task activity events"
```

---

### Task 3: Sync And Embedding Index Aggregate Events

**Files:**
- Modify: `src-tauri/src/github/supervisor.rs`
- Modify: `src-tauri/src/app_state.rs`
- Modify: `src-tauri/src/search/embedding_index_job.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/sync_runs_tests.rs`
- Test: `src-tauri/tests/search_mapping_tests.rs`

- [ ] **Step 1: Add event sink to SyncSupervisor**

Modify `SyncSupervisor` so it stores `Arc<dyn ActivityEventSink>` with noop default.

Add constructor:

```rust
pub fn with_controller_and_events(
    controller_db: Db,
    account_db: Db,
    event_sink: Arc<dyn ActivityEventSink>,
) -> Self {
    Self {
        controller_db,
        account_db,
        state: Arc::new(Mutex::new(SyncSupervisorState::default())),
        event_sink,
        #[cfg(test)]
        user_api_base_override: None,
    }
}
```

Keep existing `with_controller` by delegating to noop:

```rust
pub fn with_controller(controller_db: Db, account_db: Db) -> Self {
    Self::with_controller_and_events(
        controller_db,
        account_db,
        Arc::new(crate::activity_events::NoopActivityEventSink),
    )
}
```

- [ ] **Step 2: Update MountedAccountState to refresh supervisor sink**

Add a method on `SyncSupervisor`:

```rust
pub fn with_event_sink(&self, event_sink: Arc<dyn ActivityEventSink>) -> Self {
    Self {
        controller_db: self.controller_db.clone(),
        account_db: self.account_db.clone(),
        state: self.state.clone(),
        event_sink,
        #[cfg(test)]
        user_api_base_override: self.user_api_base_override.clone(),
    }
}
```

Add method in `MountedAccountState`:

```rust
pub fn with_activity_event_sink(mut self, sink: Arc<dyn ActivityEventSink>) -> Self {
    self.sync_supervisor = self.sync_supervisor.with_event_sink(sink);
    self
}
```

Update `AppState::set_activity_event_sink` to also rebuild the mounted account's `sync_supervisor` with the new sink:

```rust
let mut mounted_account = self
    .mounted_account
    .write()
    .expect("mounted account lock poisoned");
if let Some(account) = mounted_account.take() {
    *mounted_account = Some(account.with_activity_event_sink(self.activity_event_sink()));
}
```

- [ ] **Step 3: Emit sync events**

In `SyncSupervisor::request_sync`, after `run_id` is created, emit:

```rust
self.event_sink.emit_activity_event(ActivityEventPayload {
    job_id: sync_job_id(run_id),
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
```

Clone `event_sink` into spawned task. On success emit completed with progress:

```rust
event_sink.emit_activity_event(ActivityEventPayload {
    job_id: sync_job_id(run_id),
    kind: ActivityEventKind::SyncStars,
    status: ActivityEventStatus::Completed,
    stage: ActivityEventStage::SyncEnqueueingAnalysis,
    title: "Star sync".to_string(),
    message: "GitHub star sync completed".to_string(),
    current: Some(result.repositories_upserted as i64 + result.repositories_metadata_updated as i64),
    total: Some(result.starred_seen as i64),
    repository_id: None,
    repository_full_name: None,
    embedding_provider: None,
    embedding_model: None,
    error: None,
    updated_at_ts: now_ts(),
});
```

On failure emit failed with `error: Some(error.to_string())`.

- [ ] **Step 4: Add embedding index job event sink parameter**

Change `start_or_resume_embedding_index_job` signature:

```rust
pub async fn start_or_resume_embedding_index_job(
    db: &Db,
    provider: &str,
    model: &str,
    embedding_dim: Option<i64>,
    event_sink: Option<Arc<dyn ActivityEventSink>>,
) -> AppResult<bool>
```

At function start:

```rust
let event_sink = event_sink.unwrap_or_else(|| Arc::new(NoopActivityEventSink));
```

Emit running after job upsert:

```rust
event_sink.emit_activity_event(ActivityEventPayload {
    job_id: crate::activity_events::embedding_index_job_id(provider, model),
    kind: ActivityEventKind::EmbeddingIndex,
    status: if status == EmbeddingIndexJobStatus::Completed {
        ActivityEventStatus::Completed
    } else {
        ActivityEventStatus::Running
    },
    stage: ActivityEventStage::EmbeddingGenerating,
    title: "Vector index".to_string(),
    message: format!("Preparing vector index for {model}"),
    current: Some(completed_count),
    total: Some(total_count),
    repository_id: None,
    repository_full_name: None,
    embedding_provider: Some(provider.to_string()),
    embedding_model: Some(model.to_string()),
    error: None,
    updated_at_ts: now_ts(),
});
```

Update callers:

- Commands and startup recovery pass `Some(state.activity_event_sink())`.
- Tests can pass `None`.

- [ ] **Step 5: Write sync and embedding index tests**

Add this sync test to `src-tauri/src/github/supervisor.rs` inside the existing `#[cfg(test)] mod tests` block. Reuse the existing `TestServer` fixture and add the `RecordingSink` helper from Task 1.

```rust
#[tokio::test]
async fn request_sync_emits_activity_event_when_run_is_accepted() {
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
    let sink = Arc::new(RecordingSink::default());
    let supervisor = SyncSupervisor::with_controller_and_events(db.clone(), db.clone(), sink.clone());
    supervisor
        .set_user_api_base_override_for_test(Some(server.url()))
        .await;

    let result = supervisor
        .request_sync(SyncTriggerSource::Manual)
        .await
        .unwrap();

    assert!(result.accepted);
    let events = sink.events.lock().unwrap();
    assert!(events.iter().any(|event| {
        event.kind == ActivityEventKind::SyncStars
            && event.status == ActivityEventStatus::Running
            && event.stage == ActivityEventStage::SyncDiscovering
    }));
}
```

Add this embedding job test in `src-tauri/tests/search_mapping_tests.rs`:

```rust
#[tokio::test]
async fn start_or_resume_embedding_index_job_emits_activity_event() {
    let db = Db::in_memory().await.unwrap();
    seed_analyzed_repository(&db, 991, true).await;
    let sink = Arc::new(RecordingSink::default());

    start_or_resume_embedding_index_job(
        &db,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        Some(768),
        Some(sink.clone()),
    )
    .await
    .unwrap();

    let events = sink.events.lock().unwrap();
    assert!(events.iter().any(|event| {
        event.kind == ActivityEventKind::EmbeddingIndex
            && event.stage == ActivityEventStage::EmbeddingGenerating
            && event.total == Some(1)
    }));
}
```

- [ ] **Step 6: Verify tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 sync embedding_index_job -- --nocapture
```

Expected: `request_sync_emits_activity_event_when_run_is_accepted` and `start_or_resume_embedding_index_job_emits_activity_event` pass.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/github/supervisor.rs src-tauri/src/app_state.rs src-tauri/src/search/embedding_index_job.rs src-tauri/src/lib.rs src-tauri/tests/search_mapping_tests.rs src-tauri/tests/task_runner_tests.rs
git commit -m "feat: emit sync and embedding job activity events"
```

---

### Task 4: Model Download Events

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/local_embedding_commands_tests.rs`

- [ ] **Step 1: Add command-layer test helper for deterministic installs**

In `src-tauri/src/commands.rs`, extract the body of `install_local_embedding_model_payload_for_state` into a helper that accepts an installer future. The public command still uses `install_local_model`; tests use a no-op installer.

```rust
async fn install_local_embedding_model_payload_with_installer<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<LocalEmbeddingModelsPayload>
where
    F: FnOnce(String, std::path::PathBuf, std::path::PathBuf) -> Fut,
    Fut: std::future::Future<Output = AppResult<()>>,
{
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_model_cache_dir(&local_embedding_data_dir);
    let model_id = model_id.trim().to_string();

    installer(model_id.clone(), local_embedding_data_dir, cache_dir).await?;

    local_embedding_models_payload_for_state(state).await
}
```

Update the existing public function to call the helper:

```rust
pub async fn install_local_embedding_model_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<LocalEmbeddingModelsPayload> {
    install_local_embedding_model_payload_with_installer(
        state,
        model_id,
        |model_id, local_embedding_data_dir, cache_dir| async move {
            install_local_model(&model_id, &local_embedding_data_dir, &cache_dir).await
        },
    )
    .await
}
```

- [ ] **Step 2: Write failing model install event test**

In `src-tauri/tests/local_embedding_commands_tests.rs`, add a test that uses an `AppState` with a recording event sink, calls `install_local_embedding_model_payload_for_state`, and asserts:

- a `ModelDownloadStarting` event,
- a `ModelDownloadFinished` event,
- both use `job_id = "model-download:intfloat/multilingual-e5-small"` for that model.

Import the deterministic installer helper from `commands.rs`:

```rust
use startools_lib::commands::install_local_embedding_model_payload_with_installer_for_test;
```

The helper is added in Step 4 as a `#[doc(hidden)] pub` function so integration tests can call it without enabling a Cargo feature. The test should use a deterministic installer closure that creates the same cache files the progress command already expects:

```rust
async fn fake_successful_install(
    model_id: String,
    _local_embedding_data_dir: PathBuf,
    cache_dir: PathBuf,
) -> AppResult<()> {
    let model_dir = cache_dir.join("models--intfloat--multilingual-e5-small");
    std::fs::create_dir_all(model_dir.join("snapshots/test")).unwrap();
    std::fs::write(model_dir.join("snapshots/test/model.safetensors"), b"model").unwrap();
    assert_eq!(model_id, "intfloat/multilingual-e5-small");
    Ok(())
}
```

- [ ] **Step 3: Run test and verify it fails**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 model_install_emits_activity_events -- --nocapture
```

Expected: test fails because model install does not emit activity events.

- [ ] **Step 4: Emit model download events in command layer**

Make the helper visible to integration tests in `src-tauri/src/commands.rs`:

```rust
#[doc(hidden)]
pub async fn install_local_embedding_model_payload_with_installer_for_test<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<LocalEmbeddingModelsPayload>
where
    F: FnOnce(String, std::path::PathBuf, std::path::PathBuf) -> Fut,
    Fut: std::future::Future<Output = AppResult<()>>,
{
    install_local_embedding_model_payload_with_installer(state, model_id, installer).await
}
```

In `install_local_embedding_model_payload_with_installer`, before `installer(...)`, emit:

```rust
state.emit_activity_event(ActivityEventPayload {
    job_id: model_download_job_id(model_id),
    kind: ActivityEventKind::ModelDownload,
    status: ActivityEventStatus::Running,
    stage: ActivityEventStage::ModelDownloadStarting,
    title: "Model download".to_string(),
    message: format!("Installing local embedding model {model_id}"),
    current: None,
    total: None,
    repository_id: None,
    repository_full_name: None,
    embedding_provider: Some("local-fastembed".to_string()),
    embedding_model: Some(model_id.trim().to_string()),
    error: None,
    updated_at_ts: now_ts(),
});
```

After success, emit `Completed` and `ModelDownloadFinished`.

If `installer(...)` returns an error, emit `Failed` before returning the error:

```rust
let result = installer(model_id.clone(), local_embedding_data_dir, cache_dir).await;
if let Err(error) = result {
    state.emit_activity_event(ActivityEventPayload {
        job_id: model_download_job_id(&model_id),
        kind: ActivityEventKind::ModelDownload,
        status: ActivityEventStatus::Failed,
        stage: ActivityEventStage::ModelDownloadDownloading,
        title: "Model download".to_string(),
        message: format!("Failed to install local embedding model {model_id}"),
        current: None,
        total: None,
        repository_id: None,
        repository_full_name: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some(model_id.trim().to_string()),
        error: Some(error.to_string()),
        updated_at_ts: now_ts(),
    });
    return Err(error);
}
```

Keep existing byte progress polling through `get_local_embedding_model_install_progress`.

- [ ] **Step 5: Verify model install event test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 model_install_emits_activity_events -- --nocapture
```

Expected: test passes.

- [ ] **Step 6: Commit**

```powershell
git add src-tauri/src/commands.rs src-tauri/tests/local_embedding_commands_tests.rs
git commit -m "feat: emit model install activity events"
```

---

### Task 5: Frontend Activity Event Subscription

**Files:**
- Create: `frontend/src/lib/activityEvents.ts`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Add frontend event types**

Modify `frontend/src/types.ts`:

```ts
export type ActivityEventKind =
  | "sync_stars"
  | "repository_analysis"
  | "embedding_index"
  | "model_download";

export type ActivityEventStatus =
  | "pending"
  | "running"
  | "waiting"
  | "completed"
  | "failed"
  | "retrying";

export type ActivityEventStage =
  | "sync_discovering"
  | "sync_fetching_metadata"
  | "sync_enqueueing_analysis"
  | "analysis_fetching_readme"
  | "analysis_running_llm"
  | "analysis_saving_result"
  | "embedding_generating"
  | "embedding_writing_lancedb"
  | "embedding_index_ready"
  | "model_download_starting"
  | "model_download_downloading"
  | "model_download_finished";

export interface ActivityEventPayload {
  job_id: string;
  kind: ActivityEventKind;
  status: ActivityEventStatus;
  stage: ActivityEventStage;
  title: string;
  message: string;
  current: number | null;
  total: number | null;
  repository_id: number | null;
  repository_full_name: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  error: string | null;
  updated_at_ts: number;
}
```

- [ ] **Step 2: Create activity event wrapper**

Create `frontend/src/lib/activityEvents.ts`:

```ts
import { listen } from "@tauri-apps/api/event";

import type { ActivityEventPayload } from "../types";

export const ACTIVITY_EVENT_NAME = "activity:event";

export function listenToActivityEvents(
  onEvent: (payload: ActivityEventPayload) => void,
): Promise<() => void> {
  return listen<ActivityEventPayload>(ACTIVITY_EVENT_NAME, (event) => {
    onEvent(event.payload);
  });
}
```

- [ ] **Step 3: Write failing App subscription test**

In `frontend/src/App.test.tsx`, add a hoisted event mock:

```ts
const eventMocks = vi.hoisted(() => ({
  listenToActivityEvents: vi.fn(),
}));

vi.mock("./lib/activityEvents", () => eventMocks);
```

In `beforeEach`, set default behavior:

```ts
eventMocks.listenToActivityEvents.mockResolvedValue(vi.fn());
```

Add test:

```tsx
it("refreshes activity center when an activity event arrives", async () => {
  let eventHandler: ((payload: ActivityEventPayload) => void) | null = null;
  eventMocks.listenToActivityEvents.mockImplementation(async (handler) => {
    eventHandler = handler;
    return vi.fn();
  });
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue(demoSettings);
  apiMocks.getDashboard.mockResolvedValue(emptyDashboard);
  apiMocks.getActivityCenter
    .mockResolvedValueOnce(emptyActivityCenterPayload)
    .mockResolvedValueOnce({
      ...emptyActivityCenterPayload,
      summary: {
        ...emptyActivityCenterPayload.summary,
        active_count: 1,
        primary_label: "Vector index",
      },
    });

  render(<App />);

  await waitFor(() => expect(eventMocks.listenToActivityEvents).toHaveBeenCalled());
  eventHandler?.({
    job_id: "repo-task:7",
    kind: "embedding_index",
    status: "running",
    stage: "embedding_generating",
    title: "Vector index",
    message: "Generating repository embedding",
    current: null,
    total: null,
    repository_id: 7,
    repository_full_name: "owner/repo",
    embedding_provider: "local-fastembed",
    embedding_model: "intfloat/multilingual-e5-base",
    error: null,
    updated_at_ts: 1_777_399_200,
  });

  await waitFor(() => expect(apiMocks.getActivityCenter).toHaveBeenCalledTimes(2));
});
```

- [ ] **Step 4: Run test and verify it fails**

Run:

```powershell
npm --prefix frontend run test -- App
```

Expected: test fails because `App` does not subscribe to activity events.

- [ ] **Step 5: Implement debounced event refresh in App**

Import wrapper:

```ts
import { listenToActivityEvents } from "./lib/activityEvents";
```

Add effect after `refreshActivityCenter`:

```tsx
useEffect(() => {
  if (!tauriRuntime) {
    return;
  }

  let cancelled = false;
  let unlisten: (() => void) | null = null;
  let refreshTimer: number | null = null;

  function scheduleRefresh() {
    if (refreshTimer !== null) {
      window.clearTimeout(refreshTimer);
    }
    refreshTimer = window.setTimeout(() => {
      void refreshActivityCenter();
    }, 150);
  }

  void listenToActivityEvents(() => {
    if (!cancelled) {
      scheduleRefresh();
    }
  })
    .then((cleanup) => {
      if (cancelled) {
        cleanup();
        return;
      }
      unlisten = cleanup;
    })
    .catch(() => {
      // Polling remains the fallback when event subscription is unavailable.
    });

  return () => {
    cancelled = true;
    if (refreshTimer !== null) {
      window.clearTimeout(refreshTimer);
    }
    unlisten?.();
  };
}, [refreshActivityCenter, tauriRuntime]);
```

Keep existing polling effect unchanged in this task.

- [ ] **Step 6: Verify frontend tests**

Run:

```powershell
npm --prefix frontend run test -- App activity-indicator activity-drawer task-center-page
```

Expected: matching frontend tests pass.

- [ ] **Step 7: Commit**

```powershell
git add frontend/src/types.ts frontend/src/lib/activityEvents.ts frontend/src/App.tsx frontend/src/App.test.tsx
git commit -m "feat: refresh activity center from backend events"
```

---

### Task 6: Final Verification And Event Coverage Audit

**Files:**
- Modify only if verification exposes a concrete bug.

- [ ] **Step 1: Run backend event-focused tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 activity_event activity_center task_runner -- --nocapture
```

Expected: event, activity center, and task runner related tests pass.

- [ ] **Step 2: Run frontend focused tests**

Run:

```powershell
npm --prefix frontend run test -- App activity-indicator activity-drawer task-center-page
```

Expected: matching frontend tests pass.

- [ ] **Step 3: Run frontend build**

Run:

```powershell
npm --prefix frontend run build
```

Expected: TypeScript build and Vite build pass.

- [ ] **Step 4: Run full Rust tests if time allows**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml -j 1
```

Expected: full Rust test suite passes. If this exceeds local time limits, record the timeout and keep the focused test evidence.

- [ ] **Step 5: Audit event coverage**

Check these code points have event emission:

```powershell
rg -n "emit_activity_event|ActivityEventStage" src-tauri/src
```

Expected output includes:

- `src-tauri/src/github/supervisor.rs`
- `src-tauri/src/tasks/runner.rs`
- `src-tauri/src/search/embedding_index_job.rs`
- `src-tauri/src/commands.rs`

- [ ] **Step 6: Commit final verification fixes if any**

If Step 1 through Step 5 required code changes:

```powershell
git add <changed-files>
git commit -m "fix: complete activity event coverage"
```

If no code changes were required, do not create an empty commit.

---

## Self-Review

- Spec coverage: This plan covers backend event payloads, Tauri event emission, sync events, repository task events, embedding index events, model download events, frontend event subscription, polling fallback, and failure-state compatibility.
- Placeholder scan: No deferred task markers are present. Every task has exact files, code shape, commands, and expected outcomes.
- Type consistency: The plan consistently uses `ActivityEventPayload`, `ActivityEventKind`, `ActivityEventStatus`, `ActivityEventStage`, `ActivityEventSink`, and event channel `activity:event`.
