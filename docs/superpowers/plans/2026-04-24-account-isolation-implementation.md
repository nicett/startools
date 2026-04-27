# Account Isolation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the active GitHub account explicit and ensure repository browsing, sync history, task views, and semantic search stay isolated to that active account.

**Architecture:** Keep the current shared SQLite database and shared vector store for this phase, but introduce `active_account_id` as the only source of truth for the current account. Scope sync runs, dashboard/task queries, and semantic vector ids to that account so logout and account switching stop leaking or polluting state.

**Tech Stack:** Rust, Tauri, SQLx/SQLite, Vitest, React, TypeScript

---

## File Map

**Backend storage and migrations**
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/settings.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/storage/sync_runs.rs`
- Modify: `src-tauri/src/storage/tasks.rs`

**Backend commands, sync, and search**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/github/supervisor.rs`
- Modify: `src-tauri/src/search/repository_indexer.rs`
- Modify: `src-tauri/src/search/ai_finder.rs`

**Frontend**
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/types.ts`

**Backend tests**
- Modify: `src-tauri/tests/command_contract_tests.rs`
- Modify: `src-tauri/tests/sync_runs_tests.rs`
- Modify: `src-tauri/tests/task_center_tests.rs`
- Modify: `src-tauri/tests/ai_finder_tests.rs`
- Modify: `src-tauri/tests/repository_indexer_tests.rs`

**Frontend tests**
- Modify: `frontend/src/App.test.tsx`

### Task 1: Make Active Account Explicit In Settings And Repository Resolution

**Files:**
- Modify: `src-tauri/src/storage/migrations.rs`
- Modify: `src-tauri/src/storage/settings.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing backend contract tests for `active_account_id`**

```rust
#[tokio::test]
async fn dashboard_uses_explicit_active_account_not_latest_updated_account() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(alpha_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    sqlx::query("UPDATE accounts SET updated_at = CURRENT_TIMESTAMP WHERE id = ?1")
        .bind(beta_id)
        .execute(db.pool())
        .await
        .unwrap();

    let payload = load_dashboard_payload(&db).await.unwrap();
    assert_eq!(payload.github_login.as_deref(), Some("alpha"));
}

#[tokio::test]
async fn settings_payload_keeps_github_disconnected_when_token_missing_or_active_account_missing() {
    let db = Db::in_memory().await.unwrap();
    let account_id = db.upsert_account("alpha", "token-alpha").await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    let payload = load_settings_payload(&db).await.unwrap();
    assert!(!payload.github_configured);

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(account_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    let payload = load_settings_payload(&db).await.unwrap();
    assert!(payload.github_configured);
}
```

- [ ] **Step 2: Run the contract test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests dashboard_uses_explicit_active_account_not_latest_updated_account settings_payload_keeps_github_disconnected_when_token_missing_or_active_account_missing`

Expected: FAIL because `SettingsInput`/`AppSettings` do not contain `active_account_id`, and `current_account()` still uses `ORDER BY updated_at`.

- [ ] **Step 3: Add the settings column, payload field, and explicit current-account lookup**

```rust
// src-tauri/src/storage/settings.rs
pub struct SettingsInput {
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    pub github_token: Option<String>,
    pub active_account_id: Option<i64>,
    // existing fields...
}

pub struct AppSettings {
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    pub github_token: Option<String>,
    pub active_account_id: Option<i64>,
    // existing fields...
}

// src-tauri/src/storage/migrations.rs
ensure_column(pool, "app_settings", "active_account_id", "INTEGER").await?;

sqlx::query(
    r#"UPDATE app_settings
    SET active_account_id = (
        SELECT id FROM accounts
        ORDER BY updated_at DESC, id DESC
        LIMIT 1
    )
    WHERE active_account_id IS NULL
      AND github_token IS NOT NULL
      AND TRIM(github_token) <> ''"#
)
.execute(pool)
.await?;

