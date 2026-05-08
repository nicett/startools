# Background Jobs UI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Build the approved Background Jobs UI: compact toolbar health, jobs drawer, and full worker-lane workbench for analysis and vector indexing.

**Architecture:** Extend the Tauri job center payload so the frontend receives worker summaries, failed item diagnostics, raw item details, and attempt counts from one source. Refactor the frontend around small job UI components: toolbar summary, drawer, worker lanes, failure panel, item table, and item details. Keep the UI dense and operational; avoid duplicating job-state derivation across components.

**Tech Stack:** Rust/Tauri commands, SQLx SQLite migrations/storage, React 19, TypeScript, i18next, Vitest, Cargo integration tests.

---

## File Structure

- Modify `src-tauri/src/storage/jobs.rs`: add `attempt_count` to job item storage rows and expose query helpers for job center diagnostics.
- Modify `src-tauri/src/storage/migrations.rs`: add `job_items.attempt_count` to account databases.
- Modify `src-tauri/src/storage/controller_migrations.rs`: add `job_items.attempt_count` to controller databases.
- Modify `src-tauri/src/commands.rs`: extend `JobCenterPayload` with worker summaries and richer detail payloads.
- Modify `src-tauri/tests/job_storage_tests.rs`: test attempt count lifecycle and retry behavior.
- Modify `src-tauri/tests/command_contract_tests.rs`: test job center worker summaries, failed diagnostics, and retry semantics.
- Modify `frontend/src/types.ts`: add typed worker summary, failed item, detail fields, and new filters.
- Create `frontend/src/lib/jobs.ts`: pure helpers for stage labels, worker labels, filters, stale-update formatting, and payload-derived UI state.
- Create `frontend/src/components/BackgroundJobSummary.tsx`: compact toolbar job health summary.
- Create `frontend/src/components/BackgroundJobsDrawer.tsx`: quick worker status and recent failures.
- Create `frontend/src/components/JobWorkerLane.tsx`: one diagnostic lane for analysis or vector indexing.
- Create `frontend/src/components/JobFailurePanel.tsx`: failure triage and retry controls.
- Create `frontend/src/components/JobItemsTable.tsx`: dense filterable details table with expandable rows.
- Modify `frontend/src/components/JobCenterPage.tsx`: compose the new workbench components.
- Modify `frontend/src/components/WorkspaceToolbarStatus.tsx`: replace repository-task count tiles with `BackgroundJobSummary`.
- Modify `frontend/src/App.tsx`: wire drawer open/close, failed pre-filter, and retry actions.
- Modify `frontend/src/i18n/resources.ts`: add readable English and Chinese job UI labels.
- Add/modify frontend tests:
  - `frontend/src/__tests__/background-job-summary.test.tsx`
  - `frontend/src/__tests__/background-jobs-drawer.test.tsx`
  - `frontend/src/__tests__/job-center-page.test.tsx`
  - `frontend/src/App.test.tsx`
  - `frontend/src/__tests__/i18n-resources.test.ts`

---

### Task 1: Persist Job Item Attempt Counts

**Files:**
- Modify: `src-tauri/src/storage/jobs.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/controller_migrations.rs`
- Modify: `src-tauri/tests/job_storage_tests.rs`

- [x] **Step 1: Write the failing storage test**

Add this test to `src-tauri/tests/job_storage_tests.rs`:

```rust
#[tokio::test]
async fn job_item_attempt_count_increments_on_each_claim_and_survives_retry() {
    let db = Db::in_memory().await.unwrap();
    let job_id = "repository-analysis:1";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_pending".to_string(),
        title: "Repository analysis".to_string(),
        message: None,
        current_count: 0,
        total_count: 1,
        failed_count: 0,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{job_id}:repo:1"),
        job_id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: "1".to_string(),
        target_label: Some("owner/repo".to_string()),
        status: JobStatus::Pending,
        stage: "analysis_pending".to_string(),
        payload_json: serde_json::json!({ "repository_id": 1 }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();

    let claimed = db.claim_next_job_item(job_id).await.unwrap().unwrap();
    assert_eq!(claimed.attempt_count, 1);
    db.update_job_item(JobItemUpdateInput {
        id: claimed.id.clone(),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        result_json: None,
        error_message: Some("llm failed".to_string()),
    })
    .await
    .unwrap();
    db.retry_failed_job_items(
        JobKind::RepositoryAnalysis,
        "analysis_pending",
        "analysis_waiting",
        "Repository analysis requeued.",
    )
        .await
        .unwrap();

    let claimed_again = db.claim_next_job_item(job_id).await.unwrap().unwrap();
    assert_eq!(claimed_again.attempt_count, 2);
}
```

- [x] **Step 2: Run the failing test**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test job_storage_tests job_item_attempt_count_increments_on_each_claim_and_survives_retry
```

Expected: compile failure because `JobItemRow.attempt_count` does not exist.

- [x] **Step 3: Add the schema migration**

In `src-tauri/src/storage/migrations.rs`, add `attempt_count INTEGER NOT NULL DEFAULT 0` to the `CREATE TABLE IF NOT EXISTS job_items` statement.

Then add this call in the migration flow after the create statements have run:

```rust
ensure_column(
    pool,
    "job_items",
    "attempt_count",
    "INTEGER NOT NULL DEFAULT 0",
)
.await?;
```

Make the same `CREATE TABLE` and `ensure_column` changes in `src-tauri/src/storage/controller_migrations.rs`. Both files already define `ensure_column`.

- [x] **Step 4: Extend `JobItemRow` and row mapping**

In `src-tauri/src/storage/jobs.rs`, add:

```rust
pub attempt_count: i64,
```

to `JobItemRow`.

Update every `SELECT` that builds `JobItemRow` to select `attempt_count`, and update `job_item_row_from_tuple` to populate the field.

- [x] **Step 5: Increment attempts on claim**

In `claim_next_job_item`, change the `UPDATE job_items` statement to:

```sql
UPDATE job_items
SET status = 'running',
    attempt_count = attempt_count + 1,
    updated_at_ts = unixepoch(),
    started_at_ts = COALESCE(started_at_ts, unixepoch()),
    finished_at_ts = NULL
WHERE id = ?1 AND status = 'pending'
```

Do not increment attempts during retry. Retry should only move failed items back to pending.

- [x] **Step 6: Run storage tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test job_storage_tests
```

Expected: all job storage tests pass.

---

### Task 2: Extend Job Center Payload For Worker Summaries

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [x] **Step 1: Write the failing command contract test**

Add a test to `src-tauri/tests/command_contract_tests.rs`:

```rust
#[tokio::test]
async fn job_center_payload_includes_worker_summaries_and_failed_item_diagnostics() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token".to_string()),
        active_account_id: Some(account_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    let repository_id = db
        .upsert_repository(sample_repository_input(account_id, 101, "octo", "repo"))
        .await
        .unwrap();

    let analysis_job_id = format!("repository-analysis:{account_id}");
    db.upsert_job(JobInput {
        id: analysis_job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        title: "Repository analysis".to_string(),
        message: Some("Running LLM analysis".to_string()),
        current_count: 0,
        total_count: 2,
        failed_count: 1,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{analysis_job_id}:repo:{repository_id}"),
        job_id: analysis_job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: repository_id.to_string(),
        target_label: Some("octo/repo".to_string()),
        status: JobStatus::Running,
        stage: "analysis_running_llm".to_string(),
        payload_json: serde_json::json!({ "repository_id": repository_id }),
        result_json: None,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_job_item(JobItemInput {
        id: format!("{analysis_job_id}:repo:999"),
        job_id: analysis_job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        target_type: "repository".to_string(),
        target_id: "999".to_string(),
        target_label: Some("octo/broken".to_string()),
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        payload_json: serde_json::json!({ "repository_id": 999 }),
        result_json: None,
        error_message: Some("OpenAI 500".to_string()),
    })
    .await
    .unwrap();

    let state = AppState::with_mounted_account(
        db.clone(),
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            db.clone(),
            account_id,
            db.clone(),
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );
    let payload = get_job_center_payload_for_state(&state, JobCenterInput { filter: None })
        .await
        .unwrap();

    let analysis = payload
        .workers
        .iter()
        .find(|worker| worker.kind == "repository_analysis")
        .unwrap();
    assert_eq!(analysis.label, "Analysis Worker");
    assert_eq!(analysis.status, "running");
    assert_eq!(analysis.current_item.as_ref().unwrap().target_label.as_deref(), Some("octo/repo"));
    assert_eq!(analysis.current_item.as_ref().unwrap().stage, "analysis_running_llm");
    assert_eq!(analysis.failed_count, 1);
    assert_eq!(payload.failed_items.len(), 1);
    assert_eq!(payload.failed_items[0].target_label.as_deref(), Some("octo/broken"));
    assert_eq!(payload.failed_items[0].error.as_deref(), Some("OpenAI 500"));
}
```

- [x] **Step 2: Run the failing command test**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test command_contract_tests job_center_payload_includes_worker_summaries_and_failed_item_diagnostics
```

Expected: compile failure because `workers` and `failed_items` do not exist.

- [x] **Step 3: Add payload structs**

In `src-tauri/src/commands.rs`, extend `JobCenterPayload`:

```rust
pub struct JobCenterPayload {
    pub overview: JobCenterOverviewPayload,
    pub workers: Vec<JobWorkerSummaryPayload>,
    pub failed_items: Vec<JobCenterDetailPayload>,
    pub items: Vec<JobCenterItemPayload>,
}
```

Add:

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobWorkerSummaryPayload {
    pub kind: String,
    pub label: String,
    pub status: String,
    pub stage: String,
    pub current_item: Option<JobCenterDetailPayload>,
    pub completed_count: i64,
    pub total_count: i64,
    pub pending_count: i64,
    pub running_count: i64,
    pub failed_count: i64,
    pub succeeded_count: i64,
    pub updated_at_ts: Option<i64>,
}
```

Extend `JobCenterDetailPayload` with:

```rust
pub job_id: String,
pub kind: String,
pub attempt_count: i64,
pub payload_json: serde_json::Value,
pub result_json: Option<serde_json::Value>,
```

- [x] **Step 4: Include raw payload/result in storage rows**

Add these fields to `JobItemRow`:

```rust
pub payload_json: serde_json::Value,
pub result_json: Option<serde_json::Value>,
```

Parse JSON in the row mapper:

```rust
let payload_json = serde_json::from_str(&payload_json_text)
    .unwrap_or_else(|_| serde_json::json!({}));
let result_json = result_json_text
    .and_then(|text| serde_json::from_str(&text).ok());
```

Use empty payload on parse failure so the job center remains available even if a row contains bad JSON.

- [x] **Step 5: Build worker summaries in one backend function**

Add a helper in `src-tauri/src/commands.rs`:

```rust
fn worker_label(kind: JobKind) -> &'static str {
    match kind {
        JobKind::RepositoryAnalysis => "Analysis Worker",
        JobKind::EmbeddingIndex => "Vector Worker",
        JobKind::SyncStars => "Sync Worker",
        JobKind::ModelDownload => "Model Download",
        JobKind::Maintenance => "Maintenance",
    }
}
```

Build summaries from the already loaded `items`:

```rust
fn job_worker_summaries(items: &[JobCenterItemPayload]) -> Vec<JobWorkerSummaryPayload> {
    [JobKind::RepositoryAnalysis, JobKind::EmbeddingIndex]
        .into_iter()
        .map(|kind| {
            let kind_str = kind.as_str();
            let matching = items
                .iter()
                .filter(|item| item.kind == kind_str)
                .collect::<Vec<_>>();
            let current_item = matching
                .iter()
                .flat_map(|item| item.details.iter())
                .find(|detail| detail.status == "running")
                .cloned();
            let status = if matching.iter().any(|item| item.running_count > 0 || item.status == "running") {
                "running"
            } else if matching.iter().any(|item| item.pending_count > 0 || item.status == "pending" || item.status == "waiting") {
                "waiting"
            } else if matching.iter().any(|item| item.failed_count > 0 || item.status == "failed") {
                "failed"
            } else {
                "idle"
            };
            let stage = current_item
                .as_ref()
                .map(|item| item.stage.clone())
                .or_else(|| matching.first().map(|item| item.stage.clone()))
                .unwrap_or_else(|| "idle".to_string());
            JobWorkerSummaryPayload {
                kind: kind_str.to_string(),
                label: worker_label(kind).to_string(),
                status: status.to_string(),
                stage,
                current_item,
                completed_count: matching.iter().map(|item| item.succeeded_count).sum(),
                total_count: matching
                    .iter()
                    .map(|item| item.progress.as_ref().map(|progress| progress.total).unwrap_or(0))
                    .sum(),
                pending_count: matching.iter().map(|item| item.pending_count).sum(),
                running_count: matching.iter().map(|item| item.running_count).sum(),
                failed_count: matching.iter().map(|item| item.failed_count).sum(),
                succeeded_count: matching.iter().map(|item| item.succeeded_count).sum(),
                updated_at_ts: matching.iter().map(|item| item.updated_at_ts).max(),
            }
        })
        .collect()
}
```

- [x] **Step 6: Include failed items**

Build failed items from all job details:

```rust
let failed_items = items
    .iter()
    .flat_map(|item| item.details.iter())
    .filter(|detail| detail.status == "failed")
    .cloned()
    .take(100)
    .collect::<Vec<_>>();
```

Make `failed_count` in `JobCenterOverviewPayload` count failed items, not only parent jobs whose status is `failed`.

