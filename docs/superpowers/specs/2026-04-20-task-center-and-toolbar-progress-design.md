# Task Center And Toolbar Progress Design

## Summary

Add visible background work feedback to the desktop client in two layers:

- a compact progress summary in the top workspace toolbar
- a dedicated first-level `Task Center` page for detailed task visibility

The goal is to make background sync, repository analysis, and vector indexing perceptible to the user without turning the toolbar into a task management surface.

## Goals

- Make it obvious when the app is actively processing work
- Show high-level progress in the top toolbar at all times
- Provide a first-level page where users can inspect running, pending, and failed tasks
- Keep the first iteration focused on visibility and diagnosis, not recovery workflows

## Non-Goals

- No retry actions in the first iteration
- No task detail side panel
- No real-time push updates
- No archived task history workflows
- No failure reason drill-down beyond the current stored error summary

## Product Structure

### Toolbar Responsibilities

The workspace toolbar remains a compact status surface. It must answer:

- Is the app currently working?
- How much work is currently running or waiting?
- Are there failures?
- When was GitHub last synced?

The toolbar must not become a log viewer or a task console.

### Task Center Responsibilities

The new `Task Center` is a first-level navigation page. It is the place to inspect:

- current overall task progress
- active tasks
- pending tasks
- failed tasks

It is not yet the place to retry, edit, or deeply inspect a task.

## Toolbar Design

### Displayed Metrics

The top toolbar will display:

- `Star`
- `Running`
- `Pending`
- `Failed`
- `Last Sync`
- `Task Center` entry point

### Toolbar Interaction

- `Failed` is clickable and routes into `Task Center`
- entering from `Failed` lands in the failed task filter
- `Task Center` is also reachable from the left navigation as a first-level route
- `Running`, `Pending`, and `Last Sync` are read-only in the first iteration

### Toolbar Status Language

The toolbar must show a clear work-state signal:

- when work is active, display an explicit progress status line such as `Analyzing repositories and building indexes`
- when no background work is active, display a neutral idle state

The toolbar should not expose task-table internals or error detail text.

## Task Center Page Design

### Navigation

Add `Task Center` as a first-level left navigation destination.

### Layout

The page uses a two-zone structure.

#### Top Zone: Progress Overview

Show a compact summary band with:

- `Running`
- `Pending`
- `Failed`
- `Recently Completed`

Also show one active stage label:

- for example, `Analyzing repositories and building indexes`
- or an idle state such as `No background work is currently active`

#### Bottom Zone: Task List

Show a task list with three first-iteration filters:

- `All`
- `Running`
- `Failed`

Each task row includes:

- task type label
- related repository
- task status
- updated time
- error summary when failed

### User-Facing Task Labels

Do not expose internal enum names. First iteration labels:

- `Sync Stars`
- `Analyze Repository`
- `Build Index`

## Data Model

### Dashboard Payload Extension

Extend `DashboardPayload` with repository-scoped summary fields:

- `running_repositories_count`
- `pending_repositories_count`
- `failed_repositories_count`
- `recent_completed_tasks_count`

These support the toolbar summary.

### Task Center Payload

Add a dedicated payload for the task center page with two sections.

#### Overview Section

- `running_count`
- `pending_count`
- `failed_count`
- `completed_recent_count`
- `active_stage_label`

#### Task Items

Each item includes:

- `task_id`
- `task_kind`
- `task_label`
- `repository_id`
- `repository_full_name`
- `status`
- `updated_at`
- `last_error`

## Status Semantics

### Toolbar Counts

Toolbar metrics are reported as repository counts, not task counts.

- `Running`: number of repositories with at least one running task
- `Pending`: number of repositories with at least one pending task
- `Failed`: number of repositories with at least one failed analysis or indexing task

This keeps the toolbar understandable even when a repository generates multiple tasks.

### Task Center Counts

The task center list is task-based.

- `Running`: tasks with `status = running`
- `Pending`: tasks with `status = pending`
- `Failed`: tasks with `status = failed`
- `Recently Completed`: tasks completed within the recent reporting window, initially the last 24 hours

This keeps the page precise and diagnostic.

## Data Flow

### Toolbar

- frontend reads the expanded `DashboardPayload`
- toolbar renders backend-provided summary counts directly
- frontend does not derive task state rules locally

### Task Center

- frontend loads a dedicated task center payload
- task center overview and task list share the same backend status model
- clicking toolbar `Failed` navigates to task center with failed filter active

## Error Handling

- Missing or unavailable task data should degrade to empty-state UI, not partial fake values
- Failed tasks surface the stored `last_error` summary only
- If there are no tasks, the task center shows an idle empty state instead of a blank list

## Testing

### Backend

Add tests for:

- dashboard summary repository counts
- task center payload filtering and mapping
- failed-filter navigation behavior support

### Frontend

Add tests for:

- toolbar rendering new summary metrics
- task center route and navigation entry
- task center filter switching
- failed badge navigation into failed task view

## Acceptance Criteria

- Users can always tell from the toolbar whether the app is working
- The toolbar shows `Star`, `Running`, `Pending`, `Failed`, and `Last Sync`
- `Task Center` is available as a first-level navigation page
- The task center shows overview counts and a task list
- The task list supports `All`, `Running`, and `Failed`
- Clicking toolbar `Failed` opens task center with failed filtering applied
- Toolbar summary and task center use consistent backend status semantics
