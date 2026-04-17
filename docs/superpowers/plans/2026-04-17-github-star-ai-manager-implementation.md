# GitHub Star AI Manager Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the v1 local-first desktop GitHub Star AI manager described in `docs/superpowers/specs/2026-04-17-github-star-ai-manager-design.md`.

**Architecture:** Use a Tauri 2 desktop shell with a React 19/Vite/shadcn frontend in `frontend/` and a Rust backend in `src-tauri/`. Rust owns GitHub sync, SQLite persistence, task execution, Rig AI calls, LanceDB vector indexing, and Tauri commands; React calls Rust through typed invoke wrappers.

**Tech Stack:** Rust, Tauri 2, React 19, Vite, shadcn/ui, SQLite via `sqlx`, `rig-core`, `rig-lancedb`, LanceDB, npm, Vitest, Testing Library, Playwright smoke scripts.

---

## Scope Check

The spec describes the full v1 product and spans several subsystems: app shell, persistence, task queue, GitHub sync, AI analysis, vector search, collection generation, and frontend UI. This plan keeps those subsystems in one end-to-end plan because each milestone produces working software and the shared contracts are important. Implementation should commit after every task and run the listed verification commands before moving forward.

## References

- Tauri create-project flow: https://v2.tauri.app/start/create-project/
- shadcn/ui CLI docs: https://ui.shadcn.com/docs/cli
- Rig documentation: https://docs.rig.rs/
- LanceDB documentation: https://docs.lancedb.com/

## File Structure

Create this structure over the tasks below:

```text
frontend/
  index.html
  package.json
  tsconfig.json
  vite.config.ts
  src/
    App.tsx
    main.tsx
    styles.css
    test/setup.ts
    lib/api.ts
    lib/format.ts
    types.ts
    components/
      AppShell.tsx
      CollectionCard.tsx
      CollectionGallery.tsx
      CollectionReport.tsx
      ProgressPanel.tsx
      RepositoryDetail.tsx
      SearchBox.tsx
      SearchResults.tsx
      SettingsPage.tsx
    __tests__/
      collection-gallery.test.tsx
      progress-panel.test.tsx
      settings-page.test.tsx
      search-results.test.tsx
src-tauri/
  Cargo.toml
  build.rs
  tauri.conf.json
  src/
    main.rs
    lib.rs
    app_state.rs
    commands.rs
    domain.rs
    error.rs
    storage/
      mod.rs
      migrations.rs
      repositories.rs
      settings.rs
      tasks.rs
      usage.rs
    tasks/
      mod.rs
      runner.rs
    github/
      mod.rs
      client.rs
      models.rs
    ai/
      mod.rs
      analyzer.rs
      models.rs
      prompts.rs
      rig_client.rs
    search/
      mod.rs
      lancedb_store.rs
      models.rs
    analysis/
      mod.rs
      collections.rs
  tests/
    storage_tests.rs
    task_queue_tests.rs
    github_client_tests.rs
    ai_parser_tests.rs
    analysis_pipeline_tests.rs
    search_mapping_tests.rs
scripts/
  e2e-smoke.mjs
```

Responsibilities:

- `domain.rs`: shared Rust domain enums and structs used across storage, task execution, AI, and commands.
- `error.rs`: app error type and Tauri command error serialization.
- `storage/*`: SQLite connection, migrations, repositories, settings, task persistence, and usage records.
- `tasks/*`: task claiming, recovery, execution orchestration, and retry state transitions.
- `github/*`: GitHub OAuth web login with PKCE, fixed local callback handling, and API client.
- `ai/*`: Rig-backed analyzer traits, request/response models, prompt builders, and JSON parsing.
- `search/*`: vector document models, SQLite mapping, LanceDB adapter behind a trait.
- `analysis/*`: collection generation and collection summary orchestration.
- `commands.rs`: Tauri command surface used by React.
- `frontend/src/lib/api.ts`: typed Tauri invoke wrappers.
- `frontend/src/components/*`: page and component UI.

## Task 1: Scaffold Tauri and React Workspace

**Files:**
- Create: `frontend/package.json`
- Create: `frontend/vite.config.ts`
- Create: `frontend/src/App.tsx`
- Create: `frontend/src/main.tsx`
- Create: `frontend/src/styles.css`
- Create: `src-tauri/Cargo.toml`
- Create: `src-tauri/build.rs`
- Create: `src-tauri/tauri.conf.json`
- Create: `src-tauri/src/main.rs`
- Create: `src-tauri/src/lib.rs`
- Modify: `package.json`
- Modify: `.gitignore`

- [ ] **Step 1: Create the Vite React app shell**

Run:

```powershell
npm create vite@latest frontend -- --template react-ts
```

Expected: `frontend/package.json`, `frontend/index.html`, and `frontend/src` are created.

- [ ] **Step 2: Install frontend dependencies**

Run:

```powershell
cd frontend
npm install
npm install @tauri-apps/api lucide-react class-variance-authority clsx tailwind-merge
npm install -D @tauri-apps/cli vitest @testing-library/react @testing-library/jest-dom @testing-library/user-event jsdom tailwindcss postcss autoprefixer
npx tailwindcss init -p
npx shadcn@latest init
cd ..
```

Expected: `frontend/package-lock.json` exists.

Use these shadcn init answers:

```text
style: New York
base color: Neutral
css variables: yes
```

- [ ] **Step 3: Initialize Tauri 2 in the repository root**

Run:

```powershell
npx --prefix frontend tauri init
```

Use these prompt answers:

```text
app name: StarTools
window title: StarTools
web assets location: ../frontend/dist
dev server URL: http://localhost:5173
frontend dev command: npm --prefix frontend run dev
frontend build command: npm --prefix frontend run build
```

Expected: `src-tauri/` is created.

- [ ] **Step 4: Add root npm scripts**

Create `package.json` at the repository root:

```json
{
  "scripts": {
    "dev": "npm --prefix frontend run tauri dev",
    "build": "npm --prefix frontend run tauri build",
    "frontend:dev": "npm --prefix frontend run dev",
    "frontend:build": "npm --prefix frontend run build",
    "frontend:test": "npm --prefix frontend run test -- --run",
    "tauri:check": "cargo check --manifest-path src-tauri/Cargo.toml",
    "tauri:test": "cargo test --manifest-path src-tauri/Cargo.toml",
    "test": "npm run frontend:test && npm run tauri:test"
  }
}
```

- [ ] **Step 5: Configure frontend test environment**

Modify `frontend/package.json` scripts:

```json
{
  "scripts": {
    "dev": "vite",
    "build": "tsc -b && vite build",
    "preview": "vite preview",
    "tauri": "tauri",
    "test": "vitest"
  }
}
```

Create `frontend/src/test/setup.ts`:

```ts
import "@testing-library/jest-dom/vitest";
```

Modify `frontend/vite.config.ts`:

```ts
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  test: {
    environment: "jsdom",
    setupFiles: ["./src/test/setup.ts"],
  },
});
```

- [ ] **Step 6: Add a minimal app shell**

Replace `frontend/src/App.tsx`:

```tsx
export function App() {
  return (
    <main className="min-h-screen bg-background text-foreground">
      <section className="mx-auto flex max-w-6xl flex-col gap-6 px-6 py-8">
        <header>
          <p className="text-sm text-muted-foreground">GitHub Star AI Manager</p>
          <h1 className="text-3xl font-semibold tracking-normal">StarTools</h1>
        </header>
        <p>Configure GitHub and AI providers to start organizing your starred repositories.</p>
      </section>
    </main>
  );
}

export default App;
```

Replace `frontend/src/main.tsx`:

```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
```

Create `frontend/src/styles.css`:

```css
@tailwind base;
@tailwind components;
@tailwind utilities;

:root {
  font-family: Inter, ui-sans-serif, system-ui, sans-serif;
  color-scheme: light dark;
}

body {
  margin: 0;
}
```

- [ ] **Step 7: Verify scaffold**

Run:

```powershell
npm run frontend:build
cargo check --manifest-path src-tauri/Cargo.toml
```

Expected: both commands exit `0`.

- [ ] **Step 8: Commit scaffold**

Run:

```powershell
git add package.json frontend src-tauri .gitignore
git commit -m "chore: scaffold tauri react app"
```

## Task 2: Add Shared Rust Domain Types and Error Handling

**Files:**
- Create: `src-tauri/src/domain.rs`
- Create: `src-tauri/src/error.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/domain_tests.rs`

- [ ] **Step 1: Write domain type tests**

Create `src-tauri/tests/domain_tests.rs`:

```rust
use startools_lib::domain::{TaskKind, TaskStatus, UsageRecord};

#[test]
fn task_kind_serializes_as_snake_case() {
    let value = serde_json::to_value(TaskKind::AnalyzeRepo).unwrap();
    assert_eq!(value, "analyze_repo");
}

#[test]
fn task_status_recovers_running_as_pending() {
    assert_eq!(TaskStatus::Running.recovered_after_startup(), TaskStatus::Pending);
    assert_eq!(TaskStatus::Paused.recovered_after_startup(), TaskStatus::Paused);
}

#[test]
fn usage_record_calculates_estimated_cost() {
    let usage = UsageRecord {
        input_tokens: Some(1_000),
        output_tokens: Some(500),
        total_tokens: Some(1_500),
        input_price_per_million: Some(2.0),
        output_price_per_million: Some(8.0),
    };

    assert_eq!(usage.estimated_cost_usd(), Some(0.006));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test domain_tests
```

Expected: FAIL because `startools_lib::domain` does not exist.

- [ ] **Step 3: Add dependencies**

Modify `src-tauri/Cargo.toml`:

