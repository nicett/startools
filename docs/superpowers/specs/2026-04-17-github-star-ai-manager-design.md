# GitHub Star AI Manager Design

Date: 2026-04-17

## Summary

Build a local-first desktop application for managing GitHub Stars with AI-assisted analysis, collection generation, and semantic search.

The application uses Rust + Tauri 2 for the desktop backend, React 19 + Vite + shadcn/ui for the frontend, SQLite for authoritative local data, and LanceDB through `rig-lancedb` for vector search. AI calls use `rig-core` to avoid reimplementing provider integrations.

The first version prioritizes automatic GitHub Star synchronization, automatic AI analysis, AI-generated collections, collection-level reports, semantic search, token usage tracking, and resumable local tasks.

## Confirmed Product Decisions

- Primary use case: automatically sync GitHub Stars and use AI to classify and analyze them.
- First version uses GitHub OAuth web application flow with PKCE and a fixed local callback URL for login.
- AI analysis starts with cloud LLM APIs, with architecture compatible with future local model support.
- AI calls use `rig-core`.
- Vector search uses `rig-lancedb` and LanceDB.
- Business data uses SQLite.
- Main UI uses an AI Collections Gallery, not a traditional repository list as the first screen.
- Collection detail starts with an AI summary report.
- Initial login triggers automatic full Star sync and automatic full AI analysis.
- The app shows analysis progress, token usage, and estimated cost.
- Token usage comes from Rig usage data where available.
- If the app is closed, running work pauses and resumes on next startup.
- GitHub token and AI API keys are stored locally without encryption.
- The UI must clearly state that credentials are stored only on the local machine.
- Multiple GitHub accounts are not exposed in v1 UI, but the database schema reserves `account_id`.
- AI analysis output is read-only in v1.
- Semantic search is included in v1.
- Chat model configuration and embedding model configuration are separate.

## Architecture

The application follows the Tauri 2 desktop model:

- Frontend: React 19, Vite, shadcn/ui.
- Backend: Rust service layer exposed through Tauri commands.
- Local data: SQLite and LanceDB files inside the application data directory.
- No remote application backend in v1.

The frontend does not directly call GitHub, LLM APIs, SQLite, or LanceDB. It calls Rust Tauri commands. Rust owns synchronization, persistence, AI calls, task execution, and search.

### GitHub Login

GitHub login uses the OAuth web application flow with PKCE. The desktop app opens the system browser to GitHub's authorization page, listens on a fixed local callback URL, validates the `state`, and exchanges the returned `code` for an access token using both the OAuth app `client_secret` and the PKCE `code_verifier`.

The fixed callback URL for v1 is:

```text
http://127.0.0.1:38081/github/oauth/callback
```

Because GitHub OAuth apps still require a client secret for the authorization code exchange, the app stores the GitHub OAuth client ID and client secret locally on the machine alongside the resulting user token. This matches the product decision that credentials are stored locally without encryption in v1.

### Rust Modules

- `github`: GitHub OAuth web login with PKCE and a fixed local callback listener, Star pagination, repository metadata, README, issues, pull request, and release context fetching.
- `storage`: SQLite migrations, repositories, accounts, analyses, collections, tasks, usage records, and settings.
- `ai`: `rig-core` chat model and embedding model configuration, request execution, response parsing, and usage recording.
- `analysis`: repository analysis, collection generation, and collection summary orchestration.
- `search`: `rig-lancedb` and LanceDB integration, vector document indexing, semantic search, and result mapping.
- `tasks`: persistent task queue, task state transitions, retry handling, pause and resume behavior.
- `app_config`: local settings, provider configuration, model prices, GitHub token, and API keys.

### Storage Layout

SQLite stores authoritative business data:

- GitHub account and token.
- GitHub OAuth app client ID and client secret.
- Repository metadata and Star status.
- README summaries and repository context.
- AI analysis results.
- Collections and collection membership.
- Collection summary reports.
- Task queue state.
- Token usage and estimated cost records.
- Provider settings and model prices.

LanceDB stores vector documents:

- Repository analysis summaries.
- README summaries.
- Collection summaries.

SQLite stores `vector_doc_id` mappings so vector search results can resolve back to repositories or collections.

## Core User Flow

1. User opens the application.
2. If GitHub is not configured, the app starts GitHub OAuth web login with PKCE and opens the system browser.
3. After login completes through the fixed local callback URL, the GitHub token is saved locally and a default account is created.
4. If AI provider or embedding provider configuration is missing, the app prompts the user to configure models before starting analysis.
5. The backend automatically starts full Star synchronization.
6. The backend fetches Star pages, repository metadata, README content, and repository activity context.
7. The task queue creates repository analysis tasks.
8. Repository analysis uses `rig-core` chat model calls and records token usage where available.
9. Repository summaries and README summaries are embedded through the configured embedding model.
10. Embedding documents are written to LanceDB through `rig-lancedb`.
11. Collection generation begins after either 50 repository analyses have completed or all currently synced repositories have reached a terminal analysis state, whichever comes first.
12. Collection summaries are generated and embedded.
13. The Home screen progressively shows AI-generated collections.
14. Semantic search is available from the Home screen and searches both repositories and collections.

