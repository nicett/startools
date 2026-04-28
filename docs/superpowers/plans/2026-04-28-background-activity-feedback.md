# Background Activity Feedback Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a unified Activity layer so users can see Star sync, analysis tasks, embedding index builds, and local model downloads from a top-right activity indicator and right-side activity drawer.

**Architecture:** Phase 1 adds a backend aggregation API over existing `sync_runs`, `tasks`, and `embedding_index_jobs` instead of replacing them with a new Job system. The frontend polls this aggregate payload, renders a lightweight toolbar indicator, and opens a detailed drawer with dependency-aware explanations such as "waiting for repository analysis" for `0 / N` embedding index states.

**Tech Stack:** Rust/Tauri commands, sqlx/SQLite, React 19, TypeScript, Vitest, existing i18next resources and Tailwind utility classes.

---

## Scope

This plan implements Phase 1 from `docs/superpowers/specs/2026-04-28-background-activity-feedback-design.md`.

Included:

- Backend `get_activity_center` command.
- Dependency-aware embedding index counts.
- Frontend `ActivityIndicator` and `ActivityDrawer`.
- Activity polling in `App.tsx`.
- Links from activity drawer to Sync Center, Task Center, and Settings.
- Settings page link into the activity drawer when index is building, waiting, missing, or failed.

Deferred:

- Full event-driven Tauri progress stream.
- Global Job table replacing existing `sync_runs`, `tasks`, and `embedding_index_jobs`.
- Cancellation controls.
- Full historical timeline.

## File Structure

Create:

- `src-tauri/src/activity.rs`: activity payload structs and aggregation logic.
- `src-tauri/tests/activity_center_tests.rs`: backend activity aggregation tests.
- `frontend/src/components/ActivityIndicator.tsx`: toolbar badge/popover.
- `frontend/src/components/ActivityDrawer.tsx`: right-side detail drawer.
- `frontend/src/__tests__/activity-indicator.test.tsx`: indicator tests.
- `frontend/src/__tests__/activity-drawer.test.tsx`: drawer tests.

Modify:

- `src-tauri/src/lib.rs`: expose `activity` module and register Tauri command.
- `src-tauri/src/commands.rs`: add command wrapper and command contract serialization test if needed.
- `src-tauri/src/storage/search.rs`: add embedding index dependency count query.
- `frontend/src/types.ts`: add `ActivityCenterPayload` and related types.
- `frontend/src/lib/api.ts`: add `getActivityCenter`.
- `frontend/src/App.tsx`: own activity state, polling, drawer open state, navigation actions.
- `frontend/src/components/WorkspaceToolbarStatus.tsx`: render `ActivityIndicator`.
- `frontend/src/components/SettingsPage.tsx`: accept `onOpenActivityCenter` and show link for index states.
- `frontend/src/i18n/resources.ts`: add activity copy in English and Chinese.
- Existing tests in `frontend/src/App.test.tsx` and `frontend/src/__tests__/settings-page.test.tsx`: update fixtures and assertions.

---

### Task 1: Backend Activity Payload Contract

**Files:**

