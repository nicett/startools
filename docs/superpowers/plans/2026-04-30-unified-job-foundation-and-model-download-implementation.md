# Unified Job Foundation and Model Download Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add the durable unified Job foundation and migrate local embedding model download to start as a background job instead of blocking the Tauri command.

**Architecture:** Introduce `jobs`, `job_items`, `job_locks`, and `job_events` tables plus a focused `storage::jobs` module. Add a `job_events` backend event channel while keeping `activity:event` compatibility. Add a new model-download job command path and keep old model status polling during the transition.

**Tech Stack:** Rust, Tauri commands/events, sqlx SQLite, Tokio background tasks, React, TypeScript, Vitest.

---

## File Structure

- Create `src-tauri/src/storage/jobs.rs`: typed job storage API and serializers.
- Modify `src-tauri/src/storage/migrations.rs`: create job tables and indexes.
- Modify `src-tauri/src/storage/mod.rs`: export `jobs` module and job types.
- Create `src-tauri/src/job_events.rs`: `job:event` payload, sink trait, Tauri sink, compatibility helpers.
- Modify `src-tauri/src/lib.rs`: register job event sink in `AppState`, expose new commands.
- Modify `src-tauri/src/app_state.rs`: store and expose a `JobEventSink`, preserving existing `ActivityEventSink`.
- Modify `src-tauri/src/commands.rs`: add Job Center payloads, `get_job_center`, `start_model_download`, and background model download execution.
- Modify `frontend/src/types.ts`: add Job Center and Job Event payload types.
- Create `frontend/src/lib/jobEvents.ts`: subscribe to `job:event`.
- Modify `frontend/src/lib/api.ts`: add `getJobCenter` and `startModelDownload`.
- Modify `frontend/src/App.tsx`: subscribe to `job:event`, refresh Job Center/Activity state, and switch local model install button to start model download.
- Modify `frontend/src/components/SettingsPage.tsx`: consume model download job status where available.
- Test files:
  - `src-tauri/tests/job_storage_tests.rs`
  - `src-tauri/tests/command_contract_tests.rs`
  - `frontend/src/__tests__/settings-page.test.tsx`
  - `frontend/src/App.test.tsx`

## Task 1: Add Durable Job Tables

**Files:**
- Modify: `src-tauri/src/storage/migrations.rs`
- Create: `src-tauri/tests/job_storage_tests.rs`

- [ ] **Step 1: Write the failing migration test**

Add this test file:

```rust
use startools::storage::Db;

#[tokio::test]
async fn migrations_create_unified_job_tables() {
    let db = Db::in_memory().await.unwrap();

    for table_name in ["jobs", "job_items", "job_locks", "job_events"] {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
        )
        .bind(table_name)
        .fetch_one(db.pool())
        .await
        .unwrap();
        assert_eq!(count, 1, "{table_name} table should exist");
    }
}
```

- [ ] **Step 2: Run the failing test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests migrations_create_unified_job_tables
```

Expected: fails because `jobs`, `job_items`, `job_locks`, and `job_events` do not exist.

- [ ] **Step 3: Add the job table migrations**

Add these statements to the existing `statements` array in `src-tauri/src/storage/migrations.rs` after `tasks` creation or near other process-state tables:

```rust
r#"CREATE TABLE IF NOT EXISTS jobs (
    id TEXT PRIMARY KEY,
    account_id INTEGER,
    kind TEXT NOT NULL CHECK (kind IN (
        'sync_stars',
        'model_download',
        'repository_analysis',
        'embedding_index',
        'maintenance'
    )),
    status TEXT NOT NULL CHECK (status IN (
        'pending',
        'running',
        'waiting',
        'succeeded',
        'failed',
        'cancelled'
    )),
    stage TEXT NOT NULL,
    title TEXT NOT NULL,
    message TEXT,
    current_count INTEGER NOT NULL DEFAULT 0,
    total_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    payload_json TEXT NOT NULL DEFAULT '{}',
    result_json TEXT,
    error_message TEXT,
    created_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    started_at_ts INTEGER,
    finished_at_ts INTEGER
)"#,
r#"CREATE TABLE IF NOT EXISTS job_items (
    id TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    account_id INTEGER,
    kind TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    target_label TEXT,
    status TEXT NOT NULL CHECK (status IN (
        'pending',
        'running',
        'waiting',
        'succeeded',
        'failed',
        'cancelled'
    )),
    stage TEXT NOT NULL,
    payload_json TEXT NOT NULL DEFAULT '{}',
    result_json TEXT,
    error_message TEXT,
    created_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    updated_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    started_at_ts INTEGER,
    finished_at_ts INTEGER,
    UNIQUE(job_id, target_type, target_id),
    FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
)"#,
r#"CREATE TABLE IF NOT EXISTS job_locks (
    lock_key TEXT PRIMARY KEY,
    job_id TEXT NOT NULL,
    acquired_at_ts INTEGER NOT NULL DEFAULT (unixepoch()),
    expires_at_ts INTEGER,
    FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
)"#,
r#"CREATE TABLE IF NOT EXISTS job_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    job_id TEXT NOT NULL,
    item_id TEXT,
    kind TEXT NOT NULL,
    status TEXT NOT NULL,
    stage TEXT NOT NULL,
    message TEXT,
    current_count INTEGER,
    total_count INTEGER,
    error_message TEXT,
    created_at_ts INTEGER NOT NULL DEFAULT (unixepoch())
)"#,
r#"CREATE INDEX IF NOT EXISTS idx_jobs_status_updated ON jobs(status, updated_at_ts)"#,
r#"CREATE INDEX IF NOT EXISTS idx_jobs_account_status ON jobs(account_id, status)"#,
r#"CREATE INDEX IF NOT EXISTS idx_job_items_job_status ON job_items(job_id, status)"#,
r#"CREATE INDEX IF NOT EXISTS idx_job_events_job_created ON job_events(job_id, created_at_ts)"#,
```

- [ ] **Step 4: Verify the migration test passes**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests migrations_create_unified_job_tables
```

