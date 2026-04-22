# Multilingual Search, Topic Filters, Storage Usage, and Time Handling Design

Date: 2026-04-23

## Summary

This design refines repository discovery and system status presentation in three areas:

- AI search should support direct cross-language semantic retrieval instead of behaving like English expansion is the primary path.
- Topic filtering should stop assuming the user already knows GitHub topics and should provide intent-first entry points.
- Settings should expose local storage usage, while all internal system event times move to Unix timestamps and all UI time rendering uses the local machine time zone.

This document extends and partially supersedes the search-related parts of [2026-04-22-sync-center-task-center-and-search-experience-design.md](./2026-04-22-sync-center-task-center-and-search-experience-design.md), especially where the older design described Chinese search mainly as a direct-search-plus-English-fallback behavior without explicit locale-aware primary-path rules, merged ranking rules, and unified time handling requirements.

## Product Goals

This phase must achieve six product outcomes:

1. Chinese users can enter Chinese naturally and still find primarily English repositories.
2. English users keep an English-first retrieval path without unnecessary multilingual behavior.
3. Topic filtering becomes usable for people who do not know GitHub topic vocabulary.
4. Settings clearly show how much local storage SQLite and vector indexing consume.
5. Sync and task timestamps display consistently in the machine's local time zone.
6. Internal system event timestamps use one storage format that is easy to compare, sort, and format.

## Scope

This phase implements:

- locale-aware primary search path selection,
- input-language-aware override of the default primary path,
- direct semantic retrieval as the first search step,
- cross-language expansion only as recall enhancement,
- merged ranking and deduplication across retrieval passes,
- intent-first topic recommendations in browse filters,
- topic search that can map Chinese prompts to English topic candidates,
- settings storage usage metrics for SQLite, vector DB, and total local storage,
- Unix timestamp storage for internal system event times,
- unified local-time rendering for sync, task, and related status timestamps.

## Non-Goals

This phase does not implement:

- full AI chat-style multilingual query rewriting for every search,
- user-selectable display time zones,
- disk usage accounting for model caches, logs, or every file the application touches,
- a fully dynamic taxonomy generator for topic intent groups,
- a total rewrite of repository indexing or vector storage backends.

## Design Principles

1. Cross-language semantic retrieval is a core capability, not an exception path.
2. System locale should influence defaults but should not override an explicitly different user input language.
3. Search should remain explainable: enhancement may be visible, but only when it actually changes behavior.
4. Topic filtering should start from user intent, not from GitHub metadata vocabulary.
5. Storage usage is runtime telemetry, not persisted user configuration.
6. Internal timestamps should be machine-friendly; displayed timestamps should be human-friendly.

## Search Experience

## Primary Search Path

The system chooses a primary retrieval path using both system locale and detected input language.

Rule order:

1. if the query language is clearly detectable, prefer that language as the primary path,
2. otherwise fall back to the application locale,
3. `zh-CN` locale defaults to the Chinese primary path,
4. `en` locale defaults to the English primary path.

This preserves user intent in mixed cases:

- a Chinese UI user who types `tauri desktop app` should not be forced onto a Chinese-first expansion path,
- an English UI user who types Chinese should still get Chinese-first semantic retrieval.

Product wording:

- locale controls the default path,
- explicit query language overrides the default when obvious.

## Direct Semantic Retrieval

The first retrieval pass must always be semantic retrieval using the original user query in the primary path.

This is the behavior that makes "Chinese can directly search English repositories" true in practice.

The system should assume the embedding model and indexed content may already support multilingual semantic proximity. English expansion should not run before this direct semantic attempt.

## Retrieval Quality Evaluation

After the first semantic pass, the system evaluates result quality instead of checking only whether any result exists.

Enhancement triggers when one or more of these conditions hold:

- no results were returned,
- too few results were returned,
- top result confidence is weak,
- the first-page score distribution is weak or unstable,
- matches rely too heavily on sparse metadata rather than stronger semantic evidence.

Exact scoring thresholds remain implementation-specific but must be deterministic and testable.

## Cross-Language Enhancement

If the primary pass is weak, the system performs cross-language enhancement.

For this phase, the default enhancement mechanism is local deterministic expansion:

- Chinese query terms may expand into common English GitHub phrasing,
- domain terms may expand into likely technical synonyms,
- named technologies such as `Rust`, `Tauri`, `React`, and similar tokens must be preserved,
- expansion should optimize retrieval recall rather than produce a literal translation.

Examples:

- a Chinese phrase meaning `desktop applications` may expand toward `desktop application`, `desktop app`, `cross-platform desktop`,
- a Chinese phrase meaning `component library` may expand toward `component library`, `ui primitives`, `design system`,
- a Chinese phrase meaning `framework agnostic` may expand toward `framework agnostic`.