// src-tauri/src/storage/repositories.rs
pub async fn current_account(&self) -> AppResult<Option<AccountRow>> {
    let settings = self.get_settings().await?;
    let Some(active_account_id) = settings.and_then(|settings| settings.active_account_id) else {
        return Ok(None);
    };

    let row = sqlx::query_as::<_, (i64, String, Option<i64>)>(
        r#"SELECT id, github_login, COALESCE(last_synced_at_ts, unixepoch(last_synced_at))
        FROM accounts
        WHERE id = ?1"#
    )
    .bind(active_account_id)
    .fetch_optional(self.pool())
    .await?;

    Ok(row.map(|(id, github_login, last_synced_at_ts)| AccountRow {
        id,
        github_login,
        last_synced_at_ts,
    }))
}
```

- [ ] **Step 4: Make settings payload connection state require both token and active account**

```rust
// src-tauri/src/commands.rs
let github_configured = settings
    .github_token
    .as_deref()
    .map(str::trim)
    .is_some_and(|token| !token.is_empty())
    && settings.active_account_id.is_some();

fn merge_settings(existing: Option<AppSettings>, patch: SettingsInput) -> SettingsInput {
    let existing = existing.unwrap_or(AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        // existing fields...
    });

    SettingsInput {
        github_client_id: patch.github_client_id.or(existing.github_client_id),
        github_client_secret: patch.github_client_secret.or(existing.github_client_secret),
        github_token: patch.github_token.or(existing.github_token),
        active_account_id: patch.active_account_id.or(existing.active_account_id),
        // existing fields...
    }
}
```

- [ ] **Step 5: Run the contract tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests dashboard_uses_explicit_active_account_not_latest_updated_account settings_payload_keeps_github_disconnected_when_token_missing_or_active_account_missing`

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/storage/migrations.rs src-tauri/src/storage/settings.rs src-tauri/src/storage/repositories.rs src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add explicit active account settings"
```

### Task 2: Scope Login, Logout, And Sync Runs To The Active Account

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/github/supervisor.rs`
- Modify: `src-tauri/src/storage/sync_runs.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Test: `src-tauri/tests/sync_runs_tests.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write failing tests for active-account login/logout and account-scoped sync runs**

```rust
#[tokio::test]
async fn sync_center_ignores_runs_from_other_accounts() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(alpha_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    let alpha_run = db.create_sync_run(NewSyncRun {
        account_id: alpha_id,
        trigger_source: SyncTriggerSource::Manual,
    }).await.unwrap();
    db.finish_sync_run_success(alpha_run, 1, 1, 1, 0, 0, 0).await.unwrap();

    let beta_run = db.create_sync_run(NewSyncRun {
        account_id: beta_id,
        trigger_source: SyncTriggerSource::Manual,
    }).await.unwrap();
    db.finish_sync_run_success(beta_run, 1, 1, 1, 0, 0, 0).await.unwrap();

    let payload = db.sync_center_snapshot_for_account(alpha_id).await.unwrap();
    assert_eq!(payload.history.len(), 1);
    assert_eq!(payload.history[0].id, alpha_run);
}
```

```tsx
it("signs out by clearing both token and active account and refreshes disconnected data", async () => {
  const user = userEvent.setup();
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue(connectedSettings);
  apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
  apiMocks.saveSettings.mockResolvedValue(disconnectedSettings);

  render(<App />);

  const status = await screen.findByRole("region", { name: "Workspace status" });
  await user.click(within(status).getByRole("button", { name: "Sign out" }));

  await waitFor(() =>
    expect(apiMocks.saveSettings).toHaveBeenCalledWith({
      github_token: "",
      active_account_id: null,
    }),
  );
  await waitFor(() => expect(apiMocks.getDashboard).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(apiMocks.getSyncCenter).toHaveBeenCalledTimes(2));
});
```

