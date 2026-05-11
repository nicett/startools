# Analysis Event Log Design

## Goal

Make long-running repository analysis observable. When 707 starred repositories are queued and only one repository is actively being analyzed, the user should see which repository is active, what stage it is in, how recently it changed, and a durable event history that survives refreshes and app restarts.

## Direction

Use a persisted task event log backed by the existing `job_events` SQLite table. Repository analysis already emits `job:event` messages, but they are mostly transient and too coarse. This feature makes those events durable and visible in the task center.

## Backend Behavior

Each repository analysis item records events for:

- queued or claimed for analysis
- running LLM analysis
- analysis completed
- analysis failed

The first version does not stream hidden LLM reasoning. It records system-visible states, elapsed status, result transitions, and errors. If provider streaming is added later, only user-visible generated text or bounded status messages should be recorded.

Events are stored in account-local SQLite, scoped by `job_id` and `item_id`. The task center payload includes recent events for visible jobs so the frontend does not need a new command in the first pass.

## Frontend Behavior

The task center expanded row gains a "Recent events" section. Each event shows:

- localized stage label
- event message
- status
- timestamp
- error summary if present

For the current running repository, this reads like a small timeline:

1. Analysis claimed
2. Running LLM analysis
3. Analysis ready or failed

The worker lane remains the quick status view. The expanded task row is the diagnostic view.

## Error Handling

Failures remain visible in the existing failed items panel. The event log adds context around what happened before the failure. If event persistence fails, the analysis job should fail with a storage error rather than silently losing diagnostic data during development; this keeps broken observability visible in tests.

## Retention

The first pass reads the latest 50 events per visible job. The table can grow over time, so a later cleanup pass can prune old events by account or timestamp. This is intentionally deferred because the existing table is already present and event volume is low.

## Testing

Backend tests cover:

- inserting and reading job events in timestamp order
- repository analysis worker writes durable events
- job center payload serializes recent events for expanded details

Frontend tests cover:

- task center expanded rows render recent events
- raw stage ids are localized in event rows
