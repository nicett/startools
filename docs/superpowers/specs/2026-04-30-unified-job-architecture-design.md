# Unified Job Architecture Design

## Goal

Replace the current split background-work architecture with one durable Job system. Every long-running operation should start quickly, return a stable job identity, run in the background, emit consistent progress events, recover after app restart, and appear in one user-facing Job Center.

## Current State

The app currently uses several separate process-state systems:

- `sync_runs` tracks GitHub Star sync.
- `tasks` tracks repository analysis and repository vector indexing.
- `embedding_index_jobs` tracks per-model embedding index rebuild progress.
- `repo_embedding_status` tracks per-repository embedding state per model.
- model download emits activity events and exposes polling progress, but `install_local_embedding_model` still waits for the install command to finish.
- `ActivityCenterPayload` aggregates the above into toolbar and drawer state.

This has improved usability, but the architecture is still fragmented:

- There is no single durable `job_id` model.
- Long task commands do not share one API shape.
- Failure, retry, clear, resume, and progress semantics differ by subsystem.
- The frontend must understand Sync Center, Task Center, Activity Center, embedding index state, and model install progress separately.
- Some long work is backgrounded, but some still blocks its Tauri command until completion.

## Design Principles

- SQLite remains the source of truth for durable application data and job state.
- LanceDB remains a rebuildable vector index cache, never the source of truth.
- Job state represents process execution only. Business results remain in their domain tables.
- A job can have many items. Repository analysis and vector indexing should use item-level progress.
- User-facing status should come from `jobs` and `job_items`, not from several unrelated tables.
- Migration must be incremental. Do not break current search, sync, or indexing while moving subsystems.
- Old tables can remain as compatibility data during migration, but new code paths should write jobs first.

## Target Architecture

Add a new `jobs` module with these responsibilities:

- define job kinds, statuses, stages, events, locks, and payloads,
- persist job lifecycle in SQLite,
- run jobs in background workers,
- emit one event channel to the frontend,
- provide one Job Center payload for all long-running work,
- expose maintenance actions for retry, cancel, clear, and resume.

The target frontend model is:

- `start_*` commands return a `JobStartPayload` quickly,
- frontend subscribes to `job:event`,
- frontend hydrates with `get_job_center`,
- Activity Indicator and Job Center read the same payload,
- older Task Center and Sync Center are removed after migration.

## Job Data Model

### jobs

```sql
CREATE TABLE jobs (
  id TEXT PRIMARY KEY,
  account_id INTEGER,
  kind TEXT NOT NULL,
  status TEXT NOT NULL,
  stage TEXT NOT NULL,
  title TEXT NOT NULL,
  message TEXT,
  current_count INTEGER NOT NULL DEFAULT 0,
  total_count INTEGER NOT NULL DEFAULT 0,
  failed_count INTEGER NOT NULL DEFAULT 0,
  payload_json TEXT NOT NULL DEFAULT '{}',
  result_json TEXT,
  error_message TEXT,
  created_at_ts INTEGER NOT NULL,
  updated_at_ts INTEGER NOT NULL,
  started_at_ts INTEGER,
  finished_at_ts INTEGER
);
```

Supported `kind` values:

- `sync_stars`
- `model_download`
- `repository_analysis`
- `embedding_index`
- `maintenance`

Supported `status` values:

- `pending`
- `running`
- `waiting`
- `succeeded`
- `failed`
- `cancelled`

Supported `stage` values are kind-specific but must be stable strings, for example:

- `sync_discovering`
- `sync_fetching_repositories`
- `sync_enqueueing_analysis`
- `model_download_starting`
- `model_download_downloading`
- `model_download_finished`
- `analysis_fetching_metadata`
- `analysis_running_llm`
- `analysis_saving_result`
- `embedding_preparing`
- `embedding_generating`
- `embedding_writing_index`
- `embedding_ready`

### job_items

```sql
CREATE TABLE job_items (
  id TEXT PRIMARY KEY,
  job_id TEXT NOT NULL,
  account_id INTEGER,
  kind TEXT NOT NULL,
  target_type TEXT NOT NULL,
  target_id TEXT NOT NULL,
  target_label TEXT,
  status TEXT NOT NULL,
  stage TEXT NOT NULL,
  payload_json TEXT NOT NULL DEFAULT '{}',
  result_json TEXT,
  error_message TEXT,
  created_at_ts INTEGER NOT NULL,
  updated_at_ts INTEGER NOT NULL,
  started_at_ts INTEGER,
  finished_at_ts INTEGER,
  UNIQUE(job_id, target_type, target_id),
  FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
);
```