- [x] **Step 7: Run command tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test command_contract_tests
```

Expected: all command contract tests pass after updating serialization expectations for `workers` and `failed_items`.

---

### Task 3: Add Frontend Job Types And Pure Helpers

**Files:**
- Modify: `src-tauri/src/storage/jobs.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/types.ts`
- Modify: `src-tauri/tests/job_storage_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [x] **Step 1: Write failing storage test for selected retry**

Add this test to `src-tauri/tests/job_storage_tests.rs`:

```rust
#[tokio::test]
async fn retry_failed_job_items_by_id_requeues_only_selected_failed_items() {
    let db = Db::in_memory().await.unwrap();
    let job_id = "repository-analysis:1";
    db.upsert_job(JobInput {
        id: job_id.to_string(),
        account_id: Some(1),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        title: "Repository analysis".to_string(),
        message: None,
        current_count: 0,
        total_count: 2,
        failed_count: 2,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: Some("failed".to_string()),
    })
    .await
    .unwrap();
    for id in ["selected", "unselected"] {
        db.upsert_job_item(JobItemInput {
            id: format!("{job_id}:{id}"),
            job_id: job_id.to_string(),
            account_id: Some(1),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: id.to_string(),
            target_label: Some(format!("owner/{id}")),
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            payload_json: serde_json::json!({ "repository_id": id }),
            result_json: None,
            error_message: Some("llm failed".to_string()),
        })
        .await
        .unwrap();
    }

    let affected = db
        .retry_failed_job_items_by_ids(
            Some(1),
            &[JobKind::RepositoryAnalysis],
            &[format!("{job_id}:selected")],
        )
        .await
        .unwrap();

    assert_eq!(affected, 1);
    let items = db.job_items_for_job(job_id).await.unwrap();
    let selected = items.iter().find(|item| item.target_id == "selected").unwrap();
    let unselected = items.iter().find(|item| item.target_id == "unselected").unwrap();
    assert_eq!(selected.status, JobStatus::Pending);
    assert_eq!(unselected.status, JobStatus::Failed);
}
```

- [x] **Step 2: Run failing selected retry storage test**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test job_storage_tests retry_failed_job_items_by_id_requeues_only_selected_failed_items
```

Expected: compile failure because `retry_failed_job_items_by_ids` does not exist.

- [x] **Step 3: Extract parent job recomputation helper**

In `src-tauri/src/storage/jobs.rs`, extract the parent recomputation block from `retry_failed_job_items` into this private method:

```rust
async fn recompute_parent_job_after_item_retry(
    &self,
    job_id: &str,
    job_stage: &str,
    message: &str,
) -> AppResult<()> {
    let counts = self.job_item_counts(job_id).await?;
    let status = if counts.pending_count > 0 || counts.running_count > 0 {
        JobStatus::Running
    } else if counts.failed_count > 0 {
        JobStatus::Failed
    } else {
        JobStatus::Succeeded
    };
    let finished_at_expr = match status {
        JobStatus::Succeeded | JobStatus::Failed | JobStatus::Cancelled => "unixepoch()",
        _ => "NULL",
    };
    let sql = format!(
        r#"UPDATE jobs
        SET status = ?2,
            stage = ?3,
            message = ?4,
            current_count = ?5,
            total_count = ?6,
            failed_count = ?7,
            error_message = NULL,
            updated_at_ts = unixepoch(),
            finished_at_ts = {finished_at_expr}
        WHERE id = ?1"#
    );
    sqlx::query(&sql)
        .bind(job_id)
        .bind(status.as_str())
        .bind(job_stage)
        .bind(message)
        .bind(counts.succeeded_count)
        .bind(counts.total_count)
        .bind(counts.failed_count)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("recompute retried job {job_id}: {err}")))?;
    Ok(())
}
```

Then replace the duplicated parent update block inside `retry_failed_job_items` with:

```rust
self.recompute_parent_job_after_item_retry(&job_id, job_stage, message)
    .await?;
