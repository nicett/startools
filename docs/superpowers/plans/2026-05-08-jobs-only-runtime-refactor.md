# Jobs-Only Runtime Refactor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Remove the legacy repository `tasks` runtime and make `jobs + job_items` the only background work system for sync-created analysis and vector indexing.

**Architecture:** GitHub sync writes `repository_analysis` job items. The analysis worker only claims and runs repository-analysis items. The vector worker reconciles analyzed repositories into `embedding_index` job items and only claims embedding items. The old `tasks` table may remain in migrations as historical schema, but business code, runtime paths, dashboard counts, and tests must not depend on it.

**Tech Stack:** Rust, Tauri commands, SQLx SQLite storage, React/Vitest frontend, Cargo integration tests.

---

### Task 1: Remove Legacy Repository Task Runtime From Runner

**Files:**
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/tests/task_runner_tests.rs`

- [x] **Step 1: Write failing compile/runtime tests**

Edit `src-tauri/tests/task_runner_tests.rs` so it imports only job-item runtime functions:

```rust
use startools_lib::tasks::runner::{
    recover_repository_job_items, run_next_repository_analysis_job_item, run_next_vector_index_job,
    RepositoryMetadataRefresher,
};
```

Remove tests that call:

```rust
convert_legacy_repository_tasks_to_job_items
run_next_repository_job
run_next_repository_task
run_next_repository_task_with_refresher
```

Keep and adapt tests that prove:

```rust
repository_analysis_job_item_executes_without_legacy_task
repository_analysis_job_item_does_not_enqueue_embedding_index_when_model_is_configured
vector_index_job_reconciles_analyzed_repositories_and_processes_one_item
repeated_ai_failures_pause_repository_analysis_job_before_draining_queue
embedding_job_completion_promotes_desired_model_to_active
```

- [x] **Step 2: Run tests to verify failure**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test task_runner_tests
```

Expected: compile errors for removed imports or failures caused by old runner functions still being exposed.

- [x] **Step 3: Delete legacy runtime code**

In `src-tauri/src/tasks/runner.rs`, delete these symbols and their private support code:

```rust
RepositoryTaskClaimBatch
REPOSITORY_TASK_CONCURRENCY
recover_tasks
convert_legacy_repository_tasks_to_job_items
run_next_repository_task
run_next_repository_task_with_refresher
run_next_repository_task_with_events
run_next_repository_task_with_activity_and_job_events
run_next_repository_job
claim_repository_tasks_up_to_limit
run_claimed_repository_task
run_claimed_repository_task_with_settings_db
execute_repository_task
update_unified_embedding_job_after_task_success
update_unified_embedding_job_after_task_failure
unified_embedding_job_and_item_id_for_task
repository_account_and_id_from_task
emit_repository_task_event
supported_repository_task_kinds
repository_id_from_task
bool_from_task
optional_string_from_task
vector_index_key_from_task
```

Keep these symbols:

```rust
recover_repository_job_items
spawn_repository_analysis_worker
spawn_vector_index_worker
run_next_repository_analysis_job_item
run_next_vector_index_job
RepositoryMetadataRefresher
```

Remove legacy task startup conversion from `run_repository_analysis_worker`:

```rust
convert_legacy_repository_tasks_to_job_items(&account.db).await?;
```

- [x] **Step 4: Run tests to verify pass**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test task_runner_tests
```

Expected: all remaining task runner tests pass.

### Task 2: Remove Task-Center Storage Business API

**Files:**
- Modify: `src-tauri/src/storage/mod.rs`
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/storage/search.rs`
- Modify: `src-tauri/src/search/embedding_index_readiness.rs`
- Modify: `src-tauri/src/activity.rs`
- Remove or rewrite: `src-tauri/tests/task_queue_tests.rs`
- Remove or rewrite: `src-tauri/tests/task_center_tests.rs`
- Modify: `src-tauri/tests/search_mapping_tests.rs`
- Modify: `src-tauri/tests/activity_center_tests.rs`

- [x] **Step 1: Write failing dependency check**

Run:

```powershell
rg -n "enqueue_task|claim_next_task|claim_next_task_of_kinds|recover_interrupted_tasks|task_center_rows|task_center_overview_counts|retry_failed_repository_tasks|clear_failed_repository_tasks|has_active_repository_task|has_pending_or_running_vector_index_tasks" src-tauri/src src-tauri/tests
```

Expected before implementation: matches exist.

- [x] **Step 2: Remove old storage API exports**

In `src-tauri/src/storage/mod.rs`, remove:

```rust
pub mod tasks;
pub use tasks::{NewTask, StoredTask};
```

Delete runtime methods from `src-tauri/src/storage/tasks.rs`, or delete the file if no schema helper remains needed. The migrations keep the `tasks` table for old databases, but no source module should expose business APIs for it.

- [x] **Step 3: Move vector readiness away from tasks table**

In `src-tauri/src/storage/search.rs`, replace `has_pending_or_running_vector_index_tasks` with a jobs-only helper:

```rust
pub async fn has_pending_or_running_embedding_job_items(
    &self,
    provider: &str,
    model: &str,
) -> AppResult<bool>
```

It queries `job_items` where `kind = 'embedding_index'`, status in `pending/running`, and payload or parent job payload matches provider/model.

Update `src-tauri/src/search/embedding_index_readiness.rs` and `src-tauri/src/activity.rs` to call the jobs-only helper.

- [x] **Step 4: Remove old task tests**

Delete `src-tauri/tests/task_queue_tests.rs`.

Delete `src-tauri/tests/task_center_tests.rs`, or rewrite any still-relevant dashboard expectations into job-item tests under `src-tauri/tests/job_storage_tests.rs` or `src-tauri/tests/command_contract_tests.rs`.

Update tests that inserted legacy tasks to instead insert `jobs/job_items`, or delete them if they only prove legacy task compatibility.

- [x] **Step 5: Verify no old API references**

Run:

```powershell
rg -n "enqueue_task|claim_next_task|claim_next_task_of_kinds|recover_interrupted_tasks|task_center_rows|task_center_overview_counts|retry_failed_repository_tasks|clear_failed_repository_tasks|has_active_repository_task|has_pending_or_running_vector_index_tasks" src-tauri/src src-tauri/tests
```

Expected: no matches.

### Task 3: Make Dashboard And Commands Jobs-Only

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/storage/jobs.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/__tests__/i18n-resources.test.ts`

- [x] **Step 1: Write failing payload contract test**

In `src-tauri/tests/command_contract_tests.rs`, update dashboard tests so `failed_tasks_count` and `recent_completed_tasks_count` are sourced only from job item progress. Any test that seeds old `tasks` rows should expect zero effect or be removed.

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test command_contract_tests dashboard_counts_repository_job_items_and_ignores_legacy_tasks
```

Expected before implementation: failure if dashboard still reads old task APIs.

- [x] **Step 2: Rename frontend copy away from task center**

Keep the JSON field names if changing them would create broad UI churn, but user-facing copy should say background jobs or analysis jobs, not task center.

In `frontend/src/i18n/resources.ts`, update any `tasks.*` user-facing strings that are still shown in toolbar/status to jobs wording.

- [x] **Step 3: Remove command/storage task dependencies**

In `src-tauri/src/commands.rs`, remove imports of `NewTask` and any old task retry/clear logic. `retry_failed_jobs_payload_for_state` and `clear_failed_jobs_payload_for_state` should operate only on `jobs/job_items`.

In `src-tauri/src/storage/jobs.rs`, keep dashboard job item aggregation as the only progress source.

- [x] **Step 4: Run frontend and command tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test command_contract_tests
npm --prefix frontend run test
```

Expected: both pass.

### Task 4: Remove Analysis API Auto-Embedding Compatibility

**Files:**
- Modify: `src-tauri/src/analysis/mod.rs`
- Modify: `src-tauri/tests/analysis_pipeline_tests.rs`
- Modify: `src-tauri/tests/github_sync_tests.rs`

- [x] **Step 1: Write failing API cleanup test**

Remove calls to `analyze_repository_with_embedding_index_options` from tests. Existing tests should call:

```rust
analyze_repository(&db, &analyzer, repository_id).await.unwrap();
```

Add/assert that no embedding job is created by analysis:

```rust
assert!(db.job_by_id("embedding-index:1:local-fastembed:intfloat__multilingual-e5-base").await.unwrap().is_none());
```

- [x] **Step 2: Delete compatibility API**

In `src-tauri/src/analysis/mod.rs`, remove:

```rust
analyze_repository_with_embedding_index_options
analyze_repository_with_index_options
```

Keep:

```rust
pub async fn analyze_repository<A: RepoAnalyzer + ?Sized>(
    db: &Db,
    analyzer: &A,
    repository_id: i64,
) -> AppResult<()>
```

This function saves analysis only.

- [x] **Step 3: Run pipeline tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test analysis_pipeline_tests
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test --test github_sync_tests
```

Expected: both pass.

### Task 5: Final Verification

**Files:**
- Verify all changed files.

- [x] **Step 1: Format**

Run:

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml
```

- [x] **Step 2: Full backend tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test
```

- [x] **Step 3: Full frontend tests and build**

Run:

```powershell
npm --prefix frontend run test
npm --prefix frontend run build
```

- [x] **Step 4: Whitespace and legacy-reference checks**

Run:

```powershell
git diff --check
rg -n "enqueue_task|claim_next_task|claim_next_task_of_kinds|recover_interrupted_tasks|task_center_rows|task_center_overview_counts|retry_failed_repository_tasks|clear_failed_repository_tasks|has_active_repository_task|has_pending_or_running_vector_index_tasks|run_next_repository_task|run_claimed_repository_task|convert_legacy_repository_tasks_to_job_items|analyze_repository_with_embedding_index_options" src-tauri/src src-tauri/tests frontend/src
```

Expected: `git diff --check` has no errors. The `rg` command has no matches except harmless user-facing wording if deliberately kept, which must be reviewed before final response.