- [ ] **Step 2: Run the focused Rust and Vitest targets and confirm they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test sync_runs_tests --test command_contract_tests`

Run: `npm --prefix frontend run test -- src/App.test.tsx`

Expected: FAIL because `sync_runs` has no `account_id`, login/logout do not persist `active_account_id`, and sign-out still only clears `github_token`.

- [ ] **Step 3: Add `account_id` to sync runs and scope sync-center queries**

```rust
// src-tauri/src/storage/sync_runs.rs
pub struct NewSyncRun {
    pub account_id: i64,
    pub trigger_source: SyncTriggerSource,
}

pub async fn create_sync_run(&self, input: NewSyncRun) -> AppResult<i64> {
    let result = sqlx::query(
        r#"INSERT INTO sync_runs (
            account_id, trigger_source, status, stage, started_at_ts, updated_at_ts
        ) VALUES (?1, ?2, 'running', 'preparing', unixepoch(), unixepoch())"#
    )
    .bind(input.account_id)
    .bind(sync_trigger_source_to_db_value(input.trigger_source))
    .execute(self.pool())
    .await?;
    Ok(result.last_insert_rowid())
}

pub async fn sync_center_snapshot_for_account(
    &self,
    account_id: i64,
) -> AppResult<SyncCenterSnapshot> {
    // existing snapshot query shape, but every sync_runs lookup adds WHERE account_id = ?1
}
```

```rust
// src-tauri/src/storage/migrations.rs
ensure_column(pool, "sync_runs", "account_id", "INTEGER").await?;
```

- [ ] **Step 4: Update login, logout, and sync supervisor to require an active-account match**

```rust
// src-tauri/src/commands.rs
let account_id = db.upsert_account(&user.login, client.token()).await?;
persist_settings_patch(
    db,
    SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some(access_token.access_token),
        active_account_id: Some(account_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    },
).await?;

// frontend/src/App.tsx
const nextSettings = await saveSettings({ github_token: "", active_account_id: null });
await Promise.all([refreshLocalState(), refreshSyncCenter()]);
setBrowseRepositories([]);
setBrowseTotal(0);
setTaskCenterPayload(null);
setDetailRepository(null);

// src-tauri/src/github/supervisor.rs
let account = self.db.current_account().await?
    .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
let user = GitHubClient::new(token.clone()).fetch_current_user().await?;
if user.login != account.github_login {
    return Err(AppError::Config("GitHub token does not match the active account".to_string()));
}
let run_id = self.db.create_sync_run(NewSyncRun {
    account_id: account.id,
    trigger_source,
}).await?;
```

- [ ] **Step 5: Run the same targeted tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test sync_runs_tests --test command_contract_tests`

Run: `npm --prefix frontend run test -- src/App.test.tsx`

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/github/supervisor.rs src-tauri/src/storage/migrations.rs src-tauri/src/storage/sync_runs.rs src-tauri/tests/sync_runs_tests.rs src-tauri/tests/command_contract_tests.rs frontend/src/App.tsx frontend/src/App.test.tsx
git commit -m "feat: scope sync state to the active account"
```

### Task 3: Scope Dashboard And Task Center To Active-Account Repositories

**Files:**
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/task_center_tests.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing tests for cross-account task leakage**

```rust
#[tokio::test]
async fn task_center_only_returns_tasks_for_active_account_repositories() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(alpha_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    let alpha_repo = db.upsert_repository(sample_repository_input(alpha_id, 101, "alpha", "one")).await.unwrap();
    let beta_repo = db.upsert_repository(sample_repository_input(beta_id, 202, "beta", "two")).await.unwrap();

    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({ "repository_id": alpha_repo }),
    }).await.unwrap();

    db.enqueue_task(NewTask {
        kind: TaskKind::AnalyzeRepo,
        payload: json!({ "repository_id": beta_repo }),
    }).await.unwrap();

    let payload = get_task_center_payload(&db, TaskCenterInput { filter: "all".to_string() }).await.unwrap();
    assert_eq!(payload.items.len(), 1);
    assert_eq!(payload.items[0].repository_id, Some(alpha_repo));
}
```

- [ ] **Step 2: Run the task-center test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_center_tests --test command_contract_tests`

