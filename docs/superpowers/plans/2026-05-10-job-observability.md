# Job Observability Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an A+B task center view that shows pipeline progress and clearer worker status while preserving the current job table and retry behavior.

**Architecture:** Derive a lightweight pipeline summary in the frontend from existing `JobCenterPayload` fields. Add a small focused component for the pipeline cards, keep `JobCenterPage` responsible for page composition, and keep backend payloads unchanged for this pass.

**Tech Stack:** React, TypeScript, Vitest, Testing Library, existing i18next resources.

---

## File Structure

- Create `frontend/src/components/JobPipelineSummary.tsx`: renders the five pipeline cards.
- Modify `frontend/src/components/JobCenterPage.tsx`: computes summary values from `JobCenterPayload` and places the summary above worker lanes.
- Modify `frontend/src/components/JobWorkerLane.tsx`: improve current worker messaging without changing data contracts.
- Modify `frontend/src/i18n/resources.ts`: add English and Chinese labels for the pipeline.
- Modify `frontend/src/__tests__/job-center-page.test.tsx`: add tests for pipeline rendering and partial-search visibility.

## Tasks

### Task 1: Pipeline Summary Component

**Files:**
- Create: `frontend/src/components/JobPipelineSummary.tsx`
- Modify: `frontend/src/__tests__/job-center-page.test.tsx`

- [ ] Write a failing test that renders repository analysis and embedding jobs and expects the five pipeline labels plus counts.
- [ ] Run `npm --prefix frontend run test -- job-center-page.test.tsx` and confirm the test fails because the pipeline is not rendered.
- [ ] Create `JobPipelineSummary.tsx` with a typed `items` prop containing `{ key, label, value, tone, description }`.
- [ ] Render stable cards with labels and counts.
- [ ] Run the targeted frontend test and confirm it passes.

### Task 2: Derive Pipeline Counts

**Files:**
- Modify: `frontend/src/components/JobCenterPage.tsx`
- Modify: `frontend/src/__tests__/job-center-page.test.tsx`

- [ ] Write a failing test where an embedding job has `succeeded_count: 219`, `pending_count: 488`, and `running_count: 1`; expect "Searchable" to show 219 while the page still shows the running vector job.
- [ ] Run the targeted frontend test and confirm it fails.
- [ ] Add a helper inside `JobCenterPage.tsx` that derives:
  - `analysisWaiting` from repository analysis pending count.
  - `analyzing` from repository analysis running count.
  - `vectorWaiting` from embedding index pending count.
  - `searchable` from embedding index succeeded count.
  - `failed` from repository analysis and embedding failed counts.
- [ ] Pass those values into `JobPipelineSummary`.
- [ ] Run the targeted frontend test and confirm it passes.

### Task 3: Worker Status Clarity

**Files:**
- Modify: `frontend/src/components/JobWorkerLane.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Modify: `frontend/src/__tests__/job-center-page.test.tsx`

- [ ] Write a failing test that expects the worker lane to show the localized stage and current repository label without exposing raw `analysis_running_llm`.
- [ ] Run the targeted frontend test and confirm it fails if raw stage text is visible.
- [ ] Add concise pipeline and worker copy to `resources.ts`.
- [ ] Keep `JobWorkerLane` layout dense and stable, using existing localized `jobStageLabelKey`.
- [ ] Run the targeted frontend test and confirm it passes.

### Task 4: Full Verification

**Files:**
- No new source files beyond prior tasks.

- [ ] Run `npm --prefix frontend run test`.
- [ ] Run `cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-codex-test`.
- [ ] Run `git diff --check`.
- [ ] Inspect `git status --short` and confirm the change set is scoped to job observability plus the already completed search availability fix.
