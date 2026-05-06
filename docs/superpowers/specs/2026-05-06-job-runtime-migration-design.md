# Job Runtime Migration Design

**Goal:** Make `jobs` and `job_items` the only runtime background work queue, while preserving existing user data and legacy unfinished work.

**Decision:** Legacy `tasks` rows are compatibility input only. Production code must stop enqueueing, claiming, or executing `tasks`.

## Current State

The application already exposes a unified Background Jobs UI and Tauri `get_job_center` command. Model downloads and unified embedding index work are represented as jobs. Repository analysis also creates `repository_analysis` jobs and items, but execution still depends on legacy `tasks::runner` claiming `TaskKind::AnalyzeRepo`. Some old vector index paths still use `TaskKind::BuildRepoVectorIndex`.

Dashboard repository progress and failed task counts still read legacy `tasks` state. GitHub star sync creates a sync job, but it still enqueues legacy analysis tasks for repositories requiring analysis.

## Target Architecture

SQLite stores primary data, analysis results, and Job state. LanceDB stores rebuildable vector index caches keyed by embedding provider/model. Runtime background work is executed through `jobs` and `job_items` only.

The runtime worker loop handles these job item types:

- `repository_analysis`: one item per repository. Fetch optional repository metadata, run LLM analysis, save structured analysis in SQLite, then queue embedding index items when an embedding model is configured.
- `embedding_index`: one item per repository and embedding model. Generate embeddings from stored analysis text and write the model-specific LanceDB index.
- `sync_stars`: a parent sync job driven by `SyncSupervisor`. The supervisor may remain the high-level sync orchestrator, but it must queue repository analysis via `job_items`, not `tasks`.
- `model_download`: already runs as a Job and remains unchanged except for README documentation.

## Compatibility Migration

On startup, before workers run, the app scans unfinished legacy `tasks` rows and converts them into job items:

- `analyze_repo` rows with `pending`, `running`, or `failed` become `repository_analysis` job items.
- `build_repo_vector_index` rows with `pending`, `running`, or `failed` become `embedding_index` job items if the task payload contains an embedding provider and model.
- Conversion is idempotent because job item ids are deterministic by account/repository/model.
- After conversion, legacy rows are marked terminal so no old worker can execute them.

The migration only preserves unfinished work. Completed legacy task history is ignored by current UI and can remain in SQLite until a future schema cleanup.

## Dashboard And Maintenance

Dashboard repository running/pending/failed/recent counts must read repository-scoped `job_items`, not `tasks`. Failed cleanup and retry operate on `jobs` and `job_items` only. The old task maintenance helpers remain removed from the command surface.

## Code Boundaries

Repository analysis job functionality should live in `src-tauri/src/tasks/repository_analysis_job.rs`. The worker loop can stay in `src-tauri/src/tasks/runner.rs` during migration, but it must be renamed or reshaped so it no longer claims legacy tasks. Storage-level task queue helpers remain only for compatibility migration and tests until a later schema cleanup.

GitHub sync queuing should call repository analysis job helpers directly. Commands that manually analyze a repository should also create job items directly and must not enqueue `NewTask`.

## Error Handling

Failed job items keep their error messages and make the parent job failed only when no pending or running items remain. Retrying failed jobs resets failed items to pending and clears parent errors. User search continues to use the last completed active embedding index while a selected model index rebuilds.

## Testing Strategy

Tests must prove the migration by behavior:

- Manual repository analysis creates job items and does not create legacy task rows.
- GitHub sync queues repository analysis job items and does not create legacy task rows.
- A repository analysis job item can be claimed and executed without a legacy task row.
- Legacy unfinished tasks are converted into job items idempotently.
- Dashboard progress counts read job items.
- Failed cleanup and retry operate on job items without depending on tasks.
- Legacy task runner execution entry points are no longer used by the app startup path.

## README Scope

The README must document setup, development commands, storage layout, Job architecture, embedding model/index behavior, and manual verification steps for the desktop app.
