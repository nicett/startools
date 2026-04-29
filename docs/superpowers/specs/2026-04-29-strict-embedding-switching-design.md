# Strict Embedding Model Switching Design

## Goal

Make embedding model switching safe, explainable, and recoverable. Users can choose a new local embedding model, the app builds that model's index in the background, AI search keeps using the last ready active index while the new index is building, and the app automatically switches to the new model only after its index is ready.

## Confirmed Product Rules

- Use the strict consistency model.
- `embedding_model` is the desired model selected by the user.
- `active_embedding_model` is the model actually used by AI search.
- AI search must only use a ready active index.
- While a newly selected model is building, AI search continues to use the previous ready active model.
- When the desired model index completes, the backend automatically promotes it to active.
- Activity UI uses the existing top status indicator and right-side drawer, enhanced with clearer explanations and actions.
- A separate full background-task page is out of scope for this phase.

## Current State

The app already has most of the data structures needed:

- Controller SQLite settings store `embedding_provider`, `embedding_model`, `active_embedding_provider`, and `active_embedding_model`.
- Account SQLite stores `vector_indexes`, `embedding_index_jobs`, `repo_embedding_status`, `vector_documents`, and queued `build_repo_vector_index` tasks.
- LanceDB vectors are scoped by embedding provider and model path.
- `start_or_resume_embedding_index_job` creates or resumes model-specific index work.
- Task runner promotes active embedding model when pending vector work is complete and the desired model matches the completed job.
- `semantic_search` and AI Finder already build vector stores from active embedding settings.
- Activity events and Activity Center now expose background state to the frontend.

The remaining problem is product completeness: the UI and command contracts do not yet make the desired-vs-active behavior clear enough, search availability does not expose a precise reason to the user, and Activity Drawer is not yet the primary explanation surface for model switching and indexing.

## Architecture

Keep the existing storage model:

- SQLite remains the durable source of truth for settings, repository analysis, task state, index jobs, and per-repository embedding status.
- LanceDB remains a rebuildable cache scoped by provider and model.
- Activity events remain transient refresh signals.

The phase adds an explicit "embedding readiness" contract that is shared by backend commands and frontend UI.

```text
User selects desired embedding model
  |
  v
Save settings validates model installation
  |
  v
If target index is ready:
  promote active model immediately
Else:
  save desired model and start/resume embedding_index_job
  keep active model unchanged
  show target index build progress
  AI search keeps using active ready model
  |
  v
When job completes:
  backend promotes desired model to active
  Activity Center and settings refresh show active == desired
```

## Backend Design

### Embedding Readiness Contract

Add a backend helper that evaluates desired and active model state for the mounted account.

The helper returns:

- `desired_provider`
- `desired_model`
- `active_provider`
- `active_model`
- `desired_index_status`
- `active_index_status`
- `desired_index_progress`
- `active_search_available`
- `search_provider`
- `search_model`
- `search_unavailable_reason`
- `pending_promotion`

`active_search_available` is true only when:

- `active_embedding_provider` and `active_embedding_model` are set,
- the active model is still supported and installed when it is local,
- the active vector index is ready or completed,
- a vector store can be built for the active model.

The search layer should continue returning rule-based AI Finder results when vector search is unavailable only if that is the existing AI Finder behavior. Semantic/vector search actions must expose the unavailable reason instead of silently implying that semantic search is active.

### Save Settings Behavior

When saving embedding settings:

- Validate local model installation before accepting a desired local model.
- Persist desired `embedding_provider` and `embedding_model`.
- If desired model equals active model, no rebuild is required.
- If desired model differs from active model and its index is completed, promote it immediately.
- If desired model differs from active model and its index is missing, running, pending, failed, or stale, start or resume the index job and keep active unchanged.
- If desired model index is failed, retrying the save or pressing "Retry index" should restart or resume the same model job without deleting old active index data.

### Promotion Behavior

Promotion means updating only:

- `active_embedding_provider`
- `active_embedding_model`

Promotion must not delete old vector documents, old `repo_embedding_status`, old `embedding_index_jobs`, or old LanceDB tables/directories.

Promotion occurs when:

- the desired provider/model equals the completed job provider/model,
- there are no pending or running vector index tasks for that provider/model,
- `repo_ids_requiring_embedding(provider, model)` is empty,
- the vector index state is ready or completed.

### Search Availability

AI search and semantic search must use active model settings, not desired model settings.

If active search is available:

- Search runs against `active_embedding_provider` and `active_embedding_model`.
- When desired differs from active, response payloads or UI state should expose that the new desired model is still building.