Expected: 1 test passed.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/storage/migrations.rs src-tauri/tests/job_storage_tests.rs
git commit -m "feat: add unified job tables"
```

## Task 2: Add Job Storage API

**Files:**
- Create: `src-tauri/src/storage/jobs.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Test: `src-tauri/tests/job_storage_tests.rs`

- [ ] **Step 1: Extend the failing storage test**

Append this test to `src-tauri/tests/job_storage_tests.rs`:

```rust
use startools::storage::{
    JobInput, JobKind, JobStatus, JobUpdateInput, JobStage, JobCenterFilter,
};

#[tokio::test]
async fn job_storage_round_trips_lifecycle_and_locks() {
    let db = Db::in_memory().await.unwrap();

    let inserted = db
        .upsert_job(JobInput {
            id: "model-download:intfloat__multilingual-e5-small".to_string(),
            account_id: None,
            kind: JobKind::ModelDownload,
            status: JobStatus::Pending,
            stage: JobStage::ModelDownloadStarting.as_str().to_string(),
            title: "Model download".to_string(),
            message: Some("Queued model download".to_string()),
            current_count: 0,
            total_count: 100,
            failed_count: 0,
            payload_json: serde_json::json!({"model_id":"intfloat/multilingual-e5-small"}),
            result_json: None,
            error_message: None,
        })
        .await
        .unwrap();

    assert_eq!(inserted.id, "model-download:intfloat__multilingual-e5-small");
    assert!(db
        .try_acquire_job_lock(
            "model_download:intfloat__multilingual-e5-small",
            &inserted.id,
        )
        .await
        .unwrap());
    assert!(!db
        .try_acquire_job_lock(
            "model_download:intfloat__multilingual-e5-small",
            "another-job",
        )
        .await
        .unwrap());

    db.update_job(JobUpdateInput {
        id: inserted.id.clone(),
        status: JobStatus::Running,
        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
        message: Some("Downloading model".to_string()),
        current_count: Some(50),
        total_count: Some(100),
        failed_count: None,
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let jobs = db.job_center_rows(JobCenterFilter::All).await.unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].status, JobStatus::Running);
    assert_eq!(jobs[0].current_count, 50);

    db.release_job_lock("model_download:intfloat__multilingual-e5-small", &inserted.id)
        .await
        .unwrap();
    assert!(db
        .try_acquire_job_lock(
            "model_download:intfloat__multilingual-e5-small",
            "another-job",
        )
        .await
        .unwrap());
}
```

- [ ] **Step 2: Run the failing test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests job_storage_round_trips_lifecycle_and_locks
```

Expected: fails because `storage::jobs` types and methods do not exist.

- [ ] **Step 3: Create `storage::jobs` types**

Create `src-tauri/src/storage/jobs.rs` with:

```rust
use serde_json::Value;

use crate::{
    error::{AppError, AppResult},
    storage::Db,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    SyncStars,
    ModelDownload,
    RepositoryAnalysis,
    EmbeddingIndex,
    Maintenance,
}

impl JobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SyncStars => "sync_stars",
            Self::ModelDownload => "model_download",
            Self::RepositoryAnalysis => "repository_analysis",
            Self::EmbeddingIndex => "embedding_index",
            Self::Maintenance => "maintenance",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Pending,
    Running,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStage {
    ModelDownloadStarting,
    ModelDownloadDownloading,
    ModelDownloadFinished,
}

impl JobStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ModelDownloadStarting => "model_download_starting",
            Self::ModelDownloadDownloading => "model_download_downloading",
            Self::ModelDownloadFinished => "model_download_finished",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobCenterFilter {
    All,
    Running,
    Failed,
}