```

- [x] **Step 4: Implement selected retry storage API**

Add this method to `src-tauri/src/storage/jobs.rs`:

```rust
pub async fn retry_failed_job_items_by_ids(
    &self,
    account_id: Option<i64>,
    kinds: &[JobKind],
    item_ids: &[String],
) -> AppResult<u64> {
    if kinds.is_empty() || item_ids.is_empty() {
        return Ok(0);
    }

    let kind_values = kinds.iter().map(|kind| kind.as_str()).collect::<Vec<_>>();
    let mut affected = 0_u64;
    for item_id in item_ids {
        let item = self.job_item_by_id(item_id).await?;
        let Some(item) = item else {
            continue;
        };
        if item.status != JobStatus::Failed {
            continue;
        }
        if !kind_values.contains(&item.kind.as_str()) {
            continue;
        }
        if account_id.is_some() && item.account_id != account_id {
            continue;
        }
        let (item_stage, job_stage, message) = match item.kind {
            JobKind::RepositoryAnalysis => (
                "analysis_pending",
                "analysis_waiting",
                "Selected repository analysis jobs requeued.",
            ),
            JobKind::EmbeddingIndex => (
                "embedding_pending",
                "embedding_pending",
                "Selected vector index jobs requeued.",
            ),
            _ => (item.stage.as_str(), item.stage.as_str(), "Selected jobs requeued."),
        };
        sqlx::query(
            r#"UPDATE job_items
            SET status = 'pending',
                stage = ?2,
                error_message = NULL,
                updated_at_ts = unixepoch(),
                finished_at_ts = NULL
            WHERE id = ?1 AND status = 'failed'"#,
        )
        .bind(&item.id)
        .bind(item_stage)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("retry selected job item {}: {err}", item.id)))?;
        self.recompute_parent_job_after_item_retry(&item.job_id, job_stage, message)
            .await?;
        affected += 1;
    }
    Ok(affected)
}
```

- [x] **Step 5: Add command payload and API**

In `src-tauri/src/commands.rs`, add:

```rust
#[derive(Debug, Clone, Deserialize)]
pub struct RetryJobItemsInput {
    pub item_ids: Vec<String>,
}
```

Add:

```rust
pub async fn retry_job_items_payload_for_state(
    state: &AppState,
    input: RetryJobItemsInput,
) -> AppResult<JobMaintenancePayload> {
    let Some(account) = state.mounted_account() else {
        return Ok(JobMaintenancePayload { affected_count: 0 });
    };
    let affected_count = account
        .db
        .retry_failed_job_items_by_ids(
            Some(account.account_id),
            &[JobKind::RepositoryAnalysis, JobKind::EmbeddingIndex],
            &input.item_ids,
        )
        .await?;
    Ok(JobMaintenancePayload { affected_count })
}
```

Expose it as a Tauri command:

```rust
#[tauri::command]
pub async fn retry_job_items(
    state: tauri::State<'_, AppState>,
    input: RetryJobItemsInput,
) -> Result<JobMaintenancePayload, CommandError> {
    retry_job_items_payload_for_state(&state, input)
        .await
        .map_err(CommandError::from)
}
```

Register `retry_job_items` in the invoke handler in `src-tauri/src/lib.rs`.

- [x] **Step 6: Write command test for selected retry**

Add to `src-tauri/tests/command_contract_tests.rs`:

```rust
#[tokio::test]
async fn retry_job_items_requeues_selected_failed_items_only() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();
    let job_id = format!("repository-analysis:{account_id}");
    db.upsert_job(JobInput {
        id: job_id.clone(),
        account_id: Some(account_id),
        kind: JobKind::RepositoryAnalysis,
        status: JobStatus::Failed,
        stage: "analysis_failed".to_string(),
        title: "Repository analysis".to_string(),
        message: None,
        current_count: 0,
        total_count: 2,
        failed_count: 2,
        payload_json: serde_json::json!({}),
        result_json: None,
        error_message: Some("failed".to_string()),
    })
    .await
    .unwrap();
    let selected_id = format!("{job_id}:repo:1");
    let unselected_id = format!("{job_id}:repo:2");
    for (item_id, target_id) in [(&selected_id, "1"), (&unselected_id, "2")] {
        db.upsert_job_item(JobItemInput {
            id: item_id.clone(),
            job_id: job_id.clone(),
            account_id: Some(account_id),
            kind: JobKind::RepositoryAnalysis,
            target_type: "repository".to_string(),
            target_id: target_id.to_string(),
            target_label: Some(format!("octo/repo-{target_id}")),
            status: JobStatus::Failed,
            stage: "analysis_failed".to_string(),
            payload_json: serde_json::json!({ "repository_id": target_id }),
            result_json: None,
            error_message: Some("OpenAI 500".to_string()),
        })
        .await
        .unwrap();
    }
    let state = AppState::with_mounted_account(
        db.clone(),
        "controller.sqlite".to_string(),
        MountedAccountState::new(
            db.clone(),
            account_id,
            db.clone(),
            "account.sqlite".to_string(),
            "vectors".to_string(),
        ),
    );

    let payload = retry_job_items_payload_for_state(
        &state,
        RetryJobItemsInput {
            item_ids: vec![selected_id.clone()],
        },
    )
    .await
    .unwrap();

    assert_eq!(payload.affected_count, 1);
    let items = db.job_items_for_job(&job_id).await.unwrap();
    assert_eq!(
        items.iter().find(|item| item.id == selected_id).unwrap().status,
        JobStatus::Pending
    );
    assert_eq!(
        items.iter().find(|item| item.id == unselected_id).unwrap().status,
        JobStatus::Failed
    );
}
```

- [x] **Step 7: Add frontend API**

In `frontend/src/types.ts`, add:

```ts
export interface RetryJobItemsInput {
  item_ids: string[];
}
```

In `frontend/src/lib/api.ts`, add:

```ts
export async function retryJobItems(input: RetryJobItemsInput) {
  return invokeCommand<JobMaintenancePayload>("retry_job_items", { input });
}
```

- [x] **Step 8: Run selected retry tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test job_storage_tests retry_failed_job_items_by_id_requeues_only_selected_failed_items
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test command_contract_tests retry_job_items_requeues_selected_failed_items_only
```

Expected: both selected retry tests pass.

---

### Task 4: Add Frontend Job Types And Pure Helpers

**Files:**
- Modify: `frontend/src/types.ts`
- Create: `frontend/src/lib/jobs.ts`
- Add: `frontend/src/lib/jobs.test.ts`

- [x] **Step 1: Write failing helper tests**

Create `frontend/src/lib/jobs.test.ts`:

```ts
import { describe, expect, test } from "vitest";

import {
  filterJobItems,
  formatJobUpdateAge,
  jobStageLabelKey,
  workerProgressLabel,
} from "./jobs";
import type { JobCenterItem, JobWorkerSummary } from "../types";

const now = 1_800_000;

describe("job UI helpers", () => {
  test("maps raw stages to i18n keys", () => {
    expect(jobStageLabelKey("analysis_running_llm")).toBe("jobs.stages.analysis_running_llm");
  });

  test("formats worker progress from summary counts", () => {
    const worker: JobWorkerSummary = {
      kind: "repository_analysis",
      label: "Analysis Worker",
      status: "running",
      stage: "analysis_running_llm",
      current_item: null,
      completed_count: 9,
      total_count: 707,
      pending_count: 698,
      running_count: 1,
      failed_count: 3,
      succeeded_count: 9,
      updated_at_ts: now - 12,
    };
    expect(workerProgressLabel(worker)).toBe("9 / 707");
  });

  test("formats last update age", () => {
    expect(formatJobUpdateAge(now - 12, now)).toBe("12s");
    expect(formatJobUpdateAge(now - 120, now)).toBe("2m");
  });

  test("failed filter includes jobs with failed item counts", () => {
    const item = {
      job_id: "repository-analysis:1",
      kind: "repository_analysis",
      status: "running",
      stage: "analysis_running_llm",
      title: "Repository analysis",
      message: null,
      progress: null,
      succeeded_count: 1,
      pending_count: 1,
      running_count: 1,
      failed_count: 1,
      details: [],
      error: null,
      updated_at_ts: now,
    } satisfies JobCenterItem;
    expect(filterJobItems([item], "failed")).toEqual([item]);
  });
});
```

- [x] **Step 2: Run failing frontend helper tests**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/lib/jobs.test.ts
```

Expected: fails because `frontend/src/lib/jobs.ts` does not exist.

- [x] **Step 3: Extend frontend types**

In `frontend/src/types.ts`, add:

```ts
export type JobCenterPageFilter = "all" | "running" | "waiting" | "failed" | "completed";

export interface JobWorkerSummary {
  kind: JobKind;
  label: string;
  status: JobStatus | "idle";
  stage: string;
  current_item: JobCenterDetail | null;
  completed_count: number;
  total_count: number;
  pending_count: number;
  running_count: number;
  failed_count: number;
  succeeded_count: number;
  updated_at_ts: number | null;
}
```

Extend `JobCenterDetail`:

```ts
job_id: string;
kind: JobKind;
attempt_count: number;
payload_json: Record<string, unknown>;
result_json: Record<string, unknown> | null;
```

Extend `JobCenterPayload`:

```ts
workers: JobWorkerSummary[];
failed_items: JobCenterDetail[];
```

- [x] **Step 4: Implement pure helpers**

Create `frontend/src/lib/jobs.ts`:

```ts
import type { JobCenterItem, JobCenterPageFilter, JobWorkerSummary } from "../types";

export function jobStageLabelKey(stage: string) {
  return `jobs.stages.${stage}`;
}

export function workerProgressLabel(worker: JobWorkerSummary) {
  return `${worker.completed_count} / ${worker.total_count}`;
}

