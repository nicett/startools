# Vector Index Model Switch Rebuild Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** When the active embedding model changes, automatically rebuild the vector index for that model and block AI search/model-switch operations until the rebuild is complete.

**Architecture:** Store vector index state per `embedding_provider + embedding_model`, route LanceDB data into model-specific directories, and tag `vector_documents` rows with the provider/model that produced them. Saving a different embedding model enqueues forced repository vector-index tasks for every analyzed repository and marks the target model index as `rebuilding`; AI Finder and semantic vector operations require the active model index to be `ready`.

**Tech Stack:** Rust/Tauri, SQLx SQLite migrations, existing `TaskKind::BuildRepoVectorIndex`, LanceDB vector store factory, React Settings and AI Finder UI, Vitest and Cargo integration tests.

---

## File Structure

- Modify `src-tauri/src/storage/migrations.rs`: add `vector_indexes` table and migrate `vector_documents` to include `embedding_provider` and `embedding_model`.
- Modify `src-tauri/src/storage/search.rs`: add model-aware vector document upsert/query helpers and vector index state helpers.
- Modify `src-tauri/src/search/repository_indexer.rs`: include provider/model in vector doc IDs and skip checks.
- Modify `src-tauri/src/search/vector_store_factory.rs`: derive model-specific LanceDB paths from the account vector root.
- Modify `src-tauri/src/commands.rs`: expose vector index status in settings payload, guard AI search, and trigger rebuild on embedding model changes.
- Modify `src-tauri/src/tasks/runner.rs`: update vector index progress after each repository index task and mark the active index ready when no rebuild tasks remain.
- Modify `frontend/src/types.ts`, `frontend/src/App.tsx`, `frontend/src/components/SettingsPage.tsx`, `frontend/src/components/AiFinderPanel.tsx`, `frontend/src/i18n/resources.ts`: display rebuild status, disable unsafe controls, and block AI search while rebuilding.
- Add/modify tests in `src-tauri/tests/command_contract_tests.rs`, `src-tauri/tests/repository_indexer_tests.rs`, `src-tauri/tests/vector_store_factory_tests.rs`, `src-tauri/tests/task_runner_tests.rs`, `frontend/src/__tests__/settings-page.test.tsx`, `frontend/src/__tests__/ai-finder.test.tsx`, and `frontend/src/App.test.tsx`.

---

## Task 1: Add Vector Index State Schema

**Files:**
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/search.rs`
- Test: `src-tauri/tests/search_mapping_tests.rs`

- [ ] **Step 1: Write failing storage tests**

Add tests that prove the DB can store per-model index state and per-model vector document rows:

```rust
#[tokio::test]
async fn vector_documents_are_scoped_by_embedding_provider_and_model() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: 7,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id: "local-fastembed:intfloat__multilingual-e5-small:repository:7:repo_analysis_summary".to_string(),
        source_text: "small text".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-small".to_string(),
    }).await.unwrap();
    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: 7,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id: "local-fastembed:intfloat__multilingual-e5-base:repository:7:repo_analysis_summary".to_string(),
        source_text: "base text".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
    }).await.unwrap();

    let small = db.vector_documents_for_entity_and_model(
        "repository",
        7,
        "local-fastembed",
        "intfloat/multilingual-e5-small",
    ).await.unwrap();
    let base = db.vector_documents_for_entity_and_model(
        "repository",
        7,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
    ).await.unwrap();

    assert_eq!(small.len(), 1);
    assert_eq!(small[0].source_text, "small text");
    assert_eq!(base.len(), 1);
    assert_eq!(base[0].source_text, "base text");
}

#[tokio::test]
async fn vector_index_state_tracks_rebuild_progress() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 10,
        indexed_repositories: 2,
        last_error: None,
    }).await.unwrap();

    let state = db.vector_index_state("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap()
        .unwrap();

    assert_eq!(state.status, VectorIndexStatus::Rebuilding);
    assert_eq!(state.total_repositories, 10);
    assert_eq!(state.indexed_repositories, 2);
}
```

- [ ] **Step 2: Run tests and verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test search_mapping_tests vector_documents_are_scoped_by_embedding_provider_and_model vector_index_state_tracks_rebuild_progress -- --nocapture
```

