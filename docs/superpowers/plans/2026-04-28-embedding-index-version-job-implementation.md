# Embedding Index Version Job Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make embedding model switching behave as index-version switching: SQLite remains source of truth, LanceDB remains rebuildable cache, and search keeps using the last completed active index while a desired model index builds.

**Architecture:** Keep existing per-model LanceDB directory isolation. Treat `app_settings.embedding_provider` and `app_settings.embedding_model` as the desired target model for compatibility, and add active embedding fields for the completed search index. Add durable embedding index job and per-repo embedding status tables so index builds can resume and skip unchanged analysis text.

**Tech Stack:** Rust/Tauri, SQLx SQLite migrations, existing repository task runner, FastEmbed/LanceDB vector store factory, React Settings and AI Finder UI, Cargo tests, Vitest.

---

## File Structure

- Modify `src-tauri/src/storage/migrations.rs`: add active embedding setting columns, `embedding_index_jobs`, and `repo_embedding_status`.
- Modify `src-tauri/src/storage/settings.rs`: load/save active embedding fields and helper methods for desired/active model promotion.
- Modify `src-tauri/src/storage/search.rs`: add embedding job/status types and CRUD helpers.
- Create `src-tauri/src/search/embedding_index_job.rs`: coordinator for starting/resuming index jobs and deriving deterministic job ids.
- Modify `src-tauri/src/search/repository_indexer.rs`: compute embedding text hash, skip completed repo/model rows, and record per-repo embedding state.
- Modify `src-tauri/src/tasks/runner.rs`: pass active embedding model into analysis indexing, update job progress, and promote active model after target job completion.
- Modify `src-tauri/src/analysis/mod.rs`: add active-model-aware analysis indexing path while preserving legacy wrappers.
- Modify `src-tauri/src/commands.rs`: save desired model without overwriting active model, build vector store from active model, expose target/current index state, and add retry/start command.
- Modify `src-tauri/src/search/vector_store_factory.rs`: add helper that can build a vector store from explicit provider/model instead of only full settings.
- Modify `frontend/src/types.ts`, `frontend/src/App.tsx`, `frontend/src/components/SettingsPage.tsx`, `frontend/src/components/AiFinderPanel.tsx`, `frontend/src/i18n/resources.ts`: display target model and current search model separately; keep search enabled when active index exists.
- Tests:
  - `src-tauri/tests/search_mapping_tests.rs`
  - `src-tauri/tests/command_contract_tests.rs`
  - `src-tauri/tests/repository_indexer_tests.rs`
  - `src-tauri/tests/task_runner_tests.rs`
  - `src-tauri/tests/vector_store_factory_tests.rs`
  - `frontend/src/__tests__/settings-page.test.tsx`
  - `frontend/src/__tests__/ai-finder.test.tsx`
  - `frontend/src/App.test.tsx`

---

## Task 1: Persist Desired And Active Embedding Model State

**Files:**
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/settings.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing payload serialization test**

Add active model fields to the `SettingsPayload` test fixture and expected JSON checks in `src-tauri/tests/command_contract_tests.rs`:

```rust
#[test]
fn settings_payload_serializes_desired_and_active_embedding_models() {
    let payload = SettingsPayload {
        github_configured: true,
        chat_provider: None,
        chat_model: None,
        chat_api_key: None,
        chat_configured: false,
        chat_base_url: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some("BAAI/bge-m3".to_string()),
        embedding_configured: true,
        local_embedding_ready: true,
        embedding_base_url: None,
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
        local_credentials_notice: "Credentials are stored locally on this machine.".to_string(),
        storage_usage: startools_lib::commands::StorageUsagePayload {
            sqlite_bytes: 0,
            vector_bytes: 0,
            total_bytes: 0,
            calculated_at: 1,
        },
        vector_index: startools_lib::commands::VectorIndexPayload {
            status: "running".to_string(),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("BAAI/bge-m3".to_string()),
            indexed_repositories: 3,
            total_repositories: 12,
            last_error: None,
        },
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["embedding_model"], "BAAI/bge-m3");
    assert_eq!(json["active_embedding_model"], "intfloat/multilingual-e5-base");
    assert_eq!(json["vector_index"]["status"], "running");
}
```

- [ ] **Step 2: Run test to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests settings_payload_serializes_desired_and_active_embedding_models -- --nocapture
```

Expected: compile fails because `SettingsPayload` does not expose `active_embedding_provider` and `active_embedding_model`.

- [ ] **Step 3: Add active fields to settings storage**

In `src-tauri/src/storage/migrations.rs`, add the columns to both the create statement and compatibility migration:

```sql
active_embedding_provider TEXT,
active_embedding_model TEXT
```

In the migration body add:

```rust
ensure_column(pool, "app_settings", "active_embedding_provider", "TEXT").await?;
ensure_column(pool, "app_settings", "active_embedding_model", "TEXT").await?;
```

In `src-tauri/src/storage/settings.rs`, extend `AppSettings` and `SettingsInput`:

```rust
pub active_embedding_provider: Option<String>,
pub active_embedding_model: Option<String>,
```

Update `upsert_settings` insert/select SQL to include these fields. Keep `embedding_provider` and `embedding_model` as desired target fields.

- [ ] **Step 4: Add active promotion helper**

In `src-tauri/src/storage/settings.rs`, add:

```rust
impl Db {
    pub async fn set_active_embedding_model(
        &self,
        provider: &str,
        model: &str,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE app_settings
            SET active_embedding_provider = ?1,
                active_embedding_model = ?2
            WHERE id = 1"#,
        )
        .bind(provider)
        .bind(model)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("set active embedding model: {err}")))?;

        Ok(())
    }
}
```

- [ ] **Step 5: Add payload fields**

In `src-tauri/src/commands.rs`, add to `SettingsPayload`:

```rust
pub active_embedding_provider: Option<String>,
pub active_embedding_model: Option<String>,
```

Populate them from `AppSettings` in `build_settings_payload`.

- [ ] **Step 6: Run focused test**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests settings_payload_serializes_desired_and_active_embedding_models -- --nocapture
```

