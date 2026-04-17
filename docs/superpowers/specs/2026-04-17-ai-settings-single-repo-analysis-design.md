# AI Settings and Single Repository Analysis Design

Date: 2026-04-17

## Summary

Implement the next product slice as an end-to-end AI analysis loop:

```text
local AI settings -> Rig chat call -> strict JSON analysis -> SQLite persistence -> token/cost refresh -> UI feedback
```

This slice deliberately stays smaller than full automatic batch analysis. It proves that user-provided model configuration works with real providers and that one synced GitHub Star can be analyzed and stored correctly.

## Scope

This phase implements:

- AI chat model configuration in Settings.
- Optional embedding model configuration fields for later phases.
- Chat connection testing through a Tauri command.
- A manual action to analyze the first synced, starred repository that does not already have an analysis.
- Real repository analysis through `rig-core`.
- Support for OpenAI-compatible chat APIs and Anthropic chat APIs.
- Structured JSON parsing into `RepoAnalysisOutput`.
- Persistence into `repo_analyses`.
- Token usage persistence into `usage_records` when the provider returns usage data.
- Dashboard refresh after analysis so token and cost totals update.
- Simplified Chinese and English UI strings for the new controls and statuses.

## Non-Goals

This phase does not implement:

- Full 699-repository batch analysis.
- Automatic background task workers.
- Pause/resume controls for analysis jobs.
- Embedding generation.
- LanceDB writes for repository analyses.
- Semantic search execution.
- Repository detail pages.
- API key encryption.
- Multi-account GitHub UI.

These remain later phases after the single-repository loop is verified.

## User Experience

Settings gains an AI configuration section below the existing GitHub and language controls.

The chat configuration fields are:

- Provider: `OpenAI compatible` or `Anthropic`.
- Base URL: optional. For OpenAI-compatible providers it defaults to the Rig OpenAI client default when empty. For Anthropic it defaults to Rig's Anthropic client default when empty.
- API key: stored locally in plaintext, never returned to the frontend after saving. The UI shows status text indicating whether a key is already configured.
- Model: required.
- Input price per million tokens: optional.
- Output price per million tokens: optional.

Embedding configuration fields are shown as "configured for later search indexing" and saved locally, but this phase does not call the embedding model.

Actions:

- Save AI Settings.
- Test Chat Connection.
- Analyze First Star.

The "Analyze First Star" action selects the oldest synced starred repository without a row in `repo_analyses`. If all starred repositories already have analyses, the command returns a clear no-work status.

## Backend Design

### Settings

The existing `app_settings` table already contains the required fields:

- `chat_provider`
- `chat_base_url`
- `chat_api_key`
- `chat_model`
- `embedding_provider`
- `embedding_base_url`
- `embedding_api_key`
- `embedding_model`
- `input_price_per_million`
- `output_price_per_million`

`SettingsPayload` should expose non-secret status fields:

- `github_configured`
- `chat_model`
- `chat_provider`
- `chat_configured`
- `chat_base_url`
- `embedding_model`
- `embedding_provider`
- `embedding_configured`
- `embedding_base_url`
- `input_price_per_million`
- `output_price_per_million`
- `local_credentials_notice`

It must not serialize API keys.

`SettingsInput` remains the write shape. Merge behavior stays patch-like: `None` preserves the previous stored value. Empty strings for secret fields should clear or replace only when the UI intentionally sends them. The first implementation should avoid sending empty API key strings when the user leaves the field unchanged.

### Provider Configuration

`RigChatConfig` becomes the normalized chat configuration used by real calls.

Supported provider values:

- `openai-compatible`
- `openai`
- `anthropic`

`openai` and `openai-compatible` both use Rig's OpenAI provider client. If `chat_base_url` is present, the client is created with `openai::Client::from_url`; otherwise it uses `openai::Client::new`.

`anthropic` uses Rig's Anthropic `ClientBuilder`. If `chat_base_url` is present, the builder receives that base URL; otherwise it uses Rig's default.

Unsupported provider values return `AppError::Config` with a safe message.

### Rig Analyzer

Add a real analyzer implementation, for example `RigRepoAnalyzer`, implementing the existing `RepoAnalyzer` trait.

The analyzer:

- Builds the provider client from `RigChatConfig`.
- Sends `REPO_ANALYSIS_SYSTEM_PROMPT` as the preamble.
- Sends `RepoAnalysisInput::to_prompt()` as the user prompt.
- Sets low temperature for deterministic JSON.
- Parses the assistant text with `parse_repo_analysis`.
- Converts provider usage into the existing normalized `UsageRecord`.
- Stores the raw provider usage JSON when available.

OpenAI-compatible usage mapping:

- `input_tokens`: `usage.prompt_tokens`
- `output_tokens`: `usage.total_tokens - usage.prompt_tokens` when non-negative
- `total_tokens`: `usage.total_tokens`

Anthropic usage mapping:

- `input_tokens`: `usage.input_tokens + cache_read_input_tokens + cache_creation_input_tokens`
- `output_tokens`: `usage.output_tokens`
- `total_tokens`: input plus output

If usage is unavailable, analysis still succeeds and no usage record is written.

### Commands

Add Tauri commands:

- `test_chat_model() -> ChatTestPayload`
- `analyze_first_star() -> AnalyzeRepositoryPayload`

`test_chat_model`:

- Loads settings.
- Validates chat configuration.
- Sends a small provider request.
- Returns provider, model, and success text.
- Redacts all secrets in errors and logs.

`analyze_first_star`:

- Loads settings and validates chat configuration.
- Finds the first starred repository without analysis.
- Runs `analysis::analyze_repository`.
- Saves analysis and usage.
- Returns repository identity, summary, quality score, risk level, and updated dashboard totals.

The command is synchronous from the UI perspective for this phase. It should not enqueue a long-running background worker yet.

### Repository Selection

Add a storage helper:

```text
first_unanalyzed_starred_repository() -> Option<Repository>
```

Ordering:

1. Starred repositories only.
2. No matching `repo_analyses` row.
3. Lowest `repositories.id` first.

This makes the behavior deterministic and easy to test.

## Frontend Design

`SettingsPage` receives:

- Expanded settings payload.
- Local form state for chat and embedding settings.
- Save handler for AI settings.
- Test chat handler.
- Analyze first star handler.

The page remains a settings panel, not a full repository dashboard. It shows compact controls and status messages.

Button states:

- Save AI Settings: disabled while saving.
- Test Chat Connection: disabled while testing or when required fields are empty.
- Analyze First Star: disabled while analyzing or when chat is not configured.

New UI strings go into the existing i18n resources for `en` and `zh-CN`.

## Error Handling

Missing chat provider, API key, or model returns configuration errors that are safe to show.

Provider HTTP failures return a bounded message without API key or request headers.

Invalid JSON from the model fails the analysis command and records no `repo_analyses` row.

Usage write failures roll back the analysis write, matching the existing transactional behavior.

If no unanalyzed starred repositories exist, the command returns a successful no-work payload instead of an error.

## Testing Strategy

Rust tests:

- Settings payload serializes new non-secret fields and omits API keys.
- `RigChatConfig` supports OpenAI-compatible and Anthropic provider validation.
- Unsupported provider returns configuration error.
- First unanalyzed starred repository selection is deterministic.
- `analyze_first_star` returns no-work payload when all starred repos are analyzed.
- Analyzer usage mapping for OpenAI-compatible and Anthropic raw responses.
- Command errors redact API keys.

Frontend tests:

- Settings renders AI configuration fields in Simplified Chinese.
- Saving AI settings calls `save_settings` without sending unchanged empty API key fields.
- Test Chat Connection button calls the new API helper and renders success/failure status.
- Analyze First Star button calls the new API helper and renders summary/status.
- English language switch still localizes the new strings.

Verification:

- `npm run frontend:test`
- `npm run frontend:build`
- `npm run tauri:test`
- `npm run smoke`

Real provider calls are not required in automated tests. Tests use mocks and pure mapping helpers.

## Acceptance Criteria

- User can save chat model settings locally.
- User can test the configured chat model from the desktop app.
- User can analyze one synced starred repository with a real provider.
- The analysis result is stored in `repo_analyses`.
- Token totals update when provider usage is available.
- API keys are not serialized back to the frontend.
- Settings UI remains bilingual.
- Existing GitHub sync, i18n, and smoke checks continue to pass.