Expected: compile fails because `VectorIndexStatus`, `VectorIndexStateInput`, and model-aware helper methods do not exist yet.

- [ ] **Step 3: Add schema migration**

In `src-tauri/src/storage/migrations.rs`, add `vector_indexes`:

```sql
CREATE TABLE IF NOT EXISTS vector_indexes (
    embedding_provider TEXT NOT NULL,
    embedding_model TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('missing', 'ready', 'rebuilding', 'failed')),
    total_repositories INTEGER NOT NULL DEFAULT 0,
    indexed_repositories INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    started_at_ts INTEGER,
    completed_at_ts INTEGER,
    updated_at_ts INTEGER,
    PRIMARY KEY (embedding_provider, embedding_model)
)
```

Also migrate `vector_documents` to include:

```sql
embedding_provider TEXT NOT NULL DEFAULT 'legacy',
embedding_model TEXT NOT NULL DEFAULT 'legacy'
```

Because the existing table has `UNIQUE(entity_type, entity_id, document_kind)`, recreate the table as `vector_documents_new` with:

```sql
UNIQUE(entity_type, entity_id, document_kind, embedding_provider, embedding_model)
```

Copy rows from the old table with `legacy` provider/model, drop old table, rename the new table, and recreate indexes.

- [ ] **Step 4: Add Rust storage types and helpers**

In `src-tauri/src/storage/search.rs`, add:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorIndexStatus {
    Missing,
    Ready,
    Rebuilding,
    Failed,
}
```

Add string conversion methods:

```rust
impl VectorIndexStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Ready => "ready",
            Self::Rebuilding => "rebuilding",
            Self::Failed => "failed",
        }
    }
}
```

Add storage structs:

```rust
pub struct VectorIndexStateInput {
    pub embedding_provider: String,
    pub embedding_model: String,
    pub status: VectorIndexStatus,
    pub total_repositories: i64,
    pub indexed_repositories: i64,
    pub last_error: Option<String>,
}

pub struct VectorIndexStateRow {
    pub embedding_provider: String,
    pub embedding_model: String,
    pub status: VectorIndexStatus,
    pub total_repositories: i64,
    pub indexed_repositories: i64,
    pub last_error: Option<String>,
    pub updated_at_ts: Option<i64>,
}
```

Extend `VectorDocumentInput` and `VectorDocumentRow` with `embedding_provider` and `embedding_model`.

Add:

```rust
pub async fn upsert_vector_index_state(&self, input: VectorIndexStateInput) -> AppResult<()>;
pub async fn vector_index_state(&self, provider: &str, model: &str) -> AppResult<Option<VectorIndexStateRow>>;
pub async fn has_rebuilding_vector_index(&self) -> AppResult<bool>;
pub async fn vector_documents_for_entity_and_model(&self, entity_type: &str, entity_id: i64, provider: &str, model: &str) -> AppResult<Vec<VectorDocumentRow>>;
pub async fn delete_vector_documents_for_model(&self, provider: &str, model: &str) -> AppResult<()>;
```

- [ ] **Step 5: Run storage tests**

Run the same command from Step 2.

Expected: both tests pass.

---

## Task 2: Route Vector Stores To Model-Specific Directories

**Files:**
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Test: `src-tauri/tests/vector_store_factory_tests.rs`

- [ ] **Step 1: Write failing tests**

Add tests:

```rust
#[test]
fn vector_index_path_sanitizes_provider_and_model() {
    let root = std::path::Path::new("C:/data/accounts/1000001/vectors");
    let path = vector_index_path(root, "local-fastembed", "intfloat/multilingual-e5-small");

    assert!(path.ends_with("indexes/local-fastembed/intfloat__multilingual-e5-small"));
}

#[tokio::test]
async fn local_fastembed_store_uses_model_specific_vector_path() {
    let settings = AppSettings {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        ..default_settings()
    };
    let app_data_dir = temp_vector_db_path("model-path");
    write_runtime_catalog(&app_data_dir, r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Multilingual E5 Small","recommended":true}]}"#);
    seed_installed_model_cache(&app_data_dir, "intfloat/multilingual-e5-small");
    let vector_root = app_data_dir.join("accounts").join("1000001").join("vectors");

    let store = build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        &vector_root.to_string_lossy(),
        &app_data_dir,
    ).await.unwrap();

    assert!(store.is_some());
    assert!(vector_root.join("indexes").join("local-fastembed").join("intfloat__multilingual-e5-small").exists());
}
```

- [ ] **Step 2: Run tests and verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test vector_store_factory_tests vector_index_path_sanitizes_provider_and_model local_fastembed_store_uses_model_specific_vector_path -- --nocapture
```