```toml
[lib]
name = "startools_lib"
crate-type = ["staticlib", "cdylib", "rlib"]

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
thiserror = "2"
tauri = { version = "2", features = [] }
tauri-plugin-opener = "2"
tokio = { version = "1", features = ["macros", "rt-multi-thread", "time"] }
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["serde", "v4"] }
```

- [ ] **Step 4: Implement domain and error modules**

Create `src-tauri/src/domain.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    SyncStars,
    FetchRepoContext,
    AnalyzeRepo,
    EmbedRepoAnalysis,
    EmbedReadmeSummary,
    GenerateCollections,
    SummarizeCollection,
    EmbedCollectionSummary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    Paused,
}

impl TaskStatus {
    pub fn recovered_after_startup(self) -> Self {
        match self {
            Self::Running => Self::Pending,
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Account {
    pub id: i64,
    pub github_login: String,
    pub github_token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Repository {
    pub id: i64,
    pub account_id: i64,
    pub github_id: i64,
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub primary_language: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub html_url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageRecord {
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

impl UsageRecord {
    pub fn estimated_cost_usd(&self) -> Option<f64> {
        let input_tokens = self.input_tokens? as f64;
        let output_tokens = self.output_tokens? as f64;
        let input_price = self.input_price_per_million?;
        let output_price = self.output_price_per_million?;
        Some((input_tokens / 1_000_000.0 * input_price) + (output_tokens / 1_000_000.0 * output_price))
    }
}
```

Create `src-tauri/src/error.rs`:

```rust
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("storage error: {0}")]
    Storage(String),
    #[error("github error: {0}")]
    GitHub(String),
    #[error("ai error: {0}")]
    Ai(String),
    #[error("search error: {0}")]
    Search(String),
    #[error("configuration error: {0}")]
    Config(String),
}

#[derive(Debug, Serialize)]
pub struct CommandError {
    pub message: String,
}

impl From<AppError> for CommandError {
    fn from(value: AppError) -> Self {
        Self {
            message: value.to_string(),
        }
    }
}

pub type AppResult<T> = Result<T, AppError>;
```

Modify `src-tauri/src/lib.rs`:

```rust
pub mod domain;
pub mod error;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 5: Run test to verify it passes**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test domain_tests
```

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add shared domain types"
```

## Task 3: Add SQLite Storage and Migrations

**Files:**
- Create: `src-tauri/src/storage/mod.rs`
- Create: `src-tauri/src/storage/migrations.rs`
- Create: `src-tauri/src/storage/settings.rs`
- Create: `src-tauri/src/storage/repositories.rs`
- Create: `src-tauri/src/storage/usage.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/storage_tests.rs`

- [ ] **Step 1: Write storage integration tests**

Create `src-tauri/tests/storage_tests.rs`:

```rust
use startools_lib::storage::{Db, SettingsInput, RepositoryInput, UsageInput};

#[tokio::test]
async fn settings_round_trip_stores_local_plaintext_credentials() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
        github_token: Some("gho_local".to_string()),
        chat_provider: Some("openai-compatible".to_string()),
        chat_base_url: Some("https://api.example.test/v1".to_string()),
        chat_api_key: Some("sk-local".to_string()),
        chat_model: Some("gpt-test".to_string()),
        embedding_provider: Some("openai-compatible".to_string()),
        embedding_base_url: Some("https://api.example.test/v1".to_string()),
        embedding_api_key: Some("emb-local".to_string()),
        embedding_model: Some("text-embedding-test".to_string()),
        input_price_per_million: Some(1.0),
        output_price_per_million: Some(3.0),
    }).await.unwrap();

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(settings.github_token.as_deref(), Some("gho_local"));
    assert_eq!(settings.chat_model.as_deref(), Some("gpt-test"));
}

#[tokio::test]
async fn repository_upsert_uses_account_and_github_id_identity() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let id = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 42,
        owner: "tauri-apps".to_string(),
        name: "tauri".to_string(),
        description: Some("Desktop apps".to_string()),
        primary_language: Some("Rust".to_string()),
        stars: 100,
        forks: 10,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
    }).await.unwrap();

    let id2 = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 42,
        owner: "tauri-apps".to_string(),
        name: "tauri".to_string(),
        description: Some("Desktop apps with web UIs".to_string()),
        primary_language: Some("Rust".to_string()),
        stars: 101,
        forks: 11,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
    }).await.unwrap();

    assert_eq!(id, id2);
    let repo = db.get_repository(id).await.unwrap().unwrap();
    assert_eq!(repo.stars, 101);
}

#[tokio::test]
async fn usage_records_sum_cost() {
    let db = Db::in_memory().await.unwrap();
    db.insert_usage(UsageInput {
        task_id: None,
        provider: "openai-compatible".to_string(),
        model: "gpt-test".to_string(),
        input_tokens: Some(1_000),
        output_tokens: Some(500),
        total_tokens: Some(1_500),
        raw_usage_json: Some(serde_json::json!({"total_tokens": 1500})),
        input_price_per_million: Some(2.0),
        output_price_per_million: Some(8.0),
    }).await.unwrap();

    let total = db.usage_totals().await.unwrap();
    assert_eq!(total.total_tokens, 1_500);
    assert_eq!(total.estimated_cost_usd, 0.006);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test storage_tests
```

Expected: FAIL because `storage` does not exist.

- [ ] **Step 3: Add storage dependencies**

Modify `src-tauri/Cargo.toml` dependencies:

```toml
sqlx = { version = "0.8", features = ["runtime-tokio-rustls", "sqlite", "chrono", "json"] }
```

- [ ] **Step 4: Create storage module and migrations**

Create `src-tauri/src/storage/mod.rs`:

```rust
pub mod migrations;
pub mod repositories;
pub mod settings;
pub mod usage;

use sqlx::{sqlite::SqlitePoolOptions, SqlitePool};

use crate::error::{AppError, AppResult};

pub use repositories::RepositoryInput;
pub use settings::{AppSettings, SettingsInput};
pub use usage::{UsageInput, UsageTotals};

#[derive(Clone)]
pub struct Db {
    pool: SqlitePool,
}

impl Db {
    pub async fn in_memory() -> AppResult<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let db = Self { pool };
        migrations::run(&db.pool).await?;
        Ok(db)
    }

    pub async fn connect(path: &str) -> AppResult<Self> {
        let url = format!("sqlite://{path}?mode=rwc");
        let pool = SqlitePoolOptions::new()
            .max_connections(5)
            .connect(&url)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let db = Self { pool };
        migrations::run(&db.pool).await?;
        Ok(db)
    }

    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }
}
```

Create `src-tauri/src/storage/migrations.rs`:

```rust
use sqlx::SqlitePool;

use crate::error::{AppError, AppResult};

pub async fn run(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_login TEXT NOT NULL UNIQUE,
            github_token TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS repositories (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            account_id INTEGER NOT NULL,
            github_id INTEGER NOT NULL,
            owner TEXT NOT NULL,
            name TEXT NOT NULL,
            description TEXT,
            primary_language TEXT,
            stars INTEGER NOT NULL DEFAULT 0,
            forks INTEGER NOT NULL DEFAULT 0,
            html_url TEXT NOT NULL,
            synced_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            UNIQUE(account_id, github_id)
        )"#,
        r#"CREATE TABLE IF NOT EXISTS app_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            github_token TEXT,
            chat_provider TEXT,
            chat_base_url TEXT,
            chat_api_key TEXT,
            chat_model TEXT,
            embedding_provider TEXT,
            embedding_base_url TEXT,
            embedding_api_key TEXT,
            embedding_model TEXT,
            input_price_per_million REAL,
            output_price_per_million REAL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS usage_records (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            task_id INTEGER,
            provider TEXT NOT NULL,
            model TEXT NOT NULL,
            input_tokens INTEGER,
            output_tokens INTEGER,
            total_tokens INTEGER,
            raw_usage_json TEXT,
            input_price_per_million REAL,
            output_price_per_million REAL,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
    ];

    for statement in statements {
        sqlx::query(statement)
            .execute(pool)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
    }
    Ok(())
}
```

- [ ] **Step 5: Implement settings, repositories, and usage**

Create `src-tauri/src/storage/settings.rs`, `src-tauri/src/storage/repositories.rs`, and `src-tauri/src/storage/usage.rs`. Implement this public API with `sqlx::query` and `sqlx::query_as` so the tests compile without offline SQL preparation:

```rust
impl Db {
    pub async fn upsert_settings(&self, input: SettingsInput) -> AppResult<()>;
    pub async fn get_settings(&self) -> AppResult<Option<AppSettings>>;
    pub async fn upsert_account(&self, github_login: &str, github_token: &str) -> AppResult<i64>;
    pub async fn upsert_repository(&self, input: RepositoryInput) -> AppResult<i64>;
    pub async fn get_repository(&self, id: i64) -> AppResult<Option<crate::domain::Repository>>;
    pub async fn insert_usage(&self, input: UsageInput) -> AppResult<i64>;
    pub async fn usage_totals(&self) -> AppResult<UsageTotals>;
}
```

Use the cost formula from `UsageRecord::estimated_cost_usd()` for `UsageTotals`.

The settings upsert must use the singleton row pattern:

```rust
sqlx::query(
    r#"INSERT INTO app_settings (
        id, github_token, chat_provider, chat_base_url, chat_api_key, chat_model,
        embedding_provider, embedding_base_url, embedding_api_key, embedding_model,
        input_price_per_million, output_price_per_million
    ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
    ON CONFLICT(id) DO UPDATE SET
        github_token = excluded.github_token,
        chat_provider = excluded.chat_provider,
        chat_base_url = excluded.chat_base_url,
        chat_api_key = excluded.chat_api_key,
        chat_model = excluded.chat_model,
        embedding_provider = excluded.embedding_provider,
        embedding_base_url = excluded.embedding_base_url,
        embedding_api_key = excluded.embedding_api_key,
        embedding_model = excluded.embedding_model,
        input_price_per_million = excluded.input_price_per_million,
        output_price_per_million = excluded.output_price_per_million"#,
)
```

The repository upsert must use `(account_id, github_id)` identity:

```rust
sqlx::query(
    r#"INSERT INTO repositories (
        account_id, github_id, owner, name, description, primary_language, stars, forks, html_url
    ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
    ON CONFLICT(account_id, github_id) DO UPDATE SET
        owner = excluded.owner,
        name = excluded.name,
        description = excluded.description,
        primary_language = excluded.primary_language,
        stars = excluded.stars,
        forks = excluded.forks,
        html_url = excluded.html_url,
        synced_at = CURRENT_TIMESTAMP"#,
)
```

- [ ] **Step 6: Export storage module**

Modify `src-tauri/src/lib.rs`:

```rust
pub mod domain;
pub mod error;
pub mod storage;
```

Keep the existing `run()` function below the module exports.

- [ ] **Step 7: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test storage_tests
```