Expected: test passes.

---

## Task 2: Add Durable Embedding Index Job And Repo Status Storage

**Files:**
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/search.rs`
- Test: `src-tauri/tests/search_mapping_tests.rs`

- [ ] **Step 1: Write failing storage tests**

Add to `src-tauri/tests/search_mapping_tests.rs`:

```rust
use startools_lib::storage::search::{
    EmbeddingIndexJobInput, EmbeddingIndexJobRow, EmbeddingIndexJobStatus,
    RepoEmbeddingStatusInput, RepoEmbeddingStatusKind,
};

#[tokio::test]
async fn embedding_index_job_round_trips_progress() {
    let db = Db::in_memory().await.unwrap();

    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "local-fastembed:intfloat__multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 10,
        completed_count: 3,
        failed_count: 1,
        error_message: None,
    })
    .await
    .unwrap();

    let job = db
        .embedding_index_job("local-fastembed:intfloat__multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(
        job,
        EmbeddingIndexJobRow {
            id: "local-fastembed:intfloat__multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 10,
            completed_count: 3,
            failed_count: 1,
            error_message: None,
        }
    );
}

#[tokio::test]
async fn repo_embedding_status_tracks_hash_per_model() {
    let db = Db::in_memory().await.unwrap();

    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: 7,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "hash-v1".to_string(),
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();

    let status = db
        .repo_embedding_status(7, "local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(status.embedding_text_hash, "hash-v1");
    assert_eq!(status.status, RepoEmbeddingStatusKind::Embedded);
}
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test search_mapping_tests embedding_index_job_round_trips_progress repo_embedding_status_tracks_hash_per_model -- --nocapture
```

Expected: compile fails because the new storage types and helpers do not exist.

- [ ] **Step 3: Add schema**

In `src-tauri/src/storage/migrations.rs`, add:

```sql
CREATE TABLE IF NOT EXISTS embedding_index_jobs (
    id TEXT PRIMARY KEY,
    embedding_provider TEXT NOT NULL,
    embedding_model TEXT NOT NULL,
    embedding_dim INTEGER,
    status TEXT NOT NULL CHECK (status IN ('pending', 'running', 'completed', 'failed')),
    total_count INTEGER NOT NULL DEFAULT 0,
    completed_count INTEGER NOT NULL DEFAULT 0,
    failed_count INTEGER NOT NULL DEFAULT 0,
    started_at TEXT,
    finished_at TEXT,
    error_message TEXT
)
```

Add:

```sql
CREATE TABLE IF NOT EXISTS repo_embedding_status (
    repo_id INTEGER NOT NULL,
    embedding_provider TEXT NOT NULL,
    embedding_model TEXT NOT NULL,
    embedding_dim INTEGER,
    embedding_text_hash TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('pending', 'embedded', 'failed', 'stale')),
    embedded_at TEXT,
    error_message TEXT,
    PRIMARY KEY (repo_id, embedding_provider, embedding_model)
)
```

- [ ] **Step 4: Add storage enums and rows**

In `src-tauri/src/storage/search.rs`, add:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingIndexJobStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoEmbeddingStatusKind {
    Pending,
    Embedded,
    Failed,
    Stale,
}
```

Add `as_str` and `FromStr` implementations using the exact lowercase strings from the schema.

Add `EmbeddingIndexJobInput`, `EmbeddingIndexJobRow`, `RepoEmbeddingStatusInput`, and `RepoEmbeddingStatusRow` with the fields used in Step 1.

- [ ] **Step 5: Add storage helpers**

In `src-tauri/src/storage/search.rs`, add:

```rust
pub async fn upsert_embedding_index_job(&self, input: EmbeddingIndexJobInput) -> AppResult<()>;
pub async fn embedding_index_job(&self, id: &str) -> AppResult<Option<EmbeddingIndexJobRow>>;
pub async fn embedding_index_job_for_model(&self, provider: &str, model: &str) -> AppResult<Option<EmbeddingIndexJobRow>>;
pub async fn upsert_repo_embedding_status(&self, input: RepoEmbeddingStatusInput) -> AppResult<()>;
pub async fn repo_embedding_status(&self, repo_id: i64, provider: &str, model: &str) -> AppResult<Option<RepoEmbeddingStatusRow>>;
pub async fn repo_ids_requiring_embedding(&self, provider: &str, model: &str) -> AppResult<Vec<i64>>;
pub async fn has_pending_repository_vector_index_task_for_model(&self, repo_id: i64, provider: &str, model: &str) -> AppResult<bool>;
```

`repo_ids_requiring_embedding` should select analyzed repositories whose status row for the model is missing, `pending`, `failed`, or `stale`.

`has_pending_repository_vector_index_task_for_model` should query `tasks` with `kind = 'build_repo_vector_index'`, `status IN ('pending', 'running')`, matching `repository_id`, matching `embedding_provider`, and matching `embedding_model` from `payload_json`.

