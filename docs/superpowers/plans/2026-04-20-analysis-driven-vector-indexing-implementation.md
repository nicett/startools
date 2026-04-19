# Analysis-Driven Vector Indexing Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move repository vector indexing out of AI Finder query execution and into the background task pipeline, driven by successful repository analysis.

**Architecture:** Add a real background worker path for queued repository tasks, introduce a dedicated `BuildRepoVectorIndex` task kind, and centralize repository vector document generation in a new indexing module. Analysis success will enqueue indexing when needed, the worker will execute both queued analysis and indexing tasks, and AI Finder will only read already-built semantic data while keeping lexical fallback.

**Tech Stack:** Rust, Tauri 2, sqlx + SQLite, serde_json, tokio async runtime, rig, rig-lancedb, LanceDB.

---

## File Structure

### Backend Queue and Task Runtime

- Modify: `src-tauri/src/domain.rs`
  - Add `BuildRepoVectorIndex` to `TaskKind`.
- Modify: `src-tauri/src/storage/tasks.rs`
  - Add database mapping for the new task kind and a way to claim only supported task kinds so the worker does not steal manual-only tasks like `SyncStars`.
- Modify: `src-tauri/src/tasks/mod.rs`
  - Export the new executor module.
- Create: `src-tauri/src/tasks/executor.rs`
  - Implement payload parsing, supported-task claiming, success/failure transitions, and worker-facing task dispatch.
- Modify: `src-tauri/src/lib.rs`
  - Start a background worker loop in app setup.

### Backend Analysis and Indexing

- Modify: `src-tauri/src/analysis/mod.rs`
  - Enqueue `BuildRepoVectorIndex` after successful analysis when indexing is needed.
- Create: `src-tauri/src/search/repository_indexer.rs`
  - Build deterministic repository vector source text, decide whether indexing is current, and upsert LanceDB + `vector_documents`.
- Modify: `src-tauri/src/search/mod.rs`
  - Export the repository indexer.
- Modify: `src-tauri/src/commands.rs`
  - Reuse extracted vector-store construction so commands and worker share the same embedding configuration logic.
- Modify: `src-tauri/src/search/ai_finder.rs`
  - Remove query-time vector upserts and only read semantic hits from existing vector data.

### Backend Tests

- Modify: `src-tauri/tests/domain_tests.rs`
  - Lock JSON serialization for the new task kind.
- Modify: `src-tauri/tests/task_queue_tests.rs`
  - Verify `claim_next_task_of_kinds` skips unsupported pending tasks.
- Modify: `src-tauri/tests/analysis_pipeline_tests.rs`
  - Verify successful analysis enqueues `BuildRepoVectorIndex` only when needed.
- Create: `src-tauri/tests/repository_indexer_tests.rs`
  - Verify deterministic source text, idempotent vector document upsert decisions, and index task preconditions.
- Create: `src-tauri/tests/task_worker_tests.rs`
  - Verify the worker can execute queued `AnalyzeRepo` and `BuildRepoVectorIndex` tasks and marks failures cleanly.
- Modify: `src-tauri/tests/ai_finder_tests.rs`
  - Remove the old query-time upsert expectations and assert read-only semantic search behavior.

## Implementation Notes

- The background worker must only claim supported repository tasks, not every pending task in the table.
- `SyncStars` remains a manually started command that marks its own wrapper task succeeded or failed. The worker should not execute it.
- `AnalyzeRepo` tasks enqueued during sync must become real work, otherwise post-sync indexing never happens automatically.
- `BuildRepoVectorIndex` should fail honestly when analysis is missing or embedding config is incomplete. Failures are independent from saved analysis data.
- AI Finder must stop calling vector upsert helpers during search. All vector upsert logic should live in the indexing module.
- Use the existing natural key for repository vector documents:
  - `entity_type = repository`
  - `entity_id = repository_id`
  - `document_kind = repo_analysis_summary`

## Task 1: Add task-kind support and selective task claiming

