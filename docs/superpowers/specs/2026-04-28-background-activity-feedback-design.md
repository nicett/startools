# Background Activity Feedback Design

Date: 2026-04-28

## Problem

StarTools now has several long-running background operations:

- Star sync: discovers starred repositories and refreshes metadata.
- README / repository analysis: stores structured LLM analysis in SQLite.
- Embedding index build: creates model-specific LanceDB vector indexes from saved analysis.
- Local embedding model installation: downloads model files into the application data directory.

These operations currently surface in different places. Star sync has its own sync center, repository analysis appears in the task center, embedding index state appears in Settings, and model download state is embedded in the local model selector. This makes the app feel stuck when one operation depends on another.

The clearest example is switching embedding models. Settings can show `Building vector index: 0 / 706` while analysis tasks are still running successfully elsewhere. The user cannot tell whether indexing is blocked, waiting for analysis output, or failing.

## Goals

- Provide one global, always-available view of current background activity.
- Explain dependency-driven waiting states, especially embedding index `0 / N`.
- Keep Settings focused on configuration rather than task monitoring.
- Preserve access to existing detailed task and sync pages.
- Avoid blocking search UI unnecessarily. If semantic index is unavailable, AI Finder should continue in basic retrieval mode.
- Keep the first implementation small enough to ship without redesigning every background system into event-driven jobs.

## Non-Goals

- Replace the existing task center in the first iteration.
- Implement a full push/event system immediately.
- Add cancellation for every task type in the first iteration.
- Persist a complete historical timeline for every background activity beyond existing sync/task history.

## Recommended UX

Use a B + C combination:

- B: a right-side lightweight activity popover for quick status.
- C: a unified activity drawer for detailed state, failures, and navigation.

The top progress bar is not the default. It should be reserved for app-wide blocking or first-run onboarding states where the entire product is clearly dominated by one operation.

## Activity Popover

The popover is a small control in the top-right workspace toolbar.

It shows:

- A badge count for active or failed background activities.
- The highest-priority active item.
- Up to two secondary items.
- A compact progress bar for the primary item when progress is meaningful.
- A link or click target to open the full activity drawer.

Priority order:

1. Failed activity requiring user attention.
2. Embedding index build for the desired model.
3. Running sync.
4. Running repository analysis.
5. Local model download.
6. Pending tasks.

The popover should not be modal. It should not hide core navigation. It can auto-collapse to a badge after a short period, but the badge remains visible while work is active or failed.

## Activity Drawer

The drawer opens from the right. It does not navigate away from the current page.

It shows cards for:

- Star sync.
- Repository analysis tasks.
- Embedding index build.
- Local model downloads.
- Recent failures.

Each card has:

- Status: idle, pending, running, waiting, completed, failed.
- Human-readable detail.
- Progress if available.
- Last update time if available.
- Action target such as "Open task center", "Open sync center", "Open settings", or "Retry".

The drawer should distinguish `running` from `waiting`.

Example embedding index states:

- `running`: embedding tasks are actively being processed.
- `waiting`: target index requires repositories whose analysis is not ready yet.
- `completed`: active or desired model index is ready.
- `failed`: at least one index task failed and needs retry.

## Embedding Index Explanation

The current `0 / 706` display is insufficient because the denominator is the number of repositories that need an embedding for the selected model, not necessarily the number that can be indexed immediately.

The UI should show more context:

- `Indexed: 0 / 706`
- `Ready to index: 0`
- `Waiting for analysis: 706`
- `Failed: 0`

When `Ready to index` is `0` and `Waiting for analysis` is greater than `0`, the primary message should be:

> Waiting for repository analysis. The vector index will advance automatically as analysis finishes.

This prevents the user from interpreting `0 / 706` as a stuck index job.

## Data Model

Add a new aggregated frontend payload rather than forcing each UI component to call separate APIs.

Proposed command:

```rust
#[tauri::command]
async fn get_activity_center() -> Result<ActivityCenterPayload, CommandError>
```

Proposed payload shape:

```ts
interface ActivityCenterPayload {
  summary: ActivitySummary;
  items: ActivityItem[];
  updated_at_ts: number;
}

interface ActivitySummary {
  active_count: number;
  failed_count: number;
  primary_label: string | null;
  primary_progress: ActivityProgress | null;
}

interface ActivityItem {
  id: string;
  kind: "sync" | "analysis" | "embedding_index" | "model_download";
  title: string;
  status: "idle" | "pending" | "running" | "waiting" | "completed" | "failed";
  detail: string;
  progress: ActivityProgress | null;
  severity: "info" | "success" | "warning" | "error";
  action: ActivityAction | null;
  updated_at_ts: number | null;
}

interface ActivityProgress {
  completed: number;
  total: number;
  label: string;
}

interface ActivityAction {
  label: string;
  target: "sync_center" | "task_center" | "settings";
  filter?: string;
}
```

## Backend Aggregation

The backend should compute `ActivityCenterPayload` from existing data first:

- Sync center snapshot for current sync status.
- Task center counts and rows for analysis/index tasks.
- Settings `vector_index` and embedding index job tables.
- Local model install progress when there is an in-flight frontend install state.

For embedding index, the backend should add dependency-aware counts:

- Total repositories requiring embedding for the desired model.
- Repositories with saved analysis and not embedded.
- Repositories missing analysis.
- Failed repo embedding statuses.
- Pending/running vector index task counts.

This can be added as an extension to the settings payload or as fields inside the new activity payload. Prefer the activity payload so Settings stays focused.

## Frontend Integration

Add two components:

- `ActivityIndicator`: top-right toolbar badge/popover.
- `ActivityDrawer`: detailed right-side drawer.

`App.tsx` owns:

- `activityPayload`
- `isActivityDrawerOpen`
- `isActivityLoading`
- polling interval while active work exists

Polling rules:

- Poll every 2 seconds when active work exists.
- Poll every 10-15 seconds when idle and app is focused.
- Refresh immediately after actions that create work: sync, save embedding model, install model, analyze repo.

The existing task center and sync center remain available. The activity drawer links into them instead of duplicating every detail.

## Settings Page Changes

Settings should retain:

- Desired embedding model.
- Active search index model.
- Local model install/delete controls.
- A concise index status summary.

Settings should not be the only place where index progress is visible. If the index is building or waiting, it should link to the activity drawer.

## Error Handling

Failed activities should be visible from the badge even if the user never opens the task center.

Embedding index failure copy should distinguish:

- Model not installed.
- Vector store unavailable.
- Repository-specific indexing failure.
- Waiting on analysis.
- Previous job failed and can be retried.

The first implementation can route retry to existing actions:

- Retry failed repository tasks through task center if available.
- Re-run embedding index build through the existing `start_embedding_index_build` command.

## Testing

Backend tests:

- Activity payload reports sync running.
- Activity payload reports analysis running/pending.
- Activity payload reports embedding index running with progress.
- Activity payload reports embedding index waiting when all required repositories lack analysis.
- Activity payload reports failed embedding status.

Frontend tests:

- Activity indicator shows active count and primary label.
- Popover shows embedding index waiting explanation.
- Drawer links to task center and sync center.
- Saving a new embedding model refreshes activity state.
- AI Finder remains enabled when semantic index is missing and basic retrieval is available.

## Implementation Phases

Phase 1:

- Add backend activity aggregation command.
- Add activity indicator and drawer.
- Poll activity state in `App.tsx`.
- Show waiting explanation for embedding index.

Phase 2:

- Add richer retry actions.
- Add event-based updates from Tauri for sync/analyze/embed milestones.
- Reduce polling once event coverage is complete.

Phase 3:

- Convert more long-running commands to explicit Job APIs where needed.
- Add cancellation or pause controls where safe.

## Open Decisions

- The first implementation should use polling, not events, to reduce risk.
- The drawer should be right-side, not a full page, because it is an overlay for background context.
- The existing task center remains the detailed task table.