Expected: compile fails because `vector_index_path` does not exist.

- [ ] **Step 3: Add path helper**

In `src-tauri/src/search/vector_store_factory.rs`, add:

```rust
pub fn vector_index_path(root: &std::path::Path, provider: &str, model: &str) -> std::path::PathBuf {
    root.join("indexes")
        .join(safe_vector_path_segment(provider))
        .join(safe_vector_path_segment(model))
}

fn safe_vector_path_segment(value: &str) -> String {
    value
        .trim()
        .chars()
        .map(|ch| match ch {
            'a'..='z' | 'A'..='Z' | '0'..='9' | '-' | '_' | '.' => ch,
            _ => '_',
        })
        .collect()
}
```

- [ ] **Step 4: Use helper in factory**

Before creating `FastEmbedVectorStore` or `LanceDbVectorStore`, derive:

```rust
let model_vector_path = vector_index_path(
    std::path::Path::new(vector_db_path),
    provider,
    model,
);
```

Pass `model_vector_path.to_string_lossy().into_owned()` into the vector store constructors instead of the account vector root.

- [ ] **Step 5: Run vector factory tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test vector_store_factory_tests -- --nocapture
```

Expected: all vector store factory tests pass.

---

## Task 3: Make Repository Indexing Model-Aware

**Files:**
- Modify: `src-tauri/src/search/repository_indexer.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/repository_indexer_tests.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing repository indexer test**

Add:

```rust
#[tokio::test]
async fn repository_vector_index_does_not_skip_when_model_changes() {
    let db = seeded_repository_with_analysis().await;
    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: 7,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id: repository_vector_doc_id_for_model(1, 7, "local-fastembed", "intfloat/multilingual-e5-small"),
        source_text: "same source text".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-small".to_string(),
    }).await.unwrap();

    let enqueued = enqueue_repository_vector_index_for_model(
        &db,
        7,
        "local-fastembed",
        "intfloat/multilingual-e5-base",
        false,
    ).await.unwrap();

    assert!(enqueued);
}
```

- [ ] **Step 2: Run and verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test repository_indexer_tests repository_vector_index_does_not_skip_when_model_changes -- --nocapture
```

Expected: compile fails because model-aware functions do not exist.

- [ ] **Step 3: Add model-aware functions**

In `repository_indexer.rs`, add:

```rust
pub fn repository_vector_doc_id_for_model(
    account_id: i64,
    repository_id: i64,
    provider: &str,
    model: &str,
) -> String {
    format!(
        "{}:{}:{}",
        safe_vector_doc_part(provider),
        safe_vector_doc_part(model),
        repository_vector_doc_id(account_id, repository_id)
    )
}
```

Add:

```rust
pub async fn enqueue_repository_vector_index_for_model(
    db: &Db,
    repository_id: i64,
    provider: &str,
    model: &str,
    force: bool,
) -> AppResult<bool>
```

It should write task payload:

```rust
json!({
    "repository_id": repository_id,
    "force": force,
    "embedding_provider": provider,
    "embedding_model": model
})
```

Add:

```rust
pub async fn build_repository_vector_index_for_model<V: VectorStore + ?Sized>(
    db: &Db,
    vector_store: &V,
    repository_id: i64,
    provider: &str,
    model: &str,
    force: bool,
) -> AppResult<()>
```

It must call `vector_documents_for_entity_and_model` and `upsert_vector_document` with the provider/model.

- [ ] **Step 4: Update task runner**

In `run_claimed_repository_task_with_settings_db`, for `TaskKind::BuildRepoVectorIndex`, read:

```rust
let provider = string_from_task(&task, "embedding_provider")?;
let model = string_from_task(&task, "embedding_model")?;
```

Call `build_repository_vector_index_for_model(...)`.

Add helper:

```rust
fn string_from_task(task: &StoredTask, field: &str) -> AppResult<String>
```

For legacy tasks missing provider/model, fall back to current settings provider/model only if no vector index rebuild is active.

- [ ] **Step 5: Run indexer and task runner tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test repository_indexer_tests --test task_runner_tests -- --nocapture
```