## Persistent Task Queue

The task queue is stored in SQLite and is resumable across app restarts.

Task types:

- `sync_stars`
- `fetch_repo_context`
- `analyze_repo`
- `embed_repo_analysis`
- `embed_readme_summary`
- `generate_collections`
- `summarize_collection`
- `embed_collection_summary`

Task states:

- `pending`
- `running`
- `succeeded`
- `failed`
- `paused`

On application shutdown, the app does not continue work in the background. Running work may be interrupted. On next startup, the backend recovers interrupted tasks by moving previous `running` tasks back to `pending`. The `paused` state is reserved for rate limits, missing configuration, token invalidation, or explicit user pause behavior added later.

Already successful repository analyses, embeddings, and collection summaries are not repeated. Failed tasks keep error details, retry counts, provider and model metadata, and last failure time.

## Progress, Usage, and Cost

The UI displays:

- Star synchronization progress.
- Repository analysis progress.
- Embedding index progress.
- Collection generation progress.
- Collection summary progress.
- Successful task count.
- Failed task count.
- Current stage.
- Accumulated input tokens.
- Accumulated output tokens.
- Accumulated total tokens.
- Estimated cost.

Usage data comes from Rig usage records where providers return it:

- `input_tokens`
- `output_tokens`
- `total_tokens`

If a provider returns more detailed usage, the backend stores the raw provider usage payload alongside normalized usage fields. Cost estimation is based on user-configured model prices, not hard-coded provider prices. If the provider does not return usage, the UI shows usage as unavailable for that task and excludes it from precise cost estimates.

## AI Analysis

The app uses `rig-core` for AI provider integration. The business layer exposes its own analyzer interface so repository sync, storage, task execution, and UI code do not depend on concrete provider types.

Chat analysis model and embedding model are configured separately. This allows a strong chat model for structured analysis and a cheaper or specialized embedding model for search.

### Repository Analysis Input

Repository-level AI analysis uses:

- Repository name and owner.
- Description.
- GitHub topics.
- Primary language.
- Star count, fork count, watcher count.
- License.
- Created, pushed, and updated timestamps.
- README content or README summary.
- Open issue count.
- Open pull request count.
- Recent release information.
- Recent activity context.

Missing README, release, issue, or pull request data does not block analysis. The prompt receives explicit missing-data markers.

### Repository Analysis Output

Repository analysis returns structured JSON with:

- `summary`
- `domains`
- `tech_stack`
- `use_cases`
- `maturity`
- `maintenance_status`
- `learning_value`
- `quality_score`
- `activity_score`
- `risk_level`
- `risk_notes`
- `adoption_suggestion`
- `alternatives_or_related`
- `recommended_for`
- `not_recommended_for`

The first version treats AI output as read-only. Users cannot manually edit AI tags or analysis results in v1.

### Collection Generation

Collections are AI-generated knowledge groupings, not just tags. A repository may belong to multiple collections.

Example collections:

- Modern React Toolchain.
- Rust Desktop Applications.
- AI Agent Frameworks.
- Production-Ready DevOps Tools.
- Learning-Oriented Database Projects.

Collection generation uses completed repository analyses as input. It should generate meaningful groupings that help users discover relationships and decide what to learn, adopt, revisit, or ignore.

### Collection Summary Output

Collection summary reports include:

- `title`
- `description`
- `why_this_collection_exists`
- `core_repositories`
- `recommended_order`
- `overlaps`
- `outdated_or_risky_items`
- `best_for`
- `next_steps`

## Semantic Search

Semantic search is included in v1 and uses `rig-lancedb` with LanceDB.

Indexed document types:

- `repo_analysis_summary`
- `repo_readme_summary`
- `collection_summary`

Search returns both repositories and collections. Each result includes:

- Entity type.
- Entity ID.
- Display title.
- Summary.
- Match source.
- Similarity score where available.

Example query:

```text
Find a Rust ORM suitable for a Tauri desktop app.
```

The result page shows matching collections and repositories. Match source labels distinguish whether the result came from repository analysis, README summary, or collection summary.

## Frontend Information Architecture

The frontend is organized around AI-generated collections.

### Home / Collections Gallery

The Home screen displays collection cards. Each card shows:

- Collection title.
- Short description.
- Repository count.
- Core technologies.
- Best use case.
- Risk signal.
- Updated time.

The top area includes a semantic search input. The page also includes access to progress and settings.

When analysis is still running, the Home screen progressively shows generated collections. It does not need to wait for the full analysis run to complete.