Expected: FAIL because task-center queries and recent completed counts are still global.

- [ ] **Step 3: Thread `account_id` into dashboard and task-center queries**

```rust
// src-tauri/src/storage/tasks.rs
pub async fn task_center_overview_counts(
    &self,
    account_id: Option<i64>,
) -> AppResult<TaskCenterOverviewCounts> {
    let Some(account_id) = account_id else {
        return Ok(TaskCenterOverviewCounts {
            running_count: 0,
            pending_count: 0,
            failed_count: 0,
            completed_recent_count: 0,
        });
    };

    let sql = r#"WITH repo_tasks AS (
        SELECT t.id, t.status
        FROM tasks t
        INNER JOIN repositories r
            ON r.id = CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
        WHERE t.kind IN ('analyze_repo', 'build_repo_vector_index')
          AND json_valid(t.payload_json)
          AND r.account_id = ?1
    )
    SELECT
        COALESCE(SUM(CASE WHEN status = 'running' THEN 1 ELSE 0 END), 0),
        COALESCE(SUM(CASE WHEN status = 'pending' THEN 1 ELSE 0 END), 0),
        COALESCE(SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END), 0)
    FROM repo_tasks"#;
}

pub async fn task_center_rows(
    &self,
    account_id: Option<i64>,
    filter: TaskCenterFilter,
) -> AppResult<Vec<TaskCenterRow>> {
    // same row-shaping logic, but INNER JOIN repositories r and require r.account_id = ?1
}
```

```rust
// src-tauri/src/commands.rs
let current_account = db.current_account().await?;
let overview = db
    .task_center_overview_counts(current_account.as_ref().map(|account| account.id))
    .await?;
let items = db
    .task_center_rows(current_account.as_ref().map(|account| account.id), filter)
    .await?;
```

- [ ] **Step 4: Run the task-center tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_center_tests --test command_contract_tests`

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/storage/tasks.rs src-tauri/src/commands.rs src-tauri/tests/task_center_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: isolate dashboard and task center by active account"
```

### Task 4: Namespace Repository Vector Documents By Account

**Files:**
- Modify: `src-tauri/src/search/repository_indexer.rs`
- Test: `src-tauri/tests/repository_indexer_tests.rs`

- [ ] **Step 1: Write the failing vector-id namespace tests**

```rust
#[tokio::test]
async fn build_repository_vector_index_uses_account_prefixed_vector_doc_id() {
    let (db, repository_id) = seeded_db_with_analysis().await;
    let vector_store = FakeVectorStore::default();

    build_repository_vector_index(&db, &vector_store, repository_id).await.unwrap();

    let upsert = vector_store.upserts.lock().unwrap()[0].clone();
    assert!(upsert.vector_doc_id.starts_with("account:"));
    assert!(upsert.vector_doc_id.contains(":repository:"));
}

#[test]
fn repository_vector_doc_id_parser_supports_legacy_and_account_scoped_formats() {
    assert_eq!(
        repository_scope_from_vector_doc_id("account:7:repository:42:repo_analysis_summary"),
        Some((Some(7), 42))
    );
    assert_eq!(
        repository_scope_from_vector_doc_id("repository:42:repo_analysis_summary"),
        Some((None, 42))
    );
}
```

- [ ] **Step 2: Run the repository-indexer test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test repository_indexer_tests`

Expected: FAIL because vector ids are still `repository:{repository_id}:repo_analysis_summary`.

- [ ] **Step 3: Change vector-id generation and add compatibility parsing helpers**

```rust
// src-tauri/src/search/repository_indexer.rs
pub fn repository_vector_doc_id(account_id: i64, repository_id: i64) -> String {
    format!(
        "account:{account_id}:repository:{repository_id}:{}",
        VectorDocumentKind::RepoAnalysisSummary.as_str()
    )
}