**Files:**
- Modify: `src-tauri/src/domain.rs`
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/tests/domain_tests.rs`
- Modify: `src-tauri/tests/task_queue_tests.rs`

- [ ] **Step 1: Write the failing domain test for the new task kind**

```rust
#[test]
fn task_kind_serializes_build_repo_vector_index_as_snake_case() {
    let value = serde_json::to_value(TaskKind::BuildRepoVectorIndex).unwrap();
    assert_eq!(value, serde_json::json!("build_repo_vector_index"));
}
```

- [ ] **Step 2: Write the failing queue test for selective claiming**

```rust
#[tokio::test]
async fn claim_next_task_of_kinds_skips_pending_tasks_the_worker_cannot_handle() {
    let db = Db::in_memory().await.unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::SyncStars,
        payload: serde_json::json!({ "source": "manual" }),
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: serde_json::json!({ "repository_id": 42 }),
    })
    .await
    .unwrap();

    let task = db
        .claim_next_task_of_kinds(&[TaskKind::AnalyzeRepo, TaskKind::BuildRepoVectorIndex])
        .await
        .unwrap()
        .unwrap();

    assert_eq!(task.kind, TaskKind::AnalyzeRepo);
    assert_eq!(task.payload["repository_id"], 42);
}
```

- [ ] **Step 3: Run the domain and queue tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test domain_tests --test task_queue_tests`

Expected: FAIL because `BuildRepoVectorIndex` does not exist yet and `claim_next_task_of_kinds` is not implemented.

- [ ] **Step 4: Implement the new task kind and selective claim helper**

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    SyncStars,
    FetchRepoContext,
    AnalyzeRepo,
    BuildRepoVectorIndex,
    EmbedRepoAnalysis,
    EmbedReadmeSummary,
    GenerateCollections,
    SummarizeCollection,
    EmbedCollectionSummary,
}
```

```rust
pub async fn claim_next_task_of_kinds(
    &self,
    supported_kinds: &[TaskKind],
) -> AppResult<Option<StoredTask>> {
    let supported = supported_kinds
        .iter()
        .map(|kind| format!("'{}'", task_kind_to_db_value(*kind)))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        r#"UPDATE tasks
        SET status = 'running', started_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
        WHERE id = (
          SELECT id FROM tasks
          WHERE status = 'pending'
            AND kind IN ({supported})
          ORDER BY id
          LIMIT 1
        )
        AND status = 'pending'
        RETURNING id, kind, status, payload_json, retry_count, last_error"#
    );

    let row = sqlx::query_as::<_, (i64, String, String, String, i64, Option<String>)>(&sql)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

    row.map(
        |(id, kind, status, payload_json, retry_count, last_error)| {
            stored_task_from_row(id, kind, status, payload_json, retry_count, last_error)
        },
    )
    .transpose()
}
```

- [ ] **Step 5: Re-run the targeted tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test domain_tests --test task_queue_tests`

Expected: PASS with `BuildRepoVectorIndex` serialized as `build_repo_vector_index` and selective task claiming skipping `SyncStars`.

- [ ] **Step 6: Commit the queue foundation**

```bash
git add src-tauri/src/domain.rs src-tauri/src/storage/tasks.rs src-tauri/tests/domain_tests.rs src-tauri/tests/task_queue_tests.rs
git commit -m "feat: add vector indexing task kind support"
```

## Task 2: Centralize repository vector indexing and enqueue it after analysis

**Files:**
- Create: `src-tauri/src/search/repository_indexer.rs`
- Modify: `src-tauri/src/search/mod.rs`
- Modify: `src-tauri/src/analysis/mod.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/analysis_pipeline_tests.rs`
- Create: `src-tauri/tests/repository_indexer_tests.rs`

- [ ] **Step 1: Write the failing analysis test for queueing the new task**

```rust
#[tokio::test]
async fn repository_analysis_enqueues_build_repo_vector_index_after_success() {
    let db = Db::in_memory().await.unwrap();
    let repo_id = seed_repo(&db).await;

    analyze_repository(
        &db,
        &MockAnalyzer {
            output: sample_output("Desktop app framework", 92),
            usage: Some(sample_usage()),
            provider: "mock",
            model: "mock",
        },
        repo_id,
    )
    .await
    .unwrap();

    let task = db.claim_next_task().await.unwrap().unwrap();
    assert_eq!(task.kind, TaskKind::BuildRepoVectorIndex);
    assert_eq!(task.payload["repository_id"], repo_id);
}
```

- [ ] **Step 2: Write the failing indexer test for idempotent upsert**

```rust
#[tokio::test]
async fn build_repository_vector_index_upserts_vector_document_metadata_once() {
    let db = seeded_db_with_analysis().await;
    let vector_store = FakeVectorStore::default();

    build_repository_vector_index(&db, &vector_store, 42).await.unwrap();
    build_repository_vector_index(&db, &vector_store, 42).await.unwrap();

    let docs = db.vector_documents_for_entity("repository", 42).await.unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(vector_store.upserts.lock().unwrap().len(), 1);
}
```