- [ ] **Step 6: Run storage tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test search_mapping_tests -- --nocapture
```

Expected: all search mapping tests pass.

---

## Task 3: Build Vector Stores From Explicit Active Model

**Files:**
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Test: `src-tauri/tests/vector_store_factory_tests.rs`

- [ ] **Step 1: Write failing explicit model factory test**

Add to `src-tauri/tests/vector_store_factory_tests.rs`:

```rust
#[tokio::test]
async fn local_fastembed_factory_can_build_from_explicit_active_model() {
    let app_data_dir = temp_vector_db_path("explicit-active-model");
    write_runtime_catalog(
        &app_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-base","label":"Multilingual E5 Base","recommended":true}]}"#,
    );
    seed_installed_model_cache(&app_data_dir, "intfloat/multilingual-e5-base");
    let vector_root = app_data_dir.join("accounts").join("1000001").join("vectors");

    let store = build_vector_store_from_embedding_model_with_local_embedding_data_dir(
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        None,
        None,
        &vector_root.to_string_lossy(),
        &app_data_dir,
    )
    .await
    .unwrap();

    assert!(store.is_some());
}
```

- [ ] **Step 2: Run test to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test vector_store_factory_tests local_fastembed_factory_can_build_from_explicit_active_model -- --nocapture
```

Expected: compile fails because the explicit factory function does not exist.

- [ ] **Step 3: Add explicit factory helper**

In `src-tauri/src/search/vector_store_factory.rs`, add:

```rust
pub async fn build_vector_store_from_embedding_model_with_local_embedding_data_dir(
    provider: &str,
    model: &str,
    base_url: Option<&str>,
    api_key: Option<&str>,
    vector_db_path: &str,
    local_embedding_data_dir: &std::path::Path,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    let settings = AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some(provider.to_string()),
        embedding_base_url: base_url.map(str::to_string),
        embedding_api_key: api_key.map(str::to_string),
        embedding_model: Some(model.to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    };

    build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        vector_db_path,
        local_embedding_data_dir,
    )
    .await
}
```

If `AppSettings` construction changes after Task 1, include the same fields in this helper.

- [ ] **Step 4: Run vector store factory tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test vector_store_factory_tests -- --nocapture
```

Expected: all vector store factory tests pass.

---

## Task 4: Start Or Resume Desired Index Without Deleting Existing Indexes

**Files:**
- Create: `src-tauri/src/search/embedding_index_job.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing switch-to-ready test**

In `src-tauri/tests/command_contract_tests.rs`, add:

```rust
#[tokio::test]
async fn saving_embedding_model_with_completed_index_promotes_active_without_rebuild() {
    let (state, account_db, _root) = seeded_state_with_two_installed_models().await;
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "local-fastembed:intfloat__multilingual-e5-base".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "intfloat/multilingual-e5-base".to_string(),
            embedding_dim: Some(768),
            status: EmbeddingIndexJobStatus::Completed,
            total_count: 2,
            completed_count: 2,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let payload = save_settings_payload_for_state(
        &state,
        SettingsInput {
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            ..empty_settings_input()
        },
    )
    .await
    .unwrap();

    assert_eq!(
        payload.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );

    let (pending_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tasks WHERE kind = 'build_repo_vector_index'")
            .fetch_one(account_db.pool())
            .await
            .unwrap();
    assert_eq!(pending_count, 0);
}
```

Add `empty_settings_input()` and `seeded_state_with_two_installed_models()` helpers in the test module if they do not already exist. The helper should mirror existing local embedding setup and create a mounted account state.

- [ ] **Step 2: Write failing switch-to-missing test**

Add:

```rust
#[tokio::test]
async fn saving_embedding_model_with_missing_index_keeps_old_active_and_starts_job() {
    let (state, account_db, _root) = seeded_state_with_two_installed_models().await;
    state
        .controller_db
        .set_active_embedding_model("local-fastembed", "intfloat/multilingual-e5-small")
        .await
        .unwrap();

    let payload = save_settings_payload_for_state(
        &state,
        SettingsInput {
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            ..empty_settings_input()
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.embedding_model.as_deref(), Some("intfloat/multilingual-e5-base"));
    assert_eq!(
        payload.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert_eq!(payload.vector_index.status, "running");

    let (pending_count,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM tasks WHERE kind = 'build_repo_vector_index'")
            .fetch_one(account_db.pool())
            .await
            .unwrap();
    assert!(pending_count > 0);
}
```

- [ ] **Step 3: Run tests to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests -- --nocapture
```

Expected: compile or assertion failure because current implementation always starts rebuild instead of treating completed target indexes as active-ready.

- [ ] **Step 4: Add coordinator module**

Create `src-tauri/src/search/embedding_index_job.rs`:

```rust
use crate::{
    domain::TaskKind,
    error::AppResult,
    search::repository_indexer::enqueue_repository_vector_index_for_model,
    storage::{
        search::{EmbeddingIndexJobInput, EmbeddingIndexJobStatus},
        Db,
    },
};

pub fn embedding_index_job_id(provider: &str, model: &str) -> String {
    format!("{}:{}", safe_job_part(provider), safe_job_part(model))
}

