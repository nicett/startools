# Sync Center, Task Center, and Search Experience Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a separate observable sync center, cleanly separate analysis tasks from sync, make the workspace full-width and live-updating, replace the topic wall with searchable filters, and make Chinese AI Finder queries work through direct retrieval plus English expansion fallback.

**Architecture:** Add sync persistence and a singleton sync supervisor that are separate from the existing task queue. Keep repository analysis and vector indexing in the task queue, but filter and label the task center more precisely and allow bounded concurrency. Frontend adds a `SyncCenter` above the analysis task center and polls active work while search UI moves topic selection into a searchable picker.

**Tech Stack:** Tauri 2, Rust, Tokio, SQLx SQLite, React 19, TypeScript, Vitest, React Testing Library, Cargo tests.

---

## Scope Check

The spec spans three connected streams:

1. sync center and sync persistence,
2. analysis task center cleanup and concurrency,
3. search experience fixes.

These streams touch different files but converge in the same workspace and should ship as one user-facing change. The implementation still splits them into independent tasks so each step produces testable software.

## File Structure

### Rust Backend

- Create `src-tauri/src/storage/sync_runs.rs`
  - Owns sync run records, sync change records, retention, stale recovery, and payload rows.
- Modify `src-tauri/src/storage/mod.rs`
  - Exports sync run storage types.
- Modify `src-tauri/src/storage/migrations.rs`
  - Creates `sync_runs` and `sync_run_changes` tables and indexes.
- Modify `src-tauri/src/github/sync.rs`
  - Adds progress callbacks and diff recording inputs while preserving core GitHub reconciliation.
- Modify `src-tauri/src/github/mod.rs`
  - Exports sync supervisor/runtime types.
- Create `src-tauri/src/github/supervisor.rs`
  - Provides singleton sync request handling, startup recovery, and background execution.
- Modify `src-tauri/src/app_state.rs`
  - Stores the sync supervisor handle.
- Modify `src-tauri/src/lib.rs`
  - Starts analysis worker and startup auto-sync after state creation.
- Modify `src-tauri/src/commands.rs`
  - Adds sync center commands and changes manual sync command into a start request.
  - Keeps task center commands analysis/indexing-only.
- Modify `src-tauri/src/storage/tasks.rs`
  - Adds task detail labels and filters sync tasks from task center results.
- Modify `src-tauri/src/tasks/runner.rs`
  - Adds bounded concurrency for supported repository tasks.
- Modify `src-tauri/src/search/ai_finder.rs`
  - Adds Chinese detection, English expansion fallback, merged ranking, and fallback metadata.

### Rust Tests

- Create `src-tauri/tests/sync_runs_tests.rs`
  - Covers sync persistence, retention, stale recovery, and change rows.
- Modify `src-tauri/tests/github_sync_tests.rs`
  - Covers sync diff counts and progress hooks.
- Modify `src-tauri/tests/command_contract_tests.rs`
  - Covers sync center payload serialization and task center exclusion of sync.
- Modify `src-tauri/tests/ai_finder_tests.rs`
  - Covers Chinese fallback and merged retrieval behavior.
- Add or modify task runner tests in `src-tauri/tests/analysis_pipeline_tests.rs`
  - Covers bounded concurrent claims without duplicate execution.

### Frontend

- Modify `frontend/src/types.ts`
  - Adds sync center payload types and AI Finder fallback fields.
- Modify `frontend/src/lib/api.ts`
  - Adds `getSyncCenter()` and changes manual sync to request sync start.
- Create `frontend/src/components/SyncCenter.tsx`
  - Renders current sync status, latest result, and expandable history.
- Modify `frontend/src/components/TaskCenterPage.tsx`
  - Adds task type and detail columns and updated labels.
- Modify `frontend/src/components/WorkspaceToolbarStatus.tsx`
  - Splits sync and analysis status wording.
- Modify `frontend/src/components/RepositoryFilters.tsx`
  - Replaces the topic chip wall with a searchable topic picker.
- Modify `frontend/src/components/AiFinderPanel.tsx`
  - Shows a subtle fallback helper when English expansion was used.
- Modify `frontend/src/App.tsx`
  - Loads and polls sync center payload, integrates `SyncCenter`, updates layout to full width, and keeps task center polling active while work exists.
- Modify `frontend/src/i18n/resources.ts`
  - Adds English and Simplified Chinese strings for sync center, refined task labels, topic picker, and AI Finder fallback note.

### Frontend Tests

- Create `frontend/src/__tests__/sync-center.test.tsx`
  - Covers running, latest result, history expansion, and disabled sync.
- Modify `frontend/src/__tests__/task-center-page.test.tsx`
  - Covers type and detail rendering.
- Modify `frontend/src/components/RepositoryBrowser.test.tsx`
  - Covers searchable topic picker behavior.
- Modify `frontend/src/__tests__/ai-finder.test.tsx`
  - Covers fallback helper note.
- Modify `frontend/src/App.test.tsx`
  - Covers full-width layout, sync polling, startup sync request, and task polling.

---

### Task 1: Add Sync Run Persistence

**Files:**
- Create: `src-tauri/src/storage/sync_runs.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Test: `src-tauri/tests/sync_runs_tests.rs`

- [ ] **Step 1: Write failing persistence tests**

Create `src-tauri/tests/sync_runs_tests.rs` with these tests:

```rust
use serde_json::json;
use startools_lib::storage::{
    Db, NewSyncRun, NewSyncRunChange, SyncChangeKind, SyncRunStage, SyncRunStatus,
    SyncTriggerSource,
};

