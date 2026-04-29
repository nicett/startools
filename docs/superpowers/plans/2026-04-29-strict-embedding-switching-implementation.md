# Strict Embedding Switching Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make embedding model switching strict and observable: desired model changes build a separate index, active search keeps using the last ready index, and AI search is disabled with a clear reason when no ready active index exists.

**Architecture:** SQLite remains the source of truth for repositories, analysis results, desired model, active model, and index/job status. LanceDB remains a rebuildable cache scoped by embedding provider/model. The backend exposes a single readiness payload so settings, search, toolbar, and activity drawer show the same desired-vs-active state.

**Tech Stack:** Rust/Tauri commands, SQLx-backed SQLite storage, LanceDB vector stores, React + TypeScript, Vitest, Cargo tests.

---

## File Structure

- Modify `src-tauri/src/commands.rs`: add `EmbeddingSearchPayload`, compute desired/active index readiness, include it in `SettingsPayload`, and gate `run_ai_finder_command_payload_for_state`.
- Modify `src-tauri/src/activity.rs`: add an optional embedding summary to `ActivityCenterPayload` and keep failed repository-analysis tasks from making the toolbar permanently red when there are no active items.
- Modify `src-tauri/src/lib.rs` and `src-tauri/src/tasks/runner.rs`: reuse the same strict promotion helper logic so startup recovery and task completion only promote completed desired indexes.
- Modify `src-tauri/tests/command_contract_tests.rs`: cover serialized contract, desired-vs-active readiness, and AI search gate behavior.
- Modify `src-tauri/tests/activity_center_tests.rs`: cover embedding summary and no-idle-failure-toolbar behavior.
- Modify `src-tauri/tests/task_runner_tests.rs`: cover no promotion when the completed job no longer matches desired model.
- Modify `frontend/src/types.ts`: add `EmbeddingSearchPayload`, `EmbeddingSearchUnavailableReason`, and activity embedding summary types.
- Modify `frontend/src/components/AiFinderPanel.tsx`: disable semantic AI search when backend says active search is unavailable and show the reason.
- Modify `frontend/src/components/SettingsPage.tsx`: show selected model, active search model, desired index progress, active index state, and allow changing desired model while the target index is building.
- Modify `frontend/src/components/ActivityDrawer.tsx`: render a pinned embedding-search section above generic activity items.
- Modify `frontend/src/components/ActivityIndicator.tsx` and `frontend/src/components/WorkspaceToolbarStatus.tsx`: hide the compact activity indicator when there are no active or attention-worthy background activities.
- Modify `frontend/src/App.tsx`: pass the new readiness payload to the finder/settings components.
- Modify `frontend/src/i18n/resources.ts`: add Chinese and English labels for readiness states and reasons.
- Modify frontend tests in `frontend/src/__tests__/settings-page.test.tsx`, `frontend/src/__tests__/activity-drawer.test.tsx`, `frontend/src/__tests__/activity-indicator.test.tsx`, and `frontend/src/App.test.tsx`.

---

### Task 1: Backend Settings Readiness Contract

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing serialization contract test**

Add this test near the existing `settings_payload_serializes_expected_keys` tests in `src-tauri/tests/command_contract_tests.rs`.

```rust
#[test]
fn settings_payload_serializes_embedding_search_contract() {
    let payload = startools_lib::commands::SettingsPayload {
        github_configured: true,
        chat_provider: Some("openai-compatible".to_string()),
        chat_model: Some("qwen".to_string()),
        chat_api_key: None,
        chat_configured: true,
        chat_base_url: None,
        embedding_provider: Some("local-fastembed".to_string()),
        embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
        embedding_configured: true,
        local_embedding_ready: true,
        embedding_base_url: None,
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
        local_credentials_notice: "local".to_string(),
        storage_usage: startools_lib::commands::StorageUsagePayload::empty(),
        vector_index: startools_lib::commands::VectorIndexPayload {
            status: "running".to_string(),
            embedding_provider: Some("local-fastembed".to_string()),
            embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
            indexed_repositories: 3,
            total_repositories: 10,
            last_error: None,
        },
        embedding_search: startools_lib::commands::EmbeddingSearchPayload {
            desired_provider: Some("local-fastembed".to_string()),
            desired_model: Some("intfloat/multilingual-e5-base".to_string()),
            active_provider: Some("local-fastembed".to_string()),
            active_model: Some("intfloat/multilingual-e5-small".to_string()),
            desired_index: startools_lib::commands::VectorIndexPayload {
                status: "running".to_string(),
                embedding_provider: Some("local-fastembed".to_string()),
                embedding_model: Some("intfloat/multilingual-e5-base".to_string()),
                indexed_repositories: 3,
                total_repositories: 10,
                last_error: None,
            },
            active_index: startools_lib::commands::VectorIndexPayload {
                status: "completed".to_string(),
                embedding_provider: Some("local-fastembed".to_string()),
                embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
                indexed_repositories: 10,
                total_repositories: 10,
                last_error: None,
            },
            active_search_available: true,
            search_provider: Some("local-fastembed".to_string()),
            search_model: Some("intfloat/multilingual-e5-small".to_string()),
            search_unavailable_reason: None,
            pending_promotion: true,
        },
    };

    let json = serde_json::to_value(payload).unwrap();

    assert_eq!(
        json["embedding_search"]["desired_model"],
        "intfloat/multilingual-e5-base"
    );
    assert_eq!(
        json["embedding_search"]["active_model"],
        "intfloat/multilingual-e5-small"
    );
    assert_eq!(json["embedding_search"]["active_search_available"], true);
    assert_eq!(json["embedding_search"]["pending_promotion"], true);
}
```