- Create: `src-tauri/src/activity.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing serialization test**

Add this test to `src-tauri/tests/command_contract_tests.rs` near other payload serialization tests:

```rust
#[test]
fn activity_center_payload_serializes_expected_keys() {
    let payload = startools_lib::activity::ActivityCenterPayload {
        summary: startools_lib::activity::ActivitySummaryPayload {
            active_count: 2,
            failed_count: 1,
            primary_label: Some("Vector index 12 / 100".to_string()),
            primary_progress: Some(startools_lib::activity::ActivityProgressPayload {
                completed: 12,
                total: 100,
                label: "12 / 100".to_string(),
            }),
        },
        items: vec![startools_lib::activity::ActivityItemPayload {
            id: "embedding-index".to_string(),
            kind: "embedding_index".to_string(),
            title: "Vector index".to_string(),
            status: "running".to_string(),
            detail: "Indexing repositories for Multilingual E5 Base".to_string(),
            progress: Some(startools_lib::activity::ActivityProgressPayload {
                completed: 12,
                total: 100,
                label: "12 / 100".to_string(),
            }),
            severity: "info".to_string(),
            action: Some(startools_lib::activity::ActivityActionPayload {
                label: "Open settings".to_string(),
                target: "settings".to_string(),
                filter: None,
            }),
            updated_at_ts: Some(1_745_411_696),
        }],
        updated_at_ts: 1_745_411_700,
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(json["summary"]["active_count"], 2);
    assert_eq!(json["summary"]["failed_count"], 1);
    assert_eq!(json["summary"]["primary_label"], "Vector index 12 / 100");
    assert_eq!(json["summary"]["primary_progress"]["completed"], 12);
    assert_eq!(json["items"][0]["kind"], "embedding_index");
    assert_eq!(json["items"][0]["status"], "running");
    assert_eq!(json["items"][0]["action"]["target"], "settings");
    assert_eq!(json["updated_at_ts"], 1_745_411_700);
}
```

- [ ] **Step 2: Run test and verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests activity_center_payload_serializes_expected_keys -- --nocapture
```

Expected: fails because `startools_lib::activity` does not exist.

- [ ] **Step 3: Create payload structs**

Create `src-tauri/src/activity.rs`:

```rust
use serde::{Deserialize, Serialize};

use crate::{
    app_state::AppState,
    error::AppResult,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityCenterPayload {
    pub summary: ActivitySummaryPayload,
    pub items: Vec<ActivityItemPayload>,
    pub updated_at_ts: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivitySummaryPayload {
    pub active_count: i64,
    pub failed_count: i64,
    pub primary_label: Option<String>,
    pub primary_progress: Option<ActivityProgressPayload>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityItemPayload {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub status: String,
    pub detail: String,
    pub progress: Option<ActivityProgressPayload>,
    pub severity: String,
    pub action: Option<ActivityActionPayload>,
    pub updated_at_ts: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityProgressPayload {
    pub completed: i64,
    pub total: i64,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityActionPayload {
    pub label: String,
    pub target: String,
    pub filter: Option<String>,
}

pub async fn load_activity_center_payload_for_state(
    _state: &AppState,
) -> AppResult<ActivityCenterPayload> {
    Ok(ActivityCenterPayload {
        summary: ActivitySummaryPayload {
            active_count: 0,
            failed_count: 0,
            primary_label: None,
            primary_progress: None,
        },
        items: Vec::new(),
        updated_at_ts: chrono::Utc::now().timestamp(),
    })
}
```

Modify `src-tauri/src/lib.rs`:

```rust
pub mod activity;
```

- [ ] **Step 4: Add Tauri command wrapper**

Modify `src-tauri/src/commands.rs` imports:

```rust
use crate::activity::{load_activity_center_payload_for_state, ActivityCenterPayload};
```

Add command near `get_sync_center`:

```rust
#[tauri::command]
pub async fn get_activity_center(
    state: State<'_, AppState>,
) -> Result<ActivityCenterPayload, CommandError> {
    load_activity_center_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load activity center"))
}
```

Modify `src-tauri/src/lib.rs` `invoke_handler` list:

```rust
commands::get_activity_center,
```

- [ ] **Step 5: Run contract test**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests activity_center_payload_serializes_expected_keys -- --nocapture
```

Expected: passes.

- [ ] **Step 6: Commit**

```powershell
git add src-tauri/src/activity.rs src-tauri/src/lib.rs src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add activity center payload contract"
```

---

### Task 2: Backend Activity Aggregation and Embedding Waiting State

**Files:**

- Modify: `src-tauri/src/activity.rs`
- Modify: `src-tauri/src/storage/search.rs`
- Test: `src-tauri/tests/activity_center_tests.rs`
- Test: `src-tauri/tests/search_mapping_tests.rs`

- [ ] **Step 1: Write failing storage test for embedding dependency counts**

Add to `src-tauri/tests/search_mapping_tests.rs`:

```rust
#[tokio::test]
async fn embedding_dependency_counts_distinguish_ready_waiting_and_failed_repos() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("octo", "token").await.unwrap();

    let analyzed_id = db
        .upsert_repository(repository_input(account_id, 101, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(analyzed_id, &sample_output("Analyzed", 90))
        .await
        .unwrap();

    let waiting_id = db
        .upsert_repository(repository_input(account_id, 102, true))
        .await
        .unwrap();

    let embedded_id = db
        .upsert_repository(repository_input(account_id, 103, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(embedded_id, &sample_output("Embedded", 91))
        .await
        .unwrap();
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: embedded_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "hash".to_string(),
        status: RepoEmbeddingStatusKind::Embedded,
        error_message: None,
    })
    .await
    .unwrap();

    let failed_id = db
        .upsert_repository(repository_input(account_id, 104, true))
        .await
        .unwrap();
    db.upsert_repo_analysis(failed_id, &sample_output("Failed", 70))
        .await
        .unwrap();
    db.upsert_repo_embedding_status(RepoEmbeddingStatusInput {
        repo_id: failed_id,
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        embedding_text_hash: "old-hash".to_string(),
        status: RepoEmbeddingStatusKind::Failed,
        error_message: Some("embed failed".to_string()),
    })
    .await
    .unwrap();

    let counts = db
        .embedding_dependency_counts("local-fastembed", "intfloat/multilingual-e5-base")
        .await
        .unwrap();

    assert_eq!(counts.starred_total, 4);
    assert_eq!(counts.embedded_count, 1);
    assert_eq!(counts.ready_to_index_count, 2);
    assert_eq!(counts.waiting_for_analysis_count, 1);
    assert_eq!(counts.failed_count, 1);
    assert_eq!(waiting_id > 0, true);
}
```

If `repository_input` and `sample_output` helpers do not exist in `search_mapping_tests.rs`, add small local helpers matching existing test helper style in that file.

- [ ] **Step 2: Run storage test and verify it fails**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test search_mapping_tests embedding_dependency_counts_distinguish_ready_waiting_and_failed_repos -- --nocapture
```

Expected: fails because `embedding_dependency_counts` does not exist.

- [ ] **Step 3: Add storage count struct and query**

Modify `src-tauri/src/storage/search.rs` near other search structs:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbeddingDependencyCounts {
    pub starred_total: i64,
    pub embedded_count: i64,
    pub ready_to_index_count: i64,
    pub waiting_for_analysis_count: i64,
    pub failed_count: i64,
}
```

Add method in `impl Db`:

```rust
pub async fn embedding_dependency_counts(
    &self,
    provider: &str,
    model: &str,
) -> AppResult<EmbeddingDependencyCounts> {
    let row = sqlx::query_as::<_, (i64, i64, i64, i64, i64)>(
        r#"SELECT
            COUNT(*) AS starred_total,
            SUM(CASE WHEN s.status = 'embedded' THEN 1 ELSE 0 END) AS embedded_count,
            SUM(CASE
                WHEN a.repository_id IS NOT NULL
                 AND (s.repo_id IS NULL OR s.status IN ('pending', 'failed', 'stale'))
                THEN 1 ELSE 0 END
            ) AS ready_to_index_count,
            SUM(CASE WHEN a.repository_id IS NULL THEN 1 ELSE 0 END) AS waiting_for_analysis_count,
            SUM(CASE WHEN s.status = 'failed' THEN 1 ELSE 0 END) AS failed_count
        FROM repositories r
        LEFT JOIN repo_analyses a ON a.repository_id = r.id
        LEFT JOIN repo_embedding_status s
          ON s.repo_id = r.id
         AND s.embedding_provider = ?1
         AND s.embedding_model = ?2
        WHERE r.is_starred = 1"#,
    )
    .bind(provider)
    .bind(model)
    .fetch_one(self.pool())
    .await
    .map_err(|err| {
        AppError::Storage(format!(
            "load embedding dependency counts for {provider}:{model}: {err}"
        ))
    })?;

    Ok(EmbeddingDependencyCounts {
        starred_total: row.0,
        embedded_count: row.1,
        ready_to_index_count: row.2,
        waiting_for_analysis_count: row.3,
        failed_count: row.4,
    })
}
```

- [ ] **Step 4: Run storage test**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test search_mapping_tests embedding_dependency_counts_distinguish_ready_waiting_and_failed_repos -- --nocapture
```

Expected: passes.

- [ ] **Step 5: Write failing activity aggregation tests**

Create `src-tauri/tests/activity_center_tests.rs`:

```rust
use startools_lib::{
    activity::load_activity_center_payload_for_state,
    app_state::{AppState, MountedAccountState},
    storage::{
        search::{EmbeddingIndexJobInput, EmbeddingIndexJobStatus},
        Db, SettingsInput,
    },
};

async fn state_with_account(controller_db: Db, account_db: Db) -> AppState {
    AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(
            controller_db,
            1,
            account_db,
            "account.sqlite",
            "vectors",
        ),
    )
}

#[tokio::test]
async fn activity_center_reports_embedding_waiting_for_analysis() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    for github_id in [101, 102] {
        account_db.upsert_repository(test_repository_input(account_id, github_id)).await.unwrap();
    }
    account_db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 2,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    }).await.unwrap();

    let state = state_with_account(controller_db, account_db).await;
    let payload = load_activity_center_payload_for_state(&state).await.unwrap();

    let item = payload.items.iter().find(|item| item.kind == "embedding_index").unwrap();
    assert_eq!(item.status, "waiting");
    assert!(item.detail.contains("Waiting for repository analysis"));
    assert_eq!(item.progress.as_ref().unwrap().completed, 0);
    assert_eq!(item.progress.as_ref().unwrap().total, 2);
}
```

Add a `test_repository_input` helper copied from existing repository tests, with `is_starred: true`.

- [ ] **Step 6: Implement activity aggregation**

Replace the stub in `src-tauri/src/activity.rs` with aggregation helpers:

```rust
pub async fn load_activity_center_payload_for_state(
    state: &AppState,
) -> AppResult<ActivityCenterPayload> {
    let Some(account) = state.mounted_account() else {
        return Ok(empty_activity_center());
    };

    let mut items = Vec::new();
    append_sync_item(state, &account.db, &mut items).await?;
    append_task_item(&account.db, &mut items).await?;
    append_embedding_index_item(state, &account.db, &mut items).await?;

    items.sort_by_key(activity_sort_key);

    let active_count = items
        .iter()
        .filter(|item| matches!(item.status.as_str(), "pending" | "running" | "waiting"))
        .count() as i64;
    let failed_count = items
        .iter()
        .filter(|item| item.status == "failed")
        .count() as i64;
    let primary = items.first();

    Ok(ActivityCenterPayload {
        summary: ActivitySummaryPayload {
            active_count,
            failed_count,
            primary_label: primary.map(|item| item.title.clone()),
            primary_progress: primary.and_then(|item| item.progress.clone()),
        },
        items,
        updated_at_ts: chrono::Utc::now().timestamp(),
    })
}

fn empty_activity_center() -> ActivityCenterPayload {
    ActivityCenterPayload {
        summary: ActivitySummaryPayload {
            active_count: 0,
            failed_count: 0,
            primary_label: None,
            primary_progress: None,
        },
        items: Vec::new(),
        updated_at_ts: chrono::Utc::now().timestamp(),
    }
}
```

Implement helper logic:

```rust
async fn append_embedding_index_item(
    state: &AppState,
    db: &Db,
    items: &mut Vec<ActivityItemPayload>,
) -> AppResult<()> {
    let Some(settings) = state.controller_db.get_settings().await? else {
        return Ok(());
    };
    let Some(provider) = settings.embedding_provider.as_deref().filter(|value| !value.trim().is_empty()) else {
        return Ok(());
    };
    let Some(model) = settings.embedding_model.as_deref().filter(|value| !value.trim().is_empty()) else {
        return Ok(());
    };

    let job = db.embedding_index_job_for_model(provider, model).await?;
    let counts = db.embedding_dependency_counts(provider, model).await?;
    let pending_tasks = db
        .has_pending_or_running_vector_index_tasks(provider, model)
        .await?;
    let completed = job.as_ref().map(|job| job.completed_count).unwrap_or(counts.embedded_count);
    let total = job.as_ref().map(|job| job.total_count).unwrap_or(counts.starred_total);

    let (status, severity, detail) = if job.as_ref().is_some_and(|job| job.status.as_str() == "failed")
        || counts.failed_count > 0
    {
        (
            "failed",
            "error",
            format!("{} repositories failed while building the vector index.", counts.failed_count),
        )
    } else if pending_tasks {
        (
            "running",
            "info",
            format!("Indexing repositories for {model}."),
        )
    } else if counts.waiting_for_analysis_count > 0 && counts.ready_to_index_count == 0 {
        (
            "waiting",
            "warning",
            format!(
                "Waiting for repository analysis. {} repositories will be indexed automatically as analysis finishes.",
                counts.waiting_for_analysis_count
            ),
        )
    } else if job.as_ref().is_some_and(|job| job.status.as_str() == "completed") {
        ("completed", "success", format!("Vector index is ready for {model}."))
    } else {
        ("pending", "info", format!("Vector index is queued for {model}."))
    };

    items.push(ActivityItemPayload {
        id: format!("embedding-index:{provider}:{model}"),
        kind: "embedding_index".to_string(),
        title: "Vector index".to_string(),
        status: status.to_string(),
        detail,
        progress: Some(ActivityProgressPayload {
            completed,
            total,
            label: format!("{completed} / {total}"),
        }),
        severity: severity.to_string(),
        action: Some(ActivityActionPayload {
            label: "Open settings".to_string(),
            target: "settings".to_string(),
            filter: None,
        }),
        updated_at_ts: None,
    });

    Ok(())
}
```

Use existing `task_center_overview_counts`, `sync_center_snapshot_for_account`, and existing payload fields for sync/task items. Keep labels in English on backend; frontend can translate generic kind/status labels later.

- [ ] **Step 7: Run activity tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test activity_center_tests -- --nocapture
cargo test --manifest-path src-tauri/Cargo.toml --test search_mapping_tests embedding_dependency_counts_distinguish_ready_waiting_and_failed_repos -- --nocapture
```

Expected: both pass.

- [ ] **Step 8: Commit**

```powershell
git add src-tauri/src/activity.rs src-tauri/src/storage/search.rs src-tauri/tests/activity_center_tests.rs src-tauri/tests/search_mapping_tests.rs
git commit -m "feat: aggregate background activity state"
```

---

### Task 3: Frontend Types, API, and Fixtures

**Files:**

- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/App.test.tsx`

- [ ] **Step 1: Add frontend activity types**

Modify `frontend/src/types.ts` after `TaskCenterPayload`:

```ts
export type ActivityStatus = "idle" | "pending" | "running" | "waiting" | "completed" | "failed";
export type ActivityKind = "sync" | "analysis" | "embedding_index" | "model_download";
export type ActivitySeverity = "info" | "success" | "warning" | "error";
export type ActivityActionTarget = "sync_center" | "task_center" | "settings";

export interface ActivityProgress {
  completed: number;
  total: number;
  label: string;
}

export interface ActivityAction {
  label: string;
  target: ActivityActionTarget;
  filter: string | null;
}

export interface ActivityItem {
  id: string;
  kind: ActivityKind;
  title: string;
  status: ActivityStatus;
  detail: string;
  progress: ActivityProgress | null;
  severity: ActivitySeverity;
  action: ActivityAction | null;
  updated_at_ts: number | null;
}

export interface ActivitySummary {
  active_count: number;
  failed_count: number;
  primary_label: string | null;
  primary_progress: ActivityProgress | null;
}

export interface ActivityCenterPayload {
  summary: ActivitySummary;
  items: ActivityItem[];
  updated_at_ts: number;
}
```

- [ ] **Step 2: Add API client**

Modify `frontend/src/lib/api.ts` imports:

```ts
ActivityCenterPayload,
```

Add function:

```ts
export function getActivityCenter(): Promise<ActivityCenterPayload> {
  return invoke<ActivityCenterPayload>("get_activity_center");
}
```

- [ ] **Step 3: Update `App.test.tsx` API mock**

Modify `frontend/src/App.test.tsx` mock object:

```ts
getActivityCenter: vi.fn(),
```

Add fixture:

```ts
const emptyActivityCenterPayload: ActivityCenterPayload = {
  summary: {
    active_count: 0,
    failed_count: 0,
    primary_label: null,
    primary_progress: null,
  },
  items: [],
  updated_at_ts: 1_745_366_400,
};
```

In `beforeEach`, add:

```ts
apiMocks.getActivityCenter.mockResolvedValue(emptyActivityCenterPayload);
```

- [ ] **Step 4: Run typecheck through build**

Run:

```powershell
npm --prefix frontend run build
```

Expected: passes after later App integration is not yet added; if unused imports fail lint, keep types imported only where used.

- [ ] **Step 5: Commit**

```powershell
git add frontend/src/types.ts frontend/src/lib/api.ts frontend/src/App.test.tsx
git commit -m "feat: add frontend activity center contract"
```

---

### Task 4: Activity Indicator Component

**Files:**

- Create: `frontend/src/components/ActivityIndicator.tsx`
- Test: `frontend/src/__tests__/activity-indicator.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write component tests**

Create `frontend/src/__tests__/activity-indicator.test.tsx`:

```tsx
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ActivityIndicator } from "../components/ActivityIndicator";
import i18n from "../i18n";
import type { ActivityCenterPayload } from "../types";

const payload: ActivityCenterPayload = {
  summary: {
    active_count: 2,
    failed_count: 1,
    primary_label: "Vector index",
    primary_progress: { completed: 0, total: 706, label: "0 / 706" },
  },
  items: [
    {
      id: "embedding-index",
      kind: "embedding_index",
      title: "Vector index",
      status: "waiting",
      detail: "Waiting for repository analysis. 706 repositories will be indexed automatically as analysis finishes.",
      progress: { completed: 0, total: 706, label: "0 / 706" },
      severity: "warning",
      action: { label: "Open settings", target: "settings", filter: null },
      updated_at_ts: null,
    },
  ],
  updated_at_ts: 1_745_411_700,
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => cleanup());

test("renders active and failed counts with primary progress", () => {
  render(<ActivityIndicator payload={payload} onOpenActivityCenter={vi.fn()} />);

  expect(screen.getByRole("button", { name: /background activity/i })).toBeInTheDocument();
  expect(screen.getByText("2 active")).toBeInTheDocument();
  expect(screen.getByText("1 failed")).toBeInTheDocument();
  expect(screen.getByText("Vector index")).toBeInTheDocument();
  expect(screen.getByText("0 / 706")).toBeInTheDocument();
});

test("opens activity drawer from indicator", async () => {
  const user = userEvent.setup();
  const onOpenActivityCenter = vi.fn();
  render(<ActivityIndicator payload={payload} onOpenActivityCenter={onOpenActivityCenter} />);

  await user.click(screen.getByRole("button", { name: /background activity/i }));

  expect(onOpenActivityCenter).toHaveBeenCalledTimes(1);
});
```

- [ ] **Step 2: Run test and verify it fails**

Run:

```powershell
npm --prefix frontend run test -- activity-indicator
```

Expected: fails because component does not exist.

- [ ] **Step 3: Implement component**

Create `frontend/src/components/ActivityIndicator.tsx`:

```tsx
import { Activity, AlertTriangle } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { ActivityCenterPayload } from "../types";

interface ActivityIndicatorProps {
  payload: ActivityCenterPayload | null;
  onOpenActivityCenter: () => void;
}

export function ActivityIndicator({ payload, onOpenActivityCenter }: ActivityIndicatorProps) {
  const { t } = useTranslation();
  const activeCount = payload?.summary.active_count ?? 0;
  const failedCount = payload?.summary.failed_count ?? 0;
  const primaryLabel = payload?.summary.primary_label ?? t("activity.idle");
  const primaryProgress = payload?.summary.primary_progress;
  const hasAttention = activeCount > 0 || failedCount > 0;

  return (
    <button
      aria-label={t("activity.open")}
      className={`grid min-h-9 min-w-[13rem] gap-1 rounded-md border px-3 py-2 text-left text-xs transition-colors hover:bg-background/80 ${
        failedCount > 0 ? "border-red-300 bg-red-50 text-red-700" : "bg-background/70"
      }`}
      onClick={onOpenActivityCenter}
      type="button"
    >
      <span className="flex items-center justify-between gap-2">
        <span className="inline-flex min-w-0 items-center gap-1.5">
          {failedCount > 0 ? <AlertTriangle className="h-3.5 w-3.5" /> : <Activity className="h-3.5 w-3.5" />}
          <span className="truncate font-medium">{primaryLabel}</span>
        </span>
        <span className="shrink-0 text-muted-foreground">
          {hasAttention ? t("activity.counts", { active: activeCount, failed: failedCount }) : t("activity.none")}
        </span>
      </span>
      {primaryProgress ? (
        <span className="grid gap-1">
          <span className="text-muted-foreground">{primaryProgress.label}</span>
          <span className="h-1.5 rounded-full bg-muted">
            <span
              className="block h-1.5 rounded-full bg-primary"
              style={{
                width: `${Math.min(100, Math.floor((primaryProgress.completed / Math.max(primaryProgress.total, 1)) * 100))}%`,
              }}
            />
          </span>
        </span>
      ) : null}
    </button>
  );
}
```

- [ ] **Step 4: Add i18n keys**

Modify `frontend/src/i18n/resources.ts`:

```ts
const enActivity = ((resources.en.translation as Record<string, unknown>)["activity"] = {}) as Record<string, unknown>;
enActivity["open"] = "Open background activity";
enActivity["idle"] = "No background activity";
enActivity["none"] = "Idle";
enActivity["counts"] = "{{active}} active · {{failed}} failed";

const zhActivity = ((resources["zh-CN"].translation as Record<string, unknown>)["activity"] = {}) as Record<string, unknown>;
zhActivity["open"] = "\u6253\u5f00\u540e\u53f0\u6d3b\u52a8";
zhActivity["idle"] = "\u6682\u65e0\u540e\u53f0\u6d3b\u52a8";
zhActivity["none"] = "\u7a7a\u95f2";
zhActivity["counts"] = "{{active}} \u4e2a\u6d3b\u52a8 \u00b7 {{failed}} \u4e2a\u5931\u8d25";
```

- [ ] **Step 5: Run test**

Run:

```powershell
npm --prefix frontend run test -- activity-indicator
```

Expected: passes.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/components/ActivityIndicator.tsx frontend/src/__tests__/activity-indicator.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: add activity indicator"
```

---

### Task 5: Activity Drawer Component

**Files:**

- Create: `frontend/src/components/ActivityDrawer.tsx`
- Test: `frontend/src/__tests__/activity-drawer.test.tsx`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write drawer tests**

Create `frontend/src/__tests__/activity-drawer.test.tsx`:

```tsx
import { cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { ActivityDrawer } from "../components/ActivityDrawer";
import i18n from "../i18n";
import type { ActivityCenterPayload } from "../types";

const payload: ActivityCenterPayload = {
  summary: { active_count: 1, failed_count: 0, primary_label: "Vector index", primary_progress: null },
  items: [
    {
      id: "embedding-index",
      kind: "embedding_index",
      title: "Vector index",
      status: "waiting",
      detail: "Waiting for repository analysis. 706 repositories will be indexed automatically as analysis finishes.",
      progress: { completed: 0, total: 706, label: "0 / 706" },
      severity: "warning",
      action: { label: "Open settings", target: "settings", filter: null },
      updated_at_ts: null,
    },
    {
      id: "analysis",
      kind: "analysis",
      title: "Repository analysis",
      status: "running",
      detail: "2 running, 34 pending",
      progress: null,
      severity: "info",
      action: { label: "Open task center", target: "task_center", filter: "running" },
      updated_at_ts: 1_745_411_700,
    },
  ],
  updated_at_ts: 1_745_411_700,
};

beforeEach(async () => {
  await i18n.changeLanguage("en");
});

afterEach(() => cleanup());

test("renders waiting explanation and action buttons", async () => {
  const user = userEvent.setup();
  const onNavigate = vi.fn();
  const onClose = vi.fn();

  render(
    <ActivityDrawer
      open
      payload={payload}
      onClose={onClose}
      onNavigate={onNavigate}
    />,
  );

  expect(screen.getByRole("dialog", { name: /background activity/i })).toBeInTheDocument();
  expect(screen.getByText("Vector index")).toBeInTheDocument();
  expect(screen.getByText(/Waiting for repository analysis/i)).toBeInTheDocument();
  expect(screen.getByText("0 / 706")).toBeInTheDocument();

  await user.click(screen.getByRole("button", { name: "Open task center" }));
  expect(onNavigate).toHaveBeenCalledWith("task_center", "running");
});

test("does not render when closed", () => {
  render(<ActivityDrawer open={false} payload={payload} onClose={vi.fn()} onNavigate={vi.fn()} />);
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});
```

- [ ] **Step 2: Run test and verify it fails**

Run:

```powershell
npm --prefix frontend run test -- activity-drawer
```

Expected: fails because component does not exist.

- [ ] **Step 3: Implement drawer**

Create `frontend/src/components/ActivityDrawer.tsx`:

```tsx
import { X } from "lucide-react";
import { useTranslation } from "react-i18next";

import type { ActivityActionTarget, ActivityCenterPayload, ActivityItem } from "../types";

interface ActivityDrawerProps {
  open: boolean;
  payload: ActivityCenterPayload | null;
  onClose: () => void;
  onNavigate: (target: ActivityActionTarget, filter: string | null) => void;
}

export function ActivityDrawer({ open, payload, onClose, onNavigate }: ActivityDrawerProps) {
  const { t } = useTranslation();

  if (!open) {
    return null;
  }

  return (
    <aside
      aria-label={t("activity.drawerTitle")}
      className="fixed inset-y-0 right-0 z-40 grid w-full max-w-md grid-rows-[auto_1fr] border-l bg-background shadow-2xl"
      role="dialog"
    >
      <header className="flex items-center justify-between border-b px-4 py-3">
        <div>
          <h2 className="text-base font-semibold">{t("activity.drawerTitle")}</h2>
          <p className="text-xs text-muted-foreground">
            {payload ? t("activity.updated", { timestamp: payload.updated_at_ts }) : t("activity.loading")}
          </p>
        </div>
        <button className="rounded-md border px-2 py-1 text-sm" onClick={onClose} type="button">
          <X className="h-4 w-4" />
          <span className="sr-only">{t("activity.close")}</span>
        </button>
      </header>

      <div className="overflow-y-auto p-4">
        {payload && payload.items.length > 0 ? (
          <div className="grid gap-3">
            {payload.items.map((item) => (
              <ActivityCard key={item.id} item={item} onNavigate={onNavigate} />
            ))}
          </div>
        ) : (
          <p className="rounded-md border border-dashed p-4 text-sm text-muted-foreground">
            {t("activity.empty")}
          </p>
        )}
      </div>
    </aside>
  );
}

function ActivityCard({
  item,
  onNavigate,
}: {
  item: ActivityItem;
  onNavigate: (target: ActivityActionTarget, filter: string | null) => void;
}) {
  const { t } = useTranslation();
  return (
    <article className="grid gap-2 rounded-md border bg-card p-3 text-sm">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h3 className="font-semibold">{item.title}</h3>
          <p className="mt-1 text-xs text-muted-foreground">
            {t(`activity.status.${item.status}`, { defaultValue: item.status })}
          </p>
        </div>
        <span className={`rounded-full border px-2 py-0.5 text-xs ${severityClassName(item.severity)}`}>
          {t(`activity.kind.${item.kind}`, { defaultValue: item.kind })}
        </span>
      </div>
      <p className="text-sm text-muted-foreground">{item.detail}</p>
      {item.progress ? (
        <div className="grid gap-1">
          <div className="flex justify-between text-xs text-muted-foreground">
            <span>{item.progress.label}</span>
            <span>{Math.floor((item.progress.completed / Math.max(item.progress.total, 1)) * 100)}%</span>
          </div>
          <div className="h-1.5 rounded-full bg-muted">
            <div
              className="h-1.5 rounded-full bg-primary"
              style={{
                width: `${Math.min(100, Math.floor((item.progress.completed / Math.max(item.progress.total, 1)) * 100))}%`,
              }}
            />
          </div>
        </div>
      ) : null}
      {item.action ? (
        <button
          className="justify-self-start rounded-md border px-3 py-1.5 text-sm hover:bg-muted"
          onClick={() => onNavigate(item.action!.target, item.action!.filter)}
          type="button"
        >
          {item.action.label}
        </button>
      ) : null}
    </article>
  );
}

function severityClassName(severity: ActivityItem["severity"]) {
  if (severity === "error") return "border-red-300 bg-red-50 text-red-700";
  if (severity === "warning") return "border-amber-300 bg-amber-50 text-amber-700";
  if (severity === "success") return "border-emerald-300 bg-emerald-50 text-emerald-700";
  return "border-muted-foreground/20 bg-muted/40 text-muted-foreground";
}
```

- [ ] **Step 4: Add i18n keys**

Modify `frontend/src/i18n/resources.ts` activity overrides:

```ts
enActivity["drawerTitle"] = "Background activity";
enActivity["close"] = "Close background activity";
enActivity["loading"] = "Loading activity";
enActivity["empty"] = "No background work is running.";
enActivity["updated"] = "Updated {{timestamp}}";
enActivity["status"] = {
  idle: "Idle",
  pending: "Pending",
  running: "Running",
  waiting: "Waiting",
  completed: "Completed",
  failed: "Failed",
};
enActivity["kind"] = {
  sync: "Sync",
  analysis: "Analysis",
  embedding_index: "Vector index",
  model_download: "Model download",
};

zhActivity["drawerTitle"] = "\u540e\u53f0\u6d3b\u52a8";
zhActivity["close"] = "\u5173\u95ed\u540e\u53f0\u6d3b\u52a8";
zhActivity["loading"] = "\u6b63\u5728\u52a0\u8f7d\u6d3b\u52a8";
zhActivity["empty"] = "\u5f53\u524d\u6ca1\u6709\u6b63\u5728\u8fd0\u884c\u7684\u540e\u53f0\u4efb\u52a1\u3002";
zhActivity["updated"] = "\u66f4\u65b0\u4e8e {{timestamp}}";
zhActivity["status"] = {
  idle: "\u7a7a\u95f2",
  pending: "\u7b49\u5f85",
  running: "\u8fd0\u884c\u4e2d",
  waiting: "\u7b49\u5f85\u4f9d\u8d56",
  completed: "\u5b8c\u6210",
  failed: "\u5931\u8d25",
};
zhActivity["kind"] = {
  sync: "\u540c\u6b65",
  analysis: "\u5206\u6790",
  embedding_index: "\u5411\u91cf\u7d22\u5f15",
  model_download: "\u6a21\u578b\u4e0b\u8f7d",
};
```

- [ ] **Step 5: Run drawer tests**

Run:

```powershell
npm --prefix frontend run test -- activity-drawer
```

Expected: passes.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/components/ActivityDrawer.tsx frontend/src/__tests__/activity-drawer.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: add activity drawer"
```

---

### Task 6: Wire Activity UI into App

**Files:**

- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/App.test.tsx`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] **Step 1: Write App test for polling and drawer navigation**

