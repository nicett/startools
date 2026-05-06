# StarTools

StarTools is a Tauri desktop app for managing GitHub Stars with AI-assisted repository analysis and semantic search.

The app stores GitHub repository metadata and AI analysis results in SQLite. Vector search data is treated as a rebuildable cache: each embedding model has its own LanceDB index version, and the active embedding model determines which index AI Search actually uses.

For Chinese documentation, see [README.zh-CN.md](README.zh-CN.md).

## Development

Requirements:

- Node.js and npm
- Rust stable toolchain
- Windows WebView2 Runtime for Tauri desktop development
- Visual Studio C++ Build Tools on Windows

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
npm --prefix frontend test
npm --prefix frontend run build
```

Run Rust checks:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
```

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

## Background Jobs

Long-running work is represented by `jobs` and `job_items`:

- GitHub Star sync
- README/context fetching
- repository AI analysis
- embedding generation
- LanceDB vector index writes
- local embedding model download

The UI reads Job state from SQLite and listens for Job/activity events. This avoids blocking Tauri commands while long tasks are running.

Legacy `tasks` rows are compatibility input only. On startup, unfinished legacy repository analysis or vector-index tasks are converted into deterministic Job/JobItem records, then marked converted so they are not executed by the old queue.

## Embedding Indexes

SQLite is the source of truth for repositories and AI analysis results. LanceDB is a rebuildable vector index cache.

Model switching works by switching index versions:

```text
active_embedding_model = current search index
desired embedding model = selected model in settings
```

When the selected embedding model changes, the app builds or resumes the corresponding index from existing SQLite analysis data. It does not rerun the LLM analysis just to rebuild embeddings.

Indexes from different models are not mixed. Search only uses the active model after its index is ready. If the selected model index is missing or incomplete, AI Search remains unavailable for that model until the index build completes.

## Manual Verification Checklist

Before accepting a build, verify:

- Sign in and sync Stars.
- Repository analysis Jobs appear in the background activity UI and complete.
- Changing the local embedding model starts or resumes an embedding index Job.
- AI Search shows the actual active embedding model.
- AI Search works only after the active model index is ready.
- Clearing or retrying failed background jobs affects Job/JobItem state, not legacy task rows.
- The Settings page keeps account, storage, and logout controls at the bottom.