#[tokio::test]
async fn sync_run_lifecycle_records_summary_and_changes() {
    let db = Db::in_memory().await.unwrap();

    let run_id = db
        .create_sync_run(NewSyncRun {
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();

    db.update_sync_run_progress(
        run_id,
        SyncRunStage::FetchingStars,
        2,
        150,
        140,
        0,
        0,
        0,
    )
    .await
    .unwrap();

    db.insert_sync_run_change(NewSyncRunChange {
        sync_run_id: run_id,
        repository_id: Some(42),
        github_id: 101,
        repository_full_name: "tauri-apps/tauri".to_string(),
        change_kind: SyncChangeKind::StarredAdded,
        change_summary: "Newly starred repository".to_string(),
        before_json: None,
        after_json: Some(json!({ "full_name": "tauri-apps/tauri" })),
    })
    .await
    .unwrap();

    db.finish_sync_run_success(run_id, 2, 150, 140, 1, 0, 12)
        .await
        .unwrap();

    let payload = db.sync_center_snapshot().await.unwrap();
    assert_eq!(payload.current, None);
    assert_eq!(payload.latest.as_ref().unwrap().status, "succeeded");
    assert_eq!(payload.latest.as_ref().unwrap().starred_added, 1);
    assert_eq!(payload.history.len(), 1);
    assert_eq!(payload.history[0].changes.len(), 1);
    assert_eq!(payload.history[0].changes[0].change_kind, "starred_added");
}

#[tokio::test]
async fn sync_run_retention_keeps_newest_100_and_never_deletes_running() {
    let db = Db::in_memory().await.unwrap();

    for _ in 0..105 {
        let run_id = db
            .create_sync_run(NewSyncRun {
                trigger_source: SyncTriggerSource::Startup,
            })
            .await
            .unwrap();
        db.finish_sync_run_success(run_id, 1, 1, 1, 0, 0, 0)
            .await
            .unwrap();
    }
    let running_id = db
        .create_sync_run(NewSyncRun {
            trigger_source: SyncTriggerSource::Manual,
        })
        .await
        .unwrap();

    db.prune_sync_runs(100).await.unwrap();

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM sync_runs")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(count.0, 101);

    let running: (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM sync_runs WHERE id = ?1 AND status = 'running'")
            .bind(running_id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(running.0, 1);
}

#[tokio::test]
async fn startup_recovery_marks_stale_running_sync_runs_interrupted() {
    let db = Db::in_memory().await.unwrap();
    let run_id = db
        .create_sync_run(NewSyncRun {
            trigger_source: SyncTriggerSource::Startup,
        })
        .await
        .unwrap();

    let recovered = db.recover_interrupted_sync_runs().await.unwrap();

    assert_eq!(recovered, 1);
    let row: (String,) = sqlx::query_as("SELECT status FROM sync_runs WHERE id = ?1")
        .bind(run_id)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(row.0, "interrupted");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cd src-tauri
cargo test --test sync_runs_tests
```

Expected: FAIL because `sync_runs_tests.rs` cannot import `NewSyncRun`, `SyncRunStage`, `SyncTriggerSource`, and sync run methods.

- [ ] **Step 3: Add migrations**

In `src-tauri/src/storage/migrations.rs`, add these table statements before the `tasks` table statement:

```rust
r#"CREATE TABLE IF NOT EXISTS sync_runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    trigger_source TEXT NOT NULL CHECK (trigger_source IN ('startup', 'manual')),
    status TEXT NOT NULL CHECK (status IN ('pending', 'running', 'succeeded', 'failed', 'interrupted')),
    stage TEXT NOT NULL CHECK (stage IN (
        'preparing',
        'fetching_user',
        'fetching_stars',
        'reconciling',
        'queueing_analysis',
        'completed',
        'failed'
    )),
    pages_fetched INTEGER NOT NULL DEFAULT 0,
    starred_seen INTEGER NOT NULL DEFAULT 0,
    repositories_upserted INTEGER NOT NULL DEFAULT 0,
    repositories_unstarred INTEGER NOT NULL DEFAULT 0,
    repositories_metadata_updated INTEGER NOT NULL DEFAULT 0,
    analysis_tasks_enqueued INTEGER NOT NULL DEFAULT 0,
    summary_json TEXT,
    error_message TEXT,
    started_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    finished_at TEXT,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
)"#,
r#"CREATE TABLE IF NOT EXISTS sync_run_changes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    sync_run_id INTEGER NOT NULL,
    repository_id INTEGER,
    github_id INTEGER NOT NULL,
    repository_full_name TEXT NOT NULL,
    change_kind TEXT NOT NULL CHECK (change_kind IN (
        'starred_added',
        'starred_removed',
        'metadata_updated'
    )),
    change_summary TEXT NOT NULL,
    before_json TEXT,
    after_json TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    FOREIGN KEY(sync_run_id) REFERENCES sync_runs(id) ON DELETE CASCADE
)"#,
r#"CREATE INDEX IF NOT EXISTS idx_sync_runs_status_id ON sync_runs(status, id)"#,
r#"CREATE INDEX IF NOT EXISTS idx_sync_run_changes_run_id ON sync_run_changes(sync_run_id)"#,
```

- [ ] **Step 4: Implement sync run storage module**

Create `src-tauri/src/storage/sync_runs.rs`:

```rust
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::error::{AppError, AppResult};

use super::Db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncTriggerSource {
    Startup,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncRunStatus {
    Running,
    Succeeded,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncRunStage {
    Preparing,
    FetchingUser,
    FetchingStars,
    Reconciling,
    QueueingAnalysis,
    Completed,
    Failed,
}

#[derive(Debug, Clone)]
pub struct NewSyncRun {
    pub trigger_source: SyncTriggerSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncChangeKind {
    StarredAdded,
    StarredRemoved,
    MetadataUpdated,
}

#[derive(Debug, Clone)]
pub struct NewSyncRunChange {
    pub sync_run_id: i64,
    pub repository_id: Option<i64>,
    pub github_id: i64,
    pub repository_full_name: String,
    pub change_kind: SyncChangeKind,
    pub change_summary: String,
    pub before_json: Option<Value>,
    pub after_json: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCenterSnapshot {
    pub current: Option<SyncRunPayload>,
    pub latest: Option<SyncRunPayload>,
    pub history: Vec<SyncRunPayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRunPayload {
    pub id: i64,
    pub trigger_source: String,
    pub status: String,
    pub stage: String,
    pub pages_fetched: i64,
    pub starred_seen: i64,
    pub repositories_upserted: i64,
    pub repositories_unstarred: i64,
    pub repositories_metadata_updated: i64,
    pub analysis_tasks_enqueued: i64,
    pub starred_added: i64,
    pub error_message: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub changes: Vec<SyncRunChangePayload>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncRunChangePayload {
    pub repository_id: Option<i64>,
    pub github_id: i64,
    pub repository_full_name: String,
    pub change_kind: String,
    pub change_summary: String,
}

pub fn sync_trigger_source_to_db_value(value: SyncTriggerSource) -> &'static str {
    match value {
        SyncTriggerSource::Startup => "startup",
        SyncTriggerSource::Manual => "manual",
    }
}

pub fn sync_stage_to_db_value(value: SyncRunStage) -> &'static str {
    match value {
        SyncRunStage::Preparing => "preparing",
        SyncRunStage::FetchingUser => "fetching_user",
        SyncRunStage::FetchingStars => "fetching_stars",
        SyncRunStage::Reconciling => "reconciling",
        SyncRunStage::QueueingAnalysis => "queueing_analysis",
        SyncRunStage::Completed => "completed",
        SyncRunStage::Failed => "failed",
    }
}

pub fn sync_change_kind_to_db_value(value: SyncChangeKind) -> &'static str {
    match value {
        SyncChangeKind::StarredAdded => "starred_added",
        SyncChangeKind::StarredRemoved => "starred_removed",
        SyncChangeKind::MetadataUpdated => "metadata_updated",
    }
}

impl Db {
    pub async fn create_sync_run(&self, input: NewSyncRun) -> AppResult<i64> {
        let result = sqlx::query(
            "INSERT INTO sync_runs (trigger_source, status, stage) VALUES (?1, 'running', 'preparing')",
        )
        .bind(sync_trigger_source_to_db_value(input.trigger_source))
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("create sync run: {err}")))?;
        Ok(result.last_insert_rowid())
    }

    pub async fn update_sync_run_progress(
        &self,
        run_id: i64,
        stage: SyncRunStage,
        pages_fetched: i64,
        starred_seen: i64,
        repositories_upserted: i64,
        repositories_unstarred: i64,
        repositories_metadata_updated: i64,
        analysis_tasks_enqueued: i64,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE sync_runs
            SET stage = ?2,
                pages_fetched = ?3,
                starred_seen = ?4,
                repositories_upserted = ?5,
                repositories_unstarred = ?6,
                repositories_metadata_updated = ?7,
                analysis_tasks_enqueued = ?8,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1 AND status = 'running'"#,
        )
        .bind(run_id)
        .bind(sync_stage_to_db_value(stage))
        .bind(pages_fetched)
        .bind(starred_seen)
        .bind(repositories_upserted)
        .bind(repositories_unstarred)
        .bind(repositories_metadata_updated)
        .bind(analysis_tasks_enqueued)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("update sync run {run_id}: {err}")))?;
        Ok(())
    }

    pub async fn insert_sync_run_change(&self, input: NewSyncRunChange) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO sync_run_changes (
                sync_run_id, repository_id, github_id, repository_full_name,
                change_kind, change_summary, before_json, after_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"#,
        )
        .bind(input.sync_run_id)
        .bind(input.repository_id)
        .bind(input.github_id)
        .bind(input.repository_full_name)
        .bind(sync_change_kind_to_db_value(input.change_kind))
        .bind(input.change_summary)
        .bind(input.before_json.map(|value| value.to_string()))
        .bind(input.after_json.map(|value| value.to_string()))
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("insert sync change: {err}")))?;
        Ok(())
    }

    pub async fn finish_sync_run_success(
        &self,
        run_id: i64,
        pages_fetched: i64,
        starred_seen: i64,
        repositories_upserted: i64,
        repositories_unstarred: i64,
        repositories_metadata_updated: i64,
        analysis_tasks_enqueued: i64,
    ) -> AppResult<()> {
        let starred_added = self.count_sync_changes(run_id, SyncChangeKind::StarredAdded).await?;
        let summary = json!({
            "pages_fetched": pages_fetched,
            "starred_seen": starred_seen,
            "repositories_upserted": repositories_upserted,
            "repositories_unstarred": repositories_unstarred,
            "repositories_metadata_updated": repositories_metadata_updated,
            "analysis_tasks_enqueued": analysis_tasks_enqueued,
            "starred_added": starred_added
        });
        sqlx::query(
            r#"UPDATE sync_runs
            SET status = 'succeeded',
                stage = 'completed',
                pages_fetched = ?2,
                starred_seen = ?3,
                repositories_upserted = ?4,
                repositories_unstarred = ?5,
                repositories_metadata_updated = ?6,
                analysis_tasks_enqueued = ?7,
                summary_json = ?8,
                finished_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1"#,
        )
        .bind(run_id)
        .bind(pages_fetched)
        .bind(starred_seen)
        .bind(repositories_upserted)
        .bind(repositories_unstarred)
        .bind(repositories_metadata_updated)
        .bind(analysis_tasks_enqueued)
        .bind(summary.to_string())
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("finish sync run {run_id}: {err}")))?;
        Ok(())
    }

    pub async fn finish_sync_run_failed(&self, run_id: i64, error: &str) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE sync_runs
            SET status = 'failed',
                stage = 'failed',
                error_message = ?2,
                finished_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1"#,
        )
        .bind(run_id)
        .bind(error)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("fail sync run {run_id}: {err}")))?;
        Ok(())
    }

    pub async fn recover_interrupted_sync_runs(&self) -> AppResult<u64> {
        let result = sqlx::query(
            r#"UPDATE sync_runs
            SET status = 'interrupted',
                stage = 'failed',
                error_message = 'Application stopped before sync completed',
                finished_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP
            WHERE status = 'running'"#,
        )
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("recover interrupted sync runs: {err}")))?;
        Ok(result.rows_affected())
    }

    pub async fn prune_sync_runs(&self, keep: i64) -> AppResult<()> {
        sqlx::query(
            r#"DELETE FROM sync_run_changes
            WHERE sync_run_id IN (
                SELECT id FROM sync_runs
                WHERE status != 'running'
                  AND id NOT IN (
                    SELECT id FROM sync_runs
                    WHERE status != 'running'
                    ORDER BY id DESC
                    LIMIT ?1
                  )
            )"#,
        )
        .bind(keep)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("prune sync changes: {err}")))?;

        sqlx::query(
            r#"DELETE FROM sync_runs
            WHERE status != 'running'
              AND id NOT IN (
                SELECT id FROM sync_runs
                WHERE status != 'running'
                ORDER BY id DESC
                LIMIT ?1
              )"#,
        )
        .bind(keep)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("prune sync runs: {err}")))?;
        Ok(())
    }

    async fn count_sync_changes(&self, run_id: i64, kind: SyncChangeKind) -> AppResult<i64> {
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM sync_run_changes WHERE sync_run_id = ?1 AND change_kind = ?2",
        )
        .bind(run_id)
        .bind(sync_change_kind_to_db_value(kind))
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count sync changes: {err}")))
    }

    pub async fn sync_center_snapshot(&self) -> AppResult<SyncCenterSnapshot> {
        let mut runs = load_sync_run_payloads(self, 100).await?;
        let current = runs.iter().find(|run| run.status == "running").cloned();
        let latest = runs
            .iter()
            .find(|run| run.status != "running")
            .cloned();
        for run in &mut runs {
            run.changes = load_sync_changes(self, run.id).await?;
        }
        Ok(SyncCenterSnapshot {
            current,
            latest,
            history: runs,
        })
    }
}