#[derive(Debug, Clone)]
pub struct JobInput {
    pub id: String,
    pub account_id: Option<i64>,
    pub kind: JobKind,
    pub status: JobStatus,
    pub stage: String,
    pub title: String,
    pub message: Option<String>,
    pub current_count: i64,
    pub total_count: i64,
    pub failed_count: i64,
    pub payload_json: Value,
    pub result_json: Option<Value>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JobUpdateInput {
    pub id: String,
    pub status: JobStatus,
    pub stage: String,
    pub message: Option<String>,
    pub current_count: Option<i64>,
    pub total_count: Option<i64>,
    pub failed_count: Option<i64>,
    pub result_json: Option<Value>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JobRow {
    pub id: String,
    pub account_id: Option<i64>,
    pub kind: JobKind,
    pub status: JobStatus,
    pub stage: String,
    pub title: String,
    pub message: Option<String>,
    pub current_count: i64,
    pub total_count: i64,
    pub failed_count: i64,
    pub error_message: Option<String>,
    pub updated_at_ts: i64,
}

fn parse_job_kind(value: &str) -> AppResult<JobKind> {
    match value {
        "sync_stars" => Ok(JobKind::SyncStars),
        "model_download" => Ok(JobKind::ModelDownload),
        "repository_analysis" => Ok(JobKind::RepositoryAnalysis),
        "embedding_index" => Ok(JobKind::EmbeddingIndex),
        "maintenance" => Ok(JobKind::Maintenance),
        _ => Err(AppError::Storage(format!("unknown job kind '{value}'"))),
    }
}

fn parse_job_status(value: &str) -> AppResult<JobStatus> {
    match value {
        "pending" => Ok(JobStatus::Pending),
        "running" => Ok(JobStatus::Running),
        "waiting" => Ok(JobStatus::Waiting),
        "succeeded" => Ok(JobStatus::Succeeded),
        "failed" => Ok(JobStatus::Failed),
        "cancelled" => Ok(JobStatus::Cancelled),
        _ => Err(AppError::Storage(format!("unknown job status '{value}'"))),
    }
}
```

- [ ] **Step 4: Add storage methods**

In the same file, add:

```rust
impl Db {
    pub async fn upsert_job(&self, input: JobInput) -> AppResult<JobRow> {
        let payload_json = serde_json::to_string(&input.payload_json)
            .map_err(|err| AppError::Storage(format!("serialize job payload: {err}")))?;
        let result_json = input
            .result_json
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|err| AppError::Storage(format!("serialize job result: {err}")))?;

        sqlx::query(
            r#"INSERT INTO jobs (
                id, account_id, kind, status, stage, title, message,
                current_count, total_count, failed_count, payload_json,
                result_json, error_message, started_at_ts, finished_at_ts
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                CASE WHEN ?4 = 'running' THEN unixepoch() ELSE NULL END,
                CASE WHEN ?4 IN ('succeeded', 'failed', 'cancelled') THEN unixepoch() ELSE NULL END
            )
            ON CONFLICT(id) DO UPDATE SET
                account_id = excluded.account_id,
                kind = excluded.kind,
                status = excluded.status,
                stage = excluded.stage,
                title = excluded.title,
                message = excluded.message,
                current_count = excluded.current_count,
                total_count = excluded.total_count,
                failed_count = excluded.failed_count,
                payload_json = excluded.payload_json,
                result_json = excluded.result_json,
                error_message = excluded.error_message,
                updated_at_ts = unixepoch(),
                started_at_ts = CASE
                    WHEN excluded.status = 'running' AND jobs.started_at_ts IS NULL THEN unixepoch()
                    ELSE jobs.started_at_ts
                END,
                finished_at_ts = CASE
                    WHEN excluded.status IN ('succeeded', 'failed', 'cancelled') THEN unixepoch()
                    ELSE NULL
                END"#,
        )
        .bind(&input.id)
        .bind(input.account_id)
        .bind(input.kind.as_str())
        .bind(input.status.as_str())
        .bind(&input.stage)
        .bind(&input.title)
        .bind(&input.message)
        .bind(input.current_count)
        .bind(input.total_count)
        .bind(input.failed_count)
        .bind(payload_json)
        .bind(result_json)
        .bind(&input.error_message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("upsert job {}: {err}", input.id)))?;