export function formatJobUpdateAge(updatedAtTs: number | null, nowSeconds = Math.floor(Date.now() / 1000)) {
  if (!updatedAtTs) {
    return null;
  }
  const elapsed = Math.max(0, nowSeconds - updatedAtTs);
  if (elapsed < 60) {
    return `${elapsed}s`;
  }
  const minutes = Math.floor(elapsed / 60);
  if (minutes < 60) {
    return `${minutes}m`;
  }
  const hours = Math.floor(minutes / 60);
  return `${hours}h`;
}

export function filterJobItems(items: JobCenterItem[], filter: JobCenterPageFilter) {
  if (filter === "failed") {
    return items.filter((item) => item.status === "failed" || item.failed_count > 0);
  }
  if (filter === "running") {
    return items.filter((item) => item.status === "running" || item.running_count > 0);
  }
  if (filter === "waiting") {
    return items.filter(
      (item) => item.status === "pending" || item.status === "waiting" || item.pending_count > 0,
    );
  }
  if (filter === "completed") {
    return items.filter((item) => item.status === "succeeded");
  }
  return items;
}
```

- [x] **Step 5: Run helper tests**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/lib/jobs.test.ts
```

Expected: helper tests pass.

---

### Task 5: Build Toolbar Summary And Jobs Drawer

**Files:**
- Create: `frontend/src/components/BackgroundJobSummary.tsx`
- Create: `frontend/src/components/BackgroundJobsDrawer.tsx`
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
- Modify: `frontend/src/App.tsx`
- Add: `frontend/src/__tests__/background-job-summary.test.tsx`
- Add: `frontend/src/__tests__/background-jobs-drawer.test.tsx`

- [x] **Step 1: Write failing component tests**

Create `frontend/src/__tests__/background-job-summary.test.tsx`:

```tsx
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { expect, test, vi } from "vitest";

import { BackgroundJobSummary } from "../components/BackgroundJobSummary";
import type { JobCenterPayload } from "../types";

const payload = {
  overview: { running_count: 2, failed_count: 1, completed_recent_count: 4 },
  workers: [
    {
      kind: "repository_analysis",
      label: "Analysis Worker",
      status: "running",
      stage: "analysis_running_llm",
      current_item: null,
      completed_count: 9,
      total_count: 707,
      pending_count: 698,
      running_count: 1,
      failed_count: 1,
      succeeded_count: 9,
      updated_at_ts: 1_800_000,
    },
    {
      kind: "embedding_index",
      label: "Vector Worker",
      status: "waiting",
      stage: "embedding_pending",
      current_item: null,
      completed_count: 3,
      total_count: 126,
      pending_count: 123,
      running_count: 0,
      failed_count: 0,
      succeeded_count: 3,
      updated_at_ts: 1_800_000,
    },
  ],
  failed_items: [],
  items: [],
} satisfies JobCenterPayload;

test("renders compact analysis vector and failed summaries", async () => {
  const user = userEvent.setup();
  const onOpenJobs = vi.fn();
  const onOpenFailed = vi.fn();
  render(
    <BackgroundJobSummary
      currentLocale="en"
      onOpenFailedJobs={onOpenFailed}
      onOpenJobCenter={onOpenJobs}
      payload={payload}
    />,
  );

  expect(screen.getByText("Analysis")).toBeInTheDocument();
  expect(screen.getByText("9 / 707")).toBeInTheDocument();
  expect(screen.getByText("Vector")).toBeInTheDocument();
  expect(screen.getByText("3 / 126")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /failed/i }));
  expect(onOpenFailed).toHaveBeenCalledTimes(1);
});
```

Create `frontend/src/__tests__/background-jobs-drawer.test.tsx`:

```tsx
import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import { BackgroundJobsDrawer } from "../components/BackgroundJobsDrawer";
import type { JobCenterPayload } from "../types";

test("shows worker status and recent failures", () => {
  const payload = {
    overview: { running_count: 1, failed_count: 1, completed_recent_count: 0 },
    workers: [
      {
        kind: "repository_analysis",
        label: "Analysis Worker",
        status: "running",
        stage: "analysis_running_llm",
        current_item: {
          job_id: "repository-analysis:1",
          item_id: "item-1",
          kind: "repository_analysis",
          target_type: "repository",
          target_id: "1",
          target_label: "octo/repo",
          status: "running",
          stage: "analysis_running_llm",
          attempt_count: 1,
          payload_json: {},
          result_json: null,
          error: null,
          updated_at_ts: 1_800_000,
        },
        completed_count: 9,
        total_count: 707,
        pending_count: 698,
        running_count: 1,
        failed_count: 1,
        succeeded_count: 9,
        updated_at_ts: 1_800_000,
      },
    ],
    failed_items: [
      {
        job_id: "repository-analysis:1",
        item_id: "item-2",
        kind: "repository_analysis",
        target_type: "repository",
        target_id: "2",
        target_label: "octo/broken",
        status: "failed",
        stage: "analysis_failed",
        attempt_count: 2,
        payload_json: {},
        result_json: null,
        error: "OpenAI 500",
        updated_at_ts: 1_799_900,
      },
    ],
    items: [],
  } satisfies JobCenterPayload;

  render(
    <BackgroundJobsDrawer
      currentLocale="en"
      isOpen
      onClose={() => undefined}
      onOpenJobCenter={vi.fn()}
      payload={payload}
    />,
  );

  expect(screen.getByText("Analysis Worker")).toBeInTheDocument();
  expect(screen.getByText("octo/repo")).toBeInTheDocument();
  expect(screen.getByText("octo/broken")).toBeInTheDocument();
  expect(screen.getByText("OpenAI 500")).toBeInTheDocument();
});
```

- [x] **Step 2: Run failing component tests**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/__tests__/background-job-summary.test.tsx frontend/src/__tests__/background-jobs-drawer.test.tsx
```

Expected: fails because the components do not exist.

- [x] **Step 3: Implement `BackgroundJobSummary`**

Create `frontend/src/components/BackgroundJobSummary.tsx` with:

```tsx
import { AlertTriangle, Database, Sparkles } from "lucide-react";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { workerProgressLabel } from "../lib/jobs";
import type { JobCenterPayload, JobWorkerSummary } from "../types";

interface BackgroundJobSummaryProps {
  currentLocale: AppLocale;
  payload: JobCenterPayload | null;
  onOpenJobCenter: () => void;
  onOpenFailedJobs: () => void;
}