Expected: PASS.

- [ ] **Step 8: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add sqlite storage"
```

## Task 4: Add Persistent Task Queue

**Files:**
- Create: `src-tauri/src/storage/tasks.rs`
- Create: `src-tauri/src/tasks/mod.rs`
- Create: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/task_queue_tests.rs`

- [ ] **Step 1: Write task queue tests**

Create `src-tauri/tests/task_queue_tests.rs`:

```rust
use serde_json::json;
use startools_lib::domain::{TaskKind, TaskStatus};
use startools_lib::storage::{Db, NewTask};

#[tokio::test]
async fn pending_task_can_be_claimed_and_completed() {
    let db = Db::in_memory().await.unwrap();
    let task_id = db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({"repository_id": 7}),
    }).await.unwrap();

    let task = db.claim_next_task().await.unwrap().unwrap();
    assert_eq!(task.id, task_id);
    assert_eq!(task.status, TaskStatus::Running);

    db.mark_task_succeeded(task.id).await.unwrap();
    let stored = db.get_task(task.id).await.unwrap().unwrap();
    assert_eq!(stored.status, TaskStatus::Succeeded);
}

#[tokio::test]
async fn startup_recovers_running_tasks_to_pending() {
    let db = Db::in_memory().await.unwrap();
    let task_id = db.enqueue_task(NewTask {
        kind: TaskKind::SyncStars,
        payload: json!({}),
    }).await.unwrap();
    let claimed = db.claim_next_task().await.unwrap().unwrap();
    assert_eq!(claimed.id, task_id);

    let recovered = db.recover_interrupted_tasks().await.unwrap();
    assert_eq!(recovered, 1);

    let stored = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(stored.status, TaskStatus::Pending);
}

#[tokio::test]
async fn failed_task_records_error_and_retry_count() {
    let db = Db::in_memory().await.unwrap();
    let task_id = db.enqueue_task(NewTask {
        kind: TaskKind::EmbedReadmeSummary,
        payload: json!({"repository_id": 9}),
    }).await.unwrap();
    let task = db.claim_next_task().await.unwrap().unwrap();

    db.mark_task_failed(task.id, "provider timeout").await.unwrap();

    let stored = db.get_task(task_id).await.unwrap().unwrap();
    assert_eq!(stored.status, TaskStatus::Failed);
    assert_eq!(stored.retry_count, 1);
    assert_eq!(stored.last_error.as_deref(), Some("provider timeout"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test task_queue_tests
```

Expected: FAIL because task storage is missing.

- [ ] **Step 3: Add task table migration**

Add to `src-tauri/src/storage/migrations.rs` statements:

```sql
CREATE TABLE IF NOT EXISTS tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    kind TEXT NOT NULL,
    status TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    retry_count INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    started_at TEXT,
    completed_at TEXT
)
```

- [ ] **Step 4: Implement task storage API**

Create `src-tauri/src/storage/tasks.rs` with:

```rust
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::{TaskKind, TaskStatus};
use crate::error::{AppError, AppResult};
use crate::storage::Db;

#[derive(Debug, Clone)]
pub struct NewTask {
    pub kind: TaskKind,
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredTask {
    pub id: i64,
    pub kind: TaskKind,
    pub status: TaskStatus,
    pub payload: Value,
    pub retry_count: i64,
    pub last_error: Option<String>,
}

impl Db {
    pub async fn enqueue_task(&self, input: NewTask) -> AppResult<i64> {
        let kind = serde_json::to_string(&input.kind).map_err(|err| AppError::Storage(err.to_string()))?;
        let kind = kind.trim_matches('"').to_string();
        let payload = serde_json::to_string(&input.payload).map_err(|err| AppError::Storage(err.to_string()))?;
        let result = sqlx::query(
            "INSERT INTO tasks (kind, status, payload_json) VALUES (?1, 'pending', ?2)",
        )
        .bind(kind)
        .bind(payload)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(result.last_insert_rowid())
    }

    pub async fn claim_next_task(&self) -> AppResult<Option<StoredTask>> {
        let mut tx = self.pool().begin().await.map_err(|err| AppError::Storage(err.to_string()))?;
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT id FROM tasks WHERE status = 'pending' ORDER BY id LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        let Some((id,)) = row else {
            tx.commit().await.map_err(|err| AppError::Storage(err.to_string()))?;
            return Ok(None);
        };

        sqlx::query("UPDATE tasks SET status = 'running', started_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        tx.commit().await.map_err(|err| AppError::Storage(err.to_string()))?;
        self.get_task(id).await
    }

    pub async fn recover_interrupted_tasks(&self) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE tasks SET status = 'pending', updated_at = CURRENT_TIMESTAMP WHERE status = 'running'",
        )
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(result.rows_affected())
    }
}
```

Also implement `get_task`, `mark_task_succeeded`, and `mark_task_failed`:

```rust
pub async fn get_task(&self, id: i64) -> AppResult<Option<StoredTask>> {
    let row: Option<(i64, String, String, String, i64, Option<String>)> = sqlx::query_as(
        "SELECT id, kind, status, payload_json, retry_count, last_error FROM tasks WHERE id = ?1",
    )
    .bind(id)
    .fetch_optional(self.pool())
    .await
    .map_err(|err| AppError::Storage(err.to_string()))?;

    row.map(|(id, kind, status, payload_json, retry_count, last_error)| {
        let kind = serde_json::from_value(serde_json::Value::String(kind))
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let status = serde_json::from_value(serde_json::Value::String(status))
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let payload = serde_json::from_str(&payload_json)
            .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(StoredTask { id, kind, status, payload, retry_count, last_error })
    })
    .transpose()
}

pub async fn mark_task_succeeded(&self, id: i64) -> AppResult<()> {
    sqlx::query(
        "UPDATE tasks SET status = 'succeeded', completed_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
    )
    .bind(id)
    .execute(self.pool())
    .await
    .map_err(|err| AppError::Storage(err.to_string()))?;
    Ok(())
}

pub async fn mark_task_failed(&self, id: i64, error: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE tasks SET status = 'failed', retry_count = retry_count + 1, last_error = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
    )
    .bind(id)
    .bind(error)
    .execute(self.pool())
    .await
    .map_err(|err| AppError::Storage(err.to_string()))?;
    Ok(())
}
```

- [ ] **Step 5: Export task modules**

Modify `src-tauri/src/storage/mod.rs`:

```rust
pub mod tasks;
pub use tasks::{NewTask, StoredTask};
```

Modify `src-tauri/src/lib.rs`:

```rust
pub mod tasks;
```

Create `src-tauri/src/tasks/mod.rs`:

```rust
pub mod runner;
```

Create `src-tauri/src/tasks/runner.rs`:

```rust
use crate::error::AppResult;
use crate::storage::{Db, StoredTask};

pub trait TaskHandler: Send + Sync {
    fn can_handle(&self, task: &StoredTask) -> bool;
}

pub async fn recover_tasks(db: &Db) -> AppResult<u64> {
    db.recover_interrupted_tasks().await
}
```

- [ ] **Step 6: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test task_queue_tests
cargo test --manifest-path src-tauri/Cargo.toml --test storage_tests
```

Expected: PASS.

- [ ] **Step 7: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add persistent task queue"
```

## Task 5: Add GitHub Client and Sync Task Creation

**Files:**
- Create: `src-tauri/src/github/mod.rs`
- Create: `src-tauri/src/github/models.rs`
- Create: `src-tauri/src/github/client.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Test: `src-tauri/tests/github_client_tests.rs`

- [ ] **Step 1: Write GitHub client tests**

Create `src-tauri/tests/github_client_tests.rs`:

```rust
use startools_lib::github::{GitHubClient, GitHubRepository};

#[test]
fn starred_repository_json_maps_required_fields() {
    let json = r#"{
      "id": 1,
      "name": "tauri",
      "full_name": "tauri-apps/tauri",
      "owner": {"login": "tauri-apps"},
      "description": "Build smaller desktop apps",
      "language": "Rust",
      "stargazers_count": 90000,
      "forks_count": 2800,
      "watchers_count": 90000,
      "html_url": "https://github.com/tauri-apps/tauri",
      "topics": ["desktop", "rust"],
      "license": {"spdx_id": "MIT"},
      "created_at": "2020-01-01T00:00:00Z",
      "updated_at": "2026-01-01T00:00:00Z",
      "pushed_at": "2026-01-02T00:00:00Z"
    }"#;

    let repo: GitHubRepository = serde_json::from_str(json).unwrap();
    assert_eq!(repo.id, 1);
    assert_eq!(repo.owner.login, "tauri-apps");
    assert_eq!(repo.language.as_deref(), Some("Rust"));
    assert_eq!(repo.topics, vec!["desktop", "rust"]);
}