        self.job_by_id(&input.id)
            .await?
            .ok_or_else(|| AppError::Storage(format!("job {} was not saved", input.id)))
    }

    pub async fn update_job(&self, input: JobUpdateInput) -> AppResult<()> {
        let result_json = input
            .result_json
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|err| AppError::Storage(format!("serialize job result: {err}")))?;

        sqlx::query(
            r#"UPDATE jobs
            SET status = ?2,
                stage = ?3,
                message = ?4,
                current_count = COALESCE(?5, current_count),
                total_count = COALESCE(?6, total_count),
                failed_count = COALESCE(?7, failed_count),
                result_json = COALESCE(?8, result_json),
                error_message = ?9,
                updated_at_ts = unixepoch(),
                started_at_ts = CASE
                    WHEN ?2 = 'running' AND started_at_ts IS NULL THEN unixepoch()
                    ELSE started_at_ts
                END,
                finished_at_ts = CASE
                    WHEN ?2 IN ('succeeded', 'failed', 'cancelled') THEN unixepoch()
                    ELSE finished_at_ts
                END
            WHERE id = ?1"#,
        )
        .bind(&input.id)
        .bind(input.status.as_str())
        .bind(&input.stage)
        .bind(&input.message)
        .bind(input.current_count)
        .bind(input.total_count)
        .bind(input.failed_count)
        .bind(result_json)
        .bind(&input.error_message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("update job {}: {err}", input.id)))?;

        Ok(())
    }

    pub async fn job_by_id(&self, id: &str) -> AppResult<Option<JobRow>> {
        let row = sqlx::query_as::<_, (String, Option<i64>, String, String, String, String, Option<String>, i64, i64, i64, Option<String>, i64)>(
            r#"SELECT id, account_id, kind, status, stage, title, message,
                current_count, total_count, failed_count, error_message, updated_at_ts
            FROM jobs WHERE id = ?1"#,
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load job {id}: {err}")))?;

        row.map(job_row_from_tuple).transpose()
    }

    pub async fn job_center_rows(&self, filter: JobCenterFilter) -> AppResult<Vec<JobRow>> {
        let status_filter = match filter {
            JobCenterFilter::All => "",
            JobCenterFilter::Running => "WHERE status IN ('pending', 'running', 'waiting')",
            JobCenterFilter::Failed => "WHERE status = 'failed'",
        };
        let sql = format!(
            r#"SELECT id, account_id, kind, status, stage, title, message,
                current_count, total_count, failed_count, error_message, updated_at_ts
            FROM jobs {status_filter}
            ORDER BY
                CASE status
                    WHEN 'running' THEN 0
                    WHEN 'pending' THEN 1
                    WHEN 'waiting' THEN 2
                    WHEN 'failed' THEN 3
                    ELSE 4
                END,
                updated_at_ts DESC
            LIMIT 100"#
        );

        sqlx::query_as::<_, (String, Option<i64>, String, String, String, String, Option<String>, i64, i64, i64, Option<String>, i64)>(&sql)
            .fetch_all(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("load job center rows: {err}")))?
            .into_iter()
            .map(job_row_from_tuple)
            .collect()
    }

    pub async fn try_acquire_job_lock(&self, lock_key: &str, job_id: &str) -> AppResult<bool> {
        let result = sqlx::query(
            r#"INSERT INTO job_locks (lock_key, job_id, acquired_at_ts)
            VALUES (?1, ?2, unixepoch())
            ON CONFLICT(lock_key) DO NOTHING"#,
        )
        .bind(lock_key)
        .bind(job_id)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("acquire job lock {lock_key}: {err}")))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn release_job_lock(&self, lock_key: &str, job_id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM job_locks WHERE lock_key = ?1 AND job_id = ?2")
            .bind(lock_key)
            .bind(job_id)
            .execute(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("release job lock {lock_key}: {err}")))?;
        Ok(())
    }
}

fn job_row_from_tuple(
    row: (
        String,
        Option<i64>,
        String,
        String,
        String,
        String,
        Option<String>,
        i64,
        i64,
        i64,
        Option<String>,
        i64,
    ),
) -> AppResult<JobRow> {
    Ok(JobRow {
        id: row.0,
        account_id: row.1,
        kind: parse_job_kind(&row.2)?,
        status: parse_job_status(&row.3)?,
        stage: row.4,
        title: row.5,
        message: row.6,
        current_count: row.7,
        total_count: row.8,
        failed_count: row.9,
        error_message: row.10,
        updated_at_ts: row.11,
    })
}
```

- [ ] **Step 5: Export the module**

Modify `src-tauri/src/storage/mod.rs`:

```rust
pub mod jobs;
```

Add exports:

```rust
pub use jobs::{
    JobCenterFilter, JobInput, JobKind, JobRow, JobStage, JobStatus, JobUpdateInput,
};
```

- [ ] **Step 6: Verify job storage tests pass**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests
```

Expected: all `job_storage_tests` pass.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/storage/jobs.rs src-tauri/src/storage/mod.rs src-tauri/tests/job_storage_tests.rs
git commit -m "feat: add unified job storage api"
```

## Task 3: Add Job Event Channel and Job Center Contract

**Files:**
- Create: `src-tauri/src/job_events.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/app_state.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write backend contract tests**

Add tests to `src-tauri/tests/command_contract_tests.rs`:

```rust
#[tokio::test]
async fn job_center_payload_serializes_expected_keys() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_job(JobInput {
        id: "model-download:intfloat__multilingual-e5-small".to_string(),
        account_id: None,
        kind: JobKind::ModelDownload,
        status: JobStatus::Running,
        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
        title: "Model download".to_string(),
        message: Some("Downloading model".to_string()),
        current_count: 50,
        total_count: 100,
        failed_count: 0,
        payload_json: serde_json::json!({"model_id":"intfloat/multilingual-e5-small"}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    let state = AppState::controller_only(
        db,
        "controller.sqlite".to_string(),
    );

    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();
    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["overview"]["running_count"], 1);
    assert_eq!(json["items"][0]["job_id"], "model-download:intfloat__multilingual-e5-small");
    assert_eq!(json["items"][0]["kind"], "model_download");
    assert_eq!(json["items"][0]["status"], "running");
    assert_eq!(json["items"][0]["progress"]["completed"], 50);
    assert_eq!(json["items"][0]["progress"]["total"], 100);
}
```