Expected: repository and task runner tests pass.

---

## Task 4: Start Rebuild Automatically On Embedding Model Change

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/storage/repositories.rs` if a helper is needed to list analyzed repositories.
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing tests**

Add:

```rust
#[tokio::test]
async fn saving_different_local_embedding_model_starts_vector_rebuild() {
    let (state, account_db, app_data_dir) = seeded_state_with_two_installed_models().await;

    let payload = save_settings_payload_for_state(&state, SettingsInput {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        ..SettingsInput::empty()
    }).await.unwrap();

    assert_eq!(payload.vector_index.status, "rebuilding");
    assert_eq!(payload.vector_index.embedding_model.as_deref(), Some("intfloat/multilingual-e5-base"));
    assert_eq!(
        account_db.pending_repository_task_count(TaskKind::BuildRepoVectorIndex).await.unwrap(),
        2
    );

    let _ = std::fs::remove_dir_all(app_data_dir);
}

#[tokio::test]
async fn saving_embedding_model_is_rejected_while_vector_rebuild_is_running() {
    let (state, account_db, app_data_dir) = seeded_state_with_two_installed_models().await;
    account_db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 2,
        indexed_repositories: 0,
        last_error: None,
    }).await.unwrap();

    let error = save_settings_payload_for_state(&state, SettingsInput {
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some("BAAI/bge-m3".to_string()),
        ..SettingsInput::empty()
    }).await.unwrap_err();

    assert!(error.to_string().contains("vector index rebuild is running"));

    let _ = std::fs::remove_dir_all(app_data_dir);
}
```

- [ ] **Step 2: Run and verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests saving_different_local_embedding_model_starts_vector_rebuild saving_embedding_model_is_rejected_while_vector_rebuild_is_running -- --nocapture
```

Expected: compile fails because payload and rebuild helpers do not exist.

- [ ] **Step 3: Add payload**

In `commands.rs`, add:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorIndexPayload {
    pub status: String,
    pub embedding_provider: Option<String>,
    pub embedding_model: Option<String>,
    pub indexed_repositories: i64,
    pub total_repositories: i64,
    pub last_error: Option<String>,
}
```

Add `pub vector_index: VectorIndexPayload` to `SettingsPayload`.

- [ ] **Step 4: Add rebuild coordinator**

Add a helper in `commands.rs` or a new `src-tauri/src/search/vector_index_rebuild.rs`:

```rust
pub async fn start_vector_index_rebuild(
    db: &Db,
    provider: &str,
    model: &str,
) -> AppResult<VectorIndexStateRow>
```

It must:

1. Count repositories that have `repo_analyses`.
2. Upsert `vector_indexes` row as `rebuilding`.
3. Delete vector documents for the target provider/model.
4. Enqueue one `BuildRepoVectorIndex` task per analyzed repository with `force: true`, `embedding_provider`, and `embedding_model`.
5. If count is 0, mark the index `ready` immediately.

- [ ] **Step 5: Integrate into settings save**

In `save_settings_payload_for_state`, compare old and new embedding config:

```rust
let previous = state.controller_db.get_settings().await?;
let embedding_changed = previous.as_ref().map(|settings| {
    normalized_embedding_key(settings.embedding_provider.as_deref(), settings.embedding_model.as_deref())
}) != Some(normalized_embedding_key(input.embedding_provider.as_deref(), input.embedding_model.as_deref()));
```

If a mounted account exists and `embedding_changed`:

```rust
if mounted.db.has_rebuilding_vector_index().await? {
    return Err(AppError::Config("Cannot change embedding model while vector index rebuild is running".to_string()));
}
```

After settings are saved, call `start_vector_index_rebuild(&mounted.db, provider, model).await?`.

- [ ] **Step 6: Run command tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests -- --nocapture
```

Expected: all command contract tests pass.

---

## Task 5: Complete Rebuild Progress In Task Runner

**Files:**
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/src/storage/search.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing tests**

Add:

```rust
#[tokio::test]
async fn vector_index_rebuild_marks_ready_after_last_repository_index_task() {
    let db = seeded_two_repository_analysis_db().await;
    db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 1,
        indexed_repositories: 0,
        last_error: None,
    }).await.unwrap();
    let task_id = db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: serde_json::json!({
            "repository_id": 7,
            "force": true,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    }).await.unwrap();
    let task = db.claim_task(task_id).await.unwrap().unwrap();
    let vector_store = FakeVectorStore::default();

    run_claimed_repository_task(&db, None, Some(&vector_store), None, task).await.unwrap();

    let state = db.vector_index_state("local-fastembed", "intfloat/multilingual-e5-base").await.unwrap().unwrap();
    assert_eq!(state.status, VectorIndexStatus::Ready);
    assert_eq!(state.indexed_repositories, 1);
}
```

- [ ] **Step 2: Run and verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test task_runner_tests vector_index_rebuild_marks_ready_after_last_repository_index_task -- --nocapture
```

Expected: fails because task runner does not update vector index state.

- [ ] **Step 3: Update runner success path**

After a successful `BuildRepoVectorIndex`, if task payload contains provider/model:

```rust
db.increment_vector_index_progress(&provider, &model).await?;
if !db.has_pending_or_running_vector_index_tasks(&provider, &model).await? {
    db.mark_vector_index_ready(&provider, &model).await?;
}
```

On failure:

```rust
db.mark_vector_index_failed(&provider, &model, &message).await?;
```

- [ ] **Step 4: Run task runner tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test task_runner_tests -- --nocapture
```

Expected: all task runner tests pass.

---

## Task 6: Block AI Search When Active Index Is Not Ready

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `frontend/src/components/AiFinderPanel.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `frontend/src/__tests__/ai-finder.test.tsx`

- [ ] **Step 1: Write failing backend test**

Add:

```rust
#[tokio::test]
async fn ai_finder_rejects_when_active_vector_index_is_rebuilding() {
    let (state, account_db, app_data_dir) = seeded_state_with_active_local_embedding().await;
    account_db.upsert_vector_index_state(VectorIndexStateInput {
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        status: VectorIndexStatus::Rebuilding,
        total_repositories: 10,
        indexed_repositories: 4,
        last_error: None,
    }).await.unwrap();

    let error = run_ai_finder_command_payload_for_state(
        &state,
        AiFinderInput {
            query: "react dashboard".to_string(),
            locale: Some("en".to_string()),
        },
    ).await.unwrap_err();

    assert!(error.to_string().contains("vector index is rebuilding"));

    let _ = std::fs::remove_dir_all(app_data_dir);
}
```

- [ ] **Step 2: Add backend guard**

Before building the vector store in `run_ai_finder_command_payload`, get current settings and active vector index row. If provider/model is configured and row status is not `ready`, return:

```rust
Err(AppError::Config(format!(
    "Active vector index is {}; rebuild must finish before AI search can run",
    state.status.as_str()
)))
```

Do not fall back to rule-based search when the configured vector index is stale/rebuilding/failed.

- [ ] **Step 3: Write failing frontend test**

Add:

```tsx
test("disables AI Finder while vector index is rebuilding", () => {
  render(
    <AiFinderPanel
      embeddingConfigured={true}
      localEmbeddingReady={true}
      localEmbeddingSelected={true}
      vectorIndexStatus="rebuilding"
      vectorIndexLabel="4 / 10"
      isRuntimeAvailable={true}
      repositoryCount={10}
      onRunFinder={vi.fn()}
      onSelectCandidate={vi.fn()}
    />,
  );

  expect(screen.getByRole("button", { name: /Search/i })).toBeDisabled();
  expect(screen.getByText(/Vector index is rebuilding/i)).toBeInTheDocument();
});
```

- [ ] **Step 4: Update UI**

Add optional props:

```ts
vectorIndexStatus?: "missing" | "ready" | "rebuilding" | "failed";
vectorIndexLabel?: string;
```

Disable submit when `vectorIndexStatus !== "ready"` and show a localized message:

```tsx
const vectorIndexBlocksSearch = embeddingConfigured && vectorIndexStatus !== "ready";
```

- [ ] **Step 5: Run tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests ai_finder_rejects_when_active_vector_index_is_rebuilding -- --nocapture
npm run frontend:test -- ai-finder.test.tsx
```