Repository analysis and embedding index jobs should use one `job_item` per repository. Model download can skip items unless future multipart download details are needed.

### job_locks

```sql
CREATE TABLE job_locks (
  lock_key TEXT PRIMARY KEY,
  job_id TEXT NOT NULL,
  acquired_at_ts INTEGER NOT NULL,
  expires_at_ts INTEGER,
  FOREIGN KEY(job_id) REFERENCES jobs(id) ON DELETE CASCADE
);
```

Examples:

- `sync_stars:account:1000001`
- `embedding_index:account:1000001:local-fastembed:intfloat/multilingual-e5-base`
- `model_download:local-fastembed:intfloat/multilingual-e5-base`

Locks prevent incompatible jobs from running concurrently.

### job_events

```sql
CREATE TABLE job_events (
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
  created_at_ts INTEGER NOT NULL
);
```

`job_events` is a short durable event log for debugging and UI refresh. It should be pruned by count or age.

## Event Protocol

Use one frontend event channel:

```text
job:event
```

Payload:

```json
{
  "job_id": "embedding-index:1000001:local-fastembed:intfloat__multilingual-e5-base",
  "item_id": "repo:123",
  "kind": "embedding_index",
  "status": "running",
  "stage": "embedding_generating",
  "title": "Vector index",
  "message": "Generating embedding for tauri-apps/tauri",
  "current": 42,
  "total": 706,
  "failed": 0,
  "target_type": "repository",
  "target_id": "123",
  "target_label": "tauri-apps/tauri",
  "embedding_provider": "local-fastembed",
  "embedding_model": "intfloat/multilingual-e5-base",
  "error": null,
  "updated_at_ts": 1777536000
}
```

The existing `activity:event` can remain during migration as an alias emitted from the new job event sink. Once the frontend no longer depends on it, remove `activity:event`.

## Command API

Long-running commands should return immediately:

```rust
#[tauri::command]
async fn start_sync_stars(...) -> Result<JobStartPayload, CommandError>

#[tauri::command]
async fn start_model_download(model_id: String) -> Result<JobStartPayload, CommandError>

#[tauri::command]
async fn start_embedding_index_build(...) -> Result<JobStartPayload, CommandError>

#[tauri::command]
async fn start_repository_analysis(repository_id: i64) -> Result<JobStartPayload, CommandError>
```

Payload:

```rust
pub struct JobStartPayload {
    pub job_id: String,
    pub accepted: bool,
    pub status: String,
    pub message: String,
}
```

Read APIs:

```rust
#[tauri::command]
async fn get_job_center(filter: Option<String>) -> Result<JobCenterPayload, CommandError>

#[tauri::command]
async fn retry_job(job_id: String) -> Result<JobStartPayload, CommandError>

#[tauri::command]
async fn cancel_job(job_id: String) -> Result<JobMaintenancePayload, CommandError>

#[tauri::command]
async fn clear_finished_jobs() -> Result<JobMaintenancePayload, CommandError>
```

Short operations such as `get_settings`, `list_repositories`, `get_repository_detail`, and `run_ai_finder` should remain direct commands.

## Subsystem Migration

### Phase 1: Job Foundation

Add the `jobs`, `job_items`, `job_locks`, and `job_events` tables. Add a `jobs` Rust module with typed inputs and storage functions. Add `get_job_center`, `job:event`, and compatibility mapping to the existing Activity Center.

No old tables are removed in this phase.

### Phase 2: Model Download

Move local embedding model download first because it is isolated and currently still command-blocking.

New flow:

1. `start_model_download(model_id)` validates the catalog entry.
2. It creates a `model_download` job and lock.
3. It spawns a background worker.
4. The worker updates bytes, status, and events.
5. The frontend reads progress from `get_job_center` and `job:event`.

The old `get_local_embedding_model_install_progress` can remain temporarily, but the settings UI should move to Job Center progress.

### Phase 3: Embedding Index

Replace `embedding_index_jobs` process ownership with `jobs`.

Keep these existing domain tables:

- `repo_embedding_status`
- `vector_indexes`
- `vector_documents`

New embedding index job flow:

1. Create one `embedding_index` job per provider/model/account.
2. Create one `job_item` per repository needing embedding.
3. Worker claims job items and writes embeddings.
4. On each item success, update `repo_embedding_status` and progress.
5. On final success, mark `vector_indexes.status = ready`.
6. Promote `active_embedding_model` only when strict readiness passes.

Do not mix model indexes. Do not delete old model indexes during a switch.

### Phase 4: Repository Analysis

Replace `tasks.kind = analyze_repo` with `repository_analysis` jobs and items.

Business result remains unchanged:

- repository metadata in `repositories`,
- analysis output in `repo_analyses`,
- follow-up embedding index item creation after analysis completes.

The key improvement is that analysis and indexing become one visible chain in Job Center.

### Phase 5: GitHub Star Sync

Move `sync_runs` into the job system.

Options:

- keep `sync_runs` as historical compatibility, populated from `jobs`,
- or replace Sync Center with Job Center and stop writing new `sync_runs`.

Recommended path: keep `sync_runs` for one migration cycle, then remove frontend dependency on Sync Center before deleting sync-specific UI.

### Phase 6: Frontend Consolidation

Replace Activity Center, Task Center, and Sync Center with one Job Center.

The toolbar should show:

- active jobs count,
- failed blocking jobs count,
- primary active job summary,
- progress when available.

The Job Center should support:

- all jobs,
- running,
- failed,
- completed recent,
- retry,
- cancel where supported,
- clear completed or recovered failures.

## Failure Semantics

Use these rules consistently:

- A job failure is blocking only if the job has no active retry path and affects current user intent.
- A failed job item should not make the whole app look broken if the parent job is still running or retryable.
- Retrying a job clears job error state and moves failed items back to pending.
- Clearing failures hides historical failure state but never deletes business data.
- Search availability is still governed by active embedding index readiness, not by historical failed jobs.

## Recovery Semantics

On startup:

1. Mark interrupted running jobs as `pending` or `failed` depending on kind.
2. Re-acquire locks for resumable jobs.
3. Resume pending jobs in workers.
4. Reconstruct progress from `job_items` and domain tables when needed.

Embedding index recovery must use `repo_embedding_status` and `vector_indexes`, not LanceDB alone.

## Compatibility and Deletion Strategy

Do not delete old architecture at the start. Use compatibility layers:

- `tasks` remains until repository analysis and vector indexing are migrated.
- `sync_runs` remains until sync UI moves to Job Center.
- `embedding_index_jobs` remains until embedding index jobs are fully represented by `jobs`.
- `activity:event` remains as an alias until the frontend listens only to `job:event`.

Deletion happens only after:

- new job-backed tests cover the migrated subsystem,
- frontend no longer calls the old payload for that subsystem,
- app startup migration handles old in-progress records,
- real local data can be opened and upgraded.

## Non-Goals

- Do not move repository, analysis, account, or settings data into jobs.
- Do not make LanceDB authoritative.
- Do not rebuild LLM analysis when only the embedding model changes.
- Do not implement distributed workers.
- Do not add complex scheduling priorities before the basic job system is stable.

## Testing Strategy

Backend tests:

- migration creates all job tables,
- job creation and locking prevent duplicate incompatible jobs,
- job event payload serializes stable snake_case fields,
- model download starts and returns before the installer finishes,
- embedding index job creates per-repo items and marks `vector_indexes` ready after all items succeed,
- failed item retry moves only failed items back to pending,
- startup recovery handles interrupted running jobs.

Frontend tests:

- app subscribes to `job:event`,
- Job Center hydrates from `get_job_center`,
- toolbar hides when no jobs are active or failed,
- model download progress appears from job progress,
- embedding switch shows selected model, actual search model, and build progress,
- retry and clear actions call unified job commands.

## Rollout Plan

1. Add job tables and storage module.
2. Add backend job event channel and Job Center payload.
3. Migrate model download to job-backed execution.
4. Migrate embedding index build to job-backed execution.
5. Migrate repository analysis to job-backed execution.
6. Migrate GitHub Star sync to job-backed execution.
7. Replace Activity Center, Task Center, and Sync Center with Job Center.
8. Remove old task and sync UI commands.
9. Remove obsolete storage tables only after an explicit data migration review.

## Open Decisions

- Whether `sync_runs` should become a compatibility view or be deleted after migration.
- Whether completed `job_events` are pruned by age, count, or both.
- Whether cancellation is supported in phase one for all jobs or only model download and sync.
- Whether repository analysis and embedding index should be separate parent jobs or a linked job chain when triggered by sync.
