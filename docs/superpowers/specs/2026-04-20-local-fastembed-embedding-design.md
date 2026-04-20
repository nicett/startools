# Local FastEmbed Embedding Design

Date: 2026-04-20

## Summary

This design replaces the current "embedding API only" semantic search path with a provider-based embedding architecture that supports local embedding models through `fastembed-rs`.

The product goal is straightforward:

- keep cloud chat analysis with `qwen3.6-plus`,
- move semantic vector generation to a local model by default,
- preserve the current task pipeline and LanceDB storage model,
- keep the desktop app usable on lower-spec machines.

The default local embedding model for the first iteration is:

- `intfloat/multilingual-e5-small`

This is the best fit for the current product constraints:

- most GitHub repository content is English,
- users may search in Chinese or English,
- and the app must remain practical on modest hardware.

## Product Goal

The current architecture assumes that semantic indexing requires an external embedding API. That assumption no longer fits the user's actual deployment constraints:

- the available Alibaba Coding Plan models are chat models only,
- there is no usable embedding model in the current plan,
- and the desktop app should still provide semantic project search.

This phase changes the system so that:

1. repository analysis still runs through a remote chat model,
2. repository vector indexing can run locally,
3. AI Finder keeps semantic retrieval without depending on paid embedding APIs,
4. the default setup stays reasonable for lower-spec desktops.

## Scope

This phase implements:

- a new local embedding provider based on `fastembed-rs`,
- provider-based vector store construction for both local and OpenAI-compatible embedding modes,
- default local embedding configuration using `multilingual-e5-small`,
- first-use local model download and cache behavior,
- settings UI updates that explain local semantic search clearly,
- task worker support for local vector indexing,
- tests for provider selection, vector indexing, and settings behavior.

## Non-Goals

This phase does not implement:

- a full model marketplace or arbitrary Hugging Face model input,
- multiple local model presets in the first release,
- GPU-specific configuration,
- hybrid dense + sparse retrieval,
- automatic reindex migration when users later change embedding models,
- a download manager UI beyond clear settings and task/status messaging.

## Core Decision

The key design decision is to treat embedding as a provider choice, not as a hardcoded API path.

The system will support:

- `openai-compatible`
- `local-fastembed`

The existing task system, repository indexing pipeline, and LanceDB metadata model remain intact. Only the vector generation backend changes.

This keeps the feature scoped and avoids rewriting search, indexing, or task orchestration.

## Architecture

### High-Level Flow

The repository pipeline becomes:

```text
GitHub sync -> AnalyzeRepo task -> BuildRepoVectorIndex task -> AI Finder
```

Responsibilities remain:

- `AnalyzeRepo`: cloud chat model creates repository analysis
- `BuildRepoVectorIndex`: local or remote embedding provider generates vectors
- `AI Finder`: reads existing vector data and lexical data for ranking

This phase does not change the shape of the pipeline. It only changes how vectors are produced.

### Provider Split

Chat and embedding are explicitly separated:

- Chat provider:
  - keeps current `openai-compatible` and `anthropic` behavior
  - used for repository analysis and health checks
- Embedding provider:
  - supports `openai-compatible` for external embeddings
  - adds `local-fastembed` for local embeddings

This matches the real model landscape: chat and embedding are different capabilities and must not be conflated in settings or implementation.

## Backend Design

### Vector Store Abstraction

The existing `VectorStore` trait remains the main abstraction boundary.

The current `LanceDbVectorStore` stays in place for OpenAI-compatible embeddings.

A new local implementation will be added:

- `FastEmbedVectorStore`

Both implementations must support:

- `upsert_text`
- `search`

The rest of the indexing and retrieval pipeline should remain unaware of which embedding backend is active.

### Configuration Model

The existing settings structure already stores:

- `embedding_provider`
- `embedding_base_url`
- `embedding_api_key`
- `embedding_model`

That structure is sufficient for this phase.

Rules:

- when `embedding_provider = local-fastembed`
  - `embedding_model` is required
  - `embedding_base_url` is ignored
  - `embedding_api_key` is ignored
- when `embedding_provider = openai-compatible`
  - `embedding_model` is required
  - `embedding_api_key` is required
  - `embedding_base_url` remains optional

This avoids schema churn while keeping provider behavior explicit.

### Default Local Model

The first local default is:

- `intfloat/multilingual-e5-small`

Reasoning:

- better fit than English-only models for Chinese/English query input,
- lighter than `multilingual-e5-base`,
- lower first-run download cost,
- more suitable for lower-spec CPUs.

This is a product default, not a hard lock. The architecture should allow future local model expansion without redesign.