export function BackgroundJobSummary({
  payload,
  onOpenJobCenter,
  onOpenFailedJobs,
}: BackgroundJobSummaryProps) {
  const { t } = useTranslation();
  const analysis = payload?.workers.find((worker) => worker.kind === "repository_analysis") ?? null;
  const vector = payload?.workers.find((worker) => worker.kind === "embedding_index") ?? null;
  const failedCount = payload?.failed_items.length ?? payload?.overview.failed_count ?? 0;

  return (
    <div className="grid shrink-0 grid-cols-1 gap-1.5 sm:grid-cols-3">
      <SummaryButton
        icon={<Sparkles className="h-3.5 w-3.5" />}
        label={t("jobs.summary.analysis")}
        value={progressValue(analysis)}
        onClick={onOpenJobCenter}
      />
      <SummaryButton
        icon={<Database className="h-3.5 w-3.5" />}
        label={t("jobs.summary.vector")}
        value={progressValue(vector)}
        onClick={onOpenJobCenter}
      />
      <SummaryButton
        danger={failedCount > 0}
        icon={<AlertTriangle className="h-3.5 w-3.5" />}
        label={t("jobs.summary.failed")}
        value={failedCount.toLocaleString()}
        onClick={failedCount > 0 ? onOpenFailedJobs : onOpenJobCenter}
      />
    </div>
  );
}

function progressValue(worker: JobWorkerSummary | null) {
  if (!worker || worker.total_count === 0) {
    return "0 / 0";
  }
  return workerProgressLabel(worker);
}

function SummaryButton({
  danger = false,
  icon,
  label,
  value,
  onClick,
}: {
  danger?: boolean;
  icon: ReactNode;
  label: string;
  value: string;
  onClick: () => void;
}) {
  return (
    <button
      aria-label={`${label} ${value}`}
      className={`flex min-w-[6.5rem] flex-col rounded border bg-background/70 px-2 py-1 text-left transition-colors hover:bg-background/90 ${
        danger ? "border-destructive/40 text-destructive" : ""
      }`}
      onClick={onClick}
      type="button"
    >
      <span className="flex items-center gap-1.5 text-[0.6875rem] leading-4 text-muted-foreground">
        {icon}
        <span>{label}</span>
      </span>
      <span className="text-sm font-semibold leading-5">{value}</span>
    </button>
  );
}
```

- [x] **Step 4: Implement `BackgroundJobsDrawer`**

Create `frontend/src/components/BackgroundJobsDrawer.tsx` with a fixed right-side panel:

```tsx
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { AppLocale } from "../i18n/locale";
import { formatUnixTimestamp } from "../lib/formatters";
import { jobStageLabelKey, workerProgressLabel } from "../lib/jobs";
import type { JobCenterPayload, JobWorkerSummary } from "../types";

interface BackgroundJobsDrawerProps {
  currentLocale: AppLocale;
  isOpen: boolean;
  payload: JobCenterPayload | null;
  onClose: () => void;
  onOpenJobCenter: () => void;
}

export function BackgroundJobsDrawer({
  currentLocale,
  isOpen,
  payload,
  onClose,
  onOpenJobCenter,
}: BackgroundJobsDrawerProps) {
  const { t } = useTranslation();
  if (!isOpen) {
    return null;
  }

  return (
    <aside className="fixed inset-y-0 right-0 z-40 flex w-full max-w-md flex-col border-l bg-background shadow-xl">
      <div className="flex items-center justify-between border-b px-4 py-3">
        <h2 className="text-sm font-semibold">{t("jobs.drawer.title")}</h2>
        <button aria-label={t("common.close")} className="rounded p-1 hover:bg-muted" onClick={onClose} type="button">
          <X className="h-4 w-4" />
        </button>
      </div>
      <div className="grid gap-4 overflow-y-auto p-4">
        {(payload?.workers ?? []).map((worker) => (
          <DrawerWorker key={worker.kind} currentLocale={currentLocale} worker={worker} />
        ))}
        <section className="grid gap-2">
          <h3 className="text-xs font-semibold uppercase text-muted-foreground">{t("jobs.drawer.recentFailures")}</h3>
          {(payload?.failed_items ?? []).slice(0, 5).map((item) => (
            <div className="rounded-md border px-3 py-2 text-sm" key={item.item_id}>
              <div className="font-medium">{item.target_label ?? item.target_id}</div>
              <div className="text-xs text-muted-foreground">{t(jobStageLabelKey(item.stage), { defaultValue: item.stage })}</div>
              <div className="mt-1 text-xs text-destructive">{item.error ?? t("jobs.noError")}</div>
            </div>
          ))}
          {payload?.failed_items.length === 0 ? (
            <p className="text-sm text-muted-foreground">{t("jobs.drawer.noFailures")}</p>
          ) : null}
        </section>
        <button className="min-h-9 rounded-md border px-3 text-sm font-medium" onClick={onOpenJobCenter} type="button">
          {t("jobs.openCenter")}
        </button>
      </div>
    </aside>
  );
}

function DrawerWorker({
  currentLocale,
  worker,
}: {
  currentLocale: AppLocale;
  worker: JobWorkerSummary;
}) {
  const { t } = useTranslation();
  return (
    <section className="grid gap-1 rounded-md border px-3 py-2">
      <div className="flex items-center justify-between gap-3">
        <h3 className="text-sm font-semibold">{worker.label}</h3>
        <span className="text-xs text-muted-foreground">{workerProgressLabel(worker)}</span>
      </div>
      <div className="text-sm">{worker.current_item?.target_label ?? t("jobs.worker.noCurrentItem")}</div>
      <div className="text-xs text-muted-foreground">
        {t(jobStageLabelKey(worker.stage), { defaultValue: worker.stage })}
      </div>
      {worker.updated_at_ts ? (
        <div className="text-xs text-muted-foreground">
          {formatUnixTimestamp(worker.updated_at_ts, currentLocale)}
        </div>
      ) : null}
    </section>
  );
}
```

- [x] **Step 5: Wire toolbar and drawer in `App.tsx`**

Add state:

```ts
const [isBackgroundJobsDrawerOpen, setIsBackgroundJobsDrawerOpen] = useState(false);
```

Pass callbacks to `WorkspaceToolbarStatus`:

```tsx
onOpenActivityCenter={() => setIsBackgroundJobsDrawerOpen(true)}
onOpenJobCenter={() => {
  setActiveView("jobs");
  setIsBackgroundJobsDrawerOpen(false);
}}
onOpenFailedJobs={() => {
  setJobCenterFilter("failed");
  setActiveView("jobs");
  setIsBackgroundJobsDrawerOpen(false);
}}
```

Render drawer near the shell root:

```tsx
<BackgroundJobsDrawer
  currentLocale={currentLocale}
  isOpen={isBackgroundJobsDrawerOpen}
  onClose={() => setIsBackgroundJobsDrawerOpen(false)}
  onOpenJobCenter={() => {
    setActiveView("jobs");
    setIsBackgroundJobsDrawerOpen(false);
  }}
  payload={jobCenterPayload}
/>
```

- [x] **Step 6: Replace toolbar job tiles**

In `WorkspaceToolbarStatus`, use `BackgroundJobSummary` instead of the running/pending/failed repository tiles. Keep the GitHub identity, sync button, and Jobs navigation button.

- [x] **Step 7: Run component tests**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/__tests__/background-job-summary.test.tsx frontend/src/__tests__/background-jobs-drawer.test.tsx frontend/src/App.test.tsx
```