- [ ] **Step 2: Run the failing contract test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test command_contract_tests job_center_payload_serializes_expected_keys
```

Expected: fails because `JobCenterInput`, `JobCenterPayload`, and `get_job_center_payload_for_state` do not exist.

- [ ] **Step 3: Add job event payload types**

Create `src-tauri/src/job_events.rs`:

```rust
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
```

- [ ] **Step 4: Register module and sink**

Modify `src-tauri/src/lib.rs`:

```rust
pub mod job_events;
```

Inside setup after activity sink setup:

```rust
state.set_job_event_sink(Arc::new(job_events::TauriJobEventSink::new(
    app.handle().clone(),
)));
```

Modify `src-tauri/src/app_state.rs` to mirror existing activity sink storage:

```rust
use crate::job_events::{JobEventSink, NoopJobEventSink};
```

Add an `Arc<dyn JobEventSink>` field, initialize it with `Arc::new(NoopJobEventSink)`, and expose:

```rust
pub fn set_job_event_sink(&self, sink: Arc<dyn JobEventSink>) {
    *self.job_event_sink.write().expect("job event sink poisoned") = sink;
}

pub fn job_event_sink(&self) -> Arc<dyn JobEventSink> {
    self.job_event_sink
        .read()
        .expect("job event sink poisoned")
        .clone()
}
```

- [ ] **Step 5: Add Job Center payloads**

In `src-tauri/src/commands.rs`, add serializable payloads:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterInput {
    pub filter: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterPayload {
    pub overview: JobCenterOverviewPayload,
    pub items: Vec<JobCenterItemPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterOverviewPayload {
    pub running_count: i64,
    pub failed_count: i64,
    pub completed_recent_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobCenterItemPayload {
    pub job_id: String,
    pub kind: String,
    pub status: String,
    pub stage: String,
    pub title: String,
    pub message: Option<String>,
    pub progress: Option<ActivityProgressPayload>,
    pub failed_count: i64,
    pub error: Option<String>,
    pub updated_at_ts: i64,
}
```

Add:

```rust
pub async fn get_job_center_payload_for_state(
    state: &AppState,
    input: JobCenterInput,
) -> AppResult<JobCenterPayload> {
    let filter = match input.filter.as_deref() {
        Some("running") => JobCenterFilter::Running,
        Some("failed") => JobCenterFilter::Failed,
        _ => JobCenterFilter::All,
    };
    let rows = state.controller_db.job_center_rows(filter).await?;
    let running_count = rows
        .iter()
        .filter(|row| matches!(row.status, JobStatus::Pending | JobStatus::Running | JobStatus::Waiting))
        .count() as i64;
    let failed_count = rows
        .iter()
        .filter(|row| row.status == JobStatus::Failed)
        .count() as i64;
    let completed_recent_count = rows
        .iter()
        .filter(|row| row.status == JobStatus::Succeeded)
        .count() as i64;

    Ok(JobCenterPayload {
        overview: JobCenterOverviewPayload {
            running_count,
            failed_count,
            completed_recent_count,
        },
        items: rows
            .into_iter()
            .map(|row| JobCenterItemPayload {
                job_id: row.id,
                kind: row.kind.as_str().to_string(),
                status: row.status.as_str().to_string(),
                stage: row.stage,
                title: row.title,
                message: row.message,
                progress: Some(ActivityProgressPayload {
                    completed: row.current_count,
                    total: row.total_count,
                    label: format!("{} / {}", row.current_count, row.total_count),
                }),
                failed_count: row.failed_count,
                error: row.error_message,
                updated_at_ts: row.updated_at_ts,
            })
            .collect(),
    })
}
```

Add command:

```rust
#[tauri::command]
pub async fn get_job_center(
    state: State<'_, AppState>,
    input: JobCenterInput,
) -> Result<JobCenterPayload, CommandError> {
    get_job_center_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load job center"))
}
```

Register command in `src-tauri/src/lib.rs` invoke handler.

- [ ] **Step 6: Verify contract test passes**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test command_contract_tests job_center_payload_serializes_expected_keys
```

Expected: test passes.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/job_events.rs src-tauri/src/app_state.rs src-tauri/src/lib.rs src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add job center contract"
```

## Task 4: Start Model Download as a Background Job

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write command behavior test**

Add this test using the existing model installer test helper pattern:

```rust
#[tokio::test]
async fn start_model_download_returns_job_before_installer_finishes() {
    let root = unique_temp_path("start-model-download-job");
    let state = AppState::controller_only(
        Db::controller_in_memory().await.unwrap(),
        root.join("controller.sqlite").to_string_lossy().into_owned(),
    )
    .with_local_embedding_data_dir(root.join("startools-data"));

    write_runtime_catalog(
        &root.join("startools-data"),
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true}]}"#,
    );

    let payload = start_model_download_payload_with_installer_for_test(
        &state,
        "intfloat/multilingual-e5-small",
        |_model_id, _data_dir, _cache_dir| async move {
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
            Ok(())
        },
    )
    .await
    .unwrap();

    assert!(payload.accepted);
    assert_eq!(payload.status, "running");
    assert!(payload.job_id.contains("model-download"));

    let job = state.controller_db.job_by_id(&payload.job_id).await.unwrap().unwrap();
    assert_eq!(job.status, JobStatus::Running);

    let _ = std::fs::remove_dir_all(root);
}
```

