# Embedding Index Job Migration Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move vector index rebuild execution from `embedding_index_jobs + build_repo_vector_index tasks` toward unified `jobs + job_items` without changing the domain truth tables.

**Architecture:** `jobs` owns the parent embedding index lifecycle and `job_items` owns per-repository execution state. `repo_embedding_status`, `vector_indexes`, `vector_documents`, and LanceDB remain the factual/index data layers. The migration is incremental: old `embedding_index_jobs` and task paths remain compatible while new start/build paths begin writing unified jobs first.

**Tech Stack:** Rust, sqlx SQLite, Tokio background workers, Tauri commands/events, React/TypeScript, Vitest.

---

## File Structure

- Modify `src-tauri/src/storage/jobs.rs`: add `JobItemInput`, `JobItemUpdateInput`, `JobItemRow`, item upsert/list/claim/update/count helpers.
- Modify `src-tauri/src/storage/mod.rs`: export job item types.
- Modify `src-tauri/tests/job_storage_tests.rs`: cover item lifecycle and claim behavior.
- Modify `src-tauri/src/search/embedding_index_job.rs`: add unified embedding index job creation helpers while preserving old `start_or_resume_embedding_index_job`.
- Modify `src-tauri/tests/search_mapping_tests.rs`: cover unified embedding job/item creation.
- Modify `src-tauri/src/commands.rs`: add `start_embedding_index_build_job_payload_for_state` and later switch command return type.
- Modify `src-tauri/tests/command_contract_tests.rs`: cover command contract once the command is switched.
- Modify `src-tauri/src/tasks/runner.rs`: later update BuildRepoVectorIndex execution to update matching job items while old tasks still run.
- Modify `src-tauri/src/lib.rs`: later resume unified pending embedding jobs on startup.

## Task 1: Add Job Item Storage API

**Files:**
- Modify: `src-tauri/src/storage/jobs.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Test: `src-tauri/tests/job_storage_tests.rs`

- [ ] **Step 1: Write failing item lifecycle test**

Append a test that creates an `embedding_index` job, upserts two repository `job_items`, claims one pending item, marks it succeeded, and verifies counts.

- [ ] **Step 2: Run failing test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests job_item_storage_round_trips_lifecycle
```

Expected: fails because item storage types/methods do not exist.

- [ ] **Step 3: Implement item types and helpers**

Add these public types:

```rust
pub struct JobItemInput { ... }
pub struct JobItemUpdateInput { ... }
pub struct JobItemRow { ... }
pub struct JobItemCounts { ... }
```

Add methods:

```rust
Db::upsert_job_item(input)
Db::job_items_for_job(job_id)
Db::claim_next_job_item(job_id)
Db::update_job_item(input)
Db::job_item_counts(job_id)
```

Use `job_items.status` values already allowed by migrations.

- [ ] **Step 4: Verify storage tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests
```

Expected: all job storage tests pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/storage/jobs.rs src-tauri/src/storage/mod.rs src-tauri/tests/job_storage_tests.rs
git commit -m "feat: add job item storage"
```

## Task 2: Create Unified Embedding Index Jobs and Items

**Files:**
- Modify: `src-tauri/src/search/embedding_index_job.rs`
- Test: `src-tauri/tests/search_mapping_tests.rs`

- [ ] **Step 1: Write failing creation test**

Seed repositories and repo analyses, call a new helper:

```rust
start_or_resume_unified_embedding_index_job(&db, account_id, provider, model, dim, sink)
```

Assert:

- parent `jobs.kind = embedding_index`
- parent status is `running` when items exist
- one `job_item` exists per repository requiring embedding
- repeated calls do not duplicate items