- [ ] **Step 2: Run the failing test**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-strict-switching'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 settings_payload_serializes_embedding_search_contract
```

Expected: fail because `SettingsPayload` has no `embedding_search` field and `EmbeddingSearchPayload` does not exist.

- [ ] **Step 3: Add the payload types and default**

In `src-tauri/src/commands.rs`, add this public struct after `VectorIndexPayload`.

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmbeddingSearchPayload {
    pub desired_provider: Option<String>,
    pub desired_model: Option<String>,
    pub active_provider: Option<String>,
    pub active_model: Option<String>,
    pub desired_index: VectorIndexPayload,
    pub active_index: VectorIndexPayload,
    pub active_search_available: bool,
    pub search_provider: Option<String>,
    pub search_model: Option<String>,
    pub search_unavailable_reason: Option<String>,
    pub pending_promotion: bool,
}
```

Add `pub embedding_search: EmbeddingSearchPayload,` to `SettingsPayload`.

Add this helper after `impl VectorIndexPayload`.

```rust
impl EmbeddingSearchPayload {
    fn empty() -> Self {
        Self {
            desired_provider: None,
            desired_model: None,
            active_provider: None,
            active_model: None,
            desired_index: VectorIndexPayload::missing(None, None),
            active_index: VectorIndexPayload::missing(None, None),
            active_search_available: false,
            search_provider: None,
            search_model: None,
            search_unavailable_reason: Some("no_active_embedding_model".to_string()),
            pending_promotion: false,
        }
    }
}
```

Update `SettingsPayload::empty()` with:

```rust
embedding_search: EmbeddingSearchPayload::empty(),
```

- [ ] **Step 4: Compute readiness from settings**

In `src-tauri/src/commands.rs`, add this helper after `vector_index_payload_for_settings`.

```rust
async fn embedding_search_payload_for_settings(
    account_db: Option<&Db>,
    settings: &AppSettings,
    local_embedding_data_dir_override: Option<&std::path::Path>,
) -> AppResult<EmbeddingSearchPayload> {
    let desired = embedding_key_from_settings(Some(settings));
    let active = active_embedding_key_from_settings(Some(settings));

    let desired_index = match desired.as_ref() {
        Some((provider, model)) => {
            vector_index_payload_for_settings(account_db, Some(provider), Some(model)).await?
        }
        None => VectorIndexPayload::missing(None, None),
    };
    let active_index = match active.as_ref() {
        Some((provider, model)) => {
            vector_index_payload_for_settings(account_db, Some(provider), Some(model)).await?
        }
        None => VectorIndexPayload::missing(None, None),
    };

    let active_model_installed = match active.as_ref() {
        Some((provider, model)) => {
            local_embedding_ready_for_catalog_model(
                Some(provider),
                Some(model),
                local_embedding_data_dir_override,
            )
            .await
        }
        None => false,
    };
    let active_is_local = active
        .as_ref()
        .is_some_and(|(provider, _)| matches!(provider.as_str(), "local-fastembed" | "local_fastembed"));
    let active_index_ready = matches!(active_index.status.as_str(), "ready" | "completed");

    let search_unavailable_reason = if active.is_none() {
        Some("no_active_embedding_model".to_string())
    } else if active_is_local && !active_model_installed {
        Some("active_model_not_installed".to_string())
    } else if !active_index_ready {
        Some(match active_index.status.as_str() {
            "missing" => "active_index_missing",
            "failed" => "active_index_failed",
            "pending" | "running" | "rebuilding" => "active_index_building",
            _ => "active_index_unavailable",
        }
        .to_string())
    } else {
        None
    };

    let active_search_available = search_unavailable_reason.is_none();
    let (search_provider, search_model) = if active_search_available {
        active.clone().map_or((None, None), |(provider, model)| (Some(provider), Some(model)))
    } else {
        (None, None)
    };
    let pending_promotion = desired.is_some() && active.is_some() && desired != active;

    Ok(EmbeddingSearchPayload {
        desired_provider: desired.as_ref().map(|(provider, _)| provider.clone()),
        desired_model: desired.as_ref().map(|(_, model)| model.clone()),
        active_provider: active.as_ref().map(|(provider, _)| provider.clone()),
        active_model: active.as_ref().map(|(_, model)| model.clone()),
        desired_index,
        active_index,
        active_search_available,
        search_provider,
        search_model,
        search_unavailable_reason,
        pending_promotion,
    })
}
```

