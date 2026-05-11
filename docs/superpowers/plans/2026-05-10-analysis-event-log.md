# Analysis Event Log Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Persist repository analysis job events and show them in the task center expanded details so long-running analysis has an inspectable timeline.

**Architecture:** Reuse the existing account-local `job_events` table. Add storage methods for inserting and listing events, write events when repository analysis emits job events, include recent events in `JobCenterItemPayload`, and render them in `JobItemsTable`.

**Tech Stack:** Rust, sqlx, SQLite, Tauri command payloads, React, TypeScript, Vitest.

---

## File Structure

- Modify `src-tauri/src/storage/jobs.rs`: add `JobEventRow`, `JobEventInput`, `insert_job_event`, and `job_events_for_job`.
- Modify `src-tauri/src/tasks/repository_analysis_job.rs`: persist each emitted repository analysis event.
- Modify `src-tauri/src/commands.rs`: add `JobCenterEventPayload` and include `events` on each `JobCenterItemPayload`.
- Modify `src-tauri/tests/job_storage_tests.rs`: test event insert/list order.
- Modify `src-tauri/tests/task_runner_tests.rs`: test worker writes durable events.
- Modify `src-tauri/tests/command_contract_tests.rs`: test job center payload includes recent events.
- Modify `frontend/src/types.ts`: add `JobCenterEvent` and `events` field.
- Modify `frontend/src/components/JobItemsTable.tsx`: render recent events in expanded rows.
- Modify `frontend/src/__tests__/job-center-page.test.tsx`: test event rendering and localized stage labels.

## Tasks

### Task 1: Storage Event Persistence

**Files:**
- Modify: `src-tauri/src/storage/jobs.rs`
- Modify: `src-tauri/tests/job_storage_tests.rs`

- [x] Write a failing Rust test named `job_events_round_trip_in_created_order` that inserts two events for a job and expects `job_events_for_job(job_id, 50)` to return them oldest-to-newest.
- [x] Run `cargo test --manifest-path src-tauri/Cargo.toml --test job_storage_tests --target-dir src-tauri/target-codex-test job_events_round_trip_in_created_order -- --nocapture`; expect compile failure because event APIs do not exist.
- [x] Add `JobEventInput` and `JobEventRow` structs to `storage/jobs.rs`.
- [x] Implement `Db::insert_job_event(input)` and `Db::job_events_for_job(job_id, limit)`.
- [x] Run the targeted test; expect pass.

### Task 2: Repository Analysis Writes Durable Events

**Files:**
- Modify: `src-tauri/src/tasks/repository_analysis_job.rs`
- Modify: `src-tauri/tests/task_runner_tests.rs`

- [x] Write a failing test that runs one repository analysis item and asserts account DB has at least a running event and a ready event for the repository analysis job.
- [x] Run the targeted test; expect failure because events are emitted but not persisted.
- [x] In `emit_repository_analysis_job_event`, insert a `job_events` row before emitting through `JobEventSink`.
- [x] Run the targeted test; expect pass.

### Task 3: Job Center Payload Includes Recent Events

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [x] Write a failing command contract test that seeds job events and expects `get_job_center_payload_for_state` JSON to include `items[0].events`.
- [x] Run the targeted test; expect serialization failure or missing field.
- [x] Add `JobCenterEventPayload` and `events: Vec<JobCenterEventPayload>` to `JobCenterItemPayload`.
- [x] Load `db.job_events_for_job(&row.id, 50)` inside `job_center_payload_items_for_db`.
- [x] Run the targeted test; expect pass.

### Task 4: Frontend Event Timeline

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/components/JobItemsTable.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/__tests__/job-center-page.test.tsx`

- [x] Write a failing frontend test where a job has two `events` and the expanded row shows "Recent events", localized stage labels, messages, and errors.
- [x] Run `npm --prefix frontend run test -- job-center-page.test.tsx`; expect TypeScript or render failure.
- [x] Add `JobCenterEvent` type and `events` to `JobCenterItem`.
- [x] Render an event timeline in `ExpandedJob` above raw JSON blocks.
- [x] Add English and Chinese labels for recent events and empty event state.
- [x] Run the targeted frontend test; expect pass.

### Task 5: Verification

**Files:**
- All modified files from prior tasks.

- [x] Run `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test`.
- [x] Run `npm --prefix frontend run test`.
- [x] Run `npm --prefix frontend run build`.
- [x] Run `git diff --check`.
- [x] Inspect `git status --short`.