- [ ] **Step 3: Run the new analysis/indexer tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test analysis_pipeline_tests --test repository_indexer_tests`

Expected: FAIL because analysis does not enqueue indexing yet and `repository_indexer` does not exist.

- [ ] **Step 4: Implement repository indexer helpers and post-analysis enqueue**

```rust
pub async fn enqueue_repository_vector_index_if_needed(
    db: &Db,
    repository_id: i64,
) -> AppResult<bool> {
    let analysis = db.get_repo_analysis(repository_id).await?.ok_or_else(|| {
        AppError::Storage(format!("repository analysis {repository_id} was not saved"))
    })?;
    let repository = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    let existing = db.vector_documents_for_entity("repository", repository_id).await?;
    let already_current = existing.iter().any(|document| {
        document.document_kind == VectorDocumentKind::RepoAnalysisSummary
            && document.source_text == source_text
    });

    if already_current
        || db
            .has_active_repository_task(TaskKind::BuildRepoVectorIndex, repository_id)
            .await?
    {
        return Ok(false);
    }

    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: serde_json::json!({ "repository_id": repository_id }),
    })
    .await?;
    Ok(true)
}
```

```rust
pub async fn build_repository_vector_index(
    db: &Db,
    vector_store: &dyn VectorStore,
    repository_id: i64,
) -> AppResult<()> {
    let analysis = db.get_repo_analysis(repository_id).await?.ok_or_else(|| {
        AppError::Storage(format!("repository {repository_id} has no saved analysis"))
    })?;
    let repository = db
        .get_repository(repository_id)
        .await?
        .ok_or_else(|| AppError::Storage(format!("repository {repository_id} not found")))?;
    let source_text = repository_vector_source_text(&repository, &analysis.summary);
    let vector_doc_id = repository_vector_doc_id(repository_id);
    let existing = db.vector_documents_for_entity("repository", repository_id).await?;
    let already_current = existing.iter().any(|document| {
        document.document_kind == VectorDocumentKind::RepoAnalysisSummary
            && document.vector_doc_id == vector_doc_id
            && document.source_text == source_text
    });

    if already_current {
        return Ok(());
    }

    vector_store
        .upsert_text(VectorUpsert {
            vector_doc_id: vector_doc_id.clone(),
            text: source_text.clone(),
            entity_type: "repository".to_string(),
            entity_id: repository_id,
            document_kind: VectorDocumentKind::RepoAnalysisSummary.as_str().to_string(),
        })
        .await?;

    db.upsert_vector_document(VectorDocumentInput {
        entity_type: "repository".to_string(),
        entity_id: repository_id,
        document_kind: VectorDocumentKind::RepoAnalysisSummary,
        vector_doc_id,
        source_text,
    })
    .await
}
```

- [ ] **Step 5: Re-run the analysis and indexer tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test analysis_pipeline_tests --test repository_indexer_tests`

Expected: PASS, including new queueing behavior and idempotent vector document upserts.

- [ ] **Step 6: Commit the indexing module**

```bash
git add src-tauri/src/search/repository_indexer.rs src-tauri/src/search/mod.rs src-tauri/src/analysis/mod.rs src-tauri/src/commands.rs src-tauri/tests/analysis_pipeline_tests.rs src-tauri/tests/repository_indexer_tests.rs
git commit -m "feat: enqueue and build repository vector indexes"
```

## Task 3: Add a real background worker for queued analysis and indexing tasks

**Files:**
- Create: `src-tauri/src/tasks/executor.rs`
- Modify: `src-tauri/src/tasks/mod.rs`
- Modify: `src-tauri/src/lib.rs`
- Create: `src-tauri/tests/task_worker_tests.rs`

- [ ] **Step 1: Write the failing worker test for executing queued repository tasks**

```rust
#[tokio::test]
async fn run_next_supported_task_executes_analyze_repo_and_marks_it_succeeded() {
    let db = Db::in_memory().await.unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: serde_json::json!({ "repository_id": 42 }),
    })
    .await
    .unwrap();
    let services = FakeTaskServices::with_analyze_ok();

    let ran = run_next_supported_task(&db, &services).await.unwrap();

    assert!(ran);
    let task = db.get_task(1).await.unwrap().unwrap();
    assert_eq!(task.status, TaskStatus::Succeeded);
}
```

- [ ] **Step 2: Write the failing worker test for index-task failures**

```rust
#[tokio::test]
async fn run_next_supported_task_marks_build_repo_vector_index_failures_without_touching_analysis() {
    let db = seeded_db_with_saved_analysis().await;
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: serde_json::json!({ "repository_id": 42 }),
    })
    .await
    .unwrap();
    let services = FakeTaskServices::with_index_error("embedding config missing");

    let ran = run_next_supported_task(&db, &services).await.unwrap();

    assert!(ran);
    let task = db.get_task(1).await.unwrap().unwrap();
    assert_eq!(task.status, TaskStatus::Failed);
    assert!(db.get_repo_analysis(42).await.unwrap().is_some());
}
```