In `build_settings_payload`, compute:

```rust
let embedding_search =
    embedding_search_payload_for_settings(account_db, &settings, local_embedding_data_dir_override)
        .await?;
```

Set `vector_index: embedding_search.desired_index.clone(),` and `embedding_search,` in `SettingsPayload`.

- [ ] **Step 5: Add behavior tests for desired and active indexes**

Add this async test in `src-tauri/tests/command_contract_tests.rs` near existing embedding model save tests.

```rust
#[tokio::test]
async fn settings_payload_reports_active_search_ready_while_desired_index_builds() {
    let root = unique_temp_path("settings-active-ready-desired-running");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-small","label":"Small","recommended":true},{"id":"intfloat/multilingual-e5-base","label":"Base","recommended":false}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-small");
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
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
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-small".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-small".to_string(),
        embedding_dim: Some(384),
        status: EmbeddingIndexJobStatus::Completed,
        total_count: 10,
        completed_count: 10,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 10,
        completed_count: 4,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();

    let payload = load_settings_payload_with_storage_paths_and_local_embedding_data_dir(
        &db,
        root.join("app.sqlite").to_string_lossy().as_ref(),
        root.join("vectors").to_string_lossy().as_ref(),
        &local_embedding_data_dir,
    )
    .await
    .unwrap();

    assert_eq!(payload.vector_index.status, "running");
    assert_eq!(payload.embedding_search.desired_index.indexed_repositories, 4);
    assert_eq!(payload.embedding_search.active_index.status, "completed");
    assert_eq!(payload.embedding_search.active_search_available, true);
    assert_eq!(
        payload.embedding_search.search_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
    assert_eq!(payload.embedding_search.pending_promotion, true);

    let _ = std::fs::remove_dir_all(root);
}
```