Add to `frontend/src/App.test.tsx`:

```tsx
it("shows activity indicator and opens activity drawer", async () => {
  const user = userEvent.setup();
  apiMocks.getSettings.mockResolvedValue(connectedSettings);
  apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
  apiMocks.getActivityCenter.mockResolvedValue({
    summary: {
      active_count: 1,
      failed_count: 0,
      primary_label: "Vector index",
      primary_progress: { completed: 0, total: 706, label: "0 / 706" },
    },
    items: [
      {
        id: "embedding-index",
        kind: "embedding_index",
        title: "Vector index",
        status: "waiting",
        detail: "Waiting for repository analysis. 706 repositories will be indexed automatically as analysis finishes.",
        progress: { completed: 0, total: 706, label: "0 / 706" },
        severity: "warning",
        action: { label: "Open settings", target: "settings", filter: null },
        updated_at_ts: null,
      },
    ],
    updated_at_ts: 1_745_411_700,
  });

  render(<App />);

  expect(await screen.findByRole("button", { name: /background activity/i })).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: /background activity/i }));

  expect(screen.getByRole("dialog", { name: /background activity/i })).toBeInTheDocument();
  expect(screen.getByText(/Waiting for repository analysis/i)).toBeInTheDocument();
});
```

- [ ] **Step 2: Run App test and verify it fails**