Model-based rewriting is explicitly out of scope for the default path in this phase. It may be added later as an optional secondary enhancement layer.

## Merging and Ranking

Results from the primary semantic pass and the enhancement pass must be merged instead of one pass replacing the other.

The merged behavior must:

- deduplicate by repository identity,
- retain retrieval provenance,
- prefer stronger primary-path matches when relevance is similar,
- allow enhancement results to rise when they are materially stronger,
- preserve stable ordering for repeated equivalent queries.

Each candidate may carry internal provenance such as:

- `primary_semantic`,
- `cross_language_expansion`,
- `metadata_match`.

The UI does not need to expose all provenance, but the payload should make it available for debugging and future refinement.

## User-Facing Search Messaging

The UI should not normally expose internal query rewriting details.

Only when enhancement actually runs should the UI show a subtle helper note such as:

- cross-language expansion was used to improve recall.

The note should avoid implying that the user's original query was invalid.

## Topic Filtering

## Problem Statement

The current topic search pattern still assumes the user knows what topic text to type.

That is insufficient because GitHub topics are:

- mostly English,
- often terse or inconsistent,
- closer to repository metadata than to user intent.

The filter entry point should therefore move from topic vocabulary to user intent.

## Three-Layer Filter Model

The browse filter experience should use three entry layers:

1. intent-first recommendations,
2. assisted topic search,
3. always-visible active filter chips.

### Layer 1: Intent-First Recommendations

When the topic input is empty, the UI shows a small set of intent-oriented entries instead of a raw topic list.

Example displayed intents:

- desktop apps,
- UI and components,
- AI and LLM,
- databases,
- automation,
- developer tools,
- Rust ecosystem,
- frontend frameworks.

These labels are product-facing concepts, not raw stored topics.

Internally, each intent maps to a bounded set of real GitHub topics and related metadata terms. Selecting one intent applies the corresponding topic bundle.

Example:

- `desktop apps` may map to topics like `desktop`, `tauri`, `electron`, `gui`, `cross-platform`.

The user clicks an understandable category while the system still filters through real metadata.

### Layer 2: Assisted Topic Search

The searchable topic field remains, but it becomes a secondary precision tool rather than the primary entry point.

When the user types:

- the system returns matching raw topics,
- Chinese prompts in a Chinese UI may produce English topic candidates,
- each candidate should display repository hit count when available.

Examples:

- typing a Chinese phrase for `desktop` may suggest `desktop`, `tauri`, `gui`,
- typing a Chinese phrase for `components` may suggest `ui`, `component-library`, `design-system`.

This allows users to start with natural language and still reach precise topic filters.

### Layer 3: Active Filter Chips

Every selected filter remains visible as a removable chip.

Intent chips and raw topic chips must be distinguishable.

Examples:

- `Desktop Apps`
- `topic: tauri`
- `topic: gui`

This keeps the filtering model inspectable and prevents the user from losing track of whether they selected a broad intent or a narrow topic.

## Recommendation Generation

Intent recommendations should be semi-static rather than fully hard-coded or fully generated.

Recommended approach:

- maintain a small curated list of intent groups,
- map each intent to a bounded set of English topics and related terms,
- rank visible intent entries using actual frequency within the current repository set,
- only show intents that currently have real matches.

This avoids:

- dead-end recommendations,
- unstable AI-generated taxonomy behavior,
- giant topic walls coming back under a new name.

## Filter Interaction Rules

The UI must follow these constraints:

- do not show the full topic list by default,
- keep recommendation count intentionally small,
- show topic candidates only after user input,
- keep selected chips always visible,
- support Chinese-triggered lookup of English topics in Chinese mode.

## Settings Storage Usage

## Product Surface

Settings gains a dedicated storage usage section that belongs to system status, not to AI provider configuration.

The section should display at minimum:

- SQLite database size,
- vector database size,
- total local storage used by those two stores.

Recommended supporting fields:

- last calculated time,
- storage path details or a lightweight explanation of which storage locations are being measured.

## Data Source and Ownership

Storage usage is runtime telemetry and must not be persisted into the settings table.

Instead, settings retrieval should return a computed `storage_usage` object alongside existing configuration fields.

Suggested shape:

```ts
storage_usage: {
  sqlite_bytes: number;
  vector_bytes: number;
  total_bytes: number;
  calculated_at: number; // unix timestamp
}
```

Optional future fields:

- `sqlite_path`
- `vector_path`

These may be useful for debugging, but whether they are shown in the UI is a product decision rather than a backend contract requirement for this phase.

## Measurement Rules