- [ ] **Step 6: Run the backend contract tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-strict-switching'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 settings_payload_serializes_embedding_search_contract settings_payload_reports_active_search_ready_while_desired_index_builds
```

Expected: both tests pass.

- [ ] **Step 7: Commit Task 1**

```powershell
git add src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: expose embedding search readiness"
```

---

### Task 2: Strict Promotion and Search Gate

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write failing test for no active search**

Replace the old expectation in `ai_finder_does_not_reject_when_desired_vector_index_is_rebuilding` with a strict unavailable assertion, or add this new test beside it.

```rust
#[tokio::test]
async fn ai_finder_rejects_when_no_active_embedding_index_is_ready() {
    let root = unique_temp_path("ai-finder-no-active-index");
    let local_embedding_data_dir = root.join("startools-data");
    write_runtime_catalog(
        &local_embedding_data_dir,
        r#"{"models":[{"id":"intfloat/multilingual-e5-base","label":"Base","recommended":true}]}"#,
    );
    seed_installed_local_model(&local_embedding_data_dir, "intfloat/multilingual-e5-base");

    let controller_db = Db::controller_in_memory().await.unwrap();
    controller_db
        .upsert_settings(SettingsInput {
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
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        })
        .await
        .unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        root.join("controller.sqlite").to_string_lossy(),
        MountedAccountState::new(
            controller_db,
            1,
            account_db,
            root.join("accounts/1000001/app.sqlite").to_string_lossy(),
            root.join("accounts/1000001/vectors").to_string_lossy(),
        ),
    )
    .with_local_embedding_data_dir(local_embedding_data_dir);

    let error = run_ai_finder_command_payload_for_state(
        &state,
        AiFinderInput {
            query: "react dashboard".to_string(),
            clarification_answer: None,
            locale: Some("en".to_string()),
        },
    )
    .await
    .unwrap_err();

    assert!(error.to_string().contains("no_active_embedding_model"));
    let _ = std::fs::remove_dir_all(root);
}
```

- [ ] **Step 2: Gate AI finder before fallback**

In `run_ai_finder_command_payload_for_state`, load settings and reject when the readiness payload says active search is unavailable.

```rust
let settings = state.controller_db.get_settings().await?;
if let Some(settings_ref) = settings.as_ref() {
    let readiness = embedding_search_payload_for_settings(
        Some(&account.db),
        settings_ref,
        Some(&state.local_embedding_data_dir()),
    )
    .await?;
    if !readiness.active_search_available {
        let reason = readiness
            .search_unavailable_reason
            .unwrap_or_else(|| "active_index_unavailable".to_string());
        return Err(AppError::Config(format!("AI search is unavailable: {reason}")));
    }
}
```

Keep `run_ai_finder_command_payload` unchanged so low-level unit tests for rule-based search remain valid.

- [ ] **Step 3: Add test for no promotion when desired changed before job completes**

Add this to `src-tauri/tests/task_runner_tests.rs` after `embedding_job_completion_promotes_desired_model_to_active`.

```rust
#[tokio::test]
async fn embedding_job_completion_does_not_promote_when_desired_model_changed() {
    let db = Db::in_memory().await.unwrap();
    db.upsert_settings(SettingsInput {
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
        embedding_model: Some("BAAI/bge-m3".to_string()),
        active_embedding_provider: Some("local-fastembed".to_string()),
        active_embedding_model: Some("intfloat/multilingual-e5-small".to_string()),
        input_price_per_million: None,
        output_price_per_million: None,
    })
    .await
    .unwrap();
    let repository_id = seed_repo_with_analysis(&db, 746).await;
    db.upsert_embedding_index_job(EmbeddingIndexJobInput {
        id: "embedding-index-local-fastembed-intfloat-multilingual-e5-base".to_string(),
        embedding_provider: "local-fastembed".to_string(),
        embedding_model: "intfloat/multilingual-e5-base".to_string(),
        embedding_dim: Some(768),
        status: EmbeddingIndexJobStatus::Running,
        total_count: 1,
        completed_count: 0,
        failed_count: 0,
        error_message: None,
    })
    .await
    .unwrap();
    db.enqueue_task(NewTask {
        kind: TaskKind::BuildRepoVectorIndex,
        payload: json!({
            "repository_id": repository_id,
            "embedding_provider": "local-fastembed",
            "embedding_model": "intfloat/multilingual-e5-base"
        }),
    })
    .await
    .unwrap();

    let vector_store = FakeVectorStore::default();
    let outcome = run_next_repository_task(&db, None, Some(&vector_store))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(outcome.status, TaskStatus::Succeeded);
    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(
        settings.active_embedding_model.as_deref(),
        Some("intfloat/multilingual-e5-small")
    );
}
```

- [ ] **Step 4: Extract strict promotion helper**

Create one shared helper in `src-tauri/src/commands.rs` or a small new module only if duplication becomes awkward. The helper must:

```rust
async fn promote_active_embedding_model_if_desired_and_completed(
    settings_db: &Db,
    account_db: &Db,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<bool> {
    let settings = settings_db.get_settings().await?;
    let desired_matches = settings.as_ref().is_some_and(|settings| {
        settings.embedding_provider.as_deref() == Some(embedding_provider)
            && settings.embedding_model.as_deref() == Some(embedding_model)
    });
    if !desired_matches {
        return Ok(false);
    }

    let job_completed = account_db
        .embedding_index_job_for_model(embedding_provider, embedding_model)
        .await?
        .is_some_and(|job| job.status.as_str() == "completed");
    let index_completed = account_db
        .vector_index_state(embedding_provider, embedding_model)
        .await?
        .map(|state| state.status == VectorIndexStatus::Ready)
        .unwrap_or(job_completed);
    let has_pending = account_db
        .has_pending_or_running_vector_index_tasks(embedding_provider, embedding_model)
        .await?;
    let counts = account_db
        .embedding_dependency_counts(embedding_provider, embedding_model)
        .await?;

    if job_completed && index_completed && !has_pending && counts.ready_to_index_count == 0 {
        settings_db
            .set_active_embedding_model(embedding_provider, embedding_model)
            .await?;
        return Ok(true);
    }

    Ok(false)
}
```

Use this helper from `start_or_promote_embedding_index_job`, `start_embedding_index_build_payload`, startup recovery in `src-tauri/src/lib.rs`, and task completion in `src-tauri/src/tasks/runner.rs`. Keep helper visibility narrow unless tests need it.

- [ ] **Step 5: Run strict backend tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-strict-switching'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 ai_finder_rejects_when_no_active_embedding_index_is_ready embedding_job_completion_does_not_promote_when_desired_model_changed saving_embedding_model_with_missing_index_keeps_old_active_and_starts_job saving_embedding_model_with_completed_index_promotes_active_without_rebuild
```

Expected: all listed tests pass.

- [ ] **Step 6: Commit Task 2**

```powershell
git add src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/src/tasks/runner.rs src-tauri/tests/command_contract_tests.rs src-tauri/tests/task_runner_tests.rs
git commit -m "fix: gate search on active embedding index"
```

---

### Task 3: Frontend Search and Settings State

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/components/AiFinderPanel.tsx`
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `frontend/src/__tests__/settings-page.test.tsx`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Add TypeScript contract**

In `frontend/src/types.ts`, add:

```ts
export type EmbeddingSearchUnavailableReason =
  | "no_active_embedding_model"
  | "active_model_not_installed"
  | "active_index_missing"
  | "active_index_building"
  | "active_index_failed"
  | "active_index_unavailable";

export interface EmbeddingSearchPayload {
  desired_provider: string | null;
  desired_model: string | null;
  active_provider: string | null;
  active_model: string | null;
  desired_index: VectorIndexPayload;
  active_index: VectorIndexPayload;
  active_search_available: boolean;
  search_provider: string | null;
  search_model: string | null;
  search_unavailable_reason: EmbeddingSearchUnavailableReason | null;
  pending_promotion: boolean;
}
```

Add `embedding_search: EmbeddingSearchPayload;` to `SettingsPayload`.

- [ ] **Step 2: Update demo and test fixtures**

In `frontend/src/App.tsx`, add `embedding_search` to `demoSettings`:

```ts
embedding_search: {
  desired_provider: null,
  desired_model: null,
  active_provider: null,
  active_model: null,
  desired_index: {
    status: "missing",
    embedding_provider: null,
    embedding_model: null,
    indexed_repositories: 0,
    total_repositories: 0,
    last_error: null,
  },
  active_index: {
    status: "missing",
    embedding_provider: null,
    embedding_model: null,
    indexed_repositories: 0,
    total_repositories: 0,
    last_error: null,
  },
  active_search_available: false,
  search_provider: null,
  search_model: null,
  search_unavailable_reason: "no_active_embedding_model",
  pending_promotion: false,
},
```

Make the same fixture addition in frontend tests that construct `SettingsPayload`.

- [ ] **Step 3: Write failing finder UI test**

In `frontend/src/App.test.tsx`, add a test using the existing render helpers:

```tsx
test("disables AI finder when active embedding index is unavailable", async () => {
  await i18n.changeLanguage("en");
  mockGetSettings.mockResolvedValue({
    ...configuredSettings,
    embedding_search: {
      ...configuredSettings.embedding_search,
      active_search_available: false,
      search_model: null,
      search_unavailable_reason: "active_index_missing",
      active_index: {
        status: "missing",
        embedding_provider: "local-fastembed",
        embedding_model: "intfloat/multilingual-e5-small",
        indexed_repositories: 0,
        total_repositories: 0,
        last_error: null,
      },
    },
  });

  render(<App />);

  expect(await screen.findByText(/AI search is unavailable/i)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: /Find repositories/i })).toBeDisabled();
});
```

Use the exact submit button label from the current English `finder.query.submit` translation if it differs.

- [ ] **Step 4: Update `AiFinderPanel` props and behavior**

Change `AiFinderPanelProps` to accept:

```ts
embeddingSearch: EmbeddingSearchPayload;
```

Replace `semanticReady` computation with:

```ts
const semanticReady = embeddingSearch.active_search_available;
const unavailableReason = embeddingSearch.search_unavailable_reason;
const activeModelLabel = embeddingSearch.search_model ?? activeEmbeddingModel;
const searchDisabled = isLoading || !isRuntimeAvailable || !semanticReady;
```

Update the submit button:

```tsx
disabled={searchDisabled}
```

Before starting the request in `handleQuerySubmit`, add:

```ts
if (!semanticReady) {
  setErrorMessage(
    t(`finder.embeddingUnavailableReason.${unavailableReason ?? "active_index_unavailable"}`),
  );
  return;
}
```

Replace vector notice with a clear disabled message:

```tsx
{isRuntimeAvailable && !semanticReady ? (
  <span className="text-sm text-muted-foreground">
    {t("finder.aiSearchUnavailable", {
      reason: t(`finder.embeddingUnavailableReason.${unavailableReason ?? "active_index_unavailable"}`),
    })}
  </span>
) : null}
```

Pass `embeddingSearch={settings.embedding_search}` from `App.tsx`.

- [ ] **Step 5: Write failing settings page tests**

In `frontend/src/__tests__/settings-page.test.tsx`, replace the existing test that expects vector model controls to be locked while building with:

```tsx
test("allows choosing another desired model while target index is building", async () => {
  await i18n.changeLanguage("en");

  renderSettings(
    {
      embedding_provider: "local-fastembed",
      embedding_model: "intfloat/multilingual-e5-base",
      active_embedding_provider: "local-fastembed",
      active_embedding_model: "intfloat/multilingual-e5-small",
      embedding_configured: true,
      local_embedding_ready: true,
      embedding_base_url: null,
      vector_index: {
        status: "running",
        embedding_provider: "local-fastembed",
        embedding_model: "intfloat/multilingual-e5-base",
        indexed_repositories: 3,
        total_repositories: 12,
        last_error: null,
      },
      embedding_search: {
        ...configuredSettings.embedding_search,
        desired_model: "intfloat/multilingual-e5-base",
        active_model: "intfloat/multilingual-e5-small",
        active_search_available: true,
        search_model: "intfloat/multilingual-e5-small",
        pending_promotion: true,
        desired_index: {
          status: "running",
          embedding_provider: "local-fastembed",
          embedding_model: "intfloat/multilingual-e5-base",
          indexed_repositories: 3,
          total_repositories: 12,
          last_error: null,
        },
        active_index: {
          status: "completed",
          embedding_provider: "local-fastembed",
          embedding_model: "intfloat/multilingual-e5-small",
          indexed_repositories: 12,
          total_repositories: 12,
          last_error: null,
        },
      },
    },
    "en",
  );

  expect(screen.getByRole("combobox", { name: /Embedding provider/i })).toBeEnabled();
  expect(screen.getByRole("combobox", { name: /Local embedding model/i })).toBeEnabled();
  expect(screen.getByText(/Building selected index: 3 \/ 12/i)).toBeInTheDocument();
  expect(screen.getByText(/Current search index: intfloat\/multilingual-e5-small/i)).toBeInTheDocument();
});
```

- [ ] **Step 6: Update SettingsPage behavior**

Remove `vectorIndexBuilding` from `canSaveAiSettings` and from embedding provider/model control `disabled` props. Keep install/delete buttons disabled only while a model install/delete is running or the selected model state requires it.

Compute:

```ts
const desiredIndex = settings.embedding_search.desired_index;
const activeIndex = settings.embedding_search.active_index;
const selectedIndexBuilding =
  desiredIndex.status === "pending" ||
  desiredIndex.status === "running" ||
  desiredIndex.status === "rebuilding";