Run:

```powershell
npm --prefix frontend run test -- App.test
```

Expected: fails because activity UI is not wired.

- [ ] **Step 3: Extend `WorkspaceToolbarStatus` props**

Modify `frontend/src/components/WorkspaceToolbarStatus.tsx` imports:

```tsx
import { ActivityIndicator } from "./ActivityIndicator";
import type { ActivityCenterPayload } from "../types";
```

Add props:

```tsx
activityPayload: ActivityCenterPayload | null;
onOpenActivityCenter: () => void;
```

Render in the action button row before Task Center:

```tsx
<ActivityIndicator
  payload={activityPayload}
  onOpenActivityCenter={onOpenActivityCenter}
/>
```

- [ ] **Step 4: Wire `App.tsx` state and polling**

Modify imports:

```tsx
import { ActivityDrawer } from "./components/ActivityDrawer";
import { getActivityCenter } from "./lib/api";
import type { ActivityActionTarget, ActivityCenterPayload } from "./types";
```

Add state:

```tsx
const [activityPayload, setActivityPayload] = useState<ActivityCenterPayload | null>(null);
const [isActivityDrawerOpen, setIsActivityDrawerOpen] = useState(false);
```

Add refresh function:

```tsx
const refreshActivityCenter = useCallback(async () => {
  if (!tauriRuntime) {
    setActivityPayload(null);
    return null;
  }

  const payload = await getActivityCenter();
  setActivityPayload(payload);
  return payload;
}, [tauriRuntime]);
```