Expected: tests pass.

---

### Task 6: Build Full Jobs Workbench Components

**Files:**
- Create: `frontend/src/components/JobWorkerLane.tsx`
- Create: `frontend/src/components/JobFailurePanel.tsx`
- Create: `frontend/src/components/JobItemsTable.tsx`
- Modify: `frontend/src/components/JobCenterPage.tsx`
- Modify: `frontend/src/__tests__/job-center-page.test.tsx`

- [x] **Step 1: Write failing workbench test**

Update `frontend/src/__tests__/job-center-page.test.tsx` with a test that asserts:

```tsx
test("renders worker lanes failure diagnosis and details table", () => {
  render(
    <JobCenterPage
      filter="all"
      isRetryingFailedJobs={false}
      onFilterChange={() => undefined}
      onRetryFailedJobs={() => undefined}
      payload={payloadWithWorkersAndFailures}
    />,
  );

  expect(screen.getByText("Analysis Worker")).toBeInTheDocument();
  expect(screen.getByText("Vector Worker")).toBeInTheDocument();
  expect(screen.getByText("octo/broken")).toBeInTheDocument();
  expect(screen.getByText("OpenAI 500")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Retry all failed jobs" })).toBeInTheDocument();
});
```

Define `payloadWithWorkersAndFailures` in the test file using the same `JobCenterPayload` shape from Task 4.

- [x] **Step 2: Run failing workbench test**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/__tests__/job-center-page.test.tsx
```

Expected: fails because worker lanes and failure panel are not implemented.

- [x] **Step 3: Implement `JobWorkerLane`**

Create a compact diagnostic component that renders:

- Worker label.
- Status.
- Current item target label or idle text.
- Human-readable stage.
- Progress.
- Pending/running/failed/succeeded counts.
- Last update.

Use `jobStageLabelKey`, `workerProgressLabel`, and `formatUnixTimestamp`.

- [x] **Step 4: Implement `JobFailurePanel`**

Render only when `failedItems.length > 0`.

Props:

```ts
interface JobFailurePanelProps {
  failedItems: JobCenterDetail[];
  selectedItemIds: string[];
  isRetryingFailedJobs: boolean;
  onSelectedItemIdsChange: (itemIds: string[]) => void;
  onRetrySelectedJobItems?: (itemIds: string[]) => void | Promise<void>;
  onRetryFailedJobs?: () => void | Promise<void>;
}
```

Button text:

- `jobs.retrySelected`
- `jobs.retryAllFailed`
- disabled when `isRetryingFailedJobs`

Rows show a checkbox, target label, stage label, attempts, and error. `Retry selected` is disabled when no failed item is selected. `Retry all failed` keeps using the existing all-failed retry action.

- [x] **Step 5: Implement `JobItemsTable`**

Move the current table logic out of `JobCenterPage` into `JobItemsTable`.

Requirements:

- Use filters `all`, `running`, `waiting`, `failed`, `completed`.
- Failed filter uses `failed_count > 0`.
- Rows expand with a button.
- Expanded content shows job id, raw stage, payload JSON, result JSON, and full error.

- [x] **Step 6: Compose `JobCenterPage`**

`JobCenterPage` should render:

1. Overview metrics.
2. Worker lane grid.
3. Failure panel.
4. Filter controls.
5. Job items table.

Remove duplicated filter/table helper code from `JobCenterPage` after moving it to `JobItemsTable`.

- [x] **Step 7: Run workbench tests**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/__tests__/job-center-page.test.tsx
```

Expected: tests pass.

---

### Task 7: Add I18n Labels And Empty States

**Files:**
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/__tests__/i18n-resources.test.ts`
- Modify: `frontend/src/App.test.tsx`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/components/JobCenterPage.tsx`

- [x] **Step 1: Write failing i18n tests**

Add expectations:

```ts
expect(i18n.t("jobs.summary.analysis", { lng: "zh-CN" })).toBe("分析作业");
expect(i18n.t("jobs.summary.vector", { lng: "zh-CN" })).toBe("向量入库");
expect(i18n.t("jobs.worker.noCurrentItem", { lng: "zh-CN" })).toBe("当前没有运行�?);
expect(i18n.t("jobs.retrySelected", { lng: "zh-CN" })).toBe("重试选中作业");
expect(i18n.t("jobs.retryAllFailed", { lng: "zh-CN" })).toBe("重试全部失败作业");
expect(i18n.t("jobs.empty.configureAiTitle", { lng: "zh-CN" })).toBe("需要先配置 AI");
expect(i18n.t("jobs.empty.syncStarsTitle", { lng: "zh-CN" })).toBe("需要先同步 GitHub Star");
```