- [ ] **Step 2: Run the failing test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test command_contract_tests start_model_download_returns_job_before_installer_finishes
```

Expected: fails because `start_model_download_payload_with_installer_for_test` and `JobStartPayload` do not exist.

- [ ] **Step 3: Add `JobStartPayload` and job ID helpers**

In `src-tauri/src/commands.rs`:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobStartPayload {
    pub job_id: String,
    pub accepted: bool,
    pub status: String,
    pub message: String,
}

fn model_download_unified_job_id(model_id: &str) -> String {
    format!(
        "model-download:{}",
        model_id.trim().replace('/', "__").replace('\\', "__")
    )
}

fn model_download_lock_key(model_id: &str) -> String {
    format!(
        "model_download:{}",
        model_id.trim().replace('/', "__").replace('\\', "__")
    )
}
```

- [ ] **Step 4: Add background start function**

Add:

```rust
pub async fn start_model_download_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<JobStartPayload> {
    start_model_download_payload_with_installer(
        state,
        model_id,
        |model_id, local_embedding_data_dir, cache_dir| async move {
            install_local_model(&model_id, &local_embedding_data_dir, &cache_dir).await
        },
    )
    .await
}

async fn start_model_download_payload_with_installer<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<JobStartPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<()>> + Send + 'static,
{
    let model_id = model_id.trim().to_string();
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    let job_id = model_download_unified_job_id(&model_id);
    let lock_key = model_download_lock_key(&model_id);

    if !state
        .controller_db
        .try_acquire_job_lock(&lock_key, &job_id)
        .await?
    {
        return Ok(JobStartPayload {
            job_id,
            accepted: false,
            status: "running".to_string(),
            message: "Model download is already running.".to_string(),
        });
    }

    state
        .controller_db
        .upsert_job(JobInput {
            id: job_id.clone(),
            account_id: None,
            kind: JobKind::ModelDownload,
            status: JobStatus::Running,
            stage: JobStage::ModelDownloadStarting.as_str().to_string(),
            title: "Model download".to_string(),
            message: Some(format!("Installing local embedding model {model_id}")),
            current_count: 0,
            total_count: 0,
            failed_count: 0,
            payload_json: serde_json::json!({ "model_id": model_id }),
            result_json: None,
            error_message: None,
        })
        .await?;

    let db = state.controller_db.clone();
    let sink = state.job_event_sink();
    tauri::async_runtime::spawn(async move {
        let result = installer(
            model_id.clone(),
            local_embedding_data_dir,
            cache_dir,
        )
        .await;

        match result {
            Ok(()) => {
                let _ = db
                    .update_job(JobUpdateInput {
                        id: job_id.clone(),
                        status: JobStatus::Succeeded,
                        stage: JobStage::ModelDownloadFinished.as_str().to_string(),
                        message: Some(format!("Installed local embedding model {model_id}")),
                        current_count: None,
                        total_count: None,
                        failed_count: Some(0),
                        result_json: Some(serde_json::json!({ "model_id": model_id })),
                        error_message: None,
                    })
                    .await;
            }
            Err(error) => {
                let _ = db
                    .update_job(JobUpdateInput {
                        id: job_id.clone(),
                        status: JobStatus::Failed,
                        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
                        message: Some(format!("Failed to install local embedding model {model_id}")),
                        current_count: None,
                        total_count: None,
                        failed_count: Some(1),
                        result_json: None,
                        error_message: Some(error.to_string()),
                    })
                    .await;
            }
        }

        let _ = db.release_job_lock(&lock_key, &job_id).await;
        let _ = sink;
    });

    Ok(JobStartPayload {
        job_id,
        accepted: true,
        status: "running".to_string(),
        message: "Model download started.".to_string(),
    })
}
```

Add the test helper:

```rust
#[doc(hidden)]
pub async fn start_model_download_payload_with_installer_for_test<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<JobStartPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<()>> + Send + 'static,
{
    start_model_download_payload_with_installer(state, model_id, installer).await
}
```

- [ ] **Step 5: Add Tauri command**

Add:

```rust
#[tauri::command]
pub async fn start_model_download(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<JobStartPayload, CommandError> {
    start_model_download_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to start model download"))
}
```

Register it in `src-tauri/src/lib.rs`.

- [ ] **Step 6: Verify command behavior test passes**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test command_contract_tests start_model_download_returns_job_before_installer_finishes
```

Expected: test passes.

- [ ] **Step 7: Run existing model installer tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test command_contract_tests local_embedding
```

Expected: existing local embedding model contract tests still pass.

- [ ] **Step 8: Commit**

```powershell
git add src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: start model downloads as jobs"
```

## Task 5: Add Frontend Job Event and Job Center API Types

**Files:**
- Modify: `frontend/src/types.ts`
- Create: `frontend/src/lib/jobEvents.ts`
- Modify: `frontend/src/lib/api.ts`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Add failing frontend event subscription test**

In `frontend/src/App.test.tsx`, add a mock for `listenToJobEvents` and a test that matches the existing activity event refresh test:

```tsx
const jobEventMocks = {
  listenToJobEvents: vi.fn(),
};

vi.mock("./lib/jobEvents", () => jobEventMocks);

it("refreshes job center when a job event arrives", async () => {
  const jobListener: { handler: ((payload: JobEventPayload) => void) | null } = {
    handler: null,
  };
  jobEventMocks.listenToJobEvents.mockImplementation((handler) => {
    jobListener.handler = handler;
    return Promise.resolve(vi.fn());
  });

  render(<App />);

  await waitFor(() => expect(jobEventMocks.listenToJobEvents).toHaveBeenCalledTimes(1));
  jobListener.handler!({
    job_id: "model-download:intfloat__multilingual-e5-small",
    item_id: null,
    kind: "model_download",
    status: "running",
    stage: "model_download_downloading",
    title: "Model download",
    message: "Downloading model",
    current: 50,
    total: 100,
    failed: 0,
    target_type: null,
    target_id: null,
    target_label: null,
    embedding_provider: "local-fastembed",
    embedding_model: "intfloat/multilingual-e5-small",
    error: null,
    updated_at_ts: 1777536000,
  });

  await waitFor(() => expect(apiMocks.getJobCenter).toHaveBeenCalledTimes(2));
});
```

- [ ] **Step 2: Run the failing frontend test**

Run:

```powershell
npm --prefix frontend run test -- App.test.tsx
```

Expected: fails because `JobEventPayload`, `getJobCenter`, and `listenToJobEvents` do not exist.

- [ ] **Step 3: Add TypeScript payload types**

Add to `frontend/src/types.ts`:

```ts
export type JobStatus = "pending" | "running" | "waiting" | "succeeded" | "failed" | "cancelled";
export type JobKind =
  | "sync_stars"
  | "model_download"
  | "repository_analysis"
  | "embedding_index"
  | "maintenance";

export interface JobCenterOverview {
  running_count: number;
  failed_count: number;
  completed_recent_count: number;
}

export interface JobCenterItem {
  job_id: string;
  kind: JobKind;
  status: JobStatus;
  stage: string;
  title: string;
  message: string | null;
  progress: ActivityProgress | null;
  failed_count: number;
  error: string | null;
  updated_at_ts: number;
}

export interface JobCenterPayload {
  overview: JobCenterOverview;
  items: JobCenterItem[];
}

export interface JobStartPayload {
  job_id: string;
  accepted: boolean;
  status: JobStatus;
  message: string;
}

export interface JobEventPayload {
  job_id: string;
  item_id: string | null;
  kind: JobKind;
  status: JobStatus;
  stage: string;
  title: string;
  message: string;
  current: number | null;
  total: number | null;
  failed: number | null;
  target_type: string | null;
  target_id: string | null;
  target_label: string | null;
  embedding_provider: string | null;
  embedding_model: string | null;
  error: string | null;
  updated_at_ts: number;
}
```

- [ ] **Step 4: Add frontend API helpers**

Modify `frontend/src/lib/api.ts`:

```ts
import type { JobCenterPayload, JobStartPayload } from "../types";

export function getJobCenter(filter?: string): Promise<JobCenterPayload> {
  return invoke<JobCenterPayload>("get_job_center", {
    input: { filter: filter ?? null },
  });
}

export function startModelDownload(modelId: string): Promise<JobStartPayload> {
  return invoke<JobStartPayload>("start_model_download", { modelId });
}
```

- [ ] **Step 5: Add `job:event` listener**

Create `frontend/src/lib/jobEvents.ts`:

```ts
import { listen } from "@tauri-apps/api/event";

import type { JobEventPayload } from "../types";

export const JOB_EVENT_NAME = "job:event";

export function listenToJobEvents(onEvent: (payload: JobEventPayload) => void) {
  return listen<JobEventPayload>(JOB_EVENT_NAME, (event) => {
    onEvent(event.payload);
  });
}
```

- [ ] **Step 6: Wire `App` hydration and listener**

In `frontend/src/App.tsx`:

- import `getJobCenter`, `startModelDownload`, and `listenToJobEvents`;
- add `const [jobCenterPayload, setJobCenterPayload] = useState<JobCenterPayload | null>(null);`;
- add `refreshJobCenter` with `getJobCenter()`;
- subscribe to `listenToJobEvents` in the same area as `listenToActivityEvents`;
- call `refreshJobCenter` on received job events.

Use this pattern:

```tsx
const refreshJobCenter = useCallback(async () => {
  if (!tauriRuntime) {
    setJobCenterPayload(null);
    return;
  }
  const payload = await getJobCenter();
  setJobCenterPayload(payload);
}, [tauriRuntime]);

useEffect(() => {
  if (!tauriRuntime) {
    return;
  }

  let disposed = false;
  let unlisten: (() => void) | undefined;
  void listenToJobEvents(() => {
    if (!disposed) {
      void refreshJobCenter();
      void refreshActivityCenter();
    }
  }).then((cleanup) => {
    unlisten = cleanup;
  });

  return () => {
    disposed = true;
    unlisten?.();
  };
}, [refreshActivityCenter, refreshJobCenter, tauriRuntime]);
```

