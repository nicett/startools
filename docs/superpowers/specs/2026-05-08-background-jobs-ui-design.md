# Background Jobs UI Design

## Goal

Make the new jobs-only background runtime understandable and operable from the UI. The interface must answer two questions quickly:

1. What is running right now?
2. If something failed, what failed and how do I retry it?

The design is based on the current split-worker architecture:

- Repository analysis runs as `repository_analysis` jobs and job items.
- Vector indexing runs as `embedding_index` jobs and job items.
- Failed job-item retry requeues failed items as pending work. It must not replace or overwrite currently running work.

## Primary Priorities

The UI prioritizes:

- Real-time visibility into the analysis worker and vector worker.
- Failure diagnosis and controlled retry.

Audit-style history remains available through the full job item list, but it is not the main page purpose. First-run configuration guidance stays in login/settings/home empty states instead of turning the Jobs page into a setup wizard.

## Information Architecture

Use three layers.

### 1. Toolbar Health Summary

The workspace toolbar shows compact background health:

- Analysis progress, for example `Analysis 9 / 707`.
- Vector indexing progress, for example `Vector 3 / 126`.
- Failed count, for example `Failures 3`.
- Last update age when available.

The toolbar stays compact. It should not become a monitoring dashboard. Clicking the job summary opens the jobs drawer. Clicking the failed count opens the drawer or Jobs page pre-filtered to failed items.

### 2. Jobs Drawer

The drawer gives quick operational status without leaving the current screen:

- Analysis worker current repository and readable stage.
- Vector worker current repository and readable stage.
- Recent failures with repository name, worker type, stage, and short error.
- Actions to open the full Jobs page.

The drawer is for situational awareness, not bulk operations.

### 3. Full Background Jobs Workbench

The existing `Background Jobs` page becomes the full diagnostic workbench.

The page is organized as:

1. Worker lanes.
2. Failure diagnosis panel.
3. Filterable job item table.

## Full Jobs Workbench

### Worker Lanes

The top of the page has two diagnostic-level lanes:

- `Analysis Worker`
- `Vector Worker`

Each lane shows:

- Worker status: idle, waiting, running, failed, paused.
- Current repository, when a job item is running.
- Human-readable stage.
- Overall progress: succeeded / total.
- Queue counts: pending, running, failed, succeeded.
- Last update age.
- Next waiting count if available.

Default lane content uses readable stages, not raw stage ids. For example:

- `analysis_running_llm` becomes `Running LLM analysis`.
- `analysis_saving_result` becomes `Saving analysis result`.
- `embedding_generating` becomes `Generating embeddings`.
- `embedding_writing_index` becomes `Writing vector index`.

Raw stage ids remain available in expanded details.

### Stale Running Signal

If a running job item has not updated for a noticeable period, the UI shows a neutral warning such as:

`No update for 12m`

This is only a visibility signal. The UI must not automatically mark it failed.

### Failure Diagnosis Panel

Below the worker lanes, show a failure-focused panel when failed items exist.

Each failed row includes:

- Repository label or target id.
- Worker type.
- Human-readable failed stage.
- Error message.
- Attempt count.
- Last updated time.

Actions:

- `Retry selected`
- `Retry all failed`

Retry semantics:

- Only failed items are requeued.
- Running items are left untouched.
- Parent job counts are recomputed after retry.
- The item returns to pending/waiting and is picked up by the relevant worker later.

### Job Item Table

The bottom table remains the detailed source of truth.

Filters:

- All
- Running
- Waiting
- Failed
- Completed

Columns:

- Repository or target
- Worker
- Stage
- Status
- Progress
- Attempts
- Updated
- Error

Each row can expand to show:

- Job id.
- Job item id.
- Raw stage id.
- Payload key fields.
- Full error text.
- Result key fields, when available.

The table must remain dense and scannable. It should use rows and compact controls, not large decorative cards.

## Empty States

The UI must not imply that analysis has started when prerequisites are missing.

### No Active GitHub Account

Show the login page. The app shell should not show project pages until GitHub login succeeds.

### GitHub Connected, AI Not Configured

Home and Jobs should show a setup state:

- GitHub connected.
- AI analysis is not configured.
- Button to open Settings.

No repository analysis should appear as running.

### AI Configured, No Synced Repositories

Show a sync prompt:

- GitHub connected.
- AI configured.
- No repository data yet.
- Button to sync GitHub Stars.

### Synced Data, No Analysis Jobs

Show a neutral state:

- Repositories are synced.
- No active analysis jobs.
- Explain whether analysis is waiting for configuration, queued, or complete.

## Data Requirements

The frontend should receive enough data to avoid guessing:

- Per-worker summary derived from `jobs` and `job_items`.
- Current running item per worker.
- Queue counts per worker.
- Failed items with target label, stage, error, attempts, and updated timestamp.
- Parent job progress and status.
- Human-readable stage labels can remain frontend i18n mappings, but raw stages must be included for details.

If the existing job center payload does not expose a field needed by this UI, extend the payload instead of inferring from table rows in multiple components.

## Component Plan

Expected frontend components:

- `BackgroundJobSummary`: compact toolbar summary.
- `BackgroundJobsDrawer`: quick worker status and recent failures.
- `JobWorkerLane`: one diagnostic lane for analysis or vector indexing.
- `JobFailurePanel`: failed item triage and retry actions.
- `JobItemsTable`: filterable detailed table.
- `JobItemDetails`: expanded raw/debug information.

Existing components can be reused or refactored:

- `WorkspaceToolbarStatus` should host the compact summary.
- `JobCenterPage` should become the workbench container.
- `BackgroundJobsDrawer` supersedes the current job-related use of `ActivityDrawer`. The UI should not maintain two separate drawers for the same background runtime state. If `ActivityDrawer` remains in the codebase, it should be a thin wrapper around the same jobs payload and interaction model.

## Interaction Rules

- Poll or event-refresh job data often enough that active stages feel current.
- Job events should refresh the relevant worker lane and table without requiring manual reload.
- Retry actions must show affected item count.
- Retry actions must not hide failures until the backend confirms the requeue.
- Failed filter should include parent jobs with failed items, not only parent jobs whose status is failed.
- Running filter should include pending, waiting, and running items if they are part of active background work.

## Testing

Frontend tests should cover:

- Toolbar summary renders analysis and vector progress separately.
- Drawer opens from toolbar summary and failed count.
- Worker lanes render current item, readable stage, counts, and last update.
- Failure panel shows failed item details and calls retry.
- Retry button is disabled while retry is in progress.
- Failed filter includes jobs with failed item counts.
- Empty states distinguish missing GitHub login, missing AI config, no synced data, and no active jobs.
- Chinese labels are readable and use `后台作业` / `作业`, not old `任务中心` copy.

Backend command tests should cover:

- Job center payload includes worker summaries.
- Running item selection is deterministic.
- Failed items include attempt count and error.
- Retry requeues failed items only and leaves running items unchanged.

## Out Of Scope

- Manual pause/resume controls.
- Worker concurrency controls.
- Full historical audit timeline.
- Automatic failure classification beyond displaying stage and error.
- Changing the underlying jobs schema unless the payload cannot be produced otherwise.
