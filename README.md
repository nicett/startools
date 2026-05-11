# StarTools

<p align="center">
  <img src="src-tauri/icons/icon.png" alt="StarTools logo" width="128" height="128">
</p>

StarTools is a Tauri desktop app for managing GitHub Stars with AI-assisted repository analysis, background processing, and semantic search.

The app requires GitHub sign-in before the project workspace is available. It stores GitHub repository metadata and AI analysis results in SQLite. Vector search data is treated as a rebuildable cache: each embedding model has its own LanceDB index version, and the active embedding model determines which index AI Search actually uses.

For Chinese documentation, see [README.zh-CN.md](README.zh-CN.md).

## Development

Requirements:

- Node.js and npm
- Rust stable toolchain
- Windows WebView2 Runtime for Tauri desktop development
- Visual Studio C++ Build Tools on Windows

## GitHub OAuth Setup

StarTools signs in through a GitHub OAuth App.

Create a GitHub OAuth App with this callback URL:

```text
http://127.0.0.1:38081/github/oauth/callback
```

For local development, you can either enter the OAuth client ID and client secret in Settings, or embed them at build time:

```powershell
$env:STARTOOLS_GITHUB_CLIENT_ID='your-client-id'
$env:STARTOOLS_GITHUB_CLIENT_SECRET='your-client-secret'
npm run dev
```

Embedded OAuth credentials take precedence over locally saved Settings values. StarTools requests `read:user user:email` by default. It does not request the broad `repo` scope.

## Ollama Setup

To use a local Ollama chat model:

1. Install and start Ollama.
2. Pull a chat model, for example:

```powershell
ollama pull qwen3.6:27b
```

3. In Settings, choose `Ollama` as the chat provider.
4. Leave the API key blank.
5. Use `http://localhost:11434` as the base URL, or leave it blank to use that default.

Install frontend dependencies:

```powershell
npm --prefix frontend install
```

Run the app in development:

```powershell
npm run dev
```

Run frontend checks:

```powershell
npm --prefix frontend ci
npm --prefix frontend test
npm --prefix frontend run build
```

Run Rust checks:

```powershell
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

Run the full local verification set:

```powershell
npm --prefix frontend ci
npm --prefix frontend run test
npm --prefix frontend run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
npm --prefix frontend audit --audit-level=moderate
git diff --check
```

Build a Windows installer locally:

```powershell
npm run build
```

The NSIS installer is written under:

```text
src-tauri/target/release/bundle/nsis/
```

## Releasing

GitHub Releases are created from version tags:

```powershell
git tag v0.1.0
git push origin v0.1.0
```

The release workflow builds the Windows installer and uploads the generated artifacts. To embed OAuth credentials in official builds, configure these repository secrets before creating the tag:

- `STARTOOLS_GITHUB_CLIENT_ID`
- `STARTOOLS_GITHUB_CLIENT_SECRET`

If those secrets are not configured, users can still enter OAuth credentials in Settings.

On Windows, if MSVC `link.exe` fails with PDB/debug-info corruption during tests, rerun Rust verification with debug info disabled:

```powershell
$env:RUSTFLAGS='-C debuginfo=0'
cargo test --manifest-path src-tauri/Cargo.toml
```

## Storage Layout

Controller-level settings and account identity data live in the app data location managed by Tauri. Each GitHub account has isolated account storage:

```text
accounts/<github_id>/app.sqlite
accounts/<github_id>/vectors/
```

Local embedding runtime files are stored under the application or installation root:

```text
startools-data/local-embedding-models.json
startools-data/fastembed-cache/
```

`local-embedding-models.json` is user-editable and controls which local embedding models are shown, downloadable, and selectable in the app. If it is missing or invalid, the backend falls back to the built-in catalog for that run.

Signing out only clears the active session. "Clean up and sign out" deletes the active account row, account SQLite database, and account vector data, then returns the app to the login/configuration flow.

## AI Providers

Chat analysis and embedding search are configured separately.

Supported chat providers:

- OpenAI
- Anthropic
- OpenAI-compatible APIs
- Ollama

Ollama is an explicit provider. It does not use the OpenAI-compatible provider path, does not require an API key, and talks to the native Ollama `/api/chat` endpoint. A blank Ollama base URL defaults to `http://localhost:11434`.

Supported embedding providers:

- OpenAI
- OpenAI-compatible APIs
- local FastEmbed models

## Background Jobs

Long-running work is represented by `jobs` and `job_items`:

- GitHub Star sync
- README/context fetching
- repository AI analysis
- embedding generation
- LanceDB vector index writes
- local embedding model download

Repository analysis and vector index writes are separate Job pipelines. Analysis jobs focus on LLM repository analysis and persist structured results to SQLite. Vector index jobs scan for analyzed repositories that still need embedding/index writes and process them independently. Once a repository has been written into the active vector index, it can be searched without waiting for every other repository to finish.

The UI reads Job state from SQLite and listens for Job/activity events. This avoids blocking Tauri commands while long tasks are running. Job details expose per-item state, attempts, input, result, recent events, and failure reasons so stuck or failed repositories can be debugged from the Job Center.

Retrying failed Job items requeues the failed items and lets them wait for a worker again. It does not overwrite a currently running item. Repository analysis items have a bounded LLM timeout and record the repository, provider, and model in timeout errors.

## Embedding Indexes

SQLite is the source of truth for repositories and AI analysis results. LanceDB is a rebuildable vector index cache.

Model switching works by switching index versions:

```text
active_embedding_model = current search index
desired embedding model = selected model in settings
```

When the selected embedding model changes, the app builds or resumes the corresponding index from existing SQLite analysis data. It does not rerun the LLM analysis just to rebuild embeddings.

Indexes from different models are not mixed. Search uses the active model index. If a new desired model is building, the previous active ready index can remain searchable until the new index is complete and promoted.

## Manual Verification Checklist

Before accepting a build, verify:

- GitHub sign-in gates the workspace, and first login without existing account data enters the configuration flow.
- Sign in, sync Stars, and confirm repository analysis Jobs appear in the Job Center.
- Job Center progress, worker lanes, expanded Job items, recent events, and failure reasons update while jobs run.
- Failed Job items can be retried without replacing currently running work.
- Changing the local embedding model starts or resumes an embedding index Job.
- AI Search shows the actual active embedding model.
- AI Search can return repositories that have already been written into the active vector index, even if other repositories are still pending.
- OpenAI-compatible and Ollama chat settings behave as separate providers.
- "Clean up and sign out" removes active account data and returns to login.
- The Settings page keeps account, storage, and logout controls at the bottom.