```

Render separate labels:

```tsx
<p className="rounded-md border bg-muted/30 px-3 py-2 text-sm text-muted-foreground">
  {t("settings.currentSearchIndex", {
    model: settings.embedding_search.search_model ?? t("settings.notConfigured"),
  })}
</p>
{selectedIndexBuilding ? (
  <p className="rounded-md border bg-muted/30 px-3 py-2 text-sm text-muted-foreground">
    {t("settings.selectedIndexBuilding", {
      indexed: desiredIndex.indexed_repositories,
      total: desiredIndex.total_repositories,
    })}
  </p>
) : null}
```

- [ ] **Step 7: Add i18n keys**

In `frontend/src/i18n/resources.ts`, add both English and Chinese keys:

```ts
enSettings["currentSearchIndex"] = "Current search index: {{model}}";
enSettings["selectedIndexBuilding"] = "Building selected index: {{indexed}} / {{total}}";
enSettings["selectedIndexReady"] = "Selected index ready: {{indexed}} / {{total}}";
enSettings["selectedIndexMissing"] = "Selected model index has not been built.";

zhSettings["currentSearchIndex"] = "\u5f53\u524d\u641c\u7d22\u7d22\u5f15\uff1a{{model}}";
zhSettings["selectedIndexBuilding"] = "\u6b63\u5728\u6784\u5efa\u5df2\u9009\u6a21\u578b\u7d22\u5f15\uff1a{{indexed}} / {{total}}";
zhSettings["selectedIndexReady"] = "\u5df2\u9009\u6a21\u578b\u7d22\u5f15\u5df2\u5c31\u7eea\uff1a{{indexed}} / {{total}}";
zhSettings["selectedIndexMissing"] = "\u5df2\u9009\u6a21\u578b\u5c1a\u672a\u6784\u5efa\u7d22\u5f15\u3002";
```

Add finder keys:

```ts
enFinder["aiSearchUnavailable"] = "AI search is unavailable: {{reason}}";
enFinder["embeddingUnavailableReason"] = {
  no_active_embedding_model: "no active embedding index is ready",
  active_model_not_installed: "the active local embedding model is not installed",
  active_index_missing: "the active vector index is missing",
  active_index_building: "the active vector index is still building",
  active_index_failed: "the active vector index failed to build",
  active_index_unavailable: "the active vector index is unavailable",
};

