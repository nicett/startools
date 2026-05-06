# Job Runtime Migration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the legacy `tasks` runtime queue with `jobs` and `job_items` for repository analysis and embedding index work.

**Architecture:** Keep SQLite as the primary data and Job state store. Keep LanceDB as a rebuildable vector index cache per embedding model. Treat legacy `tasks` rows as compatibility input only, converted into deterministic job items on startup.

**Tech Stack:** Rust, Tauri 2, SQLx/SQLite, Tokio workers, LanceDB, FastEmbed, React/Vite/Vitest.

---

### Task 1: Stop Creating Legacy Analysis Tasks

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/github/sync.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `src-tauri/tests/github_sync_tests.rs`

- [ ] **Step 1: Write failing tests**

Add assertions that manual analysis and GitHub sync create `repository_analysis` job items but do not insert `analyze_repo` rows into `tasks`.

Use this SQL assertion pattern:

```rust
let legacy_count: i64 =
    sqlx::query_scalar("SELECT COUNT(*) FROM tasks WHERE kind = 'analyze_repo'")
        .fetch_one(db.pool())
        .await
        .unwrap();
assert_eq!(legacy_count, 0);
```

- [ ] **Step 2: Run tests and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml --test command_contract_tests analyze_repository_helper_enqueues_analysis_without_running_ai_inline -- --nocapture
cargo test --manifest-path src-tauri\Cargo.toml --test github_sync_tests -- --nocapture
```

Expected: at least one test fails because production code still writes legacy `tasks`.

- [ ] **Step 3: Implement minimal production change**

In `commands.rs`, remove `db.enqueue_task(NewTask { kind: TaskKind::AnalyzeRepo, ... })` from manual analysis paths and call `ensure_repository_analysis_job_item` only.

In `github/sync.rs`, replace legacy task enqueueing with `ensure_repository_analysis_job_item(account_db, account_id, repository_id)`.

- [ ] **Step 4: Run tests and verify GREEN**

Run the same two test commands. Expected: tests pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri\src\commands.rs src-tauri\src\github\sync.rs src-tauri\tests\command_contract_tests.rs src-tauri\tests\github_sync_tests.rs
git commit -m "refactor: queue repository analysis as job items"
```

### Task 2: Execute Repository Analysis Job Items Directly

**Files:**
- Modify: `src-tauri/src/tasks/repository_analysis_job.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing test**

Add a test that creates a `repository_analysis` job item, does not create a legacy task, runs one worker tick, and verifies analysis is saved and the job item succeeds.

Expected API shape:

```rust
let ran = run_next_repository_analysis_job_item(
    &db,
    &db,
    Some(&MockAnalyzer),
    None,
    Arc::new(NoopActivityEventSink),
    Arc::new(NoopJobEventSink),
)
.await
.unwrap();
assert!(ran);
```

- [ ] **Step 2: Run test and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml --test task_runner_tests repository_analysis_job_item_executes_without_legacy_task -- --nocapture
```

Expected: compile failure or test failure because the direct job item execution API does not exist.

- [ ] **Step 3: Implement direct executor**

Add `run_next_repository_analysis_job_item` that claims the next pending item from `repository_analysis_job_id(account_id)`, extracts `repository_id`, runs the same analysis logic currently used for `TaskKind::AnalyzeRepo`, updates the job item and parent job, and emits job events.

Keep existing analysis helper code, but route it through a shared `execute_repository_analysis_for_repository` function so legacy task tests can be converted without duplicating logic.

- [ ] **Step 4: Run test and verify GREEN**

Run the same task runner test. Expected: pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri\src\tasks\repository_analysis_job.rs src-tauri\src\tasks\runner.rs src-tauri\tests\task_runner_tests.rs
git commit -m "feat: run repository analysis from job items"
```

### Task 3: Convert Legacy Tasks On Startup

**Files:**
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing tests**

Add tests for idempotent conversion:

- pending `analyze_repo` task becomes a repository analysis job item.
- pending `build_repo_vector_index` task with provider/model becomes an embedding index job item.
- running legacy tasks are recovered into pending job items.
- running conversion twice does not duplicate job items.

- [ ] **Step 2: Run tests and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml --test task_runner_tests legacy_tasks_are_converted_to_job_items -- --nocapture
```

Expected: failure because conversion does not exist.

- [ ] **Step 3: Implement conversion**

Add a storage query to read unfinished legacy tasks with payload JSON. Convert each row:

- `analyze_repo`: call `ensure_repository_analysis_job_item`.
- `build_repo_vector_index`: call the existing unified embedding index job item helper for repository/model.

After successful conversion, mark the legacy row `succeeded` with last error cleared so it will not be executed.

- [ ] **Step 4: Run tests and verify GREEN**

Run the same test. Expected: pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri\src\storage\tasks.rs src-tauri\src\tasks\runner.rs src-tauri\tests\task_runner_tests.rs
git commit -m "feat: migrate legacy tasks into job items"
```

### Task 4: Replace Worker Startup With Job Runtime

**Files:**
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing test**

Add or update tests proving startup recovery calls legacy conversion and job-item recovery, but no longer claims legacy tasks.

- [ ] **Step 2: Run test and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml --test task_runner_tests -- --nocapture
```