Measurement scope must be explicit.

Included:

- the active SQLite database file,
- the vector database root path, measured recursively.

Excluded:

- model download caches,
- logs,
- temporary files unrelated to the active SQLite or vector stores,
- any unrelated application files.

This prevents the displayed total from being mistaken for full application disk usage.

## Failure and Empty-State Behavior

Storage metrics must never block settings from loading.

Recommended behavior:

- missing SQLite or vector path: show `0 B` or `Not initialized`,
- unreadable path: show `Unavailable`,
- partial failure: return the metrics that can still be computed,
- backend logs the failure detail, UI shows only a calm status.

## Time Handling

## Internal Time Model

All internal system event times should move to Unix timestamps.

This applies to application-owned events such as:

- sync run started and finished times,
- task updated and completed times,
- storage usage calculated time,
- related status and telemetry timestamps introduced in this phase.

Repository source data coming from GitHub may keep its source shape upstream, but once it enters app-facing contracts it should be convertible into a uniform format for UI formatting.

## Display Rules

All displayed times in the application should render in the machine's local time zone.

Rules:

- no direct UTC string rendering in primary UI surfaces,
- formatting should follow the selected application locale,
- all sync, task, and status timestamps should use the same formatting helper,
- local time rendering should be consistent across sync center, task center, toolbar summary, and settings telemetry.

The system must not offer alternate display time zones in this phase.

## Time Display Problem Addressed

Current behavior is inconsistent because some pages format timestamps locally while others render raw ISO strings directly.

This phase standardizes both storage and rendering so that sync start time, sync end time, and task update time all reflect the user's machine-local time zone.

## Architecture and Data Flow

## Search Request Flow

1. UI submits the raw query plus current app locale.
2. Backend determines the effective primary path from query language and app locale.
3. Backend executes primary semantic retrieval.
4. Backend evaluates retrieval quality.
5. If needed, backend computes cross-language expansion and runs enhancement retrieval.
6. Backend merges, deduplicates, ranks, and returns results with lightweight metadata about whether enhancement ran.
7. UI renders results and shows the helper note only when enhancement changed the flow.

## Topic Filter Flow

1. Backend or frontend derives available intent groups from the current dataset and mapping config.
2. Browse page renders recommended intent chips when no topic text is entered.
3. User selects an intent or searches for a topic.
4. Selected filters are converted into actual topic filter values.
5. Active filter chips remain visible and removable.

## Storage Usage Flow

1. Settings page requests settings payload.
2. Backend loads saved settings.
3. Backend resolves active SQLite and vector storage paths.
4. Backend computes byte sizes.
5. Backend returns settings plus `storage_usage`.
6. UI formats bytes and formats `calculated_at` using the shared local-time helper.

## Error Handling

Search:

- failed enhancement should not erase successful primary-path results,
- failed cross-language expansion should degrade gracefully to primary-path results only,
- payload metadata should clearly show whether enhancement was attempted.

Topic filters:

- missing recommendation mappings should degrade to topic search only,
- empty current dataset should show no recommendations rather than placeholder noise.

Storage usage:

- path lookup or measurement failures should not break settings load,
- missing storage should be treated as uninitialized rather than as an application error.

Time handling:

- invalid timestamps should render as an explicit fallback label instead of raw broken strings,
- formatting should be centralized to avoid page-specific divergence.

## Testing

This phase requires coverage for:

- Chinese locale with Chinese query using direct semantic retrieval as the primary path,
- English locale with English query using English as the primary path,
- explicit input language overriding locale defaults,
- enhancement triggering only when primary results are weak,
- merged ranking and deduplication across primary and enhancement results,
- Chinese-assisted topic lookup producing English topic candidates,
- intent recommendations appearing only when matching repositories exist,
- settings payload including storage usage metrics,
- recursive vector DB size calculation,
- partial storage metric failures degrading cleanly,
- sync and task timestamps rendering in local time instead of raw UTC strings,
- Unix timestamp storage and contract translation for internal events.

## Rollout Notes

Implementation should prefer incremental compatibility:

- backend contracts may temporarily support both legacy string timestamps and new Unix timestamps during migration,
- UI components should move to shared formatting helpers before raw timestamp fields are removed,
- existing search tests should be retained and expanded instead of replaced outright.

## Open Decisions Resolved In This Design

The following decisions are fixed by this document:

- application locale sets the default primary search path,
- explicit input language overrides locale when detectable,
- direct semantic retrieval is always the first search step,
- cross-language expansion is enhancement only,
- topic filtering is intent-first rather than raw-topic-first,
- storage usage is computed live rather than stored in settings,
- internal system event times use Unix timestamps,
- all displayed times use the local machine time zone.