zhFinder["aiSearchUnavailable"] = "AI \u641c\u7d22\u6682\u4e0d\u53ef\u7528\uff1a{{reason}}";
zhFinder["embeddingUnavailableReason"] = {
  no_active_embedding_model: "\u6ca1\u6709\u5df2\u5c31\u7eea\u7684\u5f53\u524d\u5411\u91cf\u7d22\u5f15",
  active_model_not_installed: "\u5f53\u524d\u672c\u5730\u5411\u91cf\u6a21\u578b\u5c1a\u672a\u5b89\u88c5",
  active_index_missing: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u7f3a\u5931",
  active_index_building: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u6b63\u5728\u6784\u5efa",
  active_index_failed: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u6784\u5efa\u5931\u8d25",
  active_index_unavailable: "\u5f53\u524d\u5411\u91cf\u7d22\u5f15\u4e0d\u53ef\u7528",
};
```

- [ ] **Step 8: Run frontend focused tests**

Run:

```powershell
npm --prefix frontend run test -- App settings-page
```

Expected: all matched tests pass.

- [ ] **Step 9: Commit Task 3**

```powershell
git add frontend/src/types.ts frontend/src/App.tsx frontend/src/components/AiFinderPanel.tsx frontend/src/components/SettingsPage.tsx frontend/src/i18n/resources.ts frontend/src/__tests__/settings-page.test.tsx frontend/src/App.test.tsx
git commit -m "feat: show strict embedding search readiness"
```

---

### Task 4: Activity Drawer Embedding Summary and Idle Toolbar

**Files:**
- Modify: `src-tauri/src/activity.rs`
- Test: `src-tauri/tests/activity_center_tests.rs`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/components/ActivityDrawer.tsx`
- Modify: `frontend/src/components/ActivityIndicator.tsx`
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `frontend/src/__tests__/activity-drawer.test.tsx`
- Test: `frontend/src/__tests__/activity-indicator.test.tsx`

- [ ] **Step 1: Add backend embedding summary payload**