pub async fn start_or_resume_embedding_index_job(
    db: &Db,
    provider: &str,
    model: &str,
    embedding_dim: Option<i64>,
) -> AppResult<()> {
    let repository_ids = db.repo_ids_requiring_embedding(provider, model).await?;
    let job_id = embedding_index_job_id(provider, model);

    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: job_id,
        embedding_provider: provider.to_string(),
        embedding_model: model.to_string(),
        embedding_dim,
        status: if repository_ids.is_empty() {
            EmbeddingIndexJobStatus::Completed
        } else {
            EmbeddingIndexJobStatus::Running
        },
        total_count: repository_ids.len() as i64,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await?;

    for repository_id in repository_ids {
        if !db
            .has_pending_repository_vector_index_task_for_model(repository_id, provider, model)
            .await?
        {
            enqueue_repository_vector_index_for_model(db, repository_id, provider, model, false)
                .await?;
        }
    }

    Ok(())
}

fn safe_job_part(value: &str) -> String {
    value
        .trim()
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                ch
            } else {
                '_'
            }
        })
        .collect()
}
```

Update `src-tauri/src/search/mod.rs`:

```rust
pub mod embedding_index_job;
```

- [ ] **Step 5: Replace `start_vector_index_rebuild` behavior**

In `src-tauri/src/commands.rs`, replace calls to `start_vector_index_rebuild` with:

```rust
handle_desired_embedding_model_change(&state.controller_db, &account.db, &provider, &model).await?;
```

Add:

```rust
async fn handle_desired_embedding_model_change(
    controller_db: &Db,
    account_db: &Db,
    provider: &str,
    model: &str,
) -> AppResult<()> {
    if account_db
        .embedding_index_job_for_model(provider, model)
        .await?
        .is_some_and(|job| job.status == EmbeddingIndexJobStatus::Completed)
    {
        controller_db.set_active_embedding_model(provider, model).await?;
        return Ok(());
    }

    start_or_resume_embedding_index_job(account_db, provider, model, None).await?;
    Ok(())
}
```

Remove the delete call from model switching. Do not call `delete_vector_documents_for_model` during a switch.

- [ ] **Step 6: Add explicit retry/start command**

In `src-tauri/src/commands.rs`, expose a Tauri command for retrying the desired index build without changing the desired model:

```rust
#[tauri::command]
pub async fn start_embedding_index_build(state: tauri::State<'_, AppState>) -> AppResult<SettingsPayload> {
    let settings = state
        .controller_db
        .get_settings()
        .await?
        .ok_or_else(|| AppError::Configuration("settings not configured".to_string()))?;
    let provider = settings
        .embedding_provider
        .as_deref()
        .ok_or_else(|| AppError::Configuration("embedding provider not configured".to_string()))?;
    let model = settings
        .embedding_model
        .as_deref()
        .ok_or_else(|| AppError::Configuration("embedding model not configured".to_string()))?;
    let account = state.active_account().await?;

    start_or_resume_embedding_index_job(&account.db, provider, model, None).await?;
    build_settings_payload(&state).await
}
```

Register it in the command handler next to the other settings/index commands.

- [ ] **Step 7: Run command tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests -- --nocapture
```

Expected: command contract tests pass after updating old expectations that previously required AI search blocking during rebuild.

---

## Task 5: Make Repository Indexing Resume By Text Hash

**Files:**
- Modify: `src-tauri/src/search/repository_indexer.rs`
- Test: `src-tauri/tests/repository_indexer_tests.rs`

- [ ] **Step 1: Write failing skip-by-hash test**

Add:

```rust
#[tokio::test]
async fn repository_vector_index_skips_when_embedding_hash_is_current_for_model() {
    let (db, repository_id) = seeded_db_with_analysis().await;
    let repository = db.get_repository(repository_id).await.unwrap().unwrap();
    let analysis = db.get_repo_analysis(repository_id).await.unwrap().unwrap();
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    let hash = repository_embedding_text_hash(&source_text);
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: repository_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: hash,
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();
    let vector_store = FakeVectorStore::default();

    build_repository_vector_index_for_model(
        &db,
        &vector_store,
        repository_id,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        false,
    )
    .await
    .unwrap();

    assert_eq!(vector_store.upserts.lock().unwrap().len(), 0);
}
```

- [ ] **Step 2: Run test to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test repository_indexer_tests repository_vector_index_skips_when_embedding_hash_is_current_for_model -- --nocapture
```

Expected: compile fails because hash/status helpers are missing, or assertion fails because indexing still upserts.

- [ ] **Step 3: Add hash helper**

In `src-tauri/src/search/repository_indexer.rs`, add:

```rust
pub fn repository_embedding_text_hash(source_text: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(source_text.as_bytes());
    format!("{:x}", hasher.finalize())
}
```

Add `sha2 = "0.10"` under `[dependencies]` in `src-tauri/Cargo.toml`. Keep the existing `authors = ["nicett"]` line unchanged.

- [ ] **Step 4: Skip matching embedded status**

Before vector upsert in `build_repository_vector_index_for_model`, add:

```rust
let embedding_text_hash = repository_embedding_text_hash(&source_text);
if !force {
    if let Some(status) = db
        .repo_embedding_status(repository_id, provider, model)
        .await?
    {
        if status.status == RepoEmbeddingStatusKind::Embedded
            && status.embedding_text_hash == embedding_text_hash
        {
            return Ok(());
        }
    }
}
```

- [ ] **Step 5: Record success and failure status**

After successful `upsert_text` and `upsert_vector_document`, write:

```rust
db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
    repo_id: repository_id,
    embedding_provider: provider.to_string(),
    embedding_model: model.to_string(),
    embedding_dim: None,
    embedding_text_hash,
    status: RepoEmbeddingStatusKind::Embedded,
    error_message: None,
})
.await?;
```

In the error path used by task runner failures, Task 6 will mark the row failed. Do not swallow vector store errors here.

- [ ] **Step 6: Run repository indexer tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test repository_indexer_tests -- --nocapture
```