Expected: failure where startup/worker behavior still depends on legacy task claiming.

- [ ] **Step 3: Implement job runtime loop**

Rename or reshape `spawn_repository_task_worker` into a job runtime worker that:

1. Converts unfinished legacy tasks once after mount.
2. Recovers interrupted job items.
3. Runs unified embedding index item if available.
4. Runs repository analysis job items if an analyzer is configured.
5. Sleeps when no job work is available.

Do not call `claim_repository_tasks_up_to_limit` from the app startup path.

- [ ] **Step 4: Run tests and verify GREEN**

Run the same tests. Expected: pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri\src\lib.rs src-tauri\src\tasks\runner.rs src-tauri\tests\command_contract_tests.rs src-tauri\tests\task_runner_tests.rs
git commit -m "refactor: run background work through job runtime"
```

### Task 5: Move Dashboard Counts To Job Items

**Files:**
- Modify: `src-tauri/src/storage/jobs.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `src-tauri/tests/task_center_tests.rs`

- [ ] **Step 1: Write failing tests**

Update dashboard tests so repository running/pending/failed/recent counts come from repository-scoped job items. Add an assertion that legacy task rows do not affect dashboard counts.

- [ ] **Step 2: Run tests and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml --test command_contract_tests dashboard_failed_tasks_exclude_other_accounts_failed_repository_tasks -- --nocapture
cargo test --manifest-path src-tauri\Cargo.toml --test task_center_tests -- --nocapture
```

Expected: failures while dashboard still reads task counts.

- [ ] **Step 3: Implement job item counts**

Add `Db::dashboard_job_progress_counts(account_id)` and `Db::failed_repository_job_count(account_id)`. Update `load_dashboard_payload` and mounted-account dashboard helper to use these.

- [ ] **Step 4: Run tests and verify GREEN**

Run the same tests. Expected: pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri\src\storage\jobs.rs src-tauri\src\commands.rs src-tauri\tests\command_contract_tests.rs src-tauri\tests\task_center_tests.rs
git commit -m "refactor: derive dashboard progress from job items"
```

### Task 6: Remove Legacy Runtime Surface

**Files:**
- Modify: `src-tauri/src/domain.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/task_queue_tests.rs`
- Test: `src-tauri/tests/task_center_tests.rs`
- Test: `src-tauri/tests/domain_tests.rs`

- [ ] **Step 1: Write failing compile/test checks**

Remove or rewrite tests that assert legacy task queue runtime behavior. Keep only compatibility migration tests.

- [ ] **Step 2: Run tests and verify RED/GREEN intent**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml --test task_queue_tests -- --nocapture
cargo test --manifest-path src-tauri\Cargo.toml --test domain_tests -- --nocapture
```

Expected before cleanup: tests reference old runtime APIs. After cleanup: obsolete tests are removed or replaced.

- [ ] **Step 3: Remove unused runtime APIs**

Remove app-facing use of `NewTask`, `StoredTask`, `claim_next_task`, and `claim_next_task_of_kinds` where no longer needed. Keep private compatibility types/functions only if used by legacy conversion tests.

- [ ] **Step 4: Run targeted tests**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml --test task_runner_tests -- --nocapture
cargo test --manifest-path src-tauri\Cargo.toml --test command_contract_tests -- --nocapture
```

Expected: pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri\src src-tauri\tests
git commit -m "refactor: remove legacy task runtime surface"
```

### Task 7: README

**Files:**
- Create: `README.md`

- [ ] **Step 1: Write README**

Document:

- What StarTools does.
- Development requirements.
- `npm run dev`, frontend tests, Rust tests.
- Storage layout and account-specific data.
- Job architecture.
- Embedding model/index behavior.
- Manual verification checklist.

- [ ] **Step 2: Validate formatting**

Run:

```powershell
git diff --check
```

Expected: exit 0.

- [ ] **Step 3: Commit**

```powershell
git add README.md
git commit -m "docs: add project README"
```

### Task 8: Full Verification

**Files:**
- No code changes expected.

- [ ] **Step 1: Install frontend dependencies in worktree if needed**

Run:

```powershell
npm --prefix frontend install
```

- [ ] **Step 2: Run full frontend verification**

Run:

```powershell
npm --prefix frontend test
.\node_modules\.bin\tsc.cmd -b
```

Run `tsc` from `frontend` working directory if the root command cannot find it.

- [ ] **Step 3: Run full Rust verification**

Run:

```powershell
cargo test --manifest-path src-tauri\Cargo.toml -- --nocapture
cargo check --manifest-path src-tauri\Cargo.toml
```

- [ ] **Step 4: Final diff checks**

Run:

```powershell
git diff --check
git status --short
```

Expected: no whitespace errors. Working tree may be clean if all changes were committed.