In `src-tauri/src/activity.rs`, add:

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ActivityEmbeddingSummaryPayload {
    pub desired_model: Option<String>,
    pub active_model: Option<String>,
    pub search_model: Option<String>,
    pub active_search_available: bool,
    pub search_unavailable_reason: Option<String>,
    pub pending_promotion: bool,
    pub progress: Option<ActivityProgressPayload>,
}
```

Add `pub embedding: Option<ActivityEmbeddingSummaryPayload>,` to `ActivityCenterPayload` and set `embedding: None` in `empty_activity_center()`.

- [ ] **Step 2: Populate embedding summary**

In `load_activity_center_payload_for_state`, after appending items, derive summary from the embedding item and settings:

```rust
let embedding = embedding_summary_for_state(state, &account.db, &items).await?;
```

Add helper:

```rust
async fn embedding_summary_for_state(
    state: &AppState,
    db: &Db,
    items: &[ActivityItemPayload],
) -> AppResult<Option<ActivityEmbeddingSummaryPayload>> {
    let Some(settings) = state.controller_db.get_settings().await? else {
        return Ok(None);
    };
    let desired_model = settings.embedding_model.clone();
    let active_model = settings.active_embedding_model.clone();
    let pending_promotion = desired_model.is_some() && active_model.is_some() && desired_model != active_model;
    let embedding_item = items.iter().find(|item| item.kind == "embedding_index");
    if !pending_promotion && embedding_item.is_none() {
        return Ok(None);
    }

    Ok(Some(ActivityEmbeddingSummaryPayload {
        desired_model,
        active_model: active_model.clone(),
        search_model: active_model,
        active_search_available: true,
        search_unavailable_reason: None,
        pending_promotion,
        progress: embedding_item.and_then(|item| item.progress.clone()),
    }))
}
```

This implementation intentionally mirrors the Task 1 readiness fields in the activity payload instead of inventing a second model-switching state.

- [ ] **Step 3: Adjust idle failure behavior**

In `append_task_item`, do not push repository-analysis item when only failed tasks exist and no running/pending tasks exist.

```rust
if overview.running_count == 0 && overview.pending_count == 0 {
    return Ok(());
}
```

This matches the product decision: idle historical failures should be managed from Task Center, not keep the top compact activity indicator red forever.

- [ ] **Step 4: Add backend tests**

Add to `src-tauri/tests/activity_center_tests.rs`:

```rust
#[tokio::test]
async fn activity_center_hides_idle_repository_failures_from_toolbar_summary() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = account_db.upsert_account("octo", "token").await.unwrap();
    let repository_id = account_db
        .upsert_repository(test_repository_input(account_id, 901))
        .await
        .unwrap();
    let failed_task_id = account_db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: json!({ "repository_id": repository_id }),
        })
        .await
        .unwrap();
    account_db.claim_task(failed_task_id).await.unwrap();
    account_db
        .mark_task_failed(failed_task_id, "analysis failed")
        .await
        .unwrap();

    let state = state_with_account(controller_db, account_db);
    let payload = load_activity_center_payload_for_state(&state).await.unwrap();

    assert_eq!(payload.summary.active_count, 0);
    assert_eq!(payload.summary.failed_count, 0);
    assert!(payload.items.iter().all(|item| item.id != "repository-analysis"));
}
```

- [ ] **Step 5: Add frontend types**

In `frontend/src/types.ts`, add:

```ts
export interface ActivityEmbeddingSummary {
  desired_model: string | null;
  active_model: string | null;
  search_model: string | null;
  active_search_available: boolean;
  search_unavailable_reason: EmbeddingSearchUnavailableReason | null;
  pending_promotion: boolean;
  progress: ActivityProgress | null;
}
```

Add `embedding: ActivityEmbeddingSummary | null;` to `ActivityCenterPayload`.

- [ ] **Step 6: Render pinned embedding summary in drawer**

In `ActivityDrawer.tsx`, before the generic item list, render:

```tsx
{payload?.embedding ? (
  <section className="mb-3 rounded-md border bg-muted/30 p-3 text-sm">
    <h3 className="font-semibold">{t("activity.embedding.title")}</h3>
    <p className="mt-1 text-muted-foreground">
      {t("activity.embedding.current", {
        model: payload.embedding.search_model ?? t("settings.notConfigured"),
      })}
    </p>
    {payload.embedding.pending_promotion ? (
      <p className="mt-1 text-muted-foreground">
        {t("activity.embedding.switching", {
          model: payload.embedding.desired_model ?? t("settings.notConfigured"),
        })}
      </p>
    ) : null}
    {payload.embedding.progress ? (
      <p className="mt-1 text-muted-foreground">{payload.embedding.progress.label}</p>
    ) : null}
  </section>
) : null}
```

- [ ] **Step 7: Hide compact indicator when idle**

In `ActivityIndicator.tsx`, return `null` when:

```ts
if (!payload || (activeCount === 0 && failedCount === 0)) {
  return null;
}
```

In `WorkspaceToolbarStatus.tsx`, no wrapper change is required if `ActivityIndicator` returns null. Keep the sync and task-center buttons visible.

- [ ] **Step 8: Add frontend tests**

Update `activity-drawer.test.tsx` fixture with `embedding`.

```ts
embedding: {
  desired_model: "intfloat/multilingual-e5-base",
  active_model: "intfloat/multilingual-e5-small",
  search_model: "intfloat/multilingual-e5-small",
  active_search_available: true,
  search_unavailable_reason: null,
  pending_promotion: true,
  progress: { completed: 0, total: 706, label: "0 / 706" },
},
```

Assert:

```tsx
expect(screen.getByText(/Current search index/i)).toBeInTheDocument();
expect(screen.getByText(/intfloat\/multilingual-e5-small/i)).toBeInTheDocument();
```

Add to `activity-indicator.test.tsx`:

```tsx
test("does not render when there is no active or failed activity", () => {
  render(
    <ActivityIndicator
      payload={{
        summary: {
          active_count: 0,
          failed_count: 0,
          primary_label: null,
          primary_progress: null,
        },
        embedding: null,
        items: [],
        updated_at_ts: 1_745_411_700,
      }}
      onOpenActivityCenter={vi.fn()}
    />,
  );

  expect(screen.queryByRole("button", { name: /background activity/i })).not.toBeInTheDocument();
});
```

- [ ] **Step 9: Add i18n keys**

In `frontend/src/i18n/resources.ts`:

```ts
enActivity["embedding"] = {
  title: "Embedding search",
  current: "Current search index: {{model}}",
  switching: "Building selected index: {{model}}",
};