Expected: backend and frontend tests pass.

---

## Task 7: Settings UI Status And Operation Locks

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `frontend/src/__tests__/settings-page.test.tsx`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Add frontend types**

Add:

```ts
export type VectorIndexStatus = "missing" | "ready" | "rebuilding" | "failed";

export interface VectorIndexPayload {
  status: VectorIndexStatus;
  embedding_provider: string | null;
  embedding_model: string | null;
  indexed_repositories: number;
  total_repositories: number;
  last_error: string | null;
}
```

Add `vector_index: VectorIndexPayload` to `SettingsPayload`.

- [ ] **Step 2: Write settings page tests**

Add:

```tsx
test("locks vector model controls while vector index is rebuilding", async () => {
  renderSettings({
    embedding_provider: "local-fastembed",
    embedding_model: "intfloat/multilingual-e5-base",
    vector_index: {
      status: "rebuilding",
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-base",
      indexed_repositories: 3,
      total_repositories: 12,
      last_error: null,
    },
  });

  expect(screen.getByRole("combobox", { name: /Embedding provider/i })).toBeDisabled();
  expect(screen.getByRole("combobox", { name: /Local embedding model/i })).toBeDisabled();
  expect(screen.getByText(/Rebuilding vector index: 3 \/ 12/i)).toBeInTheDocument();
});
```

- [ ] **Step 3: Update SettingsPage**

Compute:

```ts
const vectorIndexRebuilding = settings.vector_index.status === "rebuilding";
```

Disable:

```tsx
<select disabled={vectorIndexRebuilding || isSavingAiSettings} ... />
```

For install/delete:

```tsx
disabled={vectorIndexRebuilding || isInstallingLocalEmbeddingModel || ...}
```

Show status block:

```tsx
{settings.vector_index.status === "rebuilding" ? (
  <p>{t("settings.vectorIndexRebuilding", {
    indexed: settings.vector_index.indexed_repositories,
    total: settings.vector_index.total_repositories,
  })}</p>
) : null}
```

- [ ] **Step 4: Update App wiring**

Pass `settings.vector_index.status` and progress label into `AiFinderPanel`.

- [ ] **Step 5: Run frontend tests**

Run:

```powershell
npm run frontend:test -- settings-page.test.tsx App.test.tsx ai-finder.test.tsx
```

Expected: selected frontend tests pass.

---

## Task 8: Verification And Migration Safety

**Files:**
- Verify all modified backend and frontend tests.

- [ ] **Step 1: Run backend focused tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector --test command_contract_tests --test repository_indexer_tests --test task_runner_tests --test vector_store_factory_tests --test search_mapping_tests -- --nocapture
```

Expected: all selected backend tests pass.

- [ ] **Step 2: Run frontend full test suite**

Run:

```powershell
npm run frontend:test
```

Expected: all frontend tests pass.

- [ ] **Step 3: Manual smoke test**

Run the desktop app and verify:

1. Select `Multilingual E5 Small`, save, observe index status `ready` if already built.
2. Switch to `Multilingual E5 Base`, save, observe automatic rebuild status `rebuilding`.
3. During rebuild, AI Finder search button is disabled.
4. During rebuild, embedding provider/model dropdowns and delete-current-model action are disabled.
5. After queued `Build Index` tasks finish, status changes to `ready`.
6. AI Finder search is enabled and uses the Base model-specific vector index path.
7. Switch back to Small only if no rebuild is running; if Small index exists and is ready, search becomes available without rebuilding.

- [ ] **Step 4: Run complete backend test set if time allows**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-local-embedding-selector -- --nocapture
```

Expected: full backend test suite passes. If unrelated tests are slow or blocked by Windows executable locks, report the exact command and failure.

---

## Self-Review

- Spec coverage: The plan covers model-specific vector directories, per-model vector document metadata, automatic rebuild on model switch, rebuild progress, AI search blocking, settings control locks, and tests.
- Placeholder scan: No `TBD` or vague implementation-only steps remain.
- Type consistency: `VectorIndexStatus`, `VectorIndexPayload`, `VectorIndexStateInput`, and provider/model fields are used consistently across storage, commands, tasks, and frontend.