Add polling effect:

```tsx
useEffect(() => {
  if (!tauriRuntime) {
    setActivityPayload(null);
    return;
  }

  let cancelled = false;
  let timeoutId: number | null = null;

  async function poll() {
    try {
      const payload = await getActivityCenter();
      if (cancelled) return;
      setActivityPayload(payload);
      const hasActiveWork = payload.summary.active_count > 0 || payload.summary.failed_count > 0;
      timeoutId = window.setTimeout(poll, hasActiveWork ? 2000 : 12000);
    } catch {
      if (!cancelled) {
        timeoutId = window.setTimeout(poll, 12000);
      }
    }
  }

  void poll();

  return () => {
    cancelled = true;
    if (timeoutId !== null) {
      window.clearTimeout(timeoutId);
    }
  };
}, [tauriRuntime]);
```

Add navigation handler:

```tsx
function handleActivityNavigate(target: ActivityActionTarget, filter: string | null) {
  setIsActivityDrawerOpen(false);
  if (target === "sync_center") {
    setActiveView("sync");
    return;
  }
  if (target === "task_center") {
    setTaskCenterFilter(filter === "running" || filter === "failed" ? filter : "all");
    setActiveView("tasks");
    return;
  }
  if (target === "settings") {
    setActiveView("settings");
  }
}
```

