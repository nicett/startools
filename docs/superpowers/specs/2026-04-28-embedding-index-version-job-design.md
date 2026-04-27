# Embedding Index Version Job Design

**Date:** 2026-04-28

## Goal

Treat embedding indexes as model-specific, rebuildable cache versions while keeping SQLite as the source of truth for repositories, README/context data, and LLM analysis results.

The target behavior is:

- switching embedding models switches the desired index version, not the saved analysis data
- existing ready indexes remain usable and are not deleted when a new model is selected
- if the desired model index is missing or incomplete, the app builds it from SQLite analysis results without rerunning LLM analysis
- search continues using the last ready active index while the desired index builds
- when the desired index completes, it becomes the active search index automatically

## Source Of Truth

SQLite is the durable source of truth:

- accounts and repositories
- README/context snapshots where available
- Qwen/LLM analysis outputs
- active and desired embedding model settings
- embedding index job state
- per-repository embedding status for each model index

LanceDB is a rebuildable cache:

- contains only generated vectors and searchable metadata
- is safe to delete and regenerate from SQLite
- must never mix vectors produced by different embedding models

## Model State

Embedding model state must distinguish user intent from the currently usable search index.

- `desired_embedding_model`: the model the user selected in Settings.
- `active_embedding_model`: the model whose index is completed and currently used by AI Finder/search.

When a user selects a model whose index is already completed, the app can update both desired and active model immediately.

When a user selects a model whose index is missing, incomplete, stale, or failed:

1. Save the desired model.
2. Keep the previous active ready model for search.
3. Start or resume an embedding index build job for the desired model.
4. Automatically promote the desired model to active after the job completes.

If no active ready index exists, AI Finder should report that semantic search is unavailable until a model index completes.

## LanceDB Layout

Use the current low-risk isolation strategy:

- one directory per embedding provider/model
- each directory contains a fixed `documents` table

Example:

- `vectors/indexes/local-fastembed/intfloat__multilingual-e5-small/documents`
- `vectors/indexes/local-fastembed/intfloat__multilingual-e5-base/documents`
- `vectors/indexes/local-fastembed/BAAI__bge-m3/documents`

This preserves the existing implementation direction while ensuring vectors from different models do not share a table or directory.

## Index Job State

Add or evolve SQLite state so the app can resume partial index builds.

Recommended job table:

```sql
CREATE TABLE embedding_index_jobs (
  id TEXT PRIMARY KEY,
  embedding_provider TEXT NOT NULL,
  embedding_model TEXT NOT NULL,
  embedding_dim INTEGER,
  status TEXT NOT NULL,
  total_count INTEGER NOT NULL DEFAULT 0,
  completed_count INTEGER NOT NULL DEFAULT 0,
  failed_count INTEGER NOT NULL DEFAULT 0,
  started_at TEXT,
  finished_at TEXT,
  error_message TEXT
);
```

Supported `status` values:

- `pending`
- `running`
- `completed`
- `failed`

Recommended per-repository status table:

```sql
CREATE TABLE repo_embedding_status (
  repo_id INTEGER NOT NULL,
  embedding_provider TEXT NOT NULL,
  embedding_model TEXT NOT NULL,
  embedding_dim INTEGER,
  embedding_text_hash TEXT NOT NULL,
  status TEXT NOT NULL,
  embedded_at TEXT,
  error_message TEXT,
  PRIMARY KEY (repo_id, embedding_provider, embedding_model)
);
```

Supported per-repo `status` values:

- `pending`
- `embedded`
- `failed`
- `stale`

The existing `vector_indexes` and `vector_documents` tables can be migrated or reused if they map cleanly to these concepts. The important behavior is not the exact table name, but that job progress and per-repo model status are durable.

## Embedding Text

Embedding input must be derived from SQLite data only.

For repository vectors, use the existing repository metadata plus saved analysis summary. Do not call Qwen/LLM during embedding index rebuild.

Each repo/model status row stores `embedding_text_hash`. If the hash for the current saved analysis text matches an `embedded` row, that repo can be skipped during resume or rebuild. If the hash changes, mark the row `stale` and rebuild that repo for the relevant model.

## Analysis Update Behavior

When a repository analysis result changes:

- update the current active model index for that repository
- do not immediately rebuild every other model index
- other model indexes can be repaired lazily when the user switches to them

This keeps analysis and embedding costs bounded while preserving correctness for the active search index.

## Switching Behavior

Switching to a desired embedding model has three outcomes.

### Completed Index

If the desired model index is completed and not stale:

- update desired model
- update active model immediately
- AI Finder searches the desired model index

### Missing Or Partial Index

If the desired model index is missing or partially built:

- update desired model
- keep current active model for search
- start or resume the index build job
- show progress in Settings and search UI
- promote desired model to active when complete

### Failed Index

If the desired model index failed:

- keep current active model for search
- show target model failure state
- provide retry build action
- retry should resume from completed repo statuses where possible

## Long Task Model

This phase only turns embedding index construction into a job. It should reuse the existing task runner/task center where practical instead of introducing a complete new job framework for every long operation.

Tauri commands should start or resume work and return promptly. They should not block until all repositories are embedded.

Useful command shape:

```rust
#[tauri::command]
async fn start_embedding_index_build(model_id: String) -> Result<JobId, AppError>
```

Useful events:

- `embedding:started`
- `embedding:repo_embedded`
- `embedding:indexed`
- `embedding:failed`
- `embedding:finished`

Star sync, README fetching, and LLM analysis can be migrated to the same job/event style later, but they are out of scope for this phase.

## Startup Recovery

On application startup:

- find embedding index jobs with `pending` or `running` state
- verify the desired model still exists and is installed
- resume incomplete repo embedding work
- skip repos whose `embedding_text_hash` already matches an `embedded` status

If a model is no longer installed, leave the job failed or paused with a clear error message. Do not delete old ready indexes.

## UI Requirements

Settings must show both model concepts:

- target model: the user-selected desired model and its build state
- current search model: the active ready model used by AI Finder

When the target model is building:

- settings controls should prevent starting another model switch that conflicts with the running job
- AI Finder remains usable if an active ready model exists
- the UI must make clear that search is still using the previous active model

When the target model fails:

- keep AI Finder on the active ready model
- show the failure message
- provide retry build

When the target model completes:

- automatically promote it to active
- update AI Finder to use the completed target index

## Current Implementation Gaps

The implementation committed before this spec needs these corrections:

- model switching currently starts a rebuild even when the target index is already ready
- model switching currently blocks AI Finder while rebuilding, but the desired behavior is fallback to the old active ready index
- repository analysis currently enqueues legacy vector index work in some paths instead of indexing the current active embedding model
- index status is tracked per model, but it does not yet fully represent desired versus active model state
- partial resume should be based on per-repo status and embedding text hash, not only aggregate counts

## Testing Strategy

Backend tests should cover:

- switching to a completed target index immediately updates active model
- switching to a missing target index keeps old active model and starts a job
- AI Finder uses active model while desired model is rebuilding
- completed desired job promotes desired model to active
- failed desired job keeps old active model
- rebuild resumes only pending/stale/failed repo rows and skips matching embedded rows
- analysis update queues indexing for the active model only

Frontend tests should cover:

- Settings displays target model and current search model separately
- AI Finder shows when it is using the previous active model during a target build
- failed target index exposes retry without disabling old-index search
- completed target index updates the displayed current search model

## Out Of Scope

- converting Star sync, README fetch, and LLM analysis into the same job system
- changing LanceDB to one table per model
- deleting old model indexes automatically
- rebuilding all model indexes after every analysis update