If active search is unavailable:

- Disable semantic/vector search entry points in the frontend.
- Return or display a concrete reason:
  - no active embedding model,
  - active model not installed,
  - active index missing,
  - active index building,
  - active index failed,
  - vector store unavailable.

AI Finder controls that present themselves as AI or semantic search must be disabled when active search is unavailable. Existing backend rule-based fallback can remain for internal safety, but the user-facing AI search flow must not silently downgrade to non-vector search in this phase.

### Activity Center Payload

Extend the existing activity payload model rather than creating a new page.

Activity Center should include an embedding/search summary item when desired and active differ or when search is unavailable:

- Current search model: active provider/model.
- Desired model: selected provider/model.
- Target index status and progress.
- Whether AI search is using the old active model.
- Action for failed or missing target index: retry/start build.
- Action for configuration problems: open settings.

The top Activity Indicator remains compact. It should show active work only while there is active work. The drawer provides the explanation.

## Frontend Design

### Settings Page

Settings should show desired and active model as separate concepts:

- "Selected embedding model" is the desired model.
- "Current search model" is the active model.
- When desired differs from active, show a notice:
  - "Index for `<desired>` is building. Search is still using `<active>`."
- When desired index completes and active switches, show normal ready state.
- When no active index exists, show:
  - "AI search is unavailable until the first vector index is built."

Saving is allowed when the selected local model is installed. Saving should not be blocked merely because another index is currently building; instead, the backend keeps active unchanged and starts or resumes the desired job. If the backend cannot safely start the job, it returns a clear error.

### Search UI

Search UI must expose current search model state:

- If active search is ready, show the active model label near AI search or in status text.
- If desired differs from active, show a passive warning or info line that the new model is building.
- If no active ready index exists, disable vector/semantic search and show the concrete reason.

This avoids the confusing state where a user selects Base but the app silently searches Small.

### Activity Drawer

Use the existing right-side drawer and improve its content hierarchy:

- Header summary: active work count, failed work count, last update.
- Embedding section:
  - current search model,
  - selected desired model,
  - target index progress,
  - final state message.
- Task cards:
  - Star sync,
  - repository analysis,
  - embedding index,
  - model download.
- Actions:
  - open settings,
  - open task center,
  - retry failed repository tasks,
  - start or retry index build.

The drawer should not become a raw event log. It should remain an aggregate task center backed by durable state.

## Error Handling

- Local desired model not installed: reject save and keep previous settings.
- Desired index build fails: keep active unchanged; show failure in settings and Activity Drawer; allow retry.
- App restarts during index build: recover pending/running `embedding_index_jobs` and continue work.
- App restarts after job completes but before promotion: startup recovery promotes only if desired still matches completed job.
- Active model cache is deleted: search becomes unavailable with "active model not installed"; desired setting remains unchanged until user fixes it.
- Old active index should never be deleted automatically during target model build.

## Testing Strategy

Backend tests:

- Saving a new installed desired model with missing index starts job and keeps active unchanged.
- Saving a desired model with completed index promotes active immediately.
- Completing target model job promotes active when desired still matches.
- Completing target model job does not promote when desired changed to another model.
- Search availability reports ready active model while desired model is building.
- Search availability reports concrete unavailable reasons when active model/index is missing.
- Retry index action resumes the same target model without deleting old index records.

Frontend tests:

- Settings page shows selected model and current search model separately.
- Desired differs from active shows "building, search still uses active" message.
- AI search is disabled when no active ready index exists.
- Activity Drawer shows embedding index progress and the active/desired distinction.
- Retry/open settings actions call the expected handlers.

Integration smoke:

- Install model A, build index, active becomes A.
- Select installed model B, job starts, active remains A.
- Search during B build uses A.
- B job completes, active becomes B.
- Old A index remains present.

## Out Of Scope

- A standalone background-task management page.
- Deleting old model indexes automatically.
- Pausing or cancelling embedding index jobs.
- Re-analyzing repositories with Qwen when switching embedding models.
- Streaming exact model download bytes through activity events beyond the existing install progress command.

## Implementation Notes

- Prefer extending `SettingsPayload` or adding a focused readiness payload over duplicating readiness logic in the frontend.
- Keep promotion logic centralized so `save_settings`, task runner completion, and startup recovery use the same rules.
- Keep Activity Center backed by durable SQLite state; use activity events only to refresh it quickly.
- Use existing `repo_embedding_status` and `embedding_index_jobs` for resumability.
