# Job Observability Design

## Goal

Make background analysis and vector indexing understandable while they run. The user should be able to tell whether work is waiting for analysis, running LLM analysis, waiting for vector indexing, already searchable, or failed.

## Chosen Direction

Use the approved A+B approach:

- Enhance the existing task center instead of creating a new page.
- Add a pipeline summary above the worker lanes.
- Keep the existing worker lanes and job table as the detailed view.

## User Experience

The task center shows:

- Pipeline cards: waiting for analysis, analyzing, waiting for vector indexing, searchable, failed.
- Worker lanes: Analysis Worker and Vector Worker with current item, localized stage, progress, and counts.
- Job table: existing rows and expanded details remain available for failures and raw diagnostics.

The "searchable" count means repositories whose analysis has been embedded for the active vector model and can already appear in AI search. It does not wait for the full index job to finish.

## Data Flow

The first implementation derives the pipeline from existing `JobCenterPayload` data:

- Analysis waiting: pending repository analysis items.
- Analyzing: running repository analysis items.
- Vector waiting: pending embedding index items.
- Searchable: succeeded embedding index items.
- Failed: failed repository analysis plus failed embedding index items.

If future accuracy requires model-aware dependency counts, the backend can add a dedicated `pipeline` object to `JobCenterPayload`. That is intentionally out of this pass because current payloads already contain enough data for visible progress.

## Error Handling

Failed counts stay visible in the pipeline and continue to link naturally to the existing failed filter and failure panel. Retry behavior remains unchanged: retrying failed items requeues them instead of overwriting active jobs.

## Testing

Frontend tests cover:

- Pipeline cards render from real `JobCenterPayload` counts.
- Searchable count appears when vector indexing has succeeded items while other items are still pending.
- Human-readable stage labels still replace raw stage ids like `analysis_running_llm`.

Existing backend tests cover partial vector search availability and semantic search behavior.
