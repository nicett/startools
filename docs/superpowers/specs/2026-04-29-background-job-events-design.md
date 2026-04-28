# Background Job Events Design

## Goal

Improve background task observability without rewriting the existing task system. Users should know what the app is doing, which work is currently active, what failed, and whether a failure is blocking or only historical.

## Current State

The app already has several durable stores:

- `sync_runs` tracks GitHub Star sync runs.
- `tasks` tracks repository analysis and vector index tasks.
- `embedding_index_jobs` tracks per-model embedding index rebuild progress.
- `repo_embedding_status` tracks per-repository embedding state for each model.
- `ActivityCenterPayload` aggregates these stores and the frontend polls `get_activity_center`.

This works, but it has limits:

- Progress is polling-based, not event-driven.
- There is no unified user-facing Job ID.
- Long-running operations report progress indirectly through separate tables.
- Failure semantics are split between current failures, historical failures, and retryable failures.

## Design Principles

- Keep SQLite as the durable source of truth.
- Keep LanceDB as a rebuildable vector index cache.
- Do not replace `tasks`, `sync_runs`, or `embedding_index_jobs` in the first phase.
- Add a lightweight event layer over existing workflows.
- Emit events at task boundaries, not for every internal line of work.
- Treat red/error as blocking; treat retryable or historical failures as warning or task-center history.

## Architecture

The next phase adds a `background_events` module that standardizes event names and payloads. Existing long-running flows call this module when work starts, progresses, fails, retries, or completes.

The frontend will use two data paths:

- Existing polling remains as a fallback and initial hydration path.
- Tauri events update the visible Activity Center and toolbar quickly after backend state changes.

The backend remains responsible for durable state. Events are transient UI notifications, not the database.

## Event Model

Use one generic event channel with typed payloads:

```text
activity:event
```

Payload:

```json
{
  "job_id": "repo-task:123",
  "kind": "repository_analysis",
  "status": "running",
  "stage": "analyzing",
  "title": "Repository analysis",
  "message": "Analyzing tauri-apps/tauri",
  "current": 42,
  "total": 706,
  "repository_id": 123,
  "repository_full_name": "tauri-apps/tauri",
  "embedding_provider": "local-fastembed",
  "embedding_model": "intfloat/multilingual-e5-base",
  "error": null,
  "updated_at_ts": 1777399200
}
```

Supported `kind` values:

- `sync_stars`
- `repository_analysis`
- `embedding_index`
- `model_download`

Supported `status` values:

- `pending`
- `running`
- `waiting`
- `completed`
- `failed`
- `retrying`

Supported `stage` values:

- `sync_discovering`
- `sync_fetching_metadata`
- `sync_enqueueing_analysis`
- `analysis_fetching_readme`
- `analysis_running_llm`
- `analysis_saving_result`
- `embedding_generating`
- `embedding_writing_lancedb`
- `embedding_index_ready`
- `model_download_starting`
- `model_download_downloading`
- `model_download_finished`

## Job Identity

Use deterministic Job IDs derived from existing records:

- Sync run: `sync:{sync_run_id}`
- Repository task: `repo-task:{task_id}`
- Embedding model rebuild: `embedding-index:{provider}:{model}`
- Model download: `model-download:{model_id}`

This avoids a new global jobs table in phase one.

## Backend Integration Points

### Sync

`github::supervisor` and `github::sync` should emit:

- `sync_discovering` when a run starts.
- `sync_fetching_metadata` while GitHub pages are being processed.
- `sync_enqueueing_analysis` after repositories are upserted and analysis tasks are queued.
- `completed` or `failed` when the sync run finishes.

### Repository Analysis

`tasks::runner` should emit for `AnalyzeRepo`:

- `pending` when a task is claimed.
- `analysis_fetching_readme` before repository context refresh.
- `analysis_running_llm` before AI analysis.
- `analysis_saving_result` before SQLite save.
- `completed` after analysis and follow-up vector task enqueue.
- `failed` when the task fails.

### Embedding Index

`tasks::runner` should emit for `BuildRepoVectorIndex`:

- `embedding_generating` before embedding generation.
- `embedding_writing_lancedb` before LanceDB upsert.
- `completed` after repo embedding status is embedded.
- `failed` when repo embedding status is failed.

`search::embedding_index_job` should emit aggregate progress for:

- job start or resume,
- queued repository count,
- completed count increments,
- ready state,
- failed state.

### Model Download

The local model installer should emit:

- start,
- progress when bytes are known,
- progress with unknown total when content length is unavailable,
- finished,
- failed.

## Frontend Integration

Add an Activity Event subscription in `App.tsx`:

- Hydrate with `get_activity_center` on startup.
- Subscribe to `activity:event`.
- On event receipt, refresh `get_activity_center` with a short debounce.
- Keep the current polling fallback, but slow it down when events are working.

The Activity Center UI should keep its current aggregate model. It does not need to become a full event log in phase one.

## Failure Semantics

Use these rules consistently:

- If active work exists and some related work failed, show warning.
- If no active work exists and failed work remains unresolved, show error.
- If failed tasks are retried, move them to pending and clear `last_error`.
- If failed tasks are cleared, remove only current-account repository analysis/index task records.
- Historical sync failures remain visible in Sync Center but should not indefinitely dominate Activity Center if a newer run succeeds.

## Non-Goals

- Do not replace all existing task tables with a new jobs table in this phase.
- Do not stream every individual repository row update to the frontend.
- Do not make LanceDB the source of truth.
- Do not rebuild README analysis when only the embedding model changes.
- Do not add cancellation in this phase unless it falls out naturally from the event boundaries.

## Testing Strategy

Backend tests:

- Event payload serialization uses stable snake_case names.
- Sync emits start/progress/finish events from supervisor tests.
- Analysis task runner emits stage events around a successful analysis.
- Vector index task emits embedding and LanceDB write events.
- Failed vector task emits failed event and persists repo embedding failed status.

Frontend tests:

- `App` subscribes to `activity:event` and refreshes Activity Center.
- Activity indicator remains usable if event subscription fails.
- Activity drawer displays warning for active-plus-failed and error for failed-only.
- No progress bar is shown when active count is zero.

## Rollout Plan

Phase 1: Add backend event type and event emitter helper.

Phase 2: Wire events into sync, repository analysis, vector index, and model download.

Phase 3: Add frontend listener with debounced Activity Center refresh.

Phase 4: Tighten failure semantics and retry/clear UI around event-backed state.

Phase 5: Re-evaluate whether a durable `jobs` table is needed after the event layer proves useful.