The first collection generation pass runs after 50 completed repository analyses or after all currently synced repositories have reached a terminal analysis state. A final collection refresh runs after the full initial analysis batch completes.

### Collection Detail

Collection detail starts with an AI summary report:

- Why the collection exists.
- What problem it helps solve.
- Core repositories.
- Recommended learning or adoption order.
- Overlapping or alternative projects.
- Outdated or risky items.
- Suggested next steps.

Below the report, the page shows repositories in the collection. Repository entries link to repository detail.

### Repository Detail

Repository detail shows:

- GitHub metadata.
- README summary.
- AI structured analysis.
- Quality score.
- Activity score.
- Risk level.
- Maintenance status.
- Learning value.
- Recommended and not recommended scenarios.
- Related collections.
- GitHub external link.

### Search Results

Search results show matching collections and repositories together. Results show match source labels:

- Repository analysis.
- README summary.
- Collection summary.

### Progress / Tasks

Progress shows:

- Current stage.
- Sync progress.
- Analysis progress.
- Embedding progress.
- Collection generation progress.
- Failure count.
- Token usage.
- Estimated cost.

### Settings

Settings includes:

- GitHub login status.
- Chat provider configuration.
- Embedding provider configuration.
- Base URL.
- API key.
- Model.
- Model pricing.

The settings UI clearly states that credentials are stored locally on this machine and are not uploaded to an application backend.

## Data Model

Core SQLite tables:

- `accounts`
  - Preserves `account_id` for future multi-account support.
  - v1 UI uses one account.
- `repositories`
  - GitHub repository metadata, Star state, and sync timestamps.
- `repo_contexts`
  - README summary and activity context.
- `repo_analyses`
  - Structured AI analysis and scoring.
- `collections`
  - AI-generated collection metadata.
- `collection_items`
  - Many-to-many relation between collections and repositories.
- `collection_summaries`
  - Collection-level report output.
- `vector_documents`
  - Maps SQLite entities to LanceDB vector document IDs.
- `tasks`
  - Persistent resumable task queue.
- `usage_records`
  - Token usage and cost calculation source.
- `app_settings`
  - Local configuration, GitHub token, AI provider settings, embedding provider settings, model names, base URLs, API keys, and prices.

The exact schema should be defined through migrations during implementation. Schema changes should keep repository, collection, task, and vector mappings independent so search indexes can be rebuilt without losing business data.

## Error Handling

GitHub API rate limiting:

- Pause affected tasks.
- Record retry time.
- Show waiting state in the UI.

GitHub token invalid:

- Pause sync tasks.
- Show re-login flow.

Missing repository context:

- Continue analysis with explicit missing-data markers.
- Do not fail the repository solely because README, releases, issues, or pull requests are unavailable.

LLM call failure:

- Record provider, model, task ID, error text, retry count, and failure time.
- Mark task failed or pending for retry according to retry policy.

Invalid LLM JSON:

- Store a safe excerpt of the raw response.
- Mark the task failed.
- Allow retry.

Missing token usage:

- Treat analysis as successful.
- Mark usage unavailable for that call.
- Exclude that call from precise cost totals.

LanceDB write failure:

- Keep SQLite business data.
- Fail the embedding task.
- Retry indexing through the embedding task queue.

Application shutdown:

- Do not run background work in v1.
- Recover interrupted tasks on next startup.
- Do not repeat successful tasks.

## Testing Strategy

Rust unit tests:

- Task state transitions.
- Resume behavior for interrupted tasks.
- Cost estimation.
- Usage aggregation.
- AI JSON parsing.
- GitHub pagination parsing.
- Repository-to-collection mapping.
- Vector document mapping.

Rust integration tests:

- Mock GitHub data creates repository context tasks.
- Mock AI analysis writes repository analysis and usage records.
- Mock embedding writes vector document mappings.
- Collection generation creates collections and collection items.

Frontend tests:

- Collections Gallery empty state, loading state, and populated state.
- Collection detail report rendering.
- Repository detail rendering.
- Progress page token and cost display.
- Settings provider form behavior.

E2E smoke tests:

- First launch with missing configuration.
- GitHub login configured path.
- Automatic sync and analysis task creation.
- Interrupted task recovery path.
- Search route with mock vector results.

AI tests:

- CI uses mock providers.
- CI must not call real LLM providers.

LanceDB tests:

- Use temporary directories.
- Do not write to real user data directories.

## Implementation Notes

The first implementation should be split into milestones even though this spec defines the full v1:

1. Project scaffold and app shell.
2. SQLite migrations and settings.
3. GitHub Device Flow and Star sync.
4. Persistent task queue.
5. Rig chat analysis with mock and real provider paths.
6. Repository analysis UI and progress.
7. LanceDB indexing through `rig-lancedb`.
8. Semantic search UI.
9. Collection generation and collection summary.
10. Home Collections Gallery polish.

This keeps the full product direction intact while reducing implementation risk.