- [ ] **Step 3: Run the worker tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_worker_tests`

Expected: FAIL because there is no worker executor yet.

- [ ] **Step 4: Implement the worker executor and app startup loop**

```rust
#[async_trait]
pub trait TaskServices: Send + Sync {
    async fn analyze_repository(&self, repository_id: i64) -> AppResult<()>;
    async fn build_repository_vector_index(&self, repository_id: i64) -> AppResult<()>;
}

pub async fn run_next_supported_task(
    db: &Db,
    services: &dyn TaskServices,
) -> AppResult<bool> {
    let Some(task) = db
        .claim_next_task_of_kinds(&[TaskKind::AnalyzeRepo, TaskKind::BuildRepoVectorIndex])
        .await?
    else {
        return Ok(false);
    };

    let result = execute_claimed_task(services, &task).await;
    match result {
        Ok(()) => db.mark_task_succeeded(task.id).await?,
        Err(error) => {
            let message = error.to_string();
            let _ = db.mark_task_failed(task.id, &message).await;
        }
    }

    Ok(true)
}
```

```rust
tauri::async_runtime::spawn(async move {
    let services = AppTaskServices::new(worker_state.db.clone(), worker_state.vector_db_path.clone());
    loop {
        match run_next_supported_task(&worker_state.db, &services).await {
            Ok(true) => {}
            Ok(false) => tokio::time::sleep(std::time::Duration::from_secs(2)).await,
            Err(_) => tokio::time::sleep(std::time::Duration::from_secs(2)).await,
        }
    }
});
```

- [ ] **Step 5: Re-run the worker tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_worker_tests`

Expected: PASS with both queued analysis and vector indexing tasks handled through the same worker entrypoint.

- [ ] **Step 6: Commit the worker runtime**

```bash
git add src-tauri/src/tasks/executor.rs src-tauri/src/tasks/mod.rs src-tauri/src/lib.rs src-tauri/tests/task_worker_tests.rs
git commit -m "feat: add background worker for repository tasks"
```

## Task 4: Remove query-time vector upserts from AI Finder and verify the full flow

**Files:**
- Modify: `src-tauri/src/search/ai_finder.rs`
- Modify: `src-tauri/tests/ai_finder_tests.rs`

- [ ] **Step 1: Write the failing AI Finder test for read-only semantic search**

```rust
#[tokio::test]
async fn ai_finder_reads_existing_semantic_hits_without_upserting_vector_documents() {
    let db = seeded_db().await;
    let vector_store = FakeVectorStore {
        upserts: Arc::new(Mutex::new(Vec::new())),
        hits: vec![VectorSearchHit {
            vector_doc_id: "repository:42:repo_analysis_summary".to_string(),
            score: Some(0.93),
        }],
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput {
            query: "headless ui primitives".to_string(),
        },
        Some(&vector_store),
    )
    .await
    .unwrap();

    assert_eq!(vector_store.upserts.lock().unwrap().len(), 0);
    assert_eq!(payload.search_mode, "semantic");
}
```

- [ ] **Step 2: Run the AI Finder tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests`

Expected: FAIL because AI Finder still ensures vector documents on the query path.

- [ ] **Step 3: Remove query-time indexing and keep semantic reads only**

```rust
async fn load_semantic_matches(
    _db: &Db,
    rows: &[RepositoryBrowseRow],
    vector_store: &dyn VectorStore,
    query: &str,
) -> AppResult<HashMap<i64, SemanticMatch>> {
    if rows.is_empty() || query.trim().is_empty() {
        return Ok(HashMap::new());
    }

    let hits = vector_store.search(query, rows.len().min(20)).await?;
    Ok(semantic_matches_from_hits(&hits))
}
```

- [ ] **Step 4: Re-run the AI Finder tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests`

Expected: PASS with zero query-time vector upserts and semantic hits still merged into ranking.

- [ ] **Step 5: Run the full verification set**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`
Expected: PASS

Run: `npm run frontend:test`
Expected: PASS

Run: `npm run frontend:build`
Expected: PASS

Run: `git diff --check`
Expected: no output

- [ ] **Step 6: Commit the AI Finder cleanup and verification**

```bash
git add src-tauri/src/search/ai_finder.rs src-tauri/tests/ai_finder_tests.rs
git commit -m "feat: move vector indexing out of ai finder queries"
```