pub fn repository_scope_from_vector_doc_id(vector_doc_id: &str) -> Option<(Option<i64>, i64)> {
    let parts = vector_doc_id.split(':').collect::<Vec<_>>();
    match parts.as_slice() {
        ["account", account_id, "repository", repository_id, kind]
            if *kind == VectorDocumentKind::RepoAnalysisSummary.as_str() =>
        {
            Some((Some(account_id.parse().ok()?), repository_id.parse().ok()?))
        }
        ["repository", repository_id, kind]
            if *kind == VectorDocumentKind::RepoAnalysisSummary.as_str() =>
        {
            Some((None, repository_id.parse().ok()?))
        }
        _ => None,
    }
}

let vector_doc_id = repository_vector_doc_id(repository.account_id, repository_id);
```

- [ ] **Step 4: Run the repository-indexer tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test repository_indexer_tests`

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/search/repository_indexer.rs src-tauri/tests/repository_indexer_tests.rs
git commit -m "feat: namespace repository vectors by account"
```

### Task 5: Filter AI Search Semantic Hits To The Active Account

**Files:**
- Modify: `src-tauri/src/search/ai_finder.rs`
- Modify: `src-tauri/src/search/repository_indexer.rs`
- Test: `src-tauri/tests/ai_finder_tests.rs`

- [ ] **Step 1: Write the failing semantic-isolation tests**

```rust
#[tokio::test]
async fn ai_finder_ignores_semantic_hits_for_other_accounts() {
    let db = Db::in_memory().await.unwrap();
    let alpha_id = db.upsert_account("alpha", "token-alpha").await.unwrap();
    let beta_id = db.upsert_account("beta", "token-beta").await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token-alpha".to_string()),
        active_account_id: Some(alpha_id),
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: None,
        embedding_base_url: None,
        embedding_api_key: None,
        embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    }).await.unwrap();

    let alpha_repo = db.upsert_repository(sample_repository_input(alpha_id, 101, "alpha/ui-kit", Some("alpha repo"), vec!["ui"], Some("Rust"), "2026-04-01T00:00:00Z", "2026-04-10T00:00:00Z")).await.unwrap();
    let beta_repo = db.upsert_repository(sample_repository_input(beta_id, 202, "beta/ui-kit", Some("beta repo"), vec!["ui"], Some("Rust"), "2026-04-01T00:00:00Z", "2026-04-10T00:00:00Z")).await.unwrap();

    let vector_store = FakeVectorStore {
        upserts: Arc::new(Mutex::new(Vec::new())),
        hits: vec![
            VectorSearchHit {
                vector_doc_id: format!("account:{beta_id}:repository:{beta_repo}:repo_analysis_summary"),
                score: Some(0.98),
            },
            VectorSearchHit {
                vector_doc_id: format!("account:{alpha_id}:repository:{alpha_repo}:repo_analysis_summary"),
                score: Some(0.83),
            },
        ],
    };

    let payload = run_ai_finder_payload_with_vector_store(
        &db,
        AiFinderInput { query: "ui".to_string(), clarification_answer: None, locale: Some("en".to_string()) },
        Some(&vector_store),
    ).await.unwrap();

    assert!(payload.candidates.iter().all(|candidate| candidate.id == alpha_repo));
}
```

- [ ] **Step 2: Run the AI finder test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests`

Expected: FAIL because semantic matches are loaded from a global top-N hit list and only decoded by `repository_id`.

- [ ] **Step 3: Filter vector hits with account-aware decoding and legacy compatibility**