zhActivity["embedding"] = {
  title: "\u5411\u91cf\u641c\u7d22",
  current: "\u5f53\u524d\u641c\u7d22\u7d22\u5f15\uff1a{{model}}",
  switching: "\u6b63\u5728\u6784\u5efa\u5df2\u9009\u7d22\u5f15\uff1a{{model}}",
};
```

- [ ] **Step 10: Run activity tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-strict-switching'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 activity_center_hides_idle_repository_failures_from_toolbar_summary activity_center_reports_embedding_waiting_for_analysis
npm --prefix frontend run test -- activity-drawer activity-indicator
```

Expected: all listed tests pass.

- [ ] **Step 11: Commit Task 4**

```powershell
git add src-tauri/src/activity.rs src-tauri/tests/activity_center_tests.rs frontend/src/types.ts frontend/src/components/ActivityDrawer.tsx frontend/src/components/ActivityIndicator.tsx frontend/src/components/WorkspaceToolbarStatus.tsx frontend/src/i18n/resources.ts frontend/src/__tests__/activity-drawer.test.tsx frontend/src/__tests__/activity-indicator.test.tsx
git commit -m "feat: surface embedding activity readiness"
```

---

### Task 5: Full Verification and Regression Sweep

**Files:**
- Modify only files needed to fix failures found by this task.

- [ ] **Step 1: Run frontend build and targeted tests**

Run:

```powershell
npm --prefix frontend run test -- App settings-page activity-drawer activity-indicator
npm --prefix frontend run build
```

Expected: tests pass and Vite build completes.

- [ ] **Step 2: Run backend focused tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-strict-switching'; cargo test --manifest-path src-tauri/Cargo.toml -j 1 command_contract_tests activity_center_tests task_runner_tests search_mapping_tests repository_indexer_tests
```

Expected: all listed Rust test binaries pass.

- [ ] **Step 3: Run full backend tests**

Run:

```powershell
$env:CARGO_TARGET_DIR='src-tauri/target-strict-switching'; cargo test --manifest-path src-tauri/Cargo.toml -j 1
```

Expected: all Rust tests pass.

- [ ] **Step 4: Manual runtime smoke test**

Run:

```powershell
npm run dev
```

Verify these states in the desktop app:

- Select an installed new local embedding model. Settings saves successfully and shows selected-index build progress.
- AI Finder still shows the old active search model while the selected model is building.
- If no active index exists, AI Finder submit is disabled with a concrete reason.
- When the selected model index completes, settings shows it as the current search index.
- The compact activity indicator is hidden when there are no active jobs.
- The activity drawer shows embedding search state when an index is building or switching.

- [ ] **Step 5: Commit verification fixes**

If fixes were needed:

```powershell
git add <changed-files>
git commit -m "fix: stabilize strict embedding switching"
```

If no fixes were needed, do not create an empty commit.

---

## Self-Review Checklist

- The plan keeps SQLite as source of truth and LanceDB as rebuildable cache.
- The plan does not delete old LanceDB indexes when switching models.
- The plan keeps `embedding_model` as desired model and `active_embedding_model` as the model used for search.
- The plan disables user-facing AI search when there is no ready active index.
- The plan allows desired model selection while another target index is building.
- The plan gives Activity Drawer a model-switching summary without adding a separate background-task page.
- The plan hides idle background progress when there is no active or attention-worthy activity.
- The plan includes backend, frontend, and full verification commands.
