# Analysis-Driven Vector Indexing Design

Date: 2026-04-20

## Summary

This design moves repository vector indexing off the AI Finder query path and into the background task pipeline.

The new rule is simple:

- GitHub sync stores repositories and schedules analysis.
- Repository analysis stores structured AI output.
- Successful analysis schedules a vector indexing task.
- AI Finder consumes existing vector data when available and falls back to lexical retrieval when it is not.

This removes the current "query-time indexing" behavior. Search should search. It should not silently build infrastructure on the user's first query.

## Product Goal

The user experience problem is not only retrieval quality. It is also predictability:

- the first AI search should not unpredictably become slower because indexing happens on demand,
- analysis success should not be coupled to embedding provider availability,
- and the application should have a clean internal model for "analyzed" versus "search-indexed".

The goal of this phase is to make semantic retrieval operationally correct and easier to scale:

1. keep GitHub sync responsive,
2. keep repository analysis independent,
3. make vector indexing a first-class background job,
4. keep AI Finder fast and predictable.

## Scope

This phase implements:

- a new background task for repository vector indexing,
- automatic scheduling of that task after successful repository analysis,
- vector index generation only for repositories with completed AI analysis,
- idempotent vector document upsert behavior,
- AI Finder semantic retrieval that only reads already-built vector data,
- lexical fallback when vector data is unavailable.

## Non-Goals

This phase does not implement:

- UI surfacing for vector index status,
- a manual full-rebuild index action,
- automatic reindex for embedding model changes,
- batch scheduling policies beyond the existing task queue,
- vector indexing for repositories that have not completed AI analysis.

## Architectural Boundary

The feature pipeline becomes:

```text
GitHub star sync -> AnalyzeRepo task -> BuildRepoVectorIndex task -> AI Finder retrieval
```

Each stage has one clear responsibility:

- `Sync Stars`: synchronize repository metadata and enqueue repository analysis when needed.
- `AnalyzeRepo`: generate and store AI analysis.
- `BuildRepoVectorIndex`: generate embeddings from stored repository data and update LanceDB + `vector_documents`.
- `AI Finder`: read lexical and semantic signals for ranking, without performing background indexing work.

This separation is the main design decision. It avoids mixing user-facing query latency with background indexing concerns.

## Task Model

## New Task Kind

Add a new task kind:

- `BuildRepoVectorIndex`

Its payload should minimally contain:

- `repository_id`

No additional data should be duplicated into the task payload. The task should load the current repository metadata and analysis from storage at execution time.

## Scheduling Rules

### During GitHub Sync

`Sync Stars` should continue to:

- upsert repository metadata,
- mark unstarred repositories,
- enqueue `AnalyzeRepo` for repositories that need analysis.

`Sync Stars` should **not** enqueue vector indexing tasks directly.

### After Repository Analysis

When `AnalyzeRepo` succeeds and its output is persisted:

- check whether a vector indexing task is already active for the repository,
- check whether the current vector document is already up to date,
- enqueue `BuildRepoVectorIndex` only when indexing work is required.

This keeps the queue clean and avoids redundant indexing churn.

## Execution Rules

## BuildRepoVectorIndex Preconditions

The indexing task should only succeed when:

- the repository exists,
- the repository belongs to the current synced data set,
- a saved repository analysis exists,
- embedding configuration is complete enough to construct the vector store.

If the repository analysis is missing, the task should fail explicitly instead of silently succeeding.

If embedding configuration is incomplete, the task should also fail explicitly. This preserves an honest system state and allows retry after configuration is fixed.

## Vector Source Text

This phase indexes only repositories with saved AI analysis.

The vector source text should be derived from:

- repository full name,
- repository description when present,
- primary language when present,
- topics when present,
- saved AI summary.

The AI summary is the main semantic anchor. Repository metadata remains supportive context.

## Idempotency

The vector indexing task must be idempotent:

- repeated execution for the same repository must not create duplicate semantic rows,
- unchanged source text should not trigger unnecessary rewrites,
- changed source text should replace the existing vector document deterministically.

The natural key remains:

- `entity_type = repository`
- `entity_id = repository_id`
- `document_kind = repo_analysis_summary`

`vector_documents` remains the local metadata registry for indexed repository documents.

## Failure Semantics

This design intentionally separates analysis success from indexing success.

### Analysis Failure

If `AnalyzeRepo` fails:

- no vector indexing task should be created.

### Indexing Failure

If `BuildRepoVectorIndex` fails:

- repository analysis data must remain stored,
- the indexing task must fail independently,
- the failure must be retryable through the existing task system,
- AI Finder must continue to function via lexical fallback.

This ensures that embedding-provider instability cannot erase successful analysis work.

## AI Finder Behavior

AI Finder should stop doing on-demand vector preparation.

The search path becomes:

1. run lexical retrieval over local repository metadata and saved summaries,
2. query semantic hits only from already-indexed vector documents,
3. merge lexical and semantic candidates,
4. return ranked results with evidence.

If a repository has not been indexed yet, it can still appear through lexical ranking.

This is an important product behavior change: semantic search becomes "eventually available after analysis" rather than "built on first query."

## Data Consistency

The repository analysis row is the source of truth for whether semantic indexing is allowed.

The vector document row is the source of truth for whether semantic indexing is current.

The design does not introduce a third status table in this phase. Existing storage plus the task queue is enough:

- analysis presence indicates eligibility,
- vector document presence and source text indicate indexed state,
- task rows indicate in-flight or failed indexing work.

## Performance Expectations

This design prefers predictable search latency over immediate semantic coverage.

Trade-off:

- newly synced repositories may not be semantically searchable until analysis and indexing complete,
- but AI Finder avoids doing surprise background infrastructure work during user queries.

That trade is acceptable because lexical fallback still returns useful results while indexing catches up.

## Testing Strategy

The implementation should cover:

- analysis success enqueues `BuildRepoVectorIndex`,
- duplicate active index tasks are not enqueued,
- indexing tasks succeed when saved analysis exists and embedding config is valid,
- indexing tasks fail cleanly when saved analysis is missing,
- indexing task failure does not roll back saved analysis,
- AI Finder no longer performs query-time vector upserts.

Both task-chain behavior and vector metadata persistence need explicit tests.

## Acceptance Criteria

The feature is complete when:

1. `Sync Stars` does not build vector indexes directly,
2. successful repository analysis can enqueue `BuildRepoVectorIndex`,
3. `BuildRepoVectorIndex` writes LanceDB data and `vector_documents` metadata,
4. indexing can be retried independently of repository analysis,
5. AI Finder no longer creates vector documents during search,
6. lexical retrieval still works when semantic data is unavailable,
7. repeated indexing stays idempotent and clean.
