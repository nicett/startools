# Sync Center, Task Center, and Search Experience Design

Date: 2026-04-22

## Summary

This design separates GitHub star synchronization from repository analysis work and fixes two search usability problems at the same time:

- sync should be visible as its own product surface,
- analysis tasks should stay in a dedicated task center with clearer status and detail,
- browse and AI search should become easier to use when metadata volume grows,
- and Chinese AI search should work reliably against primarily English repository data.

The design keeps sync and analysis connected in sequence but distinct in meaning:

- sync reconciles the local starred repository set with GitHub,
- analysis and vector indexing process synced repositories afterward,
- and search consumes the synced and analyzed repository data.

## Product Goals

This phase must achieve five product outcomes:

1. remove ambiguity between sync activity and analysis activity,
2. make sync observable as a single-instance background process with history,
3. make analysis work observable as a separate task pipeline with clearer detail,
4. make the workspace layout use full available screen width instead of staying centered on large displays,
5. improve search usability by replacing large static tag walls and making Chinese AI queries return useful results.

## Scope

This phase implements:

- a dedicated sync center shown above the task center in the main workspace,
- automatic sync once on app startup,
- manual sync trigger from the UI with single-instance protection,
- persisted sync run history with a retention limit of 100 runs,
- persisted per-run sync differences with expandable detail,
- a task center scoped to analysis and indexing tasks only,
- clearer task labels and detail lines in the task center,
- limited concurrent execution for analysis/indexing tasks,
- live UI refresh for active sync and active analysis tasks,
- full-width workspace layout on large screens,
- searchable topic/tag filters in browse/search surfaces,
- hybrid Chinese AI search:
  - direct Chinese semantic retrieval first,
  - English expansion fallback when direct retrieval is weak.

## Non-Goals

This phase does not implement:

- moving sync into the existing `tasks` table,
- treating sync as one more analysis task type,
- multi-step sync conflict resolution UI,
- user-configurable sync schedules beyond startup and manual trigger,
- a full chat-style multilingual assistant,
- rewriting the entire retrieval stack from scratch.

## Design Principles

1. Sync and analysis are different business objects and must not share one list or one status model.
2. Sync is global and singleton. Analysis is per-repository and may run concurrently.
3. The UI should show current state first, latest result second, and historical detail third.
4. Product terms must match actual runtime semantics. Labels like "running" cannot hide what is actually running.
5. Chinese AI search should feel native to the user even if the system internally uses English expansion as a fallback.

## User Experience

## Main Workspace Layout

The right-side workspace should no longer be constrained by `max-w` centering on large screens.

The main workspace becomes two vertical sections:

1. top section: sync center,
2. bottom section: analysis task center.

The left navigation remains. The right content region stretches with the window width and uses responsive inner spacing instead of a fixed centered column.

## Sync Center

The sync center is the primary global operations surface and contains three layers.

### Current Sync Status

This card shows:

- whether a sync is currently running,
- trigger source:
  - startup
  - manual,
- current stage,
- start time,
- live progress counters,
- primary action button.

Primary action behavior:

- when idle: show `Sync Now`,
- when running: show `Syncing` and disable the button.

The UI must explicitly state that sync is single-instance and cannot be started again until the current run finishes.

### Latest Sync Result

This card shows the most recent completed run:

- completion time,
- success or failure,
- starred repositories seen,
- repositories upserted,
- newly starred repositories,
- unstarred repositories,
- metadata-updated repositories,
- analysis tasks enqueued,
- failure message when applicable.

### Sync History

The sync history list stores and displays up to 100 runs.

Each row shows:

- started time,
- finished time or duration,
- trigger source,
- final status,
- a compact summary of changes.

Each row can expand to show:

1. run summary metrics,
2. difference detail rows.

Difference rows show:

- repository full name,
- change type,
- change summary.

Change types are:

- `starred_added`,
- `starred_removed`,
- `metadata_updated`.

## Analysis Task Center

The task center remains focused on repository processing after sync.

It no longer shows sync tasks at all.

The default task center information model is:

- analysis in progress,
- pending analysis/indexing,
- failed analysis/indexing,
- recent completed work.

Each task row shows:

- task type,
- repository,
- status,
- updated time,
- detail line,
- last error.

Supported visible task types in this phase are:

- `Analyze Repository`,
- `Build Index`.

The detail line should be human-readable, for example:

- `Analyzing repository summary`,
- `Building semantic index`.

## Search Experience

## Topic/Tag Filtering

Large static topic lists should be replaced with a searchable filter control.

Default behavior:

- show a searchable topic input,
- show currently selected topics as removable chips,
- show matching topic candidates only when the user types,
- optionally show a small set of popular or recent topics when the input is empty.

The UI should not render the full topic list by default.

## Chinese AI Search

Chinese AI search should work as a two-layer retrieval strategy while remaining a single natural-language input for the user.

### Layer 1: Direct Chinese Retrieval

When the user enters Chinese text, the system first runs the normal semantic/AI retrieval flow with the original Chinese query.

### Layer 2: English Expansion Fallback

If direct retrieval returns no results, too few results, or weak retrieval confidence, the system generates an English retrieval-oriented expansion and runs a second retrieval pass.

This expansion is not a literal translation only. It should include likely English GitHub phrasing, technical synonyms, and domain terms.

Example intent:

- user query: Chinese for `Rust framework suitable for desktop applications`
- internal expansion: `Rust desktop application framework tauri egui iced`

### Result Behavior

The final result set should:

- merge direct Chinese retrieval and English fallback retrieval when both exist,
- deduplicate repositories,
- rank merged results consistently.

When English expansion fallback was needed, the UI may show a subtle helper note indicating that English query expansion was used to improve Chinese retrieval recall.

## Data Model

## Sync Runs

Add a dedicated `sync_runs` table.

Each row represents one complete sync attempt.

Suggested fields:

- `id`
- `trigger_source`
- `status`
- `stage`
- `started_at`
- `finished_at`
- `pages_fetched`
- `starred_seen`
- `repositories_upserted`
- `repositories_unstarred`
- `repositories_metadata_updated`
- `analysis_tasks_enqueued`
- `summary_json`
- `error_message`

Status values:

- `pending`
- `running`
- `succeeded`
- `failed`
- `interrupted`

Stage values:

- `preparing`
- `fetching_user`
- `fetching_stars`
- `reconciling`
- `queueing_analysis`
- `completed`
- `failed`

## Sync Run Changes

Add a dedicated `sync_run_changes` table.

Each row represents one repository-level difference for a specific sync run.

Suggested fields:

- `id`
- `sync_run_id`
- `repository_id`
- `github_id`
- `repository_full_name`
- `change_kind`
- `change_summary`
- `before_json`
- `after_json`

This table supports expandable history detail and allows future richer explanations without redesigning the sync history UI.

## History Retention

Keep the most recent 100 sync runs.

Cleanup rules:

- delete runs older than the newest 100 after a new sync completes,
- cascade-delete corresponding `sync_run_changes`,
- never delete a currently running sync run.

## Runtime Architecture

## Sync Supervisor

Sync runs through a dedicated singleton runtime supervisor, not through the analysis task queue.

All sync requests use one unified entry point:

- `request_sync(trigger_source)`

This entry point is used by:

- app startup,
- manual user action.

### Start Rules

On a sync request:

1. check in-memory runtime state for an active sync,
2. check persisted sync run state for a residual `running` sync,
3. if a sync is already active, reject the request and keep the current run,
4. if not active, create a new `sync_run` and start background execution.

### Crash Recovery

On application startup:

- any stale `running` sync run from a previous crashed session should be converted to `interrupted`,
- then the startup auto-sync request may proceed normally.

This avoids permanent false positives where the app believes a sync is still running forever.

## Deadlock Avoidance

The sync system must obey four runtime constraints:

1. only hold the startup/start-request lock while deciding whether a new run can start,
2. perform network IO and long database work outside the lock,
3. never wait for analysis task completion inside sync,
4. only enqueue downstream analysis tasks and return.