Pass props to `WorkspaceToolbarStatus`:

```tsx
activityPayload={activityPayload}
onOpenActivityCenter={() => setIsActivityDrawerOpen(true)}
```

Render drawer near the end of `App`:

```tsx
<ActivityDrawer
  open={isActivityDrawerOpen}
  payload={activityPayload}
  onClose={() => setIsActivityDrawerOpen(false)}
  onNavigate={handleActivityNavigate}
/>
```

After actions that create work, call `void refreshActivityCenter()`:

- After `requestGitHubStarSync`.
- After `syncGitHubStars`.
- After `saveSettings`.
- After `installLocalEmbeddingModel`.
- After `analyzeRepository`.

- [ ] **Step 5: Add Settings link**

Modify `SettingsPageProps`:

```tsx
onOpenActivityCenter?: () => void;
```

Near vector index status messages, add:

```tsx
{onOpenActivityCenter && (vectorIndexBuilding || vectorIndexMissing || vectorIndexFailed) ? (
  <button className={buttonClassName} onClick={onOpenActivityCenter} type="button">
    {t("settings.openActivityCenter")}
  </button>
) : null}
```

Add i18n:

```ts
enSettings["openActivityCenter"] = "Open activity center";
zhSettings["openActivityCenter"] = "\u6253\u5f00\u6d3b\u52a8\u4e2d\u5fc3";
```