- [x] **Step 2: Run failing i18n test**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/__tests__/i18n-resources.test.ts
```

Expected: fails because keys are missing.

- [x] **Step 3: Add English keys**

Add under existing `enJobs` overrides:

```ts
enJobs["summary"] = {
  analysis: "Analysis",
  vector: "Vector",
  failed: "Failed",
};
enJobs["drawer"] = {
  title: "Background jobs",
  recentFailures: "Recent failures",
  noFailures: "No recent failures",
};
enJobs["worker"] = {
  noCurrentItem: "No running item",
  lastUpdate: "Updated {{value}}",
};
enJobs["retryAllFailed"] = "Retry all failed jobs";
enJobs["retrySelected"] = "Retry selected jobs";
enJobs["attempts"] = "Attempts {{count}}";
enJobs["empty"] = {
  configureAiTitle: "Configure AI first",
  configureAiDescription: "GitHub is connected, but repository analysis needs AI settings before jobs can run.",
  syncStarsTitle: "Sync GitHub Stars first",
  syncStarsDescription: "AI is configured, but there are no synced repositories yet.",
  noJobsTitle: "No background jobs",
  noJobsDescription: "Background work will appear here when sync, analysis, downloads, or indexing starts.",
};
```

- [x] **Step 4: Add Chinese keys**

Add under existing `zhJobs` overrides:

```ts
zhJobs["summary"] = {
  analysis: "\u5206\u6790\u4f5c\u4e1a",
  vector: "\u5411\u91cf\u5165\u5e93",
  failed: "\u5931\u8d25",
};
zhJobs["drawer"] = {
  title: "\u540e\u53f0\u4f5c\u4e1a",
  recentFailures: "\u6700\u8fd1\u5931\u8d25",
  noFailures: "\u6682\u65e0\u6700\u8fd1\u5931\u8d25",
};
zhJobs["worker"] = {
  noCurrentItem: "\u5f53\u524d\u6ca1\u6709\u8fd0\u884c\u9879",
  lastUpdate: "\u66f4\u65b0\u4e8e {{value}}",
};
zhJobs["retryAllFailed"] = "\u91cd\u8bd5\u5168\u90e8\u5931\u8d25\u4f5c\u4e1a";
zhJobs["retrySelected"] = "\u91cd\u8bd5\u9009\u4e2d\u4f5c\u4e1a";
zhJobs["attempts"] = "\u5c1d\u8bd5 {{count}} \u6b21";
zhJobs["empty"] = {
  configureAiTitle: "\u9700\u8981\u5148\u914d\u7f6e AI",
  configureAiDescription:
    "GitHub \u5df2\u8fde\u63a5\uff0c\u4f46\u4ed3\u5e93\u5206\u6790\u9700\u8981\u5148\u5b8c\u6210 AI \u8bbe\u7f6e\u3002",
  syncStarsTitle: "\u9700\u8981\u5148\u540c\u6b65 GitHub Star",
  syncStarsDescription:
    "AI \u5df2\u914d\u7f6e\uff0c\u4f46\u5f53\u524d\u8fd8\u6ca1\u6709\u5df2\u540c\u6b65\u7684\u4ed3\u5e93\u3002",
  noJobsTitle: "\u6682\u65e0\u540e\u53f0\u4f5c\u4e1a",
  noJobsDescription:
    "\u540c\u6b65\u3001\u5206\u6790\u3001\u4e0b\u8f7d\u6216\u7d22\u5f15\u5f00\u59cb\u540e\u4f1a\u663e\u793a\u5728\u8fd9\u91cc\u3002",
};
```

- [x] **Step 5: Write failing empty-state tests**

In `frontend/src/App.test.tsx`, add tests for the Jobs view empty states:

```tsx
it("shows AI configuration guidance on jobs page when GitHub is connected but AI is missing", async () => {
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue({
    ...connectedSettings,
    chat_configured: false,
    chat_provider: null,
    chat_model: null,
  });
  apiMocks.getDashboard.mockResolvedValue({
    ...connectedDashboard,
    repositories_count: 0,
  });
  apiMocks.getJobCenter.mockResolvedValue({
    overview: { running_count: 0, failed_count: 0, completed_recent_count: 0 },
    workers: [],
    failed_items: [],
    items: [],
  });

  await renderWorkspaceApp();
  await userEvent.click(screen.getByRole("button", { name: "Background Jobs" }));

  expect(await screen.findByText("Configure AI first")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Settings" })).toBeInTheDocument();
});

it("shows sync guidance on jobs page when AI is configured but no repositories are synced", async () => {
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue(connectedSettings);
  apiMocks.getDashboard.mockResolvedValue({
    ...connectedDashboard,
    repositories_count: 0,
  });
  apiMocks.getJobCenter.mockResolvedValue({
    overview: { running_count: 0, failed_count: 0, completed_recent_count: 0 },
    workers: [],
    failed_items: [],
    items: [],
  });

  await renderWorkspaceApp();
  await userEvent.click(screen.getByRole("button", { name: "Background Jobs" }));

  expect(await screen.findByText("Sync GitHub Stars first")).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Sync Stars" })).toBeInTheDocument();
});
```

- [x] **Step 6: Run failing empty-state tests**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/App.test.tsx
```

Expected: fails because `JobCenterPage` does not render contextual empty-state actions.

- [x] **Step 7: Add empty-state props and rendering**

In `frontend/src/components/JobCenterPage.tsx`, add:

```ts
export type JobCenterEmptyStateKind = "configure_ai" | "sync_stars" | "no_jobs";

interface JobCenterEmptyState {
  kind: JobCenterEmptyStateKind;
  onAction?: () => void;
}
```

Add `emptyState?: JobCenterEmptyState` to `JobCenterPageProps`.

When `payload` exists and there are no items, render:

```tsx
<div className="rounded-md border border-dashed bg-muted/20 px-4 py-8 text-center">
  <p className="text-base font-medium text-foreground">
    {t(`jobs.empty.${emptyStateKey(emptyState?.kind, "Title")}`)}
  </p>
  <p className="mt-1 text-sm text-muted-foreground">
    {t(`jobs.empty.${emptyStateKey(emptyState?.kind, "Description")}`)}
  </p>
  {emptyState?.onAction ? (
    <button className="mt-4 min-h-9 rounded-md border px-3 text-sm font-medium" onClick={emptyState.onAction} type="button">
      {emptyState.kind === "configure_ai" ? t("settings.title") : t("settings.syncStars")}
    </button>
  ) : null}
</div>
```

Add:

```ts
function emptyStateKey(kind: JobCenterEmptyStateKind | undefined, suffix: "Title" | "Description") {
  if (kind === "configure_ai") {
    return `configureAi${suffix}`;
  }
  if (kind === "sync_stars") {
    return `syncStars${suffix}`;
  }
  return `noJobs${suffix}`;
}
```

In `frontend/src/App.tsx`, compute:

```ts
const jobCenterEmptyState = !settings.chat_configured
  ? { kind: "configure_ai" as const, onAction: () => setActiveView("settings") }
  : dashboard.repositories_count === 0
    ? { kind: "sync_stars" as const, onAction: () => void handleSyncStars() }
    : { kind: "no_jobs" as const };
```

Pass it to `JobCenterPage`.

- [x] **Step 8: Run i18n and empty-state tests**

Run:

```powershell
npm --prefix frontend run test -- frontend/src/__tests__/i18n-resources.test.ts
npm --prefix frontend run test -- frontend/src/App.test.tsx
```

Expected: tests pass.

---

### Task 8: Final Verification

**Files:**
- Verify all changed files.

- [x] **Step 1: Format Rust**

Run:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml
```

- [x] **Step 2: Run backend tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test
```

Expected: all Rust tests pass.

- [x] **Step 3: Run frontend tests**

Run:

```powershell
npm --prefix frontend run test
```

Expected: all Vitest tests pass.

- [x] **Step 4: Build frontend**

Run:

```powershell
npm --prefix frontend run build
```

Expected: TypeScript and Vite build pass.

- [x] **Step 5: Check stale copy and legacy APIs**

Run:

```powershell
rg -n "Task Center|task center|任务中心|failed tasks|Retry failed tasks|analysis_running_llm" frontend/src
rg -n "enqueue_task|claim_next_task|TaskKind|TaskStatus|NewTask|StoredTask|run_next_repository_task|analyze_repository_with_embedding_index_options" src-tauri/src src-tauri/tests frontend/src
```

Expected:

- No old task queue API matches.
- No old Task Center / failed tasks copy.
- `analysis_running_llm` should only appear as an i18n key or test fixture, not as visible fallback text.

- [x] **Step 6: Check whitespace**

Run:

```powershell
git diff --check
```

Expected: no whitespace errors. Git may print LF/CRLF warnings on this Windows checkout; those warnings are not whitespace failures.