Expected: all repository indexer tests pass.

---

## Task 6: Progress Jobs And Promote Desired Model After Completion

**Files:**
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/src/storage/search.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing promotion test**

Add to `src-tauri/tests/task_runner_tests.rs`:

```rust
#[tokio::test]
async fn embedding_job_completion_promotes_desired_model_to_active() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
            ..empty_settings_input()
        })
        .await
        .unwrap();
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 146).await;
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "local-fastembed:intfloat__multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 1,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    let task_id = db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": repository_id,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    }).await.unwrap();
    let task = db.claim_task(task_id).await.unwrap().unwrap();
    let vector_store = FakeVectorStore::default();

    run_claimed_repository_task_with_settings_db_for_test(
        &db,
        &controller_db,
        None,
        Some(&vector_store),
        None,
        task,
    )
    .await
    .unwrap();

    let settings = controller_db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-base")
    );
}
```

Expose a `#[doc(hidden)]` test helper if `run_claimed_repository_task_with_settings_db` remains private:

```rust
pub async fn run_claimed_repository_task_with_settings_db_for_test(...)
```

- [ ] **Step 2: Run test to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test task_runner_tests embedding_job_completion_promotes_desired_model_to_active -- --nocapture
```

Expected: compile failure or assertion failure because job completion does not promote active model.

- [ ] **Step 3: Add job progress helpers**

In `src-tauri/src/storage/search.rs`, add:

```rust
pub async fn increment_embedding_index_job_completed(&self, provider: &str, model: &str) -> AppResult<()>;
pub async fn mark_embedding_index_job_completed(&self, provider: &str, model: &str) -> AppResult<()>;
pub async fn mark_embedding_index_job_failed(&self, provider: &str, model: &str, error: &str) -> AppResult<()>;
```

The completed helper should set:

```sql
status = 'completed',
finished_at = CURRENT_TIMESTAMP,
error_message = NULL
```

- [ ] **Step 4: Update task runner success path**

In `src-tauri/src/tasks/runner.rs`, after successful `BuildRepoVectorIndex` task:

```rust
db.increment_embedding_index_job_completed(provider, model).await?;
if !db.has_pending_or_running_vector_index_tasks(provider, model).await? {
    db.mark_embedding_index_job_completed(provider, model).await?;
    let settings = settings_db.get_settings().await?;
    if settings.as_ref().and_then(|s| s.embedding_provider.as_deref()) == Some(provider)
        && settings.as_ref().and_then(|s| s.embedding_model.as_deref()) == Some(model)
    {
        settings_db.set_active_embedding_model(provider, model).await?;
    }
}
```

Keep existing `vector_indexes` updates only if frontend compatibility still depends on them during the transition.

- [ ] **Step 5: Update task runner failure path**

On `BuildRepoVectorIndex` failure:

```rust
db.mark_embedding_index_job_failed(provider, model, &message).await?;
db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
    repo_id: repository_id_from_task(&task)?,
    embedding_provider: provider.to_string(),
    embedding_model: model.to_string(),
    embedding_dim: None,
    embedding_text_hash: String::new(),
    status: RepoEmbeddingStatusKind::Failed,
    error_message: Some(message.clone()),
}).await?;
```

When task failure happens before the embedding text hash is computed, store an empty string in `embedding_text_hash`; retry recomputes the hash before embedding.

- [ ] **Step 6: Run task runner tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test task_runner_tests -- --nocapture
```

Expected: all task runner tests pass.

---

## Task 7: AI Finder Uses Active Model And Falls Back While Desired Builds

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing active-index search test**

Add to `src-tauri/tests/command_contract_tests.rs`:

```rust
#[tokio::test]
async fn ai_finder_uses_active_index_while_desired_index_is_running() {
    let (state, account_db, _root) = seeded_state_with_two_installed_models().await;
    state
        .controller_db
        .set_active_embedding_model("local-fastembed", "intfloat/multilingual-e5-small")
        .await
        .unwrap();
    account_db
        .upsert_embedding_index_job(EmbeddingIndexJobInput {
            id: "local-fastembed:BAAI__bge-m3".to_string(),
            embedding_provider: "local-fastembed".to_string(),
            embedding_model: "BAAI/bge-m3".to_string(),
            embedding_dim: Some(1024),
            status: EmbeddingIndexJobStatus::Running,
            total_count: 10,
            completed_count: 3,
            failed_count: 0,
            error_message: None,
        })
        .await
        .unwrap();

    let payload = load_settings_payload_for_state(&state).await.unwrap();

    assert_eq!(
        payload.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert_eq!(payload.vector_index.status, "running");
}
```

This test verifies the payload contract that lets AI Finder continue using the active model while the desired model builds.

- [ ] **Step 2: Run test to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests ai_finder_uses_active_index_while_desired_index_is_running -- --nocapture
```

Expected: fails because current payload/search semantics treat rebuilding desired model as blocking.

- [ ] **Step 3: Build vector store from active model**

In `src-tauri/src/commands.rs`, update `run_ai_finder_command_payload_for_state`:

```rust
let settings = state.controller_db.get_settings().await?;
let active_provider = settings
    .as_ref()
    .and_then(|settings| settings.active_embedding_provider.as_deref());