- [ ] **Step 6: Run frontend tests**

Run:

```powershell
npm --prefix frontend run test -- App.test settings-page activity-indicator activity-drawer
```

Expected: passes.

- [ ] **Step 7: Commit**

```powershell
git add frontend/src/App.tsx frontend/src/components/WorkspaceToolbarStatus.tsx frontend/src/components/SettingsPage.tsx frontend/src/App.test.tsx frontend/src/__tests__/settings-page.test.tsx frontend/src/i18n/resources.ts
git commit -m "feat: wire activity center into workspace"
```

---

### Task 7: Final Verification and Documentation Update

**Files:**

- Modify: `docs/superpowers/specs/2026-04-28-background-activity-feedback-design.md` only if implementation intentionally differs.

- [ ] **Step 1: Run backend focused tests**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test activity_center_tests -- --nocapture
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests activity_center_payload_serializes_expected_keys -- --nocapture
cargo test --manifest-path src-tauri/Cargo.toml --test search_mapping_tests embedding_dependency_counts_distinguish_ready_waiting_and_failed_repos -- --nocapture
```

Expected: all pass.

- [ ] **Step 2: Run frontend tests**

Run:

```powershell
npm --prefix frontend run test -- activity-indicator activity-drawer settings-page App.test
```

Expected: all pass.

- [ ] **Step 3: Run frontend build**

Run:

```powershell
npm --prefix frontend run build
```

Expected: `tsc -b && vite build` succeeds.

- [ ] **Step 4: Run broader regression if system resources allow**

Run:

```powershell
npm --prefix frontend run test
cargo test --manifest-path src-tauri/Cargo.toml --target-dir src-tauri/target-activity-center -j 1
```

Expected: all pass. If Windows reports `os error 1455` page-file exhaustion, stop lingering `cargo`/`rustc` processes and record that the focused suites passed.

- [ ] **Step 5: Manual dev smoke**

Run:

```powershell
npm run dev
```

Manual checks:

- Right-top activity indicator appears after app loads.
- Switching embedding model shows activity item.
- Activity drawer explains waiting state when index is `0 / N` because analysis is missing.
- Task Center and Sync Center links navigate correctly.
- AI Finder remains usable in basic mode while vector index is missing or waiting.

- [ ] **Step 6: Commit final doc/test adjustments**

Only if there are changes:

```powershell
git add docs/superpowers/specs/2026-04-28-background-activity-feedback-design.md
git commit -m "docs: update activity feedback implementation notes"
```

---

## Plan Self-Review

Spec coverage:

- Global activity view: Task 4, Task 5, Task 6.
- Dependency explanation for `0 / N`: Task 2 and Task 5.
- Settings as configuration page: Task 6.
- Existing task/sync pages preserved: Task 5 and Task 6 action targets.
- Avoid search blocking: retained from previous fix and covered in Task 7 manual smoke.
- Polling first, events later: Task 6.

Scope check:

- This plan does not implement the full Job/Event backend. It creates the Activity aggregation layer first, which is the agreed lower-risk first phase.

Type consistency:

- Backend payload names map directly to frontend types.
- Action targets are limited to `sync_center`, `task_center`, and `settings`.
- Activity statuses match the design: `idle`, `pending`, `running`, `waiting`, `completed`, `failed`.