### Model Download and Cache

When local embedding is first used:

- the app downloads the model through `fastembed-rs`,
- caches it locally,
- and reuses the cached model for later indexing and queries.

Behavior requirements:

- first-use download must be implicit but user-visible through settings copy and task/status messaging,
- repeated app launches must not redownload the model when the cache is already present,
- model initialization failures must surface as honest task or status errors.

The exact cache directory may remain library-managed in the first iteration unless a product-specific override is required by implementation constraints.

### Task Worker Behavior

`BuildRepoVectorIndex` must become available whenever embedding configuration is valid for either:

- `openai-compatible`, or
- `local-fastembed`

This means `configured_vector_store` must branch on provider instead of requiring API credentials unconditionally.

The task worker does not need a new task kind. The current `BuildRepoVectorIndex` task remains correct.

### Search Behavior

AI Finder continues the current model:

1. lexical retrieval over synced repository data,
2. semantic retrieval over existing vectors,
3. merged ranking and evidence output.

No query-time vector building is introduced.

When local embedding is enabled:

- index creation uses the local model,
- search query embedding uses the same local model,
- the vector space remains consistent.

Consistency of embedding space is mandatory. The same configured local model must be used for both index writes and query embedding.

## Frontend Design

### Settings Structure

The settings page should make the separation between analysis and retrieval explicit.

#### Analysis Section

Keep the current cloud chat model settings:

- provider
- base URL
- API key
- model
- optional token price fields

This section continues to drive repository analysis only.

#### Semantic Search Section

Replace the current embedding configuration presentation with a mode-oriented UI:

- retrieval provider:
  - `Local model`
  - `OpenAI-compatible API`
- model name

Conditional fields:

- for `Local model`
  - show only model selection/input
  - hide embedding base URL and API key inputs
  - show a note that first use downloads the local model and caches it
- for `OpenAI-compatible API`
  - show model, base URL, and API key inputs

This reduces user confusion and aligns the UI with actual capability boundaries.

### Default UX

For first-time users, semantic retrieval should default to:

- provider: `local-fastembed`
- model: `intfloat/multilingual-e5-small`

This keeps the app usable out of the box once the user has configured chat analysis.

### User Messaging

The settings page should explain:

- local semantic retrieval does not require a cloud embedding API,
- the first use downloads the retrieval model,
- repository analysis and semantic retrieval use different models.

The language should stay product-facing, not ML-internal.

## Error Handling

### Local Model Initialization Failure

If the local model fails to download or initialize:

- `BuildRepoVectorIndex` should fail explicitly,
- the failure should be visible in Task Center,
- AI Finder should continue lexical fallback behavior,
- existing repository analysis must remain intact.

### Configuration Errors

If `embedding_provider = local-fastembed` and `embedding_model` is missing:

- the vector store is unavailable,
- index tasks remain unhandled,
- status/error messaging should clearly identify configuration as the cause.

### Cache or Runtime Failures

Local embedding failures must not corrupt LanceDB rows or `vector_documents` metadata. The write path remains:

1. compute embedding,
2. write LanceDB row,
3. update `vector_documents` metadata

If embedding generation fails, later persistence steps must not run.

## Performance Expectations

This phase explicitly optimizes for acceptable behavior on lower-spec machines.

Expected trade-offs:

- first local model initialization is slower than later runs,
- local indexing will use CPU and may take time on large libraries,
- but ongoing query latency should remain practical for a desktop tool,
- and no additional cloud embedding cost is introduced.

The default `multilingual-e5-small` choice is primarily a product performance decision, not a benchmark-maximizing decision.

## Testing Strategy

Implementation should add or update tests for:

- vector store selection based on `embedding_provider`,
- local embedding configuration validation,
- task worker support for `local-fastembed`,
- repository vector index build success with local provider,
- lexical fallback when local vector search is unavailable,
- settings UI conditional rendering for local vs API embedding modes,
- persistence of local embedding provider settings without requiring API credentials.

Where possible, unit tests should isolate provider selection logic from actual model download behavior. Full real-model runtime verification can remain a manual validation step.

## Acceptance Criteria

The feature is complete when:

1. users can configure semantic retrieval with `local-fastembed`,
2. the default local retrieval model is `intfloat/multilingual-e5-small`,
3. repository analysis still works with the configured chat provider,
4. `BuildRepoVectorIndex` runs when local embedding is configured,
5. AI Finder uses locally generated vectors for semantic retrieval,
6. settings no longer force users to enter embedding API credentials for local mode,
7. failures in local embedding leave analysis results intact and visible,
8. the app remains usable on lower-spec machines with the default local model.