let active_model = settings
    .as_ref()
    .and_then(|settings| settings.active_embedding_model.as_deref());
```

If both active values exist, build vector store using the explicit factory from Task 3. If active is missing, fall back to rule-based AI Finder or return a semantic-unavailable message depending on existing behavior. Do not block because the desired model is running.

- [ ] **Step 4: Update index status payload**

In `build_settings_payload`, make `vector_index` describe the desired model job:

```rust
let desired_provider = embedding_provider;
let desired_model = embedding_model;
let vector_index = embedding_index_payload_for_desired_model(account_db, desired_provider, desired_model).await?;
```

Map job statuses:

- `pending` -> `"pending"`
- `running` -> `"running"`
- `completed` -> `"completed"`
- `failed` -> `"failed"`
- missing job -> `"missing"`

- [ ] **Step 5: Remove rebuild blocking guard**

Delete or bypass the current guard that returns an error when the desired vector index is rebuilding. AI Finder should only fail semantic search when no active ready model exists or when the active vector store cannot be built.

- [ ] **Step 6: Run command tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests -- --nocapture
```

Expected: all command contract tests pass after updating older tests that expected blocking.

---

## Task 8: Index Active Model After Analysis Updates

**Files:**
- Modify: `src-tauri/src/analysis/mod.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/analysis_pipeline_tests.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing active-model analysis enqueue test**

In `src-tauri/tests/task_runner_tests.rs`, add:

```rust
#[tokio::test]
async fn analysis_task_enqueues_vector_index_for_active_embedding_model() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            active_embedding_provider: Some("local-fastembed".to_string()),
            active_embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            ..empty_settings_input()
        })
        .await
        .unwrap();
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo(&db, 245).await;
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({ "repository_id": repository_id }),
    })
    .await
    .unwrap();

    let outcome = run_next_repository_task_with_settings_db_for_test(
        &db,
        &controller_db,
        Some(&MockAnalyzer),
        None,
        None,
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(outcome.kind, TaskKind::AnalyzeRepo);
    let task_payload: serde_json::Value = sqlx::query_scalar(
        r#"SELECT payload_json
        FROM tasks
        WHERE kind = 'build_repo_vector_index'
          AND json_extract(payload_json, '$.repository_id') = ?1
        LIMIT 1"#,
    )
    .bind(repository_id)
    .fetch_one(db.pool())
        .await
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        task_payload.get("embedding_model").and_then(|value| value.as_str()),
        Some("intfloat/multilingual-e5-base")
    );
}
```

- [ ] **Step 2: Run test to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test task_runner_tests analysis_task_enqueues_vector_index_for_active_embedding_model -- --nocapture
```

Expected: fails because analysis currently enqueues legacy vector work.

- [ ] **Step 3: Add active-model-aware analysis function**

In `src-tauri/src/analysis/mod.rs`, add:

```rust
pub async fn analyze_repository_with_active_embedding<A: RepoAnalyzer + ?Sized>(
    db: &Db,
    analyzer: &A,
    repository_id: i64,
    active_embedding: Option<(&str, &str)>,
    force_vector_reindex: bool,
) -> AppResult<()> {
    // Reuse the existing analysis input construction and save path.
    // After saving, enqueue for active embedding when available.
    let repo = db.get_repository(repository_id).await?.ok_or_else(|| {
        AppError::Storage(format!("repository {repository_id} not found"))
    })?;
    let input = RepoAnalysisInput {
        owner: repo.owner_login,
        name: repo.name,
        description: repo.description,
        topics: repo.topics,
        primary_language: repo.language,
        stars: repo.stargazers_count,
        forks: repo.forks_count,
        license: repo.license,
        readme_summary: None,
        activity_summary: None,
    };
    let response = analyzer.analyze_repo(input).await?;
    let usage_input = response.usage.map(|usage| UsageInput {
        task_id: None,
        provider: analyzer.provider().to_string(),
        model: analyzer.model().to_string(),
        input_tokens: usage.input_tokens,
        output_tokens: usage.output_tokens,
        total_tokens: usage.total_tokens,
        raw_usage_json: response.raw_usage_json,
        input_price_per_million: usage.input_price_per_million,
        output_price_per_million: usage.output_price_per_million,
    });
    db.save_repo_analysis_result(repository_id, &response.output, usage_input).await?;
    if let Some((provider, model)) = active_embedding {
        enqueue_repository_vector_index_for_model(
            db,
            repository_id,
            provider,
            model,
            force_vector_reindex,
        )
        .await?;
    }
    Ok(())
}
```

Keep the existing `analyze_repository_with_index_options` wrapper calling this with `None` or legacy behavior only for tests that explicitly require legacy.

- [ ] **Step 4: Update task runner analysis path**

In `src-tauri/src/tasks/runner.rs`, before running `AnalyzeRepo`, load active embedding from `settings_db.get_settings()` and call the new function:

```rust
let settings = settings_db.get_settings().await?;
let active_embedding = settings.as_ref().and_then(|settings| {
    Some((
        settings.active_embedding_provider.as_deref()?,
        settings.active_embedding_model.as_deref()?,
    ))
});
analyze_repository_with_active_embedding(
    db,
    analyzer,
    repository_id,
    active_embedding,
    bool_from_task(&task, "force_vector_reindex"),
)
.await
```