- [ ] **Step 2: Run failing test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test search_mapping_tests unified_embedding_index_job_creates_items_for_repositories
```

Expected: fails because helper does not exist.

- [ ] **Step 3: Implement helper**

Keep the existing old helper untouched. Add a new helper that:

- computes deterministic job id `embedding-index:<account_id>:<provider>:<model>`
- upserts `jobs` parent with `JobKind::EmbeddingIndex`
- creates one `job_item` per `repo_ids_requiring_embedding`
- uses `target_type = "repository"` and `target_id = repo id`
- sets progress from `job_item_counts`
- emits `job:event`

- [ ] **Step 4: Verify creation test**

Run the same focused test. Expected: pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/search/embedding_index_job.rs src-tauri/tests/search_mapping_tests.rs
git commit -m "feat: create embedding index jobs with items"
```

## Task 3: Switch Manual Start Command to JobStartPayload

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/types.ts`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Add failing backend command contract test**

Assert `start_embedding_index_build` command helper returns `JobStartPayload` quickly with an embedding index job id.

- [ ] **Step 2: Implement backend command**

Add `start_embedding_index_build_job_payload_for_state` and change the Tauri command return type from `SettingsPayload` to `JobStartPayload`.

- [ ] **Step 3: Update frontend API type**

Change `startEmbeddingIndexBuild` to return `JobStartPayload` if it exists in frontend API.

- [ ] **Step 4: Verify backend and frontend tests**

Run command contract tests and App tests.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/command_contract_tests.rs frontend/src/lib/api.ts frontend/src/types.ts frontend/src/App.test.tsx
git commit -m "feat: start embedding index builds as jobs"
```

## Task 4: Execute Embedding Job Items

**Files:**
- Modify: `src-tauri/src/search/embedding_index_job.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`
- Test: `src-tauri/tests/search_mapping_tests.rs`

- [ ] **Step 1: Add failing execution test**

Create a parent embedding job and job item, run the repository vector index path, and assert the item moves to `succeeded`, parent progress increments, and `vector_indexes` becomes ready when no pending items remain.

- [ ] **Step 2: Implement item progress updates**

When BuildRepoVectorIndex succeeds, update the matching `job_item` if present. When it fails, mark the item failed and increment parent failed count.

- [ ] **Step 3: Implement direct job-item worker**

Add a focused helper that claims pending `job_items` for an embedding job and calls `build_repository_vector_index_for_model`.

- [ ] **Step 4: Verify task runner tests**

Run task runner and search mapping tests.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/search/embedding_index_job.rs src-tauri/src/tasks/runner.rs src-tauri/tests/task_runner_tests.rs src-tauri/tests/search_mapping_tests.rs
git commit -m "feat: run embedding index job items"
```

## Task 5: Startup Recovery and UI Compatibility

**Files:**
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/activity.rs`
- Modify: `frontend/src/App.tsx`
- Test: `src-tauri/tests/activity_center_tests.rs`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Add recovery tests**

Seed pending/running embedding index jobs and assert startup recovery resumes unified jobs.

- [ ] **Step 2: Update startup recovery**

Resume unified `jobs.kind = embedding_index` before or alongside old `embedding_index_jobs`.

- [ ] **Step 3: Update activity compatibility**

Ensure toolbar/activity state can read embedding progress from unified jobs while old activity center still exists.

- [ ] **Step 4: Verify compatibility suite**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-background-events'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 --test job_storage_tests --test command_contract_tests --test task_runner_tests --test activity_center_tests --test search_mapping_tests
npm --prefix frontend run test
npm --prefix frontend run build
```

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/lib.rs src-tauri/src/activity.rs frontend/src/App.tsx src-tauri/tests/activity_center_tests.rs frontend/src/App.test.tsx
git commit -m "feat: recover embedding index jobs"
```

## Completion Criteria

- New embedding index starts create durable `jobs + job_items`.
- New code does not create new `build_repo_vector_index` tasks for manual/model-switch index builds.
- `repo_embedding_status`, `vector_indexes`, and `vector_documents` remain authoritative facts.
- Search remains gated by strict active index readiness.
- Old `embedding_index_jobs` and task flow still pass compatibility tests until repository analysis migration is done.