This keeps sync single-instance without allowing long-running work to block future runtime progress.

## Sync Execution Flow

The sync execution flow is:

1. create `sync_run`,
2. mark it `running`,
3. fetch current GitHub user,
4. fetch starred repositories page by page,
5. reconcile local starred state,
6. detect per-repository differences,
7. write `sync_run_changes`,
8. update summary counters,
9. enqueue downstream analysis tasks for newly relevant repositories,
10. mark the sync run as `succeeded` or `failed`.

## Analysis Task Concurrency

Repository analysis/indexing remains in the existing task system but supports limited concurrency.

Recommended default behavior:

- up to 2 concurrent repository analysis tasks,
- index building limited to 1 concurrent task or shares the same total concurrency budget of 2.

Sync remains singleton and separate from this pool.

## Status Semantics

The dashboard and workspace must stop using ambiguous labels that hide object type.

Preferred surface semantics:

- sync status:
  - idle
  - syncing
  - failed
- analysis status:
  - analyzing
  - pending
  - failed
  - recently completed

Completed tasks are not counted as pending or running.

Once a task moves from `pending` to `running`, it leaves the pending count immediately.

## Real-Time Refresh

The UI should poll more aggressively only while there is active work.

### Sync Center Polling

- while a sync run is `running`: refresh every 2 seconds,
- when the run finishes: refresh immediately once,
- when idle: load on entry and avoid unnecessary high-frequency polling.

### Task Center Polling

- while the task center is open and work exists: refresh every 2 seconds,
- when there are no active tasks: reduce or stop polling.

The dashboard summary should derive from the same live data sources rather than maintain a third inconsistent state model.

## Retrieval and Indexing Implications

Chinese AI search depends on more than UI wiring. This phase should validate three layers:

1. query processing:
   - Chinese input detection,
   - expansion fallback trigger rules,
2. retrieval:
   - semantic/vector recall behavior with Chinese queries,
   - lexical contribution if used,
3. index content:
   - repository text fields available for retrieval,
   - whether current vector documents are too English-only for acceptable cross-language recall.

If indexing text needs light normalization or additional structured source text to improve bilingual retrieval, that is in scope as a targeted retrieval fix, not a full indexing redesign.

## Error Handling

Sync failures must be visible in the sync center with:

- failed status,
- failure timestamp,
- error message on the latest run,
- preserved failure row in sync history.

Task failures must stay in the task center and must not be conflated with sync failures.

Chinese AI search fallback failure should degrade gracefully:

- if direct Chinese retrieval fails and expansion also fails, show a normal empty-state or error-state message,
- do not present the system as if Chinese search is supported when no retrieval path actually succeeded.

## Testing

This work should be validated in four layers.

### Backend Sync Tests

- startup marks stale running sync runs as interrupted,
- startup auto-sync requests a new run when no sync is active,
- manual sync requests are rejected while another sync is running,
- sync runs record summary counters correctly,
- sync runs record change rows correctly,
- retention keeps only the newest 100 runs,
- sync completion enqueues downstream analysis tasks without waiting on them.

### Backend Task Tests

- task center excludes sync runs entirely,
- analysis task counts reflect only analysis/indexing work,
- concurrent worker execution respects configured limits.

### Frontend UI Tests

- sync center shows running state and disables the button,
- sync center shows latest result and expandable history,
- task center clearly distinguishes task type and detail,
- main workspace stretches on large screens without fixed centered width,
- searchable topic filter replaces full static topic wall.

### Search Tests

- direct Chinese AI search returns results when cross-language retrieval is sufficient,
- English expansion fallback is invoked when direct Chinese retrieval is weak,
- merged result ranking is stable after fallback,
- helper copy appears only when fallback expansion was used.

## Rollout Notes

This design intentionally decomposes the work into three connected streams:

1. sync center and sync persistence,
2. analysis task center cleanup and concurrency,
3. search experience fixes.

They belong to one feature cycle because they all affect the same user-facing workspace, but implementation should still be planned in small increments so runtime stability remains testable throughout.