async fn load_sync_run_payloads(db: &Db, limit: i64) -> AppResult<Vec<SyncRunPayload>> {
    let rows = sqlx::query_as::<_, (
        i64, String, String, String, i64, i64, i64, i64, i64, i64, Option<String>, String, Option<String>
    )>(
        r#"SELECT id, trigger_source, status, stage, pages_fetched, starred_seen,
            repositories_upserted, repositories_unstarred, repositories_metadata_updated,
            analysis_tasks_enqueued, error_message,
            strftime('%Y-%m-%dT%H:%M:%SZ', started_at),
            strftime('%Y-%m-%dT%H:%M:%SZ', finished_at)
        FROM sync_runs
        ORDER BY id DESC
        LIMIT ?1"#,
    )
    .bind(limit)
    .fetch_all(db.pool())
    .await
    .map_err(|err| AppError::Storage(format!("load sync runs: {err}")))?;

    let mut payloads = Vec::with_capacity(rows.len());
    for row in rows {
        let starred_added = db.count_sync_changes(row.0, SyncChangeKind::StarredAdded).await?;
        payloads.push(SyncRunPayload {
            id: row.0,
            trigger_source: row.1,
            status: row.2,
            stage: row.3,
            pages_fetched: row.4,
            starred_seen: row.5,
            repositories_upserted: row.6,
            repositories_unstarred: row.7,
            repositories_metadata_updated: row.8,
            analysis_tasks_enqueued: row.9,
            starred_added,
            error_message: row.10,
            started_at: row.11,
            finished_at: row.12,
            changes: vec![],
        });
    }
    Ok(payloads)
}

async fn load_sync_changes(db: &Db, run_id: i64) -> AppResult<Vec<SyncRunChangePayload>> {
    sqlx::query_as::<_, (Option<i64>, i64, String, String, String)>(
        r#"SELECT repository_id, github_id, repository_full_name, change_kind, change_summary
        FROM sync_run_changes
        WHERE sync_run_id = ?1
        ORDER BY id ASC"#,
    )
    .bind(run_id)
    .fetch_all(db.pool())
    .await
    .map(|rows| {
        rows.into_iter()
            .map(|row| SyncRunChangePayload {
                repository_id: row.0,
                github_id: row.1,
                repository_full_name: row.2,
                change_kind: row.3,
                change_summary: row.4,
            })
            .collect()
    })
    .map_err(|err| AppError::Storage(format!("load sync changes: {err}")))
}
```

- [ ] **Step 5: Export module**

Modify `src-tauri/src/storage/mod.rs`:

```rust
pub mod sync_runs;

pub use sync_runs::{
    NewSyncRun, NewSyncRunChange, SyncCenterSnapshot, SyncChangeKind, SyncRunStage,
    SyncRunStatus, SyncTriggerSource,
};
```

- [ ] **Step 6: Run tests to verify persistence passes**

Run:

```powershell
cd src-tauri
cargo test --test sync_runs_tests
```

Expected: PASS.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/storage/migrations.rs src-tauri/src/storage/mod.rs src-tauri/src/storage/sync_runs.rs src-tauri/tests/sync_runs_tests.rs
git commit -m "feat: persist sync run history"
```

---

### Task 2: Add Diff-Aware Sync Core

**Files:**
- Modify: `src-tauri/src/github/sync.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Test: `src-tauri/tests/github_sync_tests.rs`

- [ ] **Step 1: Write failing sync diff test**

Add this test to `src-tauri/tests/github_sync_tests.rs`:

```rust
#[tokio::test]
async fn sync_starred_repositories_reports_added_removed_and_metadata_updated_changes() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token-123").await.unwrap();

    db.upsert_repository(sample_repository_input(account_id, 201, "octo", "existing"))
        .await
        .unwrap();
    db.upsert_repository(sample_repository_input(account_id, 202, "octo", "removed"))
        .await
        .unwrap();

    let server = MultiRequestServer::spawn(vec![
        ResponseSpec::json(200, json!({ "login": "octo" })),
        ResponseSpec::json(
            200,
            json!([
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 201,
                        "name": "existing",
                        "full_name": "octo/existing",
                        "owner": { "login": "octo", "type": "User" },
                        "description": "Updated description",
                        "language": "Rust",
                        "stargazers_count": 999,
                        "forks_count": 10,
                        "watchers_count": 999,
                        "html_url": "https://github.com/octo/existing",
                        "topics": ["desktop"]
                    }
                },
                {
                    "starred_at": "2026-04-01T10:00:00Z",
                    "repo": {
                        "id": 203,
                        "name": "new",
                        "full_name": "octo/new",
                        "owner": { "login": "octo", "type": "User" },
                        "description": "New repository",
                        "language": "TypeScript",
                        "stargazers_count": 5,
                        "forks_count": 1,
                        "watchers_count": 5,
                        "html_url": "https://github.com/octo/new",
                        "topics": ["ui"]
                    }
                }
            ]),
        ),
        ResponseSpec::json(200, json!([])),
    ]);
    let client = GitHubClient::with_base_url("token-123".to_string(), server.url());

    let result = sync_starred_repositories(&db, &client).await.unwrap();

    assert_eq!(result.repositories_added, 1);
    assert_eq!(result.repositories_unstarred, 1);
    assert_eq!(result.repositories_metadata_updated, 1);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cd src-tauri
cargo test --test github_sync_tests sync_starred_repositories_reports_added_removed_and_metadata_updated_changes
```

Expected: FAIL because `SyncStarsResult` does not expose `repositories_added` or `repositories_metadata_updated`.

- [ ] **Step 3: Add repository snapshot helper**

In `src-tauri/src/storage/repositories.rs`, add a compact snapshot type and loader:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositorySyncSnapshot {
    pub id: i64,
    pub github_id: i64,
    pub full_name: String,
    pub description: Option<String>,
    pub language: Option<String>,
    pub topics: Vec<String>,
    pub stargazers_count: i64,
    pub forks_count: i64,
    pub archived: Option<bool>,
    pub disabled: Option<bool>,
    pub default_branch: Option<String>,
}

impl Db {
    pub async fn active_repository_sync_snapshots(
        &self,
        account_id: i64,
    ) -> AppResult<std::collections::HashMap<i64, RepositorySyncSnapshot>> {
        let rows = sqlx::query_as::<_, (i64, i64, String, Option<String>, Option<String>, i64, i64, Option<bool>, Option<bool>, Option<String>)>(
            r#"SELECT id, github_id, full_name, description, language, stargazers_count,
                forks_count, archived, disabled, default_branch
            FROM repositories
            WHERE account_id = ?1 AND is_starred = 1"#,
        )
        .bind(account_id)
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load repository sync snapshots: {err}")))?;

        let mut snapshots = std::collections::HashMap::new();
        for row in rows {
            snapshots.insert(row.1, RepositorySyncSnapshot {
                id: row.0,
                github_id: row.1,
                full_name: row.2,
                description: row.3,
                language: row.4,
                topics: load_repository_topics_by_id(self.pool(), row.0).await?,
                stargazers_count: row.5,
                forks_count: row.6,
                archived: row.7,
                disabled: row.8,
                default_branch: row.9,
            });
        }
        Ok(snapshots)
    }
}
```

- [ ] **Step 4: Extend sync result**

In `src-tauri/src/github/sync.rs`, update `SyncStarsResult`:

```rust
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyncStarsResult {
    pub pages_fetched: u32,
    pub starred_seen: u64,
    pub repositories_upserted: u64,
    pub repositories_unstarred: u64,
    pub repositories_added: u64,
    pub repositories_metadata_updated: u64,
    pub analysis_tasks_enqueued: u64,
}
```

Update existing tests to assert `repositories_added` where needed.

- [ ] **Step 5: Compute diff counters**

In `sync_starred_repositories`, replace `previously_starred` with snapshots:

```rust
let previous_snapshots = db.active_repository_sync_snapshots(account_id).await?;
let previously_starred = previous_snapshots.keys().copied().collect::<HashSet<_>>();
let mut repositories_added = 0_u64;
let mut repositories_metadata_updated = 0_u64;
```

Inside the repository loop, before upsert, compute whether the repo is new or changed:

```rust
let was_known = previous_snapshots.get(&repository.id);
if was_known.is_none() {
    repositories_added += 1;
} else if repository_metadata_changed(was_known.unwrap(), &repository, &starred_repository.repo.topics) {
    repositories_metadata_updated += 1;
}
```

Add helper in `sync.rs`:

```rust
fn repository_metadata_changed(
    previous: &crate::storage::repositories::RepositorySyncSnapshot,
    current: &super::GitHubRepository,
    topics: &[String],
) -> bool {
    previous.full_name != current.full_name
        || previous.description != current.description
        || previous.language != current.language
        || previous.stargazers_count != current.stargazers_count
        || previous.forks_count != current.forks_count
        || previous.archived != current.archived
        || previous.disabled != current.disabled
        || previous.default_branch != current.default_branch
        || normalized_topic_set(&previous.topics) != normalized_topic_set(topics)
}

fn normalized_topic_set(topics: &[String]) -> std::collections::BTreeSet<String> {
    topics
        .iter()
        .map(|topic| topic.trim().to_ascii_lowercase())
        .filter(|topic| !topic.is_empty())
        .collect()
}
```

Return the new counters in `SyncStarsResult`.

- [ ] **Step 6: Run sync tests**

Run:

```powershell
cd src-tauri
cargo test --test github_sync_tests
```

Expected: PASS.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/github/sync.rs src-tauri/src/storage/repositories.rs src-tauri/tests/github_sync_tests.rs
git commit -m "feat: report sync repository differences"
```

---

### Task 3: Add Sync Supervisor and Commands

**Files:**
- Create: `src-tauri/src/github/supervisor.rs`
- Modify: `src-tauri/src/github/mod.rs`
- Modify: `src-tauri/src/app_state.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing command contract tests**

Add to `src-tauri/tests/command_contract_tests.rs`:

```rust
use startools_lib::commands::{SyncCenterPayload, SyncRequestPayload};

#[test]
fn sync_center_payload_serializes_expected_keys() {
    let payload = SyncCenterPayload {
        current: None,
        latest: None,
        history: vec![],
    };

    let json = serde_json::to_value(payload).unwrap();
    let keys: std::collections::BTreeSet<_> =
        json.as_object().unwrap().keys().map(String::as_str).collect();

    assert_eq!(keys, std::collections::BTreeSet::from(["current", "history", "latest"]));
}

#[test]
fn sync_request_payload_serializes_singleton_response() {
    let payload = SyncRequestPayload {
        accepted: false,
        current_run_id: Some(42),
        message: "Sync is already running".to_string(),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["accepted"], false);
    assert_eq!(json["current_run_id"], 42);
    assert_eq!(json["message"], "Sync is already running");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cd src-tauri
cargo test --test command_contract_tests sync_center_payload_serializes_expected_keys sync_request_payload_serializes_singleton_response
```

Expected: FAIL because the payload types are missing.

- [ ] **Step 3: Add payload exports**

In `src-tauri/src/commands.rs`, add:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCenterPayload {
    pub current: Option<crate::storage::sync_runs::SyncRunPayload>,
    pub latest: Option<crate::storage::sync_runs::SyncRunPayload>,
    pub history: Vec<crate::storage::sync_runs::SyncRunPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncRequestPayload {
    pub accepted: bool,
    pub current_run_id: Option<i64>,
    pub message: String,
}
```

Add helper:

```rust
pub async fn load_sync_center_payload(db: &Db) -> AppResult<SyncCenterPayload> {
    let snapshot = db.sync_center_snapshot().await?;
    Ok(SyncCenterPayload {
        current: snapshot.current,
        latest: snapshot.latest,
        history: snapshot.history,
    })
}
```

- [ ] **Step 4: Add supervisor**

Create `src-tauri/src/github/supervisor.rs`:

```rust
use std::sync::Arc;

use tokio::sync::Mutex;

use crate::{
    error::{AppError, AppResult},
    github::{sync_starred_repositories, GitHubClient},
    storage::{Db, NewSyncRun, SyncTriggerSource},
};

#[derive(Clone)]
pub struct SyncSupervisor {
    db: Db,
    state: Arc<Mutex<SyncSupervisorState>>,
}

#[derive(Debug, Default)]
struct SyncSupervisorState {
    current_run_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncRequestResult {
    pub accepted: bool,
    pub current_run_id: Option<i64>,
    pub message: String,
}

impl SyncSupervisor {
    pub fn new(db: Db) -> Self {
        Self {
            db,
            state: Arc::new(Mutex::new(SyncSupervisorState::default())),
        }
    }

    pub async fn recover_interrupted_runs(&self) -> AppResult<u64> {
        self.db.recover_interrupted_sync_runs().await
    }

    pub async fn request_sync(&self, trigger_source: SyncTriggerSource) -> AppResult<SyncRequestResult> {
        let mut state = self.state.lock().await;
        if let Some(run_id) = state.current_run_id {
            return Ok(SyncRequestResult {
                accepted: false,
                current_run_id: Some(run_id),
                message: "Sync is already running".to_string(),
            });
        }

        let settings = self
            .db
            .get_settings()
            .await?
            .ok_or_else(|| AppError::Config("GitHub is not configured".to_string()))?;
        let token = settings
            .github_token
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| AppError::Config("GitHub token is missing; sign in before syncing".to_string()))?
            .to_string();

        let run_id = self.db.create_sync_run(NewSyncRun { trigger_source }).await?;
        state.current_run_id = Some(run_id);
        drop(state);

        let db = self.db.clone();
        let supervisor = self.clone();
        tauri::async_runtime::spawn(async move {
            let client = GitHubClient::new(token);
            let result = sync_starred_repositories(&db, &client).await;
            match result {
                Ok(result) => {
                    let _ = db.finish_sync_run_success(
                        run_id,
                        result.pages_fetched as i64,
                        result.starred_seen as i64,
                        result.repositories_upserted as i64,
                        result.repositories_unstarred as i64,
                        result.repositories_metadata_updated as i64,
                        result.analysis_tasks_enqueued as i64,
                    ).await;
                    let _ = db.prune_sync_runs(100).await;
                }
                Err(error) => {
                    let _ = db.finish_sync_run_failed(run_id, &error.to_string()).await;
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
}
```

- [ ] **Step 5: Wire app state and startup**

Modify `src-tauri/src/app_state.rs`:

```rust
use crate::{github::SyncSupervisor, storage::Db};

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
    pub vector_db_path: String,
    pub sync_supervisor: SyncSupervisor,
}

impl AppState {
    pub fn new(db: Db, vector_db_path: impl Into<String>) -> Self {
        let sync_supervisor = SyncSupervisor::new(db.clone());
        Self {
            db,
            vector_db_path: vector_db_path.into(),
            sync_supervisor,
        }
    }
}
```

Modify `src-tauri/src/lib.rs` after `spawn_repository_task_worker(state.clone());`:

```rust
let startup_state = state.clone();
tauri::async_runtime::spawn(async move {
    if let Err(error) = startup_state.sync_supervisor.recover_interrupted_runs().await {
        eprintln!("recover sync runs failed: {error}");
    }
    if let Err(error) = startup_state
        .sync_supervisor
        .request_sync(storage::SyncTriggerSource::Startup)
        .await
    {
        eprintln!("startup sync request skipped: {error}");
    }
});
```

- [ ] **Step 6: Add commands**

In `src-tauri/src/commands.rs`, add:

```rust
#[tauri::command]
pub async fn get_sync_center(
    state: State<'_, AppState>,
) -> Result<SyncCenterPayload, CommandError> {
    load_sync_center_payload(&state.db)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load sync center"))
}

#[tauri::command]
pub async fn request_github_star_sync(
    state: State<'_, AppState>,
) -> Result<SyncRequestPayload, CommandError> {
    let result = state
        .sync_supervisor
        .request_sync(crate::storage::SyncTriggerSource::Manual)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to request GitHub sync"))?;
    Ok(SyncRequestPayload {
        accepted: result.accepted,
        current_run_id: result.current_run_id,
        message: result.message,
    })
}
```

Update `src-tauri/src/lib.rs` `invoke_handler` to include `get_sync_center` and `request_github_star_sync`.

- [ ] **Step 7: Run command tests**

Run:

```powershell
cd src-tauri
cargo test --test command_contract_tests sync_center_payload_serializes_expected_keys sync_request_payload_serializes_singleton_response
```

Expected: PASS.

- [ ] **Step 8: Run backend compile checks**

Run:

```powershell
cd src-tauri
cargo test --no-run
```

Expected: PASS compile.

- [ ] **Step 9: Commit**

```powershell
git add src-tauri/src/github/supervisor.rs src-tauri/src/github/mod.rs src-tauri/src/app_state.rs src-tauri/src/lib.rs src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add singleton sync supervisor"
```

---

### Task 4: Clean Task Center Semantics

**Files:**
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing backend task center test**

Add to `src-tauri/tests/command_contract_tests.rs`:

```rust
#[tokio::test]
async fn task_center_excludes_sync_tasks_and_includes_details() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 101, "octo", "repo"))
        .await
        .unwrap();

    db.enqueue_task(NewTask {
        kind: TaskKind::SyncStars,
        payload: serde_json::json!({ "source": "legacy" }),
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: serde_json::json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let payload = startools_lib::commands::get_task_center_payload(
        &db,
        startools_lib::commands::TaskCenterInput {
            filter: "all".to_string(),
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.items.len(), 1);
    assert_eq!(payload.items[0].task_kind, "analyze_repo");
    assert_eq!(payload.items[0].task_detail, "Analyzing repository summary");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cd src-tauri
cargo test --test command_contract_tests task_center_excludes_sync_tasks_and_includes_details
```

Expected: FAIL because `task_detail` is missing and sync tasks are included.

- [ ] **Step 3: Add task detail to storage row and payload**

In `src-tauri/src/storage/tasks.rs`, extend `TaskCenterRow`:

```rust
pub struct TaskCenterRow {
    pub task_id: i64,
    pub task_kind: String,
    pub task_label: String,
    pub task_detail: String,
    pub repository_id: Option<i64>,
    pub repository_full_name: Option<String>,
    pub status: String,
    pub updated_at: String,
    pub last_error: Option<String>,
}
```

Add:

```rust
fn task_detail_from_db_value(value: &str) -> String {
    match value {
        "analyze_repo" => "Analyzing repository summary".to_string(),
        "build_repo_vector_index" => "Building semantic index".to_string(),
        _ => "Processing task".to_string(),
    }
}
```

Change task center SQL filter to exclude sync and unsupported task kinds:

```rust
let base_clause = "t.kind IN ('analyze_repo', 'build_repo_vector_index')";
let status_clause = match filter {
    TaskCenterFilter::All => format!("WHERE {base_clause}"),
    TaskCenterFilter::Running => format!("WHERE {base_clause} AND t.status = 'running'"),
    TaskCenterFilter::Failed => format!("WHERE {base_clause} AND t.status = 'failed'"),
};
```

Map `task_detail`:

```rust
task_detail: task_detail_from_db_value(&task_kind),
```

In `src-tauri/src/commands.rs`, add `task_detail` to `TaskCenterItemPayload` and mapping.

- [ ] **Step 4: Update serialization test**

In `task_center_payload_serializes_expected_keys`, add `task_detail: "Analyzing repository summary".to_string()` and include `"task_detail"` in expected keys.

- [ ] **Step 5: Run tests**

Run:

```powershell
cd src-tauri
cargo test --test command_contract_tests task_center
```

Expected: PASS for task center contract tests.

- [ ] **Step 6: Commit**

```powershell
git add src-tauri/src/storage/tasks.rs src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "fix: separate analysis task center from sync"
```

---

### Task 5: Add Bounded Analysis Worker Concurrency

**Files:**
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/analysis_pipeline_tests.rs`

- [ ] **Step 1: Write failing concurrency test**

Add to `src-tauri/tests/analysis_pipeline_tests.rs`:

```rust
#[tokio::test]
async fn repository_task_worker_claims_multiple_supported_tasks_up_to_limit() {
    let db = Db::in_memory().await.unwrap();
    let first_repo = seed_repo(&db).await;
    let second_repo = seed_repo(&db).await;

    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: serde_json::json!({ "repository_id": first_repo }),
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: serde_json::json!({ "repository_id": second_repo }),
    })
    .await
    .unwrap();

    let tasks = startools_lib::tasks::runner::claim_next_repository_tasks_for_test(
        &db,
        &[TaskKind::AnalyzeRepo],
        2,
    )
    .await
    .unwrap();

    assert_eq!(tasks.len(), 2);
    assert_ne!(tasks[0].id, tasks[1].id);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cd src-tauri
cargo test --test analysis_pipeline_tests repository_task_worker_claims_multiple_supported_tasks_up_to_limit
```

Expected: FAIL because `claim_next_repository_tasks_for_test` does not exist.

- [ ] **Step 3: Add claim helper and concurrency constants**

In `src-tauri/src/tasks/runner.rs`, add:

```rust
const REPOSITORY_TASK_CONCURRENCY: usize = 2;

#[cfg(test)]
pub async fn claim_next_repository_tasks_for_test(
    db: &Db,
    supported_kinds: &[TaskKind],
    limit: usize,
) -> AppResult<Vec<StoredTask>> {
    claim_next_repository_tasks(db, supported_kinds, limit).await
}

async fn claim_next_repository_tasks(
    db: &Db,
    supported_kinds: &[TaskKind],
    limit: usize,
) -> AppResult<Vec<StoredTask>> {
    let mut tasks = Vec::with_capacity(limit);
    for _ in 0..limit {
        let Some(task) = db.claim_next_task_of_kinds(supported_kinds).await? else {
            break;
        };
        tasks.push(task);
    }
    Ok(tasks)
}
```

- [ ] **Step 4: Process batches concurrently**

Refactor `run_next_repository_task` into a single-task helper:

```rust
async fn run_claimed_repository_task(
    db: &Db,
    analyzer: Option<&dyn RepoAnalyzer>,
    vector_store: Option<&dyn VectorStore>,
    task: StoredTask,
) -> AppResult<TaskRunOutcome> {
    let result = match task.kind {
        TaskKind::AnalyzeRepo => {
            let analyzer = analyzer.ok_or_else(|| {
                AppError::Config("repository analyzer is unavailable for AnalyzeRepo tasks".to_string())
            })?;
            let repository_id = repository_id_from_task(&task)?;
            analyze_repository(db, analyzer, repository_id).await
        }
        TaskKind::BuildRepoVectorIndex => {
            let vector_store = vector_store.ok_or_else(|| {
                AppError::Config("vector store is unavailable for BuildRepoVectorIndex tasks".to_string())
            })?;
            let repository_id = repository_id_from_task(&task)?;
            build_repository_vector_index(db, vector_store, repository_id).await
        }
        other => Err(AppError::Storage(format!(
            "run_claimed_repository_task does not support task kind {:?}",
            other
        ))),
    };

    match result {
        Ok(()) => {
            db.mark_task_succeeded(task.id).await?;
            Ok(TaskRunOutcome {
                task_id: task.id,
                kind: task.kind,
                status: TaskStatus::Succeeded,
                error: None,
            })
        }
        Err(error) => {
            let message = error.to_string();
            db.mark_task_failed(task.id, &message).await?;
            Ok(TaskRunOutcome {
                task_id: task.id,
                kind: task.kind,
                status: TaskStatus::Failed,
                error: Some(message),
            })
        }
    }
}
```

Then make the worker claim up to `REPOSITORY_TASK_CONCURRENCY` per loop and run them with `futures_util::future::join_all` or a simple `tokio::spawn` collection. Use `Arc<dyn VectorStore>` already present in the function to avoid lifetime issues. If analyzer is not cloneable, keep `AnalyzeRepo` serial in this task and use concurrency only for vector index tasks; then update the test to target `BuildRepoVectorIndex`.

- [ ] **Step 5: Run task tests**

Run:

```powershell
cd src-tauri
cargo test --test analysis_pipeline_tests
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add src-tauri/src/tasks/runner.rs src-tauri/tests/analysis_pipeline_tests.rs
git commit -m "feat: run repository tasks with bounded concurrency"
```

---

### Task 6: Add Frontend Sync Types and API

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Test: TypeScript build in later task

- [ ] **Step 1: Add frontend sync types**

In `frontend/src/types.ts`, add:

```ts
export type SyncTriggerSource = "startup" | "manual";
export type SyncRunStatus = "pending" | "running" | "succeeded" | "failed" | "interrupted";
export type SyncRunStage =
  | "preparing"
  | "fetching_user"
  | "fetching_stars"
  | "reconciling"
  | "queueing_analysis"
  | "completed"
  | "failed";

export interface SyncRunChange {
  repository_id: number | null;
  github_id: number;
  repository_full_name: string;
  change_kind: "starred_added" | "starred_removed" | "metadata_updated";
  change_summary: string;
}

export interface SyncRun {
  id: number;
  trigger_source: SyncTriggerSource;
  status: SyncRunStatus;
  stage: SyncRunStage;
  pages_fetched: number;
  starred_seen: number;
  repositories_upserted: number;
  repositories_unstarred: number;
  repositories_metadata_updated: number;
  analysis_tasks_enqueued: number;
  starred_added: number;
  error_message: string | null;
  started_at: string;
  finished_at: string | null;
  changes: SyncRunChange[];
}

export interface SyncCenterPayload {
  current: SyncRun | null;
  latest: SyncRun | null;
  history: SyncRun[];
}

export interface SyncRequestPayload {
  accepted: boolean;
  current_run_id: number | null;
  message: string;
}
```

Add `task_detail: string` to `TaskCenterItem`.

Add AI Finder fields for Task 11:

```ts
export interface AiFinderPayload {
  search_mode: string;
  candidates: AiFinderCandidate[];
  query_expansion_used?: boolean;
  expanded_query?: string | null;
}
```

- [ ] **Step 2: Add API wrappers**

In `frontend/src/lib/api.ts`, add imports and functions:

```ts
import type { SyncCenterPayload, SyncRequestPayload } from "../types";

export function getSyncCenter(): Promise<SyncCenterPayload> {
  return invoke<SyncCenterPayload>("get_sync_center");
}

export function requestGitHubStarSync(): Promise<SyncRequestPayload> {
  return invoke<SyncRequestPayload>("request_github_star_sync");
}
```

Keep `syncGitHubStars()` temporarily for existing tests, but change callers in Task 9.

- [ ] **Step 3: Run TypeScript check**

Run:

```powershell
cd frontend
npm run build
```

Expected: FAIL until call sites include the new `task_detail` and AI Finder optional fields. This is acceptable at this stage because the next frontend tasks update consumers.

- [ ] **Step 4: Commit only if build still passes**

If the build passes because optional fields do not break consumers, commit:

```powershell
git add frontend/src/types.ts frontend/src/lib/api.ts
git commit -m "feat: add frontend sync API types"
```

If the build fails, do not commit yet. Carry these edits into Task 7 and commit after the first frontend component passes.

---

### Task 7: Build SyncCenter Component

**Files:**
- Create: `frontend/src/components/SyncCenter.tsx`
- Create: `frontend/src/__tests__/sync-center.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write failing component tests**

Create `frontend/src/__tests__/sync-center.test.tsx`:

```tsx
import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { SyncCenter } from "../components/SyncCenter";
import i18n from "../i18n";
import type { SyncCenterPayload } from "../types";

const payload: SyncCenterPayload = {
  current: {
    id: 10,
    trigger_source: "manual",
    status: "running",
    stage: "fetching_stars",
    pages_fetched: 3,
    starred_seen: 220,
    repositories_upserted: 200,
    repositories_unstarred: 0,
    repositories_metadata_updated: 4,
    analysis_tasks_enqueued: 0,
    starred_added: 0,
    error_message: null,
    started_at: "2026-04-22T08:00:00Z",
    finished_at: null,
    changes: [],
  },
  latest: {
    id: 9,
    trigger_source: "startup",
    status: "succeeded",
    stage: "completed",
    pages_fetched: 8,
    starred_seen: 701,
    repositories_upserted: 701,
    repositories_unstarred: 2,
    repositories_metadata_updated: 12,
    analysis_tasks_enqueued: 3,
    starred_added: 5,
    error_message: null,
    started_at: "2026-04-22T07:00:00Z",
    finished_at: "2026-04-22T07:01:00Z",
    changes: [
      {
        repository_id: 42,
        github_id: 101,
        repository_full_name: "tauri-apps/tauri",
        change_kind: "starred_added",
        change_summary: "Newly starred repository",
      },
    ],
  },
  history: [],
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => cleanup());

test("renders running sync state and disables sync button", () => {
  render(<SyncCenter payload={payload} isLoading={false} errorMessage={null} onRequestSync={vi.fn()} />);

  expect(screen.getByRole("heading", { name: "Sync Center" })).toBeInTheDocument();
  expect(screen.getByText("Syncing")).toBeInTheDocument();
  expect(screen.getByText("Fetching starred repositories")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Syncing" })).toBeDisabled();
  expect(screen.getByText("Pages fetched")).toBeInTheDocument();
  expect(screen.getByText("3")).toBeInTheDocument();
});

test("renders latest sync result and expandable changes", async () => {
  const user = userEvent.setup();
  render(<SyncCenter payload={{ ...payload, current: null, history: [payload.latest!] }} isLoading={false} errorMessage={null} onRequestSync={vi.fn()} />);

  expect(screen.getByRole("button", { name: "Sync Now" })).toBeEnabled();
  expect(screen.getByText("New Starred")).toBeInTheDocument();
  expect(screen.getByText("5")).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: /Show details/i }));

  const details = screen.getByRole("region", { name: /Sync details/i });
  expect(within(details).getByText("tauri-apps/tauri")).toBeInTheDocument();
  expect(within(details).getByText("Newly starred repository")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cd frontend
npm test -- sync-center.test.tsx
```

Expected: FAIL because `SyncCenter` is missing.

- [ ] **Step 3: Add i18n strings**

In `frontend/src/i18n/resources.ts`, add English keys:

```ts
sync: {
  title: "Sync Center",
  running: "Syncing",
  idle: "Idle",
  syncNow: "Sync Now",
  singletonNotice: "GitHub Star sync is single-instance. A new sync can start after the current one finishes.",
  current: "Current Sync",
  latest: "Latest Result",
  history: "Sync History",
  showDetails: "Show details",
  hideDetails: "Hide details",
  detailsRegion: "Sync details",
  metrics: {
    pages: "Pages fetched",
    seen: "Stars seen",
    upserted: "Repositories written",
    added: "New Starred",
    removed: "Unstarred",
    updated: "Metadata updated",
    enqueued: "Analysis tasks queued",
  },
  stages: {
    preparing: "Preparing",
    fetching_user: "Checking GitHub account",
    fetching_stars: "Fetching starred repositories",
    reconciling: "Reconciling local database",
    queueing_analysis: "Queueing analysis tasks",
    completed: "Completed",
    failed: "Failed",
  },
  changes: {
    starred_added: "New Star",
    starred_removed: "Unstarred",
    metadata_updated: "Metadata Updated",
  },
}
```

Add Simplified Chinese equivalents under the existing zh resources.

- [ ] **Step 4: Implement component**

Create `frontend/src/components/SyncCenter.tsx`:

```tsx
import { ChevronDown, ChevronUp, RefreshCw } from "lucide-react";
import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { SyncCenterPayload, SyncRun } from "../types";

interface SyncCenterProps {
  payload: SyncCenterPayload | null;
  isLoading: boolean;
  errorMessage: string | null;
  onRequestSync: () => void;
}

export function SyncCenter({ payload, isLoading, errorMessage, onRequestSync }: SyncCenterProps) {
  const { t } = useTranslation();
  const current = payload?.current ?? null;
  const latest = payload?.latest ?? null;
  const history = payload?.history ?? [];
  const isRunning = current?.status === "running";

  return (
    <section className="grid gap-4 rounded-md border bg-card p-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold">{t("sync.title")}</h2>
          <p className="mt-1 text-sm text-muted-foreground">{t("sync.singletonNotice")}</p>
        </div>
        <button
          className="inline-flex min-h-9 items-center gap-2 rounded-md border bg-background px-3 text-sm font-medium disabled:cursor-not-allowed disabled:opacity-60"
          disabled={isRunning || isLoading}
          onClick={onRequestSync}
          type="button"
        >
          <RefreshCw className={`h-4 w-4 ${isRunning ? "animate-spin" : ""}`} />
          <span>{isRunning ? t("sync.running") : t("sync.syncNow")}</span>
        </button>
      </div>

      {errorMessage ? <p className="text-sm text-destructive">{errorMessage}</p> : null}
      {isLoading && !payload ? <p className="text-sm text-muted-foreground">{t("tasks.loading")}</p> : null}

      {current ? <SyncRunSummary title={t("sync.current")} run={current} emphasizeRunning /> : null}
      {latest ? <SyncRunSummary title={t("sync.latest")} run={latest} /> : null}

      <div className="grid gap-2">
        <h3 className="text-sm font-medium">{t("sync.history")}</h3>
        {history.length > 0 ? history.map((run) => <SyncHistoryRow key={run.id} run={run} />) : null}
      </div>
    </section>
  );
}

function SyncRunSummary({
  title,
  run,
  emphasizeRunning = false,
}: {
  title: string;
  run: SyncRun;
  emphasizeRunning?: boolean;
}) {
  const { t } = useTranslation();
  return (
    <section className="grid gap-3 rounded-md border bg-background/70 p-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h3 className="text-sm font-medium">{title}</h3>
        <span className="rounded-full border px-2 py-1 text-xs">
          {emphasizeRunning ? t("sync.running") : run.status}
        </span>
      </div>
      <p className="text-sm text-muted-foreground">{t(`sync.stages.${run.stage}`)}</p>
      <MetricGrid run={run} />
      {run.error_message ? <p className="text-sm text-destructive">{run.error_message}</p> : null}
    </section>
  );
}

function MetricGrid({ run }: { run: SyncRun }) {
  const { t } = useTranslation();
  const metrics = [
    [t("sync.metrics.pages"), run.pages_fetched],
    [t("sync.metrics.seen"), run.starred_seen],
    [t("sync.metrics.upserted"), run.repositories_upserted],
    [t("sync.metrics.added"), run.starred_added],
    [t("sync.metrics.removed"), run.repositories_unstarred],
    [t("sync.metrics.updated"), run.repositories_metadata_updated],
    [t("sync.metrics.enqueued"), run.analysis_tasks_enqueued],
  ];
  return (
    <dl className="grid gap-2 sm:grid-cols-2 xl:grid-cols-7">
      {metrics.map(([label, value]) => (
        <div className="rounded border bg-card px-2 py-1" key={label}>
          <dt className="text-xs text-muted-foreground">{label}</dt>
          <dd className="text-sm font-semibold">{value}</dd>
        </div>
      ))}
    </dl>
  );
}

function SyncHistoryRow({ run }: { run: SyncRun }) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <article className="rounded-md border bg-background/70 p-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="text-sm">
          <span className="font-medium">{run.started_at}</span>
          <span className="ml-2 text-muted-foreground">{run.status}</span>
        </div>
        <button
          className="inline-flex min-h-8 items-center gap-1 rounded-md border px-2 text-xs"
          onClick={() => setOpen((value) => !value)}
          type="button"
        >
          {open ? <ChevronUp className="h-3.5 w-3.5" /> : <ChevronDown className="h-3.5 w-3.5" />}
          <span>{open ? t("sync.hideDetails") : t("sync.showDetails")}</span>
        </button>
      </div>
      {open ? (
        <div aria-label={t("sync.detailsRegion")} className="mt-3 grid gap-2" role="region">
          <MetricGrid run={run} />
          {run.changes.map((change) => (
            <div className="grid gap-1 rounded border px-2 py-2 text-sm" key={`${run.id}-${change.github_id}-${change.change_kind}`}>
              <span className="font-medium">{change.repository_full_name}</span>
              <span className="text-muted-foreground">{t(`sync.changes.${change.change_kind}`)} - {change.change_summary}</span>
            </div>
          ))}
        </div>
      ) : null}
    </article>
  );
}
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cd frontend
npm test -- sync-center.test.tsx
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/components/SyncCenter.tsx frontend/src/__tests__/sync-center.test.tsx frontend/src/i18n/resources.ts frontend/src/types.ts frontend/src/lib/api.ts
git commit -m "feat: add sync center component"
```

---

### Task 8: Integrate Sync Center, Polling, and Full-Width Layout

**Files:**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`

- [ ] **Step 1: Write failing App tests**

Add to `frontend/src/App.test.tsx`:

```tsx
it("renders sync center above task center and stretches workspace content", async () => {
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue(connectedSettings);
  apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
  apiMocks.getSyncCenter.mockResolvedValue({
    current: null,
    latest: null,
    history: [],
  });

  render(<App />);
  await screen.findByRole("heading", { name: "Sync Center" });

  const toolbar = screen.getByRole("banner", { name: "Workspace toolbar" });
  expect(toolbar.firstElementChild?.className ?? "").not.toContain("max-w-7xl");
  const workspace = screen.getByRole("region", { name: "Workspace content" });
  expect(workspace.firstElementChild?.className ?? "").not.toContain("max-w-7xl");
});

it("requests manual sync through sync supervisor and refreshes sync center", async () => {
  const user = userEvent.setup();
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue(connectedSettings);
  apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
  apiMocks.getSyncCenter.mockResolvedValue({
    current: null,
    latest: null,
    history: [],
  });
  apiMocks.requestGitHubStarSync.mockResolvedValue({
    accepted: true,
    current_run_id: 10,
    message: "Sync started",
  });

  render(<App />);

  await user.click(await screen.findByRole("button", { name: "Sync Now" }));

  await waitFor(() => expect(apiMocks.requestGitHubStarSync).toHaveBeenCalledTimes(1));
  await waitFor(() => expect(apiMocks.getSyncCenter).toHaveBeenCalledTimes(2));
});
```

Update API mocks at the top of `App.test.tsx`:

```ts
getSyncCenter: vi.fn(),
requestGitHubStarSync: vi.fn(),
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cd frontend
npm test -- App.test.tsx
```

Expected: FAIL because `App` does not use `SyncCenter` or new API functions.

- [ ] **Step 3: Integrate state and loaders**

In `frontend/src/App.tsx`, import:

```ts
import { SyncCenter } from "./components/SyncCenter";
import { getSyncCenter, requestGitHubStarSync } from "./lib/api";
import type { SyncCenterPayload } from "./types";
```

Add state:

```ts
const [syncCenterPayload, setSyncCenterPayload] = useState<SyncCenterPayload | null>(null);
const [isSyncCenterLoading, setIsSyncCenterLoading] = useState(false);
const [syncCenterErrorMessage, setSyncCenterErrorMessage] = useState<string | null>(null);
```

Add loader:

```ts
async function refreshSyncCenter() {
  if (!tauriRuntime) {
    return;
  }
  const payload = await getSyncCenter();
  setSyncCenterPayload(payload);
}
```

Add initial and polling effect:

```ts
useEffect(() => {
  if (!tauriRuntime) {
    return;
  }

  let cancelled = false;
  let timer: ReturnType<typeof window.setTimeout> | null = null;

  async function load() {
    setIsSyncCenterLoading(true);
    setSyncCenterErrorMessage(null);
    try {
      const payload = await getSyncCenter();
      if (cancelled) {
        return;
      }
      setSyncCenterPayload(payload);
      if (payload.current?.status === "running") {
        timer = window.setTimeout(load, 2000);
      }
    } catch (error) {
      if (!cancelled) {
        setSyncCenterErrorMessage(getErrorMessage(error));
      }
    } finally {
      if (!cancelled) {
        setIsSyncCenterLoading(false);
      }
    }
  }

  void load();

  return () => {
    cancelled = true;
    if (timer) {
      window.clearTimeout(timer);
    }
  };
}, [tauriRuntime]);
```

- [ ] **Step 4: Replace manual sync handler**

In `handleSyncStars`, replace `syncGitHubStars()` with:

```ts
const result = await requestGitHubStarSync();
await Promise.all([refreshLocalState(), refreshSyncCenter()]);
setCurrentStage({ key: result.accepted ? "app.githubSyncStarted" : "app.githubSyncAlreadyRunning" });
setStatusMessage(result.message);
reloadBrowseResultsIfActive();
```

Keep `isSyncing` derived from `syncCenterPayload?.current?.status === "running"` for disabling the toolbar sync action.

- [ ] **Step 5: Update layout**

In `frontend/src/App.tsx`, change:

```tsx
<div className="mx-auto grid w-full max-w-7xl gap-3 px-4 py-3 lg:px-6">
```

to:

```tsx
<div className="grid w-full gap-3 px-4 py-3 lg:px-6">
```

Change:

```tsx
<div className="mx-auto grid max-w-7xl gap-6">
```

to:

```tsx
<div className="grid w-full gap-6">
```

Render sync center above content:

```tsx
<SyncCenter
  payload={syncCenterPayload}
  isLoading={isSyncCenterLoading}
  errorMessage={syncCenterErrorMessage}
  onRequestSync={handleSyncStars}
/>
```

- [ ] **Step 6: Run App tests**

Run:

```powershell
cd frontend
npm test -- App.test.tsx
```

Expected: PASS.

- [ ] **Step 7: Commit**

```powershell
git add frontend/src/App.tsx frontend/src/App.test.tsx frontend/src/components/WorkspaceToolbarStatus.tsx
git commit -m "feat: integrate sync center workspace"
```

---

### Task 9: Update Task Center Frontend Details

**Files:**
- Modify: `frontend/src/components/TaskCenterPage.tsx`
- Modify: `frontend/src/__tests__/task-center-page.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Update failing tests**

In `frontend/src/__tests__/task-center-page.test.tsx`, add `task_detail` to fixture items and assert:

```tsx
expect(screen.getByText("Analyze Repository")).toBeInTheDocument();
expect(screen.getByText("Analyzing repository summary")).toBeInTheDocument();
expect(screen.getByText("Task Type")).toBeInTheDocument();
expect(screen.getByText("Details")).toBeInTheDocument();
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cd frontend
npm test -- task-center-page.test.tsx
```

Expected: FAIL because details column is not rendered.

- [ ] **Step 3: Add columns**

In `TaskCenterPage.tsx`, change table headers to:

```tsx
<Th className="min-w-[220px]">{t("tasks.task")}</Th>
<Th className="min-w-[160px]">{t("tasks.type")}</Th>
<Th className="min-w-[140px]">{t("tasks.status")}</Th>
<Th className="min-w-[240px]">{t("tasks.details")}</Th>
<Th className="min-w-[180px]">{t("tasks.updatedAt")}</Th>
<Th className="min-w-[320px]">{t("tasks.lastError")}</Th>
```

Render row detail:

```tsx
<Td className="min-w-[160px]">{item.task_label}</Td>
<Td className="min-w-[240px]">
  <span className="text-muted-foreground">{item.task_detail}</span>
</Td>
```

Keep repository full name under the task column.

- [ ] **Step 4: Add translations**

Add:

```ts
type: "Task Type",
details: "Details",
```

and Simplified Chinese equivalents:

```ts
type: "任务类型",
details: "详情",
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cd frontend
npm test -- task-center-page.test.tsx
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/components/TaskCenterPage.tsx frontend/src/__tests__/task-center-page.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: clarify analysis task details"
```

---

### Task 10: Replace Topic Wall with Searchable Topic Picker

**Files:**
- Modify: `frontend/src/components/RepositoryFilters.tsx`
- Modify: `frontend/src/components/RepositoryBrowser.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write failing topic picker test**

In `frontend/src/components/RepositoryBrowser.test.tsx`, add:

```tsx
test("uses searchable topic filter instead of rendering every topic by default", async () => {
  const user = userEvent.setup();
  const onInputChange = vi.fn();
  const repositories = [
    ...sampleRepositories,
    {
      ...sampleRepositories[0],
      id: 3,
      full_name: "octo/large-topic-set",
      topics: ["database", "desktop", "graphics", "machine-learning", "rust"],
    },
  ];

  render(
    <RepositoryBrowser
      repositories={repositories}
      total={repositories.length}
      onInputChange={onInputChange}
      onOpenRepository={vi.fn()}
    />,
  );

  expect(screen.queryByRole("button", { name: /machine-learning/i })).not.toBeInTheDocument();

  await user.type(screen.getByRole("searchbox", { name: "Search topics" }), "machine");
  await user.click(screen.getByRole("button", { name: "machine-learning" }));

  expect(onInputChange).toHaveBeenLastCalledWith(expect.objectContaining({
    topics: ["machine-learning"],
  }));
  expect(screen.getByRole("button", { name: "Remove topic machine-learning" })).toBeInTheDocument();
});
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cd frontend
npm test -- RepositoryBrowser.test.tsx
```

Expected: FAIL because all topic buttons render by default and no topic searchbox exists.

- [ ] **Step 3: Add translations**

Add:

```ts
topicSearch: "Search topics",
topicSearchPlaceholder: "Type to find topics",
topicMatches: "Matching topics",
```

and Chinese equivalents.

- [ ] **Step 4: Implement searchable topic group**

In `RepositoryFilters.tsx`, import `useMemo` and `useState`:

```ts
import { useMemo, useState } from "react";
```

Replace the topic `FilterChipGroup` with:

```tsx
<SearchableTopicFilter
  emptyLabel={t("browse.filters.noTopics")}
  label={t("browse.filters.topics")}
  options={availableTopics}
  selectedOptions={selectedTopics}
  onToggle={onToggleTopic}
/>
```

Add component:

```tsx
function SearchableTopicFilter({
  emptyLabel,
  label,
  options,
  selectedOptions,
  onToggle,
}: {
  emptyLabel: string;
  label: string;
  options: string[];
  selectedOptions: string[];
  onToggle: (value: string) => void;
}) {
  const { t } = useTranslation();
  const [query, setQuery] = useState("");
  const normalizedQuery = query.trim().toLowerCase();
  const matches = useMemo(() => {
    if (!normalizedQuery) {
      return [];
    }
    return options
      .filter((option) => option.toLowerCase().includes(normalizedQuery))
      .slice(0, 20);
  }, [normalizedQuery, options]);

  return (
    <div className="grid gap-2">
      <p className="text-sm text-muted-foreground">{label}</p>
      <input
        aria-label={t("browse.filters.topicSearch")}
        className="min-h-10 rounded-md border bg-background px-3 text-sm"
        onChange={(event) => setQuery(event.target.value)}
        placeholder={t("browse.filters.topicSearchPlaceholder")}
        type="search"
        value={query}
      />
      {selectedOptions.length > 0 ? (
        <div className="flex flex-wrap gap-2">
          {selectedOptions.map((option) => (
            <button
              aria-pressed="true"
              className={`${chipClassName} ${activeChipClassName}`}
              key={option}
              onClick={() => onToggle(option)}
              type="button"
            >
              <CheckCircle2 className="mr-1 h-3.5 w-3.5" />
              <span>{option}</span>
              <X className="ml-1 h-3.5 w-3.5" />
            </button>
          ))}
        </div>
      ) : null}
      {normalizedQuery ? (
        matches.length > 0 ? (
          <div className="flex flex-wrap gap-2" aria-label={t("browse.filters.topicMatches")}>
            {matches.map((option) => {
              const selected = selectedOptions.includes(option);
              return (
                <button
                  aria-pressed={selected}
                  className={`${chipClassName} ${selected ? activeChipClassName : ""}`}
                  key={option}
                  onClick={() => onToggle(option)}
                  type="button"
                >
                  {selected ? <CheckCircle2 className="mr-1 h-3.5 w-3.5" /> : <CircleDashed className="mr-1 h-3.5 w-3.5" />}
                  <span>{option}</span>
                </button>
              );
            })}
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">{emptyLabel}</p>
        )
      ) : null}
    </div>
  );
}
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cd frontend
npm test -- RepositoryBrowser.test.tsx
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/components/RepositoryFilters.tsx frontend/src/components/RepositoryBrowser.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: make topic filters searchable"
```

---

### Task 11: Add Chinese AI Finder Expansion Fallback

**Files:**
- Modify: `src-tauri/src/search/ai_finder.rs`
- Modify: `src-tauri/tests/ai_finder_tests.rs`
- Modify: `frontend/src/types.ts`

- [ ] **Step 1: Write failing backend test**

Add to `src-tauri/tests/ai_finder_tests.rs`:

```rust
#[derive(Clone, Default)]
struct QueryCapturingVectorStore {
    queries: Arc<Mutex<Vec<String>>>,
    hits_by_query: std::collections::HashMap<String, Vec<VectorSearchHit>>,
}

#[async_trait]
impl VectorStore for QueryCapturingVectorStore {
    async fn upsert_text(&self, _input: VectorUpsert) -> AppResult<()> {
        Ok(())
    }

    async fn search(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        self.queries.lock().unwrap().push(query.to_string());
        Ok(self
            .hits_by_query
            .get(query)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .take(limit)
            .collect())
    }
}

#[tokio::test]
async fn chinese_ai_finder_uses_english_expansion_when_direct_results_are_empty() {
    let db = seeded_db().await;
    let account = db.current_account().await.unwrap().unwrap();
    let repositories = db
        .list_repositories(account.id, &RepositoryListInput::default())
        .await
        .unwrap();
    let frameworkless_repository_id = repositories
        .iter()
        .find(|repository| repository.full_name == "octo/frameworkless-ui")
        .map(|repository| repository.id)
        .unwrap();

    let expanded_query = "framework agnostic ui primitives components";
    let mut hits_by_query = std::collections::HashMap::new();
    hits_by_query.insert(
        expanded_query.to_string(),
        vec![VectorSearchHit {
            vector_doc_id: format!("repository:{frameworkless_repository_id}:repo_analysis_summary"),
            score: Some(0.91),
        }],
    );
    let vector_store = QueryCapturingVectorStore {
        queries: Arc::new(Mutex::new(Vec::new())),
        hits_by_query,
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "无框架 UI 组件".to_string(),
            clarification_answer: None,
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(payload.candidates[0].full_name, "octo/frameworkless-ui");
    assert_eq!(payload.query_expansion_used, true);
    assert_eq!(payload.expanded_query.as_deref(), Some(expanded_query));

    let queries = vector_store.queries.lock().unwrap();
    assert_eq!(queries[0], "无框架 UI 组件");
    assert_eq!(queries[1], expanded_query);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cd src-tauri
cargo test --test ai_finder_tests chinese_ai_finder_uses_english_expansion_when_direct_results_are_empty
```

Expected: FAIL because fallback fields and expansion logic are missing.

- [ ] **Step 3: Extend payload**

In `src-tauri/src/search/ai_finder.rs`, update `AiFinderPayload`:

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AiFinderPayload {
    pub search_mode: String,
    pub candidates: Vec<AiFinderCandidatePayload>,
    #[serde(default)]
    pub query_expansion_used: bool,
    #[serde(default)]
    pub expanded_query: Option<String>,
}
```

Update all `AiFinderPayload` constructors with `query_expansion_used: false` and `expanded_query: None`.

- [ ] **Step 4: Add expansion helpers**

In `ai_finder.rs`, add:

```rust
fn contains_cjk(value: &str) -> bool {
    value.chars().any(|ch| {
        ('\u{4e00}'..='\u{9fff}').contains(&ch)
            || ('\u{3400}'..='\u{4dbf}').contains(&ch)
    })
}

fn english_expansion_for_query(query: &str) -> Option<String> {
    if !contains_cjk(query) {
        return None;
    }

    let mut terms = Vec::<&str>::new();
    if query.contains("框架") {
        terms.push("framework");
    }
    if query.contains("无框架") || query.contains("框架无关") {
        terms.push("framework agnostic");
    }
    if query.contains("组件") {
        terms.push("components");
    }
    if query.to_ascii_lowercase().contains("ui") || query.contains("界面") {
        terms.push("ui");
    }
    if query.contains("桌面") {
        terms.push("desktop application");
    }
    if query.to_ascii_lowercase().contains("rust") {
        terms.push("rust");
    }
    if terms.is_empty() {
        return None;
    }

    let mut unique = terms.join(" ");
    unique = unique.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(unique)
}
```

This deterministic helper is intentionally small. Future AI-powered query rewrite can replace it after tests lock the behavior.

- [ ] **Step 5: Run fallback retrieval**

In `run_ai_finder_payload_with_vector_store`, after direct candidates are ranked:

```rust
let mut query_expansion_used = false;
let mut expanded_query = None;
let mut candidates = rank_candidates(&rows, query, &semantic_matches);

if candidates.is_empty() {
    if let (Some(vector_store), Some(expansion)) = (vector_store, english_expansion_for_query(query)) {
        let fallback_matches = load_semantic_matches(&rows, vector_store, &expansion).await?;
        let fallback_candidates = rank_candidates(&rows, &expansion, &fallback_matches);
        if !fallback_candidates.is_empty() {
            query_expansion_used = true;
            expanded_query = Some(expansion);
            candidates = fallback_candidates;
        }
    }
}
```

Return:

```rust
Ok(AiFinderPayload {
    search_mode: search_mode.to_string(),
    candidates,
    query_expansion_used,
    expanded_query,
})
```

- [ ] **Step 6: Run AI finder tests**

Run:

```powershell
cd src-tauri
cargo test --test ai_finder_tests
```

Expected: PASS.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/search/ai_finder.rs src-tauri/tests/ai_finder_tests.rs frontend/src/types.ts
git commit -m "feat: add Chinese AI finder expansion fallback"
```

---

### Task 12: Show AI Finder Fallback Note

**Files:**
- Modify: `frontend/src/components/AiFinderPanel.tsx`
- Modify: `frontend/src/__tests__/ai-finder.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write failing UI test**

Add to `frontend/src/__tests__/ai-finder.test.tsx`:

```tsx
test("shows Chinese fallback note when query expansion was used", async () => {
  const user = userEvent.setup();
  const onRunFinder = vi.fn<(input: AiFinderInput) => Promise<AiFinderPayload>>()
    .mockResolvedValue({
      search_mode: "semantic",
      query_expansion_used: true,
      expanded_query: "framework agnostic ui primitives components",
      candidates: semanticCandidatesPayload.candidates,
    });

  render(
    <AiFinderPanel
      isRuntimeAvailable
      onOpenRepository={vi.fn()}
      onRunFinder={onRunFinder}
    />,
  );

  await user.type(screen.getByRole("textbox"), "无框架 UI 组件");
  await user.click(screen.getByRole("button", { name: /find/i }));

  expect(await screen.findByText("English query expansion improved this Chinese search.")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cd frontend
npm test -- ai-finder.test.tsx
```

Expected: FAIL because no fallback note is rendered.

- [ ] **Step 3: Add translations**

Add:

```ts
fallbackExpansionUsed: "English query expansion improved this Chinese search.",
```

and Simplified Chinese:

```ts
fallbackExpansionUsed: "已结合英文扩展查询提升中文检索召回。",
```

- [ ] **Step 4: Render note**

In `AiFinderPanel.tsx`, store the full payload:

```ts
const [queryExpansionUsed, setQueryExpansionUsed] = useState(false);
```

After `const payload = await onRunFinder(...)`, set:

```ts
setQueryExpansionUsed(Boolean(payload.query_expansion_used));
```

Near result mode text, render:

```tsx
{queryExpansionUsed ? (
  <p className="rounded-md border bg-muted/30 px-3 py-2 text-sm text-muted-foreground">
    {t("finder.fallbackExpansionUsed")}
  </p>
) : null}
```

Clear it before each new search:

```ts
setQueryExpansionUsed(false);
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cd frontend
npm test -- ai-finder.test.tsx
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/components/AiFinderPanel.tsx frontend/src/__tests__/ai-finder.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: explain AI finder query expansion"
```

---

### Task 13: Final Verification and Contract Cleanup

**Files:**
- Modify only the files changed by earlier tasks when a verification command identifies a concrete regression.

- [ ] **Step 1: Run backend tests**

Run:

```powershell
cd src-tauri
cargo test
```

Expected: PASS.

- [ ] **Step 2: Run frontend tests**

Run:

```powershell
cd frontend
npm test
```

Expected: PASS.

- [ ] **Step 3: Run frontend build**

Run:

```powershell
cd frontend
npm run build
```

Expected: PASS.

- [ ] **Step 4: Run repository smoke script if present**

Run from repo root:

```powershell
npm run test
```

Expected: PASS if the root script is configured. If no root test script exists, record that root-level test is unavailable and rely on backend and frontend commands above.

- [ ] **Step 5: Inspect final task separation manually**

Run:

```powershell
rg -n "sync_stars" frontend/src src-tauri/src/storage/tasks.rs src-tauri/src/commands.rs
```

Expected:

- `sync_stars` may remain in legacy task enum and migration constraints.
- `sync_stars` must not appear in task center row queries or task center UI fixtures.
- sync center uses `sync_runs`, not `tasks`.

- [ ] **Step 6: Commit verification fixes**

If verification required fixes:

```powershell
git add <changed-files>
git commit -m "fix: stabilize sync center task and search integration"
```

If no fixes were required, do not create an empty commit.

---

## Self-Review

Spec coverage:

- Dedicated sync center: Tasks 1, 3, 7, 8.
- Startup sync and manual singleton sync: Tasks 3 and 8.
- Sync history retention and diff detail: Tasks 1 and 2.
- Task center analysis/indexing-only: Tasks 4 and 9.
- Analysis concurrency: Task 5.
- Live refresh: Task 8.
- Full-width layout: Task 8.
- Searchable topic filter: Task 10.
- Chinese AI Finder fallback: Tasks 11 and 12.

Type consistency:

- Backend sync snapshot type is `SyncCenterSnapshot`; command payload is `SyncCenterPayload`.
- Frontend payload mirrors command JSON fields.
- `task_detail` is added to backend and frontend task item types.
- AI Finder fallback fields are optional on the frontend and concrete on the backend.

Execution order:

- Backend sync primitives land before supervisor.
- Supervisor lands before frontend integration.
- Task center backend lands before task center frontend.
- Search backend fallback lands before UI helper note.