- [ ] **Step 5: Run analysis and runner tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test analysis_pipeline_tests --test task_runner_tests -- --nocapture
```

Expected: selected tests pass after updating old expectations to include active model payload where relevant.

---

## Task 9: Startup Recovery For Pending Embedding Jobs

**Files:**
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/src/storage/search.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing recovery test**

Add:

```rust
#[tokio::test]
async fn recover_tasks_resumes_running_embedding_index_jobs() {
    let db = Db::in_memory().await.unwrap();
    let repository_id = seed_repo_with_analysis(&db, 346).await;
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "local-fastembed:intfloat__multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 1,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();

    recover_tasks(&db).await.unwrap();

    let (pending_count,): (i64,) = sqlx::query_as(
        r#"SELECT COUNT(*)
        FROM tasks
        WHERE kind = 'build_repo_vector_index'
          AND json_extract(payload_json, '$.repository_id') = ?1
          AND json_extract(payload_json, '$.embedding_model') = 'intfloat/multilingual-e5-base'"#,
    )
    .bind(repository_id)
    .fetch_one(db.pool())
    .await
    .unwrap();
    assert_eq!(pending_count, 1);
}
```

- [ ] **Step 2: Run test to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test task_runner_tests recover_tasks_resumes_running_embedding_index_jobs -- --nocapture
```

Expected: fails because recovery does not resume embedding jobs.

- [ ] **Step 3: Add query for resumable jobs**

In `src-tauri/src/storage/search.rs`, add:

```rust
pub async fn resumable_embedding_index_jobs(&self) -> AppResult<Vec<EmbeddingIndexJobRow>>;
```

It should select rows where `status IN ('pending', 'running')`.

- [ ] **Step 4: Update `recover_tasks`**

In `src-tauri/src/tasks/runner.rs`, update `recover_tasks`:

```rust
pub async fn recover_tasks(db: &Db) -> AppResult<u64> {
    let recovered = db.recover_interrupted_tasks().await?;
    for job in db.resumable_embedding_index_jobs().await? {
        start_or_resume_embedding_index_job(
            db,
            &job.embedding_provider,
            &job.embedding_model,
            job.embedding_dim,
        )
        .await?;
    }
    Ok(recovered)
}
```

- [ ] **Step 5: Run task runner tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test task_runner_tests -- --nocapture
```

Expected: all task runner tests pass.

---

## Task 10: Frontend Target Model And Current Search Model UX

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/components/AiFinderPanel.tsx`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `frontend/src/__tests__/settings-page.test.tsx`
- Test: `frontend/src/__tests__/ai-finder.test.tsx`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Update frontend types**

In `frontend/src/types.ts`, add to `SettingsPayload`:

```ts
active_embedding_provider: string | null;
active_embedding_model: string | null;
```

Update `VectorIndexStatus` to:

```ts
export type VectorIndexStatus = "missing" | "pending" | "running" | "completed" | "failed";
```

- [ ] **Step 2: Write Settings display test**

Add:

```tsx
test("shows target model and current search model separately", () => {
  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "BAAI/bge-m3",
      active_embedding_provider: "local-fastembed",
      active_embedding_model: "intfloat/multilingual-e5-base",
      vector_index: {
        status: "running",
        embedding_provider: "local-fastembed",
        embedding_model: "BAAI/bge-m3",
        indexed_repositories: 3,
        total_repositories: 12,
        last_error: null,
      },
    },
    "en",
  );

  expect(screen.getByText(/Target embedding model/i)).toBeInTheDocument();
  expect(screen.getByText("BAAI/bge-m3")).toBeInTheDocument();
  expect(screen.getByText(/Current search model/i)).toBeInTheDocument();
  expect(screen.getByText("intfloat/multilingual-e5-base")).toBeInTheDocument();
  expect(screen.getByText(/Building target index: 3 \/ 12/i)).toBeInTheDocument();
});
```

- [ ] **Step 3: Write Settings retry test**

Add:

```tsx
test("shows retry action when target index failed", async () => {
  const onStartEmbeddingIndexBuild = vi.fn();
  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "BAAI/bge-m3",
      active_embedding_provider: "local-fastembed",
      active_embedding_model: "intfloat/multilingual-e5-base",
      vector_index: {
        status: "failed",
        embedding_provider: "local-fastembed",
        embedding_model: "BAAI/bge-m3",
        indexed_repositories: 3,
        total_repositories: 12,
        last_error: "download failed",
      },
    },
    "en",
    { onStartEmbeddingIndexBuild },
  );

  await userEvent.click(screen.getByRole("button", { name: /Retry target index build/i }));

  expect(onStartEmbeddingIndexBuild).toHaveBeenCalledTimes(1);
});
```

- [ ] **Step 4: Write AI Finder fallback banner test**

Add:

```tsx
test("keeps finder enabled while desired index builds if active index exists", () => {
  render(
    <AiFinderPanel
      embeddingConfigured
      localEmbeddingReady
      localEmbeddingSelected={false}
      vectorIndexStatus="running"
      vectorIndexLabel="3 / 12"
      activeEmbeddingModel="intfloat/multilingual-e5-base"
      desiredEmbeddingModel="BAAI/bge-m3"
      isRuntimeAvailable
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
      repositoryCount={12}
    />,
  );

  expect(screen.getByRole("button", { name: "Find project" })).toBeEnabled();
  expect(screen.getByText(/currently searching with intfloat\/multilingual-e5-base/i)).toBeInTheDocument();
});
```

- [ ] **Step 5: Implement Settings UI**

In `SettingsPage.tsx`, render a compact index status block:

```tsx
<dl className="grid gap-3 md:grid-cols-2">
  <div className="rounded-md border p-3">
    <dt className="text-sm text-muted-foreground">{t("settings.targetEmbeddingModel")}</dt>
    <dd className="mt-1 break-all text-sm font-medium">
      {settings.embedding_model ?? t("settings.notConfigured")}
    </dd>
  </div>
  <div className="rounded-md border p-3">
    <dt className="text-sm text-muted-foreground">{t("settings.currentSearchModel")}</dt>
    <dd className="mt-1 break-all text-sm font-medium">
      {settings.active_embedding_model ?? t("settings.notConfigured")}
    </dd>
  </div>
</dl>
```

For running jobs:

```tsx
{settings.vector_index.status === "running" ? (
  <p className="rounded-md border bg-muted/30 px-3 py-2 text-sm text-muted-foreground">
    {t("settings.targetIndexRunning", {
      indexed: settings.vector_index.indexed_repositories,
      total: settings.vector_index.total_repositories,
    })}
  </p>
) : null}
```

For failed jobs, render error and retry button:

```tsx
{settings.vector_index.status === "failed" ? (
  <div className="rounded-md border border-destructive/40 bg-destructive/5 px-3 py-2 text-sm">
    <p>{settings.vector_index.last_error ?? t("settings.targetIndexFailed")}</p>
    <button type="button" onClick={onStartEmbeddingIndexBuild}>
      {t("settings.retryTargetIndexBuild")}
    </button>
  </div>
) : null}
```

- [ ] **Step 6: Implement AI Finder UI**

Add props:

```ts
activeEmbeddingModel?: string | null;
desiredEmbeddingModel?: string | null;
```

Change blocking logic:

```ts
const hasActiveSearchIndex = Boolean(activeEmbeddingModel);
const vectorIndexBlocksSearch =
  embeddingConfigured && semanticReady && !hasActiveSearchIndex && vectorIndexStatus !== "completed";
```

Show fallback banner when desired is running and active differs:

```tsx
{vectorIndexStatus === "running" && activeEmbeddingModel && desiredEmbeddingModel !== activeEmbeddingModel ? (
  <p className="text-sm text-muted-foreground">
    {t("finder.usingActiveIndexWhileTargetBuilds", {
      active: activeEmbeddingModel,
      target: desiredEmbeddingModel,
      progress: vectorIndexLabel ?? "",
    })}
  </p>
) : null}
```

- [ ] **Step 7: Wire App props and retry command**

In `frontend/src/App.tsx`, pass:

```tsx
activeEmbeddingModel={settings.active_embedding_model}
desiredEmbeddingModel={settings.embedding_model}
onStartEmbeddingIndexBuild={handleStartEmbeddingIndexBuild}
```

Add:

```ts
const handleStartEmbeddingIndexBuild = async () => {
  const payload = await invoke<SettingsPayload>("start_embedding_index_build");
  setSettings(payload);
};
```

- [ ] **Step 8: Add i18n keys**

In `frontend/src/i18n/resources.ts`, add English and Chinese keys:

```ts
enSettings["targetEmbeddingModel"] = "Target embedding model";
enSettings["currentSearchModel"] = "Current search model";
enSettings["targetIndexRunning"] = "Building target index: {{indexed}} / {{total}}";
enSettings["targetIndexFailed"] = "Target index build failed.";
enSettings["retryTargetIndexBuild"] = "Retry target index build";
enFinderHints["usingActiveIndexWhileTargetBuilds"] =
  "Target index {{target}} is building. Currently searching with {{active}}. {{progress}}";
```

Use corresponding Chinese strings for `zhSettings` and `zhFinderHints`.

- [ ] **Step 9: Run frontend tests**

Run:

```powershell
npm run frontend:test -- settings-page.test.tsx ai-finder.test.tsx App.test.tsx
```

Expected: selected frontend tests pass.

---

## Task 11: Final Verification And Commits

**Files:**
- Verify all modified backend and frontend files.
- Include `src-tauri/Cargo.toml` author change if it is still present and intended.

- [ ] **Step 1: Run focused backend tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests --test repository_indexer_tests --test task_runner_tests --test vector_store_factory_tests --test search_mapping_tests --test analysis_pipeline_tests -- --nocapture
```

Expected: all selected backend tests pass.

- [ ] **Step 2: Run frontend full tests**

Run:

```powershell
npm run frontend:test
```

Expected: all frontend tests pass.

- [ ] **Step 3: Check worktree**

Run:

```powershell
git status --short
```

Expected: only intended source, test, doc, and `src-tauri/Cargo.toml` author changes are listed. No `target-*` or `startools-data` files should appear.

- [ ] **Step 4: Commit implementation**

Run:

```powershell
git add frontend/src src-tauri/src src-tauri/tests src-tauri/Cargo.toml
git commit -m "feat: make embedding model switching use index jobs"
```

Expected: commit succeeds.

---

## Self-Review

- Spec coverage: The plan covers desired/active model split, per-model LanceDB directory isolation, durable job state, per-repo hash status, active-index fallback during target builds, failed target retry state, startup recovery, analysis-update indexing for active model only, and frontend display changes.
- Placeholder scan: No unresolved placeholder markers or unspecified implementation steps remain.
- Type consistency: The plan consistently uses `active_embedding_provider`, `active_embedding_model`, `EmbeddingIndexJobStatus`, `RepoEmbeddingStatusKind`, `embedding_index_jobs`, and `repo_embedding_status`.