#[tokio::test]
async fn client_builds_authorized_request() {
    let client = GitHubClient::new("token-123".to_string());
    let request = client.starred_request(1).unwrap();
    assert_eq!(request.url().path(), "/user/starred");
    assert_eq!(request.url().query(), Some("per_page=100&page=1"));
    assert_eq!(request.headers().get("authorization").unwrap(), "Bearer token-123");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test github_client_tests
```

Expected: FAIL because `github` does not exist.

- [ ] **Step 3: Add HTTP dependencies**

Modify `src-tauri/Cargo.toml`:

```toml
reqwest = { version = "0.12", features = ["json", "rustls-tls"] }
url = "2"
```

- [ ] **Step 4: Implement GitHub models**

Create `src-tauri/src/github/models.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GitHubOwner {
    pub login: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GitHubLicense {
    pub spdx_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct GitHubRepository {
    pub id: i64,
    pub name: String,
    pub full_name: String,
    pub owner: GitHubOwner,
    pub description: Option<String>,
    pub language: Option<String>,
    #[serde(default)]
    pub stargazers_count: i64,
    #[serde(default)]
    pub forks_count: i64,
    #[serde(default)]
    pub watchers_count: i64,
    pub html_url: String,
    #[serde(default)]
    pub topics: Vec<String>,
    pub license: Option<GitHubLicense>,
    pub created_at: String,
    pub updated_at: String,
    pub pushed_at: Option<String>,
}
```

- [ ] **Step 5: Implement GitHub client request builder**

Create `src-tauri/src/github/client.rs`:

```rust
use reqwest::{Client, Request};
use url::Url;

use crate::error::{AppError, AppResult};

use super::models::GitHubRepository;

#[derive(Clone)]
pub struct GitHubClient {
    token: String,
    http: Client,
    api_base: Url,
}

impl GitHubClient {
    pub fn new(token: String) -> Self {
        Self {
            token,
            http: Client::new(),
            api_base: Url::parse("https://api.github.com").unwrap(),
        }
    }

    pub fn with_base_url(token: String, api_base: Url) -> Self {
        Self {
            token,
            http: Client::new(),
            api_base,
        }
    }

    pub fn starred_request(&self, page: u32) -> AppResult<Request> {
        let mut url = self.api_base.join("/user/starred").map_err(|err| AppError::GitHub(err.to_string()))?;
        url.query_pairs_mut()
            .append_pair("per_page", "100")
            .append_pair("page", &page.to_string());
        self.http
            .get(url)
            .header("accept", "application/vnd.github+json")
            .header("user-agent", "startools")
            .bearer_auth(&self.token)
            .build()
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub async fn fetch_starred_page(&self, page: u32) -> AppResult<Vec<GitHubRepository>> {
        let request = self.starred_request(page)?;
        let response = self.http.execute(request).await.map_err(|err| AppError::GitHub(err.to_string()))?;
        if !response.status().is_success() {
            return Err(AppError::GitHub(format!("GitHub returned {}", response.status())));
        }
        response.json::<Vec<GitHubRepository>>().await.map_err(|err| AppError::GitHub(err.to_string()))
    }
}
```

Create `src-tauri/src/github/mod.rs`:

```rust
pub mod client;
pub mod models;

pub use client::GitHubClient;
pub use models::{GitHubLicense, GitHubOwner, GitHubRepository};
```

Modify `src-tauri/src/lib.rs`:

```rust
pub mod github;
```

- [ ] **Step 6: Add repository context table**

Add migration for `repo_contexts`:

```sql
CREATE TABLE IF NOT EXISTS repo_contexts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repository_id INTEGER NOT NULL UNIQUE,
    readme_summary TEXT,
    open_issues INTEGER,
    open_pull_requests INTEGER,
    latest_release TEXT,
    recent_activity_summary TEXT,
    fetched_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
)
```

- [ ] **Step 7: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test github_client_tests
cargo test --manifest-path src-tauri/Cargo.toml --test storage_tests
```

Expected: PASS.

- [ ] **Step 8: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add github client"
```

## Task 6: Add AI Models, Prompt Builders, and Parser

**Files:**
- Create: `src-tauri/src/ai/mod.rs`
- Create: `src-tauri/src/ai/models.rs`
- Create: `src-tauri/src/ai/prompts.rs`
- Create: `src-tauri/src/ai/analyzer.rs`
- Create: `src-tauri/src/ai/rig_client.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/ai_parser_tests.rs`

- [ ] **Step 1: Write AI parser tests**

Create `src-tauri/tests/ai_parser_tests.rs`:

```rust
use startools_lib::ai::{parse_repo_analysis, RepoAnalysisOutput, RepoAnalysisInput};

#[test]
fn repo_analysis_json_parses_required_fields() {
    let json = r#"{
      "summary": "Tauri builds small desktop apps with web frontends.",
      "domains": ["desktop", "rust"],
      "tech_stack": ["Rust", "WebView"],
      "use_cases": ["desktop apps"],
      "maturity": "mature",
      "maintenance_status": "active",
      "learning_value": "high",
      "quality_score": 92,
      "activity_score": 88,
      "risk_level": "low",
      "risk_notes": ["API changes require migration attention"],
      "adoption_suggestion": "Use for Rust-first desktop applications.",
      "alternatives_or_related": ["Electron", "Neutralino"],
      "recommended_for": ["Rust desktop apps"],
      "not_recommended_for": ["Teams avoiding Rust"]
    }"#;

    let parsed = parse_repo_analysis(json).unwrap();
    assert_eq!(parsed.quality_score, 92);
    assert_eq!(parsed.domains, vec!["desktop", "rust"]);
}

#[test]
fn prompt_marks_missing_context_explicitly() {
    let input = RepoAnalysisInput {
        owner: "owner".to_string(),
        name: "repo".to_string(),
        description: None,
        topics: vec![],
        primary_language: None,
        stars: 10,
        forks: 1,
        license: None,
        readme_summary: None,
        activity_summary: None,
    };

    let prompt = input.to_prompt();
    assert!(prompt.contains("description: MISSING"));
    assert!(prompt.contains("readme_summary: MISSING"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test ai_parser_tests
```

Expected: FAIL because `ai` does not exist.

- [ ] **Step 3: Add AI dependencies**

Modify `src-tauri/Cargo.toml`:

```toml
async-trait = "0.1"
rig-core = "0.21"
```

- [ ] **Step 4: Implement AI models and parser**

Create `src-tauri/src/ai/models.rs`:

```rust
use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct RepoAnalysisInput {
    pub owner: String,
    pub name: String,
    pub description: Option<String>,
    pub topics: Vec<String>,
    pub primary_language: Option<String>,
    pub stars: i64,
    pub forks: i64,
    pub license: Option<String>,
    pub readme_summary: Option<String>,
    pub activity_summary: Option<String>,
}

impl RepoAnalysisInput {
    pub fn to_prompt(&self) -> String {
        format!(
            "Analyze this GitHub repository and return strict JSON.\nowner: {}\nname: {}\ndescription: {}\ntopics: {}\nprimary_language: {}\nstars: {}\nforks: {}\nlicense: {}\nreadme_summary: {}\nactivity_summary: {}",
            self.owner,
            self.name,
            self.description.as_deref().unwrap_or("MISSING"),
            if self.topics.is_empty() { "MISSING".to_string() } else { self.topics.join(", ") },
            self.primary_language.as_deref().unwrap_or("MISSING"),
            self.stars,
            self.forks,
            self.license.as_deref().unwrap_or("MISSING"),
            self.readme_summary.as_deref().unwrap_or("MISSING"),
            self.activity_summary.as_deref().unwrap_or("MISSING"),
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RepoAnalysisOutput {
    pub summary: String,
    pub domains: Vec<String>,
    pub tech_stack: Vec<String>,
    pub use_cases: Vec<String>,
    pub maturity: String,
    pub maintenance_status: String,
    pub learning_value: String,
    pub quality_score: i64,
    pub activity_score: i64,
    pub risk_level: String,
    pub risk_notes: Vec<String>,
    pub adoption_suggestion: String,
    pub alternatives_or_related: Vec<String>,
    pub recommended_for: Vec<String>,
    pub not_recommended_for: Vec<String>,
}

pub fn parse_repo_analysis(value: &str) -> AppResult<RepoAnalysisOutput> {
    serde_json::from_str(value).map_err(|err| AppError::Ai(format!("invalid repository analysis JSON: {err}")))
}
```

Create `src-tauri/src/ai/mod.rs`:

```rust
pub mod analyzer;
pub mod models;
pub mod prompts;
pub mod rig_client;

pub use models::{parse_repo_analysis, RepoAnalysisInput, RepoAnalysisOutput};
```

Create `src-tauri/src/ai/analyzer.rs`:

```rust
use async_trait::async_trait;

use crate::domain::UsageRecord;
use crate::error::AppResult;

use super::models::{RepoAnalysisInput, RepoAnalysisOutput};

#[derive(Debug, Clone)]
pub struct AiResponse<T> {
    pub output: T,
    pub usage: Option<UsageRecord>,
    pub raw_usage_json: Option<serde_json::Value>,
}

#[async_trait]
pub trait RepoAnalyzer: Send + Sync {
    async fn analyze_repo(&self, input: RepoAnalysisInput) -> AppResult<AiResponse<RepoAnalysisOutput>>;
}
```

Create `src-tauri/src/ai/prompts.rs`:

```rust
pub const REPO_ANALYSIS_SYSTEM_PROMPT: &str = r#"Return strict JSON with summary, domains, tech_stack, use_cases, maturity, maintenance_status, learning_value, quality_score, activity_score, risk_level, risk_notes, adoption_suggestion, alternatives_or_related, recommended_for, and not_recommended_for."#;
```

Create `src-tauri/src/ai/rig_client.rs`:

```rust
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct RigChatConfig {
    pub provider: String,
    pub base_url: Option<String>,
    pub api_key: String,
    pub model: String,
}

impl RigChatConfig {
    pub fn validate(&self) -> AppResult<()> {
        if self.provider.trim().is_empty() {
            return Err(AppError::Config("chat provider is required".to_string()));
        }
        if self.api_key.trim().is_empty() {
            return Err(AppError::Config("chat api key is required".to_string()));
        }
        if self.model.trim().is_empty() {
            return Err(AppError::Config("chat model is required".to_string()));
        }
        Ok(())
    }
}
```

- [ ] **Step 5: Export AI module**

Modify `src-tauri/src/lib.rs`:

```rust
pub mod ai;
```

- [ ] **Step 6: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test ai_parser_tests
```

Expected: PASS.

- [ ] **Step 7: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add ai analysis models"
```

## Task 7: Add Repository Analysis Pipeline

**Files:**
- Create: `src-tauri/src/analysis/mod.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/analysis_pipeline_tests.rs`

- [ ] **Step 1: Write pipeline integration test**

Create `src-tauri/tests/analysis_pipeline_tests.rs`:

```rust
use async_trait::async_trait;
use startools_lib::ai::{AiResponse, RepoAnalysisInput, RepoAnalysisOutput, RepoAnalyzer};
use startools_lib::analysis::analyze_repository;
use startools_lib::domain::UsageRecord;
use startools_lib::storage::{Db, RepositoryInput};

struct MockAnalyzer;

#[async_trait]
impl RepoAnalyzer for MockAnalyzer {
    async fn analyze_repo(&self, _input: RepoAnalysisInput) -> startools_lib::error::AppResult<AiResponse<RepoAnalysisOutput>> {
        Ok(AiResponse {
            output: RepoAnalysisOutput {
                summary: "Desktop app framework".to_string(),
                domains: vec!["desktop".to_string()],
                tech_stack: vec!["Rust".to_string()],
                use_cases: vec!["desktop apps".to_string()],
                maturity: "mature".to_string(),
                maintenance_status: "active".to_string(),
                learning_value: "high".to_string(),
                quality_score: 92,
                activity_score: 88,
                risk_level: "low".to_string(),
                risk_notes: vec!["watch release notes".to_string()],
                adoption_suggestion: "Use for Rust desktop apps".to_string(),
                alternatives_or_related: vec!["Electron".to_string()],
                recommended_for: vec!["Rust teams".to_string()],
                not_recommended_for: vec!["No-Rust teams".to_string()],
            },
            usage: Some(UsageRecord {
                input_tokens: Some(100),
                output_tokens: Some(50),
                total_tokens: Some(150),
                input_price_per_million: Some(1.0),
                output_price_per_million: Some(3.0),
            }),
            raw_usage_json: Some(serde_json::json!({"total_tokens":150})),
        })
    }
}

#[tokio::test]
async fn repository_analysis_persists_output_and_usage() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 42,
        owner: "tauri-apps".to_string(),
        name: "tauri".to_string(),
        description: Some("Desktop apps".to_string()),
        primary_language: Some("Rust".to_string()),
        stars: 100,
        forks: 10,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
    }).await.unwrap();

    analyze_repository(&db, &MockAnalyzer, repo_id).await.unwrap();

    let analysis = db.get_repo_analysis(repo_id).await.unwrap().unwrap();
    assert_eq!(analysis.quality_score, 92);
    assert_eq!(analysis.summary, "Desktop app framework");

    let usage = db.usage_totals().await.unwrap();
    assert_eq!(usage.total_tokens, 150);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test analysis_pipeline_tests
```

Expected: FAIL because `analysis` and `repo_analyses` storage do not exist.

- [ ] **Step 3: Add repo analysis migration**

Add migration:

```sql
CREATE TABLE IF NOT EXISTS repo_analyses (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    repository_id INTEGER NOT NULL UNIQUE,
    summary TEXT NOT NULL,
    analysis_json TEXT NOT NULL,
    quality_score INTEGER NOT NULL,
    activity_score INTEGER NOT NULL,
    risk_level TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
)
```

- [ ] **Step 4: Add analysis storage methods**

Add to repository storage:

```rust
#[derive(Debug, Clone)]
pub struct RepoAnalysisRow {
    pub repository_id: i64,
    pub summary: String,
    pub quality_score: i64,
    pub activity_score: i64,
    pub risk_level: String,
    pub analysis_json: serde_json::Value,
}

impl Db {
    pub async fn upsert_repo_analysis(&self, repository_id: i64, output: &crate::ai::RepoAnalysisOutput) -> AppResult<()>;
    pub async fn get_repo_analysis(&self, repository_id: i64) -> AppResult<Option<RepoAnalysisRow>>;
}
```

Store the full structured result in `analysis_json`.

- [ ] **Step 5: Implement analysis orchestration**

Create `src-tauri/src/analysis/mod.rs`:

```rust
use crate::ai::{RepoAnalysisInput, RepoAnalyzer};
use crate::error::{AppError, AppResult};
use crate::storage::{Db, UsageInput};

pub async fn analyze_repository<A: RepoAnalyzer>(db: &Db, analyzer: &A, repository_id: i64) -> AppResult<()> {
    let repo = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;

    let input = RepoAnalysisInput {
        owner: repo.owner,
        name: repo.name,
        description: repo.description,
        topics: vec![],
        primary_language: repo.primary_language,
        stars: repo.stars,
        forks: repo.forks,
        license: None,
        readme_summary: None,
        activity_summary: None,
    };

    let response = analyzer.analyze_repo(input).await?;
    db.upsert_repo_analysis(repository_id, &response.output).await?;

    if let Some(usage) = response.usage {
        db.insert_usage(UsageInput {
            task_id: None,
            provider: "mock".to_string(),
            model: "mock".to_string(),
            input_tokens: usage.input_tokens,
            output_tokens: usage.output_tokens,
            total_tokens: usage.total_tokens,
            raw_usage_json: response.raw_usage_json,
            input_price_per_million: usage.input_price_per_million,
            output_price_per_million: usage.output_price_per_million,
        }).await?;
    }

    Ok(())
}
```

- [ ] **Step 6: Export analysis module**

Modify `src-tauri/src/lib.rs`:

```rust
pub mod analysis;
```

- [ ] **Step 7: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test analysis_pipeline_tests
cargo test --manifest-path src-tauri/Cargo.toml --test ai_parser_tests
```

Expected: PASS.

- [ ] **Step 8: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add repository analysis pipeline"
```

## Task 8: Add Vector Document Mapping and LanceDB Adapter Boundary

**Files:**
- Create: `src-tauri/src/search/mod.rs`
- Create: `src-tauri/src/search/models.rs`
- Create: `src-tauri/src/search/lancedb_store.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/search_mapping_tests.rs`

- [ ] **Step 1: Write vector mapping tests**

Create `src-tauri/tests/search_mapping_tests.rs`:

```rust
use startools_lib::search::{VectorDocumentInput, VectorDocumentKind};
use startools_lib::storage::Db;

#[tokio::test]
async fn vector_document_mapping_round_trips() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: 7,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id: "repo-analysis-7".to_string(),
        source_text: "Rust desktop application framework".to_string(),
    }).await.unwrap();

    let docs = db.vector_documents_for_entity("repository", 7).await.unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].vector_doc_id, "repo-analysis-7");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test search_mapping_tests
```

Expected: FAIL because `search` and vector document storage do not exist.

- [ ] **Step 3: Add vector document migration**

Add migration:

```sql
CREATE TABLE IF NOT EXISTS vector_documents (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    entity_type TEXT NOT NULL,
    entity_id INTEGER NOT NULL,
    document_kind TEXT NOT NULL,
    vector_doc_id TEXT NOT NULL UNIQUE,
    source_text TEXT NOT NULL,
    indexed_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(entity_type, entity_id, document_kind)
)
```

- [ ] **Step 4: Add search models**

Create `src-tauri/src/search/models.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VectorDocumentKind {
    RepoAnalysisSummary,
    RepoReadmeSummary,
    CollectionSummary,
}

#[derive(Debug, Clone)]
pub struct VectorDocumentInput {
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: VectorDocumentKind,
    pub vector_doc_id: String,
    pub source_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VectorDocumentRow {
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: VectorDocumentKind,
    pub vector_doc_id: String,
    pub source_text: String,
}
```

Create `src-tauri/src/search/mod.rs`:

```rust
pub mod lancedb_store;
pub mod models;

pub use models::{VectorDocumentInput, VectorDocumentKind, VectorDocumentRow};
```

- [ ] **Step 5: Implement SQLite vector mapping methods**

Add to storage:

```rust
impl Db {
    pub async fn upsert_vector_document(&self, input: crate::search::VectorDocumentInput) -> AppResult<()>;
    pub async fn vector_documents_for_entity(&self, entity_type: &str, entity_id: i64) -> AppResult<Vec<crate::search::VectorDocumentRow>>;
}
```

Serialize `VectorDocumentKind` as snake_case text using `serde_json::to_string` and trim the quotes.

- [ ] **Step 6: Add LanceDB adapter boundary**

Create `src-tauri/src/search/lancedb_store.rs`:

```rust
use async_trait::async_trait;

use crate::error::AppResult;

#[derive(Debug, Clone)]
pub struct VectorUpsert {
    pub vector_doc_id: String,
    pub text: String,
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: String,
}

#[derive(Debug, Clone)]
pub struct VectorSearchHit {
    pub vector_doc_id: String,
    pub score: Option<f32>,
}

#[async_trait]
pub trait VectorStore: Send + Sync {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()>;
    async fn search(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>>;
}

pub struct LanceDbVectorStore {
    pub db_path: String,
}

#[async_trait]
impl VectorStore for LanceDbVectorStore {
    async fn upsert_text(&self, _input: VectorUpsert) -> AppResult<()> {
        Err(crate::error::AppError::Search("LanceDB adapter not configured in this task".to_string()))
    }

    async fn search(&self, _query: &str, _limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        Err(crate::error::AppError::Search("LanceDB adapter not configured in this task".to_string()))
    }
}
```

Task 13 replaces this temporary adapter body with `rig-lancedb` calls after the business mapping and UI are stable.

- [ ] **Step 7: Export search module**

Modify `src-tauri/src/lib.rs`:

```rust
pub mod search;
```

- [ ] **Step 8: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test search_mapping_tests
```

Expected: PASS.

- [ ] **Step 9: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add vector document mapping"
```

## Task 9: Add Collection Generation Data Model

**Files:**
- Create: `src-tauri/src/analysis/collections.rs`
- Modify: `src-tauri/src/analysis/mod.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Test: `src-tauri/tests/collection_tests.rs`

- [ ] **Step 1: Write collection tests**

Create `src-tauri/tests/collection_tests.rs`:

```rust
use startools_lib::analysis::{CollectionDraft, CollectionItemDraft, upsert_collection_draft};
use startools_lib::storage::{Db, RepositoryInput};

#[tokio::test]
async fn collection_draft_persists_summary_and_items() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let repo_id = db.upsert_repository(RepositoryInput {
        account_id,
        github_id: 1,
        owner: "tauri-apps".to_string(),
        name: "tauri".to_string(),
        description: None,
        primary_language: Some("Rust".to_string()),
        stars: 1,
        forks: 1,
        html_url: "https://github.com/tauri-apps/tauri".to_string(),
    }).await.unwrap();

    let collection_id = upsert_collection_draft(&db, CollectionDraft {
        title: "Rust Desktop Apps".to_string(),
        description: "Tools for building desktop apps in Rust".to_string(),
        summary_json: serde_json::json!({
            "why_this_collection_exists": "These projects help build desktop software.",
            "core_repositories": ["tauri"]
        }),
        items: vec![CollectionItemDraft {
            repository_id: repo_id,
            reason: "Core desktop framework".to_string(),
        }],
    }).await.unwrap();

    let collection = db.get_collection(collection_id).await.unwrap().unwrap();
    assert_eq!(collection.title, "Rust Desktop Apps");
    let items = db.collection_items(collection_id).await.unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].repository_id, repo_id);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test collection_tests
```

Expected: FAIL because collection storage does not exist.

- [ ] **Step 3: Add collection migrations**

Add migrations:

```sql
CREATE TABLE IF NOT EXISTS collections (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL,
    summary_json TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
    updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
)
```

```sql
CREATE TABLE IF NOT EXISTS collection_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    collection_id INTEGER NOT NULL,
    repository_id INTEGER NOT NULL,
    reason TEXT NOT NULL,
    UNIQUE(collection_id, repository_id)
)
```

- [ ] **Step 4: Implement collection models and storage**

Create `src-tauri/src/analysis/collections.rs`:

```rust
use crate::error::AppResult;
use crate::storage::Db;

#[derive(Debug, Clone)]
pub struct CollectionItemDraft {
    pub repository_id: i64,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub struct CollectionDraft {
    pub title: String,
    pub description: String,
    pub summary_json: serde_json::Value,
    pub items: Vec<CollectionItemDraft>,
}

pub async fn upsert_collection_draft(db: &Db, draft: CollectionDraft) -> AppResult<i64> {
    let collection_id = db
        .upsert_collection(&draft.title, &draft.description, draft.summary_json)
        .await?;
    for item in draft.items {
        db.upsert_collection_item(collection_id, item.repository_id, &item.reason).await?;
    }
    Ok(collection_id)
}
```

Modify `src-tauri/src/analysis/mod.rs`:

```rust
pub mod collections;
pub use collections::{upsert_collection_draft, CollectionDraft, CollectionItemDraft};
```

Add storage methods:

```rust
impl Db {
    pub async fn upsert_collection(&self, title: &str, description: &str, summary_json: serde_json::Value) -> AppResult<i64>;
    pub async fn upsert_collection_item(&self, collection_id: i64, repository_id: i64, reason: &str) -> AppResult<()>;
    pub async fn get_collection(&self, collection_id: i64) -> AppResult<Option<CollectionRow>>;
    pub async fn collection_items(&self, collection_id: i64) -> AppResult<Vec<CollectionItemRow>>;
}
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test collection_tests
```

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add collection data model"
```

## Task 10: Add Tauri Commands and App State

**Files:**
- Create: `src-tauri/src/app_state.rs`
- Create: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write command contract tests**

Create `src-tauri/tests/command_contract_tests.rs`:

```rust
use startools_lib::commands::{DashboardPayload, SettingsPayload};

#[test]
fn dashboard_payload_serializes_for_frontend() {
    let payload = DashboardPayload {
        collections_count: 2,
        repositories_count: 10,
        failed_tasks_count: 1,
        total_tokens: 1500,
        estimated_cost_usd: 0.006,
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["collections_count"], 2);
    assert_eq!(json["estimated_cost_usd"], 0.006);
}

#[test]
fn settings_payload_exposes_local_credential_notice() {
    let payload = SettingsPayload::empty();
    assert!(payload.local_credentials_notice.contains("stored locally"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests
```

Expected: FAIL because commands do not exist.

- [ ] **Step 3: Implement app state**

Create `src-tauri/src/app_state.rs`:

```rust
use crate::storage::Db;

#[derive(Clone)]
pub struct AppState {
    pub db: Db,
}

impl AppState {
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}
```

- [ ] **Step 4: Implement command payloads and commands**

Create `src-tauri/src/commands.rs`:

```rust
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::app_state::AppState;
use crate::error::CommandError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardPayload {
    pub collections_count: i64,
    pub repositories_count: i64,
    pub failed_tasks_count: i64,
    pub total_tokens: i64,
    pub estimated_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsPayload {
    pub github_configured: bool,
    pub chat_model: Option<String>,
    pub embedding_model: Option<String>,
    pub local_credentials_notice: String,
}

impl SettingsPayload {
    pub fn empty() -> Self {
        Self {
            github_configured: false,
            chat_model: None,
            embedding_model: None,
            local_credentials_notice: "Credentials are stored locally on this machine and are not uploaded to an application backend.".to_string(),
        }
    }
}

#[tauri::command]
pub async fn get_dashboard(state: State<'_, AppState>) -> Result<DashboardPayload, CommandError> {
    let usage = state.db.usage_totals().await.map_err(CommandError::from)?;
    Ok(DashboardPayload {
        collections_count: 0,
        repositories_count: 0,
        failed_tasks_count: 0,
        total_tokens: usage.total_tokens,
        estimated_cost_usd: usage.estimated_cost_usd,
    })
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsPayload, CommandError> {
    let settings = state.db.get_settings().await.map_err(CommandError::from)?;
    Ok(match settings {
        Some(settings) => SettingsPayload {
            github_configured: settings.github_token.is_some(),
            chat_model: settings.chat_model,
            embedding_model: settings.embedding_model,
            local_credentials_notice: SettingsPayload::empty().local_credentials_notice,
        },
        None => SettingsPayload::empty(),
    })
}
```

- [ ] **Step 5: Register state and commands**

Modify `src-tauri/src/lib.rs`:

```rust
pub mod app_state;
pub mod commands;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::get_dashboard,
            commands::get_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

If the compiler requires state at runtime, initialize `Db::connect` in a setup hook and manage `AppState` there.

- [ ] **Step 6: Run tests and check**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests
cargo check --manifest-path src-tauri/Cargo.toml
```

Expected: PASS and `cargo check` exits `0`.

- [ ] **Step 7: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add tauri command contracts"
```

## Task 11: Add Frontend API Types and Collections Gallery

**Files:**
- Create: `frontend/src/types.ts`
- Create: `frontend/src/lib/api.ts`
- Create: `frontend/src/components/AppShell.tsx`
- Create: `frontend/src/components/CollectionCard.tsx`
- Create: `frontend/src/components/CollectionGallery.tsx`
- Create: `frontend/src/__tests__/collection-gallery.test.tsx`
- Modify: `frontend/src/App.tsx`

- [ ] **Step 1: Write gallery component tests**

Create `frontend/src/__tests__/collection-gallery.test.tsx`:

```tsx
import { render, screen } from "@testing-library/react";
import { CollectionGallery } from "../components/CollectionGallery";
import type { CollectionSummary } from "../types";

test("renders empty analysis state", () => {
  render(<CollectionGallery collections={[]} isAnalyzing={true} />);
  expect(screen.getByText("Generating AI collections")).toBeInTheDocument();
});

test("renders collection cards", () => {
  const collections: CollectionSummary[] = [
    {
      id: 1,
      title: "Rust Desktop Apps",
      description: "Projects for building desktop apps with Rust.",
      repositoryCount: 12,
      coreTechnologies: ["Rust", "Tauri"],
      bestFor: "Desktop app development",
      riskSignal: "Low",
      updatedAt: "2026-04-17",
    },
  ];

  render(<CollectionGallery collections={collections} isAnalyzing={false} />);
  expect(screen.getByText("Rust Desktop Apps")).toBeInTheDocument();
  expect(screen.getByText("12 repos")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
npm --prefix frontend run test -- --run collection-gallery
```

Expected: FAIL because components do not exist.

- [ ] **Step 3: Add frontend types**

Create `frontend/src/types.ts`:

```ts
export interface CollectionSummary {
  id: number;
  title: string;
  description: string;
  repositoryCount: number;
  coreTechnologies: string[];
  bestFor: string;
  riskSignal: string;
  updatedAt: string;
}

export interface DashboardPayload {
  collections_count: number;
  repositories_count: number;
  failed_tasks_count: number;
  total_tokens: number;
  estimated_cost_usd: number;
}

export interface SettingsPayload {
  github_configured: boolean;
  chat_model: string | null;
  embedding_model: string | null;
  local_credentials_notice: string;
}
```

- [ ] **Step 4: Add Tauri API wrapper**

Create `frontend/src/lib/api.ts`:

```ts
import { invoke } from "@tauri-apps/api/core";
import type { DashboardPayload, SettingsPayload } from "../types";

export function getDashboard(): Promise<DashboardPayload> {
  return invoke<DashboardPayload>("get_dashboard");
}

export function getSettings(): Promise<SettingsPayload> {
  return invoke<SettingsPayload>("get_settings");
}
```

- [ ] **Step 5: Implement gallery components**

Create `frontend/src/components/CollectionCard.tsx`:

```tsx
import type { CollectionSummary } from "../types";

export function CollectionCard({ collection }: { collection: CollectionSummary }) {
  return (
    <article className="rounded-md border bg-card p-4 shadow-sm">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h3 className="text-lg font-semibold">{collection.title}</h3>
          <p className="mt-1 text-sm text-muted-foreground">{collection.description}</p>
        </div>
        <span className="text-sm text-muted-foreground">{collection.repositoryCount} repos</span>
      </div>
      <div className="mt-4 flex flex-wrap gap-2">
        {collection.coreTechnologies.map((tech) => (
          <span key={tech} className="rounded-md border px-2 py-1 text-xs">
            {tech}
          </span>
        ))}
      </div>
      <dl className="mt-4 grid grid-cols-2 gap-3 text-sm">
        <div>
          <dt className="text-muted-foreground">Best for</dt>
          <dd>{collection.bestFor}</dd>
        </div>
        <div>
          <dt className="text-muted-foreground">Risk</dt>
          <dd>{collection.riskSignal}</dd>
        </div>
      </dl>
    </article>
  );
}
```

Create `frontend/src/components/CollectionGallery.tsx`:

```tsx
import { CollectionCard } from "./CollectionCard";
import type { CollectionSummary } from "../types";

export function CollectionGallery({
  collections,
  isAnalyzing,
}: {
  collections: CollectionSummary[];
  isAnalyzing: boolean;
}) {
  if (collections.length === 0) {
    return (
      <section className="rounded-md border p-6">
        <h2 className="text-xl font-semibold">Generating AI collections</h2>
        <p className="mt-2 text-sm text-muted-foreground">
          StarTools is syncing repositories and preparing AI-generated knowledge groups.
        </p>
      </section>
    );
  }

  return (
    <section>
      <div className="mb-4 flex items-end justify-between gap-4">
        <div>
          <h2 className="text-xl font-semibold">AI Collections</h2>
          <p className="text-sm text-muted-foreground">
            {isAnalyzing ? "Collections will update as analysis continues." : "Generated from your starred repositories."}
          </p>
        </div>
      </div>
      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        {collections.map((collection) => (
          <CollectionCard key={collection.id} collection={collection} />
        ))}
      </div>
    </section>
  );
}
```

- [ ] **Step 6: Use gallery in App**

Modify `frontend/src/App.tsx`:

```tsx
import { CollectionGallery } from "./components/CollectionGallery";
import type { CollectionSummary } from "./types";

const demoCollections: CollectionSummary[] = [];

export function App() {
  return (
    <main className="min-h-screen bg-background text-foreground">
      <section className="mx-auto flex max-w-6xl flex-col gap-6 px-6 py-8">
        <header>
          <p className="text-sm text-muted-foreground">GitHub Star AI Manager</p>
          <h1 className="text-3xl font-semibold tracking-normal">StarTools</h1>
        </header>
        <CollectionGallery collections={demoCollections} isAnalyzing={true} />
      </section>
    </main>
  );
}

export default App;
```

- [ ] **Step 7: Run frontend tests and build**

Run:

```powershell
npm --prefix frontend run test -- --run collection-gallery
npm run frontend:build
```

Expected: PASS and build exits `0`.

- [ ] **Step 8: Commit**

Run:

```powershell
git add frontend
git commit -m "feat: add collections gallery UI"
```

## Task 12: Add Progress, Settings, and Search UI

**Files:**
- Create: `frontend/src/components/ProgressPanel.tsx`
- Create: `frontend/src/components/SettingsPage.tsx`
- Create: `frontend/src/components/SearchBox.tsx`
- Create: `frontend/src/components/SearchResults.tsx`
- Create: `frontend/src/lib/format.ts`
- Create: `frontend/src/__tests__/progress-panel.test.tsx`
- Create: `frontend/src/__tests__/settings-page.test.tsx`
- Create: `frontend/src/__tests__/search-results.test.tsx`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/App.tsx`

- [ ] **Step 1: Write UI tests**

Create `frontend/src/__tests__/progress-panel.test.tsx`:

```tsx
import { render, screen } from "@testing-library/react";
import { ProgressPanel } from "../components/ProgressPanel";

test("renders token and cost progress", () => {
  render(
    <ProgressPanel
      currentStage="Analyzing repositories"
      totalTokens={1500}
      estimatedCostUsd={0.006}
      failedTasksCount={2}
    />,
  );

  expect(screen.getByText("Analyzing repositories")).toBeInTheDocument();
  expect(screen.getByText("1,500")).toBeInTheDocument();
  expect(screen.getByText("$0.0060")).toBeInTheDocument();
});
```

Create `frontend/src/__tests__/settings-page.test.tsx`:

```tsx
import { render, screen } from "@testing-library/react";
import { SettingsPage } from "../components/SettingsPage";

test("renders local credentials notice", () => {
  render(
    <SettingsPage
      settings={{
        github_configured: false,
        chat_model: null,
        embedding_model: null,
        local_credentials_notice: "Credentials are stored locally on this machine.",
      }}
    />,
  );

  expect(screen.getByText(/stored locally/)).toBeInTheDocument();
});
```

Create `frontend/src/__tests__/search-results.test.tsx`:

```tsx
import { render, screen } from "@testing-library/react";
import { SearchResults } from "../components/SearchResults";

test("renders repository and collection results with match source", () => {
  render(
    <SearchResults
      results={[
        { id: "collection-1", entityType: "collection", title: "Rust Desktop Apps", summary: "Tauri projects", matchSource: "collection_summary" },
        { id: "repo-1", entityType: "repository", title: "tauri", summary: "Desktop framework", matchSource: "repo_analysis_summary" },
      ]}
    />,
  );

  expect(screen.getByText("Rust Desktop Apps")).toBeInTheDocument();
  expect(screen.getByText("collection_summary")).toBeInTheDocument();
  expect(screen.getByText("repo_analysis_summary")).toBeInTheDocument();
});
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```powershell
npm --prefix frontend run test -- --run progress-panel settings-page search-results
```

Expected: FAIL because components do not exist.

- [ ] **Step 3: Add frontend formatting and search types**

Create `frontend/src/lib/format.ts`:

```ts
export function formatTokens(value: number): string {
  return new Intl.NumberFormat("en-US").format(value);
}

export function formatUsd(value: number): string {
  return `$${value.toFixed(4)}`;
}
```

Add to `frontend/src/types.ts`:

```ts
export interface SearchResultItem {
  id: string;
  entityType: "repository" | "collection";
  title: string;
  summary: string;
  matchSource: "repo_analysis_summary" | "repo_readme_summary" | "collection_summary";
}
```

- [ ] **Step 4: Implement components**

Create `frontend/src/components/ProgressPanel.tsx`:

```tsx
import { formatTokens, formatUsd } from "../lib/format";

export function ProgressPanel({
  currentStage,
  totalTokens,
  estimatedCostUsd,
  failedTasksCount,
}: {
  currentStage: string;
  totalTokens: number;
  estimatedCostUsd: number;
  failedTasksCount: number;
}) {
  return (
    <dl className="grid gap-3 rounded-md border p-4 md:grid-cols-4">
      <div>
        <dt className="text-sm text-muted-foreground">Stage</dt>
        <dd>{currentStage}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">Tokens</dt>
        <dd>{formatTokens(totalTokens)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">Estimated cost</dt>
        <dd>{formatUsd(estimatedCostUsd)}</dd>
      </div>
      <div>
        <dt className="text-sm text-muted-foreground">Failures</dt>
        <dd>{failedTasksCount}</dd>
      </div>
    </dl>
  );
}
```

Create `frontend/src/components/SettingsPage.tsx`:

```tsx
import type { SettingsPayload } from "../types";

export function SettingsPage({ settings }: { settings: SettingsPayload }) {
  return (
    <section className="rounded-md border p-4">
      <h2 className="text-xl font-semibold">Settings</h2>
      <p className="mt-2 text-sm text-muted-foreground">{settings.local_credentials_notice}</p>
      <dl className="mt-4 grid gap-3 md:grid-cols-3">
        <div>
          <dt className="text-sm text-muted-foreground">GitHub</dt>
          <dd>{settings.github_configured ? "Configured" : "Not configured"}</dd>
        </div>
        <div>
          <dt className="text-sm text-muted-foreground">Chat model</dt>
          <dd>{settings.chat_model ?? "Not configured"}</dd>
        </div>
        <div>
          <dt className="text-sm text-muted-foreground">Embedding model</dt>
          <dd>{settings.embedding_model ?? "Not configured"}</dd>
        </div>
      </dl>
    </section>
  );
}
```

Create `frontend/src/components/SearchBox.tsx`:

```tsx
export function SearchBox({
  query,
  onQueryChange,
  onSubmit,
}: {
  query: string;
  onQueryChange: (value: string) => void;
  onSubmit: () => void;
}) {
  return (
    <form
      className="flex gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit();
      }}
    >
      <input
        className="min-h-10 flex-1 rounded-md border bg-background px-3 text-sm"
        value={query}
        onChange={(event) => onQueryChange(event.target.value)}
        placeholder="Search your stars semantically"
      />
      <button className="rounded-md border px-4 text-sm" type="submit">
        Search
      </button>
    </form>
  );
}
```

Create `frontend/src/components/SearchResults.tsx`:

```tsx
import type { SearchResultItem } from "../types";

export function SearchResults({ results }: { results: SearchResultItem[] }) {
  if (results.length === 0) {
    return <p className="text-sm text-muted-foreground">No semantic search results yet.</p>;
  }

  return (
    <section className="grid gap-3">
      {results.map((result) => (
        <article key={result.id} className="rounded-md border p-4">
          <div className="flex items-start justify-between gap-4">
            <div>
              <p className="text-xs uppercase text-muted-foreground">{result.entityType}</p>
              <h3 className="text-lg font-semibold">{result.title}</h3>
            </div>
            <span className="rounded-md border px-2 py-1 text-xs">{result.matchSource}</span>
          </div>
          <p className="mt-2 text-sm text-muted-foreground">{result.summary}</p>
        </article>
      ))}
    </section>
  );
}
```

- [ ] **Step 5: Wire components into App**

Modify `frontend/src/App.tsx`:

```tsx
import { useState } from "react";
import { CollectionGallery } from "./components/CollectionGallery";
import { ProgressPanel } from "./components/ProgressPanel";
import { SearchBox } from "./components/SearchBox";
import { SearchResults } from "./components/SearchResults";
import { SettingsPage } from "./components/SettingsPage";
import type { CollectionSummary, SearchResultItem, SettingsPayload } from "./types";

const demoCollections: CollectionSummary[] = [];
const demoResults: SearchResultItem[] = [];
const demoSettings: SettingsPayload = {
  github_configured: false,
  chat_model: null,
  embedding_model: null,
  local_credentials_notice: "Credentials are stored locally on this machine and are not uploaded to an application backend.",
};

export function App() {
  const [query, setQuery] = useState("");

  return (
    <main className="min-h-screen bg-background text-foreground">
      <section className="mx-auto flex max-w-6xl flex-col gap-6 px-6 py-8">
        <header>
          <p className="text-sm text-muted-foreground">GitHub Star AI Manager</p>
          <h1 className="text-3xl font-semibold tracking-normal">StarTools</h1>
        </header>
        <SearchBox query={query} onQueryChange={setQuery} onSubmit={() => undefined} />
        <ProgressPanel
          currentStage="Waiting for configuration"
          totalTokens={0}
          estimatedCostUsd={0}
          failedTasksCount={0}
        />
        <CollectionGallery collections={demoCollections} isAnalyzing={true} />
        <SearchResults results={demoResults} />
        <SettingsPage settings={demoSettings} />
      </section>
    </main>
  );
}

export default App;
```

- [ ] **Step 6: Run tests and build**

Run:

```powershell
npm --prefix frontend run test -- --run
npm run frontend:build
```

Expected: PASS and build exits `0`.

- [ ] **Step 7: Commit**

Run:

```powershell
git add frontend
git commit -m "feat: add progress settings and search UI"
```

## Task 13: Integrate `rig-lancedb` and Search Command

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/search/lancedb_store.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/search_command_tests.rs`

- [ ] **Step 1: Write search command contract test**

Create `src-tauri/tests/search_command_tests.rs`:

```rust
use startools_lib::commands::SearchResultPayload;

#[test]
fn search_result_payload_serializes_match_source() {
    let payload = SearchResultPayload {
        entity_type: "repository".to_string(),
        entity_id: 7,
        title: "tauri".to_string(),
        summary: "Rust desktop apps".to_string(),
        match_source: "repo_analysis_summary".to_string(),
        score: Some(0.92),
    };

    let json = serde_json::to_value(payload).unwrap();
    assert_eq!(json["match_source"], "repo_analysis_summary");
    assert_eq!(json["score"], 0.92);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test search_command_tests
```

Expected: FAIL because payload does not exist.

- [ ] **Step 3: Add LanceDB dependencies**

Modify `src-tauri/Cargo.toml`:

```toml
rig-lancedb = "0.2"
lancedb = "0.22"
```

If the build reports a `protoc` error, install Protocol Buffers for the local development environment and rerun `cargo check`.

- [ ] **Step 4: Implement LanceDB adapter**

Update `src-tauri/src/search/lancedb_store.rs` so `LanceDbVectorStore` opens a local LanceDB path and upserts documents into a table named `documents`. Keep the `VectorStore` trait unchanged. The table schema must include:

```text
vector_doc_id: string
text: string
entity_type: string
entity_id: int64
document_kind: string
```

Use Rig embedding APIs in the adapter boundary only. Keep callers passing plain text and metadata.

- [ ] **Step 5: Add search payload and command**

Add to `src-tauri/src/commands.rs`:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResultPayload {
    pub entity_type: String,
    pub entity_id: i64,
    pub title: String,
    pub summary: String,
    pub match_source: String,
    pub score: Option<f32>,
}

#[tauri::command]
pub async fn semantic_search(
    _state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SearchResultPayload>, CommandError> {
    if query.trim().is_empty() {
        return Ok(vec![]);
    }
    Ok(vec![])
}
```

Register `semantic_search` in the Tauri invoke handler. The command returns an empty vector until task execution has indexed documents; the contract is now stable for the frontend.

- [ ] **Step 6: Run tests and check**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test search_command_tests
cargo check --manifest-path src-tauri/Cargo.toml
```

Expected: PASS and `cargo check` exits `0`.

- [ ] **Step 7: Commit**

Run:

```powershell
git add src-tauri
git commit -m "feat: add semantic search command"
```

## Task 14: Add End-to-End Smoke Script

**Files:**
- Create: `scripts/e2e-smoke.mjs`
- Modify: `package.json`

- [ ] **Step 1: Write smoke script**

Create `scripts/e2e-smoke.mjs`:

```js
import { existsSync } from "node:fs";
import { join } from "node:path";

const required = [
  "frontend/src/App.tsx",
  "frontend/src/components/CollectionGallery.tsx",
  "frontend/src/components/ProgressPanel.tsx",
  "frontend/src/components/SettingsPage.tsx",
  "src-tauri/src/commands.rs",
  "src-tauri/src/storage/migrations.rs",
  "src-tauri/src/tasks/runner.rs",
];

const missing = required.filter((file) => !existsSync(join(process.cwd(), file)));

if (missing.length > 0) {
  console.error(`Missing required files:\n${missing.join("\n")}`);
  process.exit(1);
}

console.log("E2E smoke file check passed");
```

- [ ] **Step 2: Add smoke script**

Modify root `package.json`:

```json
{
  "scripts": {
    "smoke": "node scripts/e2e-smoke.mjs"
  }
}
```

Keep existing scripts and add `smoke` without removing other keys.

- [ ] **Step 3: Run full verification**

Run:

```powershell
npm run frontend:build
npm run frontend:test
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
npm run smoke
```

Expected: all commands exit `0`.

- [ ] **Step 4: Commit**

Run:

```powershell
git add package.json scripts
git commit -m "test: add smoke verification"
```

## Final Verification

Run:

```powershell
git status --short --branch
npm run frontend:build
npm run frontend:test
cargo test --manifest-path src-tauri/Cargo.toml
cargo check --manifest-path src-tauri/Cargo.toml
npm run smoke
```

Expected:

```text
## master
```

The build, frontend tests, Rust tests, Rust check, and smoke script all exit `0`.

## Known Implementation Boundaries

- Real GitHub web OAuth UI wiring starts after the GitHub client and settings commands compile.
- Real LLM calls stay behind `RepoAnalyzer`; tests use mock analyzers.
- Real LanceDB indexing stays behind `VectorStore`; tests verify SQLite mappings before exercising external vector storage.
- Credentials are stored locally in plaintext, matching the approved spec.
- Multi-account UI is not included; `account_id` remains in schema for forward compatibility.

## GitHub Auth Revision

The approved GitHub authentication approach changed after plan creation:

- Use GitHub OAuth web application flow instead of Device Flow.
- Use PKCE and a fixed local callback URL: `http://127.0.0.1:38081/github/oauth/callback`.
- Store GitHub OAuth `client_id`, `client_secret`, and resulting user token in local settings.
- Treat `sync_stars` as a real backend task that marks current stars as active, marks missing stars as inactive, and queues downstream `fetch_repo_context` / `analyze_repo` work.

Execution after this note should follow the revised auth design instead of the original Device Flow wording in Task 5.