```rust
// src-tauri/src/search/ai_finder.rs
use crate::search::repository_indexer::repository_scope_from_vector_doc_id;

async fn load_semantic_matches(
    rows: &[RepositoryBrowseRow],
    vector_store: &dyn VectorStore,
    active_account_id: i64,
    query: &str,
) -> AppResult<HashMap<i64, i64>> {
    let allowed_repository_ids = rows.iter().map(|row| row.id).collect::<BTreeSet<_>>();
    let hits = vector_store.search(query, rows.len().min(20)).await?;

    let mut matches = HashMap::new();
    for hit in hits {
        let Some((hit_account_id, repository_id)) =
            repository_scope_from_vector_doc_id(&hit.vector_doc_id)
        else {
            continue;
        };

        let account_match = match hit_account_id {
            Some(hit_account_id) => hit_account_id == active_account_id,
            None => allowed_repository_ids.contains(&repository_id),
        };

        if account_match && allowed_repository_ids.contains(&repository_id) {
            matches.insert(repository_id, semantic_score_from_hit(&hit));
        }
    }

    Ok(matches)
}

let semantic_matches = load_semantic_matches(&rows, vector_store, account.id, query).await?;
```

- [ ] **Step 4: Run the AI finder tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test ai_finder_tests`

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/search/ai_finder.rs src-tauri/src/search/repository_indexer.rs src-tauri/tests/ai_finder_tests.rs
git commit -m "feat: isolate semantic search hits by active account"
```

### Task 6: Final Session-State Polish And Verification

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Add the remaining frontend contract and session reset assertions**

```tsx
it("clears local repository and task state after sign out", async () => {
  const user = userEvent.setup();
  apiMocks.hasTauriRuntime.mockReturnValue(true);
  apiMocks.getSettings.mockResolvedValue(connectedSettings);
  apiMocks.getDashboard.mockResolvedValue(connectedDashboard);
  apiMocks.listRepositories.mockResolvedValue({ total: 1, repositories: [browseRepository] });
  apiMocks.saveSettings.mockResolvedValue(disconnectedSettings);

  render(<App />);
  await user.click(screen.getByRole("button", { name: "Browse" }));
  expect(await screen.findByText("tauri-apps/tauri")).toBeInTheDocument();

  const status = await screen.findByRole("region", { name: "Workspace status" });
  await user.click(within(status).getByRole("button", { name: "Sign out" }));

  await waitFor(() => expect(screen.queryByText("tauri-apps/tauri")).not.toBeInTheDocument());
  expect(screen.getByRole("button", { name: "Connect GitHub" })).toBeInTheDocument();
});
```

- [ ] **Step 2: Update frontend type definitions for the new save-settings patch**

```ts
export interface SaveSettingsInput {
  github_client_id?: string | null;
  github_client_secret?: string | null;
  github_token?: string | null;
  active_account_id?: number | null;
  // existing fields...
}
```

- [ ] **Step 3: Run the full targeted verification suite**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests --test sync_runs_tests --test task_center_tests --test ai_finder_tests --test repository_indexer_tests`

Run: `npm --prefix frontend run test -- src/App.test.tsx`

Expected: PASS.

- [ ] **Step 4: Run the previous regression suite that covers the touched product surfaces**

Run: `npm --prefix frontend run test -- src/__tests__/sync-center.test.tsx src/__tests__/repository-detail.test.tsx src/__tests__/ai-finder.test.tsx src/__tests__/task-center-page.test.tsx`

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test task_runner_tests`

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add frontend/src/types.ts frontend/src/App.tsx frontend/src/App.test.tsx src-tauri/tests/command_contract_tests.rs
git commit -m "test: verify active account isolation end to end"
```

## Self-Review

**Spec coverage:** All approved scope items are covered.
- `active_account_id`: Task 1
- logout clears active account: Task 2
- sync runs scoped to account: Task 2
- task center/dashboard scoped to active account: Task 3
- account-aware vector ids: Task 4
- AI semantic filtering and legacy compatibility: Task 5
- frontend sign-out behavior and regression verification: Task 6

**Placeholder scan:** No `TODO`, `TBD`, or deferred implementation markers remain in the task steps.

**Type consistency:** The plan consistently uses `active_account_id: Option<i64>` in Rust and `active_account_id?: number | null` in TypeScript. Sync-run creation consistently uses `NewSyncRun { account_id, trigger_source }`, and vector parsing consistently uses `repository_scope_from_vector_doc_id`.