- [ ] **Step 7: Verify frontend App test passes**

Run:

```powershell
npm --prefix frontend run test -- App.test.tsx
```

Expected: App tests pass.

- [ ] **Step 8: Commit**

```powershell
git add frontend/src/types.ts frontend/src/lib/jobEvents.ts frontend/src/lib/api.ts frontend/src/App.tsx frontend/src/App.test.tsx
git commit -m "feat: add frontend job event plumbing"
```

## Task 6: Switch Settings Model Install Action to Start Model Download Job

**Files:**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/components/SettingsPage.tsx`
- Test: `frontend/src/__tests__/settings-page.test.tsx`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write failing test for job-backed install action**

In `frontend/src/App.test.tsx`, update the existing local model install test to expect `startModelDownload` instead of `installLocalEmbeddingModel`:

```tsx
await user.click(screen.getByRole("button", { name: "Install" }));

expect(apiMocks.startModelDownload).toHaveBeenCalledWith("BAAI/bge-m3");
expect(apiMocks.installLocalEmbeddingModel).not.toHaveBeenCalled();
```

- [ ] **Step 2: Run failing frontend test**

Run:

```powershell
npm --prefix frontend run test -- App.test.tsx
```

Expected: fails because install still calls the old blocking API.

- [ ] **Step 3: Update App install handler**

In `frontend/src/App.tsx`, change `handleInstallLocalEmbeddingModel`:

```tsx
async function handleInstallLocalEmbeddingModel(modelId: string) {
  if (!tauriRuntime) {
    return;
  }

  setIsInstallingLocalEmbeddingModel(true);
  setInstallingLocalEmbeddingModelId(modelId);
  setLocalEmbeddingInstallProgress({
    model_id: modelId,
    installed: false,
    total_bytes: localEmbeddingModels?.models.find((model) => model.id === modelId)?.total_bytes ?? null,
    downloaded_bytes:
      localEmbeddingModels?.models.find((model) => model.id === modelId)?.downloaded_bytes ?? 0,
  });
  setLocalEmbeddingInstallSpeedBytesPerSecond(null);

  try {
    await startModelDownload(modelId);
    await Promise.all([refreshJobCenter(), refreshActivityCenter()]);
  } catch (error) {
    setStatusMessage(getErrorMessage(error));
    setIsInstallingLocalEmbeddingModel(false);
    setInstallingLocalEmbeddingModelId(null);
    setLocalEmbeddingInstallProgress(null);
    setLocalEmbeddingInstallSpeedBytesPerSecond(null);
  }
}
```

Keep the existing polling effect for `getLocalEmbeddingModelInstallProgress` during migration. It can still update byte progress while the backend job is active.

- [ ] **Step 4: Ensure install state clears after model becomes installed**

In the existing polling effect, keep the existing branch that clears `isInstallingLocalEmbeddingModel` when progress reports `installed: true`. If it does not exist, add:

```tsx
if (progress.installed) {
  setIsInstallingLocalEmbeddingModel(false);
  setInstallingLocalEmbeddingModelId(null);
  setLocalEmbeddingInstallProgress(null);
  setLocalEmbeddingInstallSpeedBytesPerSecond(null);
}
```

- [ ] **Step 5: Verify settings and App tests pass**

Run:

```powershell
npm --prefix frontend run test -- App.test.tsx settings-page.test.tsx
```

Expected: tests pass.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/App.tsx frontend/src/App.test.tsx frontend/src/components/SettingsPage.tsx frontend/src/__tests__/settings-page.test.tsx
git commit -m "feat: use job-backed model downloads"
```

## Task 7: Compatibility Verification

**Files:**
- No new files unless tests reveal regressions.

- [ ] **Step 1: Run backend command and job tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests --test command_contract_tests
```

Expected: all selected backend tests pass.

- [ ] **Step 2: Run task runner and activity tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test task_runner_tests --test activity_center_tests
```

Expected: existing task and activity tests pass, proving old architecture still works during migration.

- [ ] **Step 3: Run frontend tests and build**

Run:

```powershell
npm --prefix frontend run test
npm --prefix frontend run build
```

Expected: all frontend tests pass and production build succeeds.

- [ ] **Step 4: Commit any verification fixes**

If verification requires small compatibility fixes, commit them:

```powershell
git add <changed-files>
git commit -m "fix: preserve compatibility during job rollout"
```

If no fixes are needed, do not create an empty commit.

## Completion Criteria

- New durable Job tables exist in account SQLite databases.
- Backend has typed job storage with lifecycle and lock operations.
- `get_job_center` returns a stable serialized payload.
- `job:event` exists and frontend subscribes to it.
- `start_model_download` returns immediately with `JobStartPayload`.
- Model download runs in the background and updates durable job state.
- Existing model install status polling remains available during migration.
- Existing Activity Center, Task Center, Sync Center, repository analysis, and embedding index flows still pass tests.

## Follow-Up Plan

After this plan lands, the next implementation plan should migrate embedding index build from `embedding_index_jobs + tasks` ownership into parent `embedding_index` jobs with per-repository `job_items`, while keeping `repo_embedding_status` and `vector_indexes` as domain truth.
