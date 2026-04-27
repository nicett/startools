# Account Session And Purge Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add non-destructive sign-out plus destructive `purge and sign out` for the active account, while preserving per-account library reuse on re-login.

**Architecture:** Keep all session authority in `controller.sqlite`, keep physical account libraries under `accounts/<github_user_id>/`, and add two dedicated Tauri commands for session teardown. Frontend keeps quick sign-out in the top GitHub status area and exposes the destructive purge flow in Settings with locale-specific typed confirmation.

**Tech Stack:** Rust, Tauri, SQLx/SQLite, React, TypeScript, Vitest

---

## File Structure

- Modify: `src-tauri/src/commands.rs`
  Add dedicated sign-out and purge commands, payload helpers, active-work guards, and backend unit tests.
- Modify: `src-tauri/src/app_state.rs`
  Reuse mounted-account replacement helpers so session teardown can unmount runtime state safely.
- Modify: `src-tauri/src/storage/repositories.rs`
  Add controller-account deletion helper and current-account library path lookup support if needed.
- Modify: `src-tauri/src/storage/tasks.rs`
  Add a helper to detect running repository tasks for the active account.
- Modify: `src-tauri/src/storage/sync_runs.rs`
  Add a helper to detect an active sync run for the active account.
- Modify: `src-tauri/src/lib.rs`
  Register the new Tauri commands.
- Modify: `frontend/src/lib/api.ts`
  Add client wrappers for sign-out and purge commands.
- Modify: `frontend/src/types.ts`
  Add any response types needed by the new commands if they differ from existing settings/dashboard payloads.
- Modify: `frontend/src/components/WorkspaceToolbarStatus.tsx`
  Keep normal sign-out in the top status area and wire it to the new non-destructive command.
- Modify: `frontend/src/components/SettingsPage.tsx`
  Add the `Account and Storage` section with inline purge confirmation UI and locale-specific confirmation word behavior.
- Modify: `frontend/src/App.tsx`
  Orchestrate the new command calls, refresh settings/dashboard/session state, and surface success/failure messages.
- Modify: `frontend/src/i18n/resources.ts`
  Add copy for account-and-storage section, purge warnings, confirmation prompts, and success/error messages in `zh-CN` and `en`.
- Modify: `src-tauri/tests/command_contract_tests.rs`
  Add backend integration tests for sign-out and purge flows.
- Modify: `frontend/src/__tests__/settings-page.test.tsx`
  Add Settings purge UI tests.
- Modify: `frontend/src/App.test.tsx`
  Add command wiring tests for sign-out and purge flows.

### Task 1: Add Backend Sign-Out Command

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing backend sign-out test**

```rust
#[tokio::test]
async fn sign_out_clears_session_and_keeps_account_storage() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("sign-out-keeps-storage");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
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
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(
            controller_db.clone(),
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    );

    let payload = sign_out_current_account_payload(&state).await.unwrap();
    let settings = controller_db.get_settings().await.unwrap().unwrap();

    assert!(!payload.github_configured);
    assert_eq!(settings.github_token, None);
    assert_eq!(settings.active_account_id, None);
    assert!(state.mounted_account().is_none());
    assert!(account_paths.sqlite_path.exists());
    assert!(account_paths.vector_path.exists());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests sign_out_clears_session_and_keeps_account_storage`
Expected: FAIL with missing `sign_out_current_account_payload` or equivalent teardown helper.

- [ ] **Step 3: Implement the minimal sign-out backend flow**

```rust
async fn sign_out_current_account_payload(state: &AppState) -> AppResult<SettingsPayload> {
    state.controller_db.clear_github_session().await?;
    state.replace_mounted_account(None);
    load_settings_payload_for_state(state).await
}

#[tauri::command]
pub async fn sign_out_current_account(
    state: State<'_, AppState>,
) -> Result<SettingsPayload, CommandError> {
    sign_out_current_account_payload(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to sign out"))
}
```

- [ ] **Step 4: Register the command**

```rust
.invoke_handler(tauri::generate_handler![
    commands::get_dashboard,
    commands::get_task_center,
    commands::get_sync_center,
    commands::get_settings,
    commands::save_settings,
    commands::start_github_login,
    commands::sign_out_current_account,
    commands::purge_current_account_and_sign_out,
    commands::request_github_star_sync,
    commands::sync_github_stars,
    commands::test_chat_model,
    commands::analyze_repository,
    commands::open_external_url,
    commands::list_repositories,
    commands::get_repository_detail,
    commands::semantic_search,
    commands::run_ai_finder
])
```

- [ ] **Step 5: Run test to verify it passes**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests sign_out_clears_session_and_keeps_account_storage`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add non-destructive account sign-out"
```

### Task 2: Add Active-Work Guards And Controller Purge Helpers

**Files:**
- Modify: `src-tauri/src/storage/tasks.rs`
- Modify: `src-tauri/src/storage/sync_runs.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing purge-guard test for running sync**

```rust
#[tokio::test]
async fn purge_rejects_when_sync_is_running() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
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
        })
        .await
        .unwrap();
    let run_id = account_db
        .create_sync_run(account_id, SyncTriggerSource::Manual)
        .await
        .unwrap();
    account_db
        .mark_sync_run_started(run_id, SyncRunStage::FetchingStars)
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(controller_db, account_id, account_db, "app.sqlite", "vectors"),
    );

    let error = purge_current_account_and_sign_out_payload(&state).await.unwrap_err();

    assert!(error.to_string().contains("running"));
}
```

- [ ] **Step 2: Write the failing purge-guard test for running repository tasks**

```rust
#[tokio::test]
async fn purge_rejects_when_repository_tasks_are_running() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let account_db = Db::in_memory().await.unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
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
        })
        .await
        .unwrap();
    let task_id = account_db
        .enqueue_task(NewTask {
            kind: TaskKind::AnalyzeRepo,
            payload: serde_json::json!({ "repository_id": 1 }),
        })
        .await
        .unwrap();
    account_db.mark_task_running(task_id).await.unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(controller_db, account_id, account_db, "app.sqlite", "vectors"),
    );

    let error = purge_current_account_and_sign_out_payload(&state).await.unwrap_err();

    assert!(error.to_string().contains("running"));
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests purge_rejects_when_`
Expected: FAIL because purge command/helper and active-work checks do not exist yet.

- [ ] **Step 4: Add minimal storage helpers**

```rust
impl Db {
    pub async fn has_running_repository_tasks(&self) -> AppResult<bool> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM tasks WHERE status = 'running' AND kind != 'sync_stars'",
        )
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count running repository tasks: {err}")))?;
        Ok(count > 0)
    }

    pub async fn has_running_sync(&self, account_id: i64) -> AppResult<bool> {
        let count: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM sync_runs WHERE account_id = ?1 AND status = 'running'",
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count running sync runs: {err}")))?;
        Ok(count > 0)
    }

    pub async fn delete_account_by_id(&self, account_id: i64) -> AppResult<()> {
        sqlx::query("DELETE FROM accounts WHERE id = ?1")
            .bind(account_id)
            .execute(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("delete account {account_id}: {err}")))?;
        Ok(())
    }
}
```

- [ ] **Step 5: Run tests to verify they still fail for the right reason**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests purge_rejects_when_`
Expected: FAIL now points to missing purge orchestration, not missing helper methods.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/storage/tasks.rs src-tauri/src/storage/sync_runs.rs src-tauri/src/storage/repositories.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add account purge guards and controller helpers"
```

### Task 3: Add Backend Purge Command

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing destructive purge test**

```rust
#[tokio::test]
async fn purge_deletes_active_account_storage_and_controller_row() {
    let controller_db = Db::controller_in_memory().await.unwrap();
    let app_data_dir = unique_temp_path("purge-account");
    let account_paths = ensure_account_storage_initialized(&app_data_dir, "1000001")
        .await
        .unwrap();
    std::fs::write(&account_paths.sqlite_path, b"sqlite").unwrap();
    std::fs::write(account_paths.vector_path.join("segment.bin"), b"vector").unwrap();
    let account_id = controller_db
        .upsert_account_identity(1000001, "nicett", "token")
        .await
        .unwrap();
    controller_db
        .upsert_settings(SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some("token".to_string()),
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
        })
        .await
        .unwrap();
    let state = AppState::with_mounted_account(
        controller_db.clone(),
        "controller.sqlite",
        MountedAccountState::new(
            controller_db.clone(),
            account_id,
            Db::connect(&account_paths.sqlite_path).await.unwrap(),
            account_paths.sqlite_path.to_string_lossy().into_owned(),
            account_paths.vector_path.to_string_lossy().into_owned(),
        ),
    );

    let payload = purge_current_account_and_sign_out_payload(&state).await.unwrap();

    assert!(!payload.github_configured);
    assert!(state.mounted_account().is_none());
    assert!(!account_paths.sqlite_path.exists());
    assert!(!account_paths.vector_path.exists());
    assert!(controller_db.account_by_github_user_id(1000001).await.unwrap().is_none());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests purge_deletes_active_account_storage_and_controller_row`
Expected: FAIL with missing purge helper/command.

- [ ] **Step 3: Implement the minimal purge flow**

```rust
async fn purge_current_account_and_sign_out_payload(state: &AppState) -> AppResult<SettingsPayload> {
    let current_account = current_account_required_from_controller(state).await?;
    let mounted = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    if mounted.db.has_running_sync(current_account.id).await? {
        return Err(AppError::Config(
            "Cannot purge account while sync is still running".to_string(),
        ));
    }
    if mounted.db.has_running_repository_tasks().await? {
        return Err(AppError::Config(
            "Cannot purge account while repository tasks are still running".to_string(),
        ));
    }

    let account_root = std::path::Path::new(&mounted.sqlite_db_path)
        .parent()
        .ok_or_else(|| AppError::Storage("resolve account root".to_string()))?
        .to_path_buf();
    std::fs::remove_dir_all(&account_root)
        .map_err(|err| AppError::Storage(format!("delete account storage: {err}")))?;
    state.controller_db.delete_account_by_id(current_account.id).await?;
    state.controller_db.clear_github_session().await?;
    state.replace_mounted_account(None);
    load_settings_payload_for_state(state).await
}

#[tauri::command]
pub async fn purge_current_account_and_sign_out(
    state: State<'_, AppState>,
) -> Result<SettingsPayload, CommandError> {
    purge_current_account_and_sign_out_payload(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to purge account and sign out"))
}
```

- [ ] **Step 4: Run the purge tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests purge_`
Expected: PASS for purge success and guard tests.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add destructive account purge command"
```

### Task 4: Wire Frontend API And App Orchestration

**Files:**
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/App.tsx`
- Test: `frontend/src/App.test.tsx`

- [ ] **Step 1: Write the failing App sign-out wiring test**

```tsx
test("sign out keeps account data but clears the active session", async () => {
  vi.mocked(api.signOutCurrentAccount).mockResolvedValue({
    ...configuredSettings,
    github_configured: false,
  });

  render(<App />);
  await screen.findByText("GitHub");
  await user.click(screen.getByRole("button", { name: /退出登录|Sign out/i }));

  await waitFor(() => expect(api.signOutCurrentAccount).toHaveBeenCalledTimes(1));
  expect(await screen.findByText(/已退出登录|Signed out/i)).toBeInTheDocument();
});
```

- [ ] **Step 2: Write the failing App purge wiring test**

```tsx
test("purge command refreshes the app into an unsigned state", async () => {
  vi.mocked(api.purgeCurrentAccountAndSignOut).mockResolvedValue({
    ...configuredSettings,
    github_configured: false,
  });

  render(<App />);
  await screen.findByText("GitHub");
  await user.type(screen.getByLabelText(/确认|CONFIRM/i), "确认");
  await user.click(screen.getByRole("button", { name: /清理并退出|Purge and Sign out/i }));

  await waitFor(() => expect(api.purgeCurrentAccountAndSignOut).toHaveBeenCalledTimes(1));
  expect(await screen.findByText(/已清理当前账号本地数据并退出登录|Purged local data/i)).toBeInTheDocument();
});
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `npm --prefix frontend run test -- src/App.test.tsx`
Expected: FAIL because API wrappers and App handlers do not exist yet.

- [ ] **Step 4: Add minimal API wrappers**

```ts
export async function signOutCurrentAccount() {
  return invoke<SettingsPayload>("sign_out_current_account");
}

export async function purgeCurrentAccountAndSignOut() {
  return invoke<SettingsPayload>("purge_current_account_and_sign_out");
}
```

- [ ] **Step 5: Add App handlers**

```tsx
async function handleSignOutCurrentAccount() {
  const nextSettings = await api.signOutCurrentAccount();
  setSettings(nextSettings);
  setDashboard((current) => ({ ...current, github_login: null, last_synced_at_ts: null }));
  setStatusMessage(t("settings.signOutSuccess"));
}

async function handlePurgeCurrentAccountAndSignOut() {
  const nextSettings = await api.purgeCurrentAccountAndSignOut();
  setSettings(nextSettings);
  setDashboard((current) => ({ ...current, github_login: null, last_synced_at_ts: null }));
  setStatusMessage(t("settings.purgeSuccess"));
}
```

- [ ] **Step 6: Pass handlers into toolbar and settings**

```tsx
<WorkspaceToolbarStatus
  ...
  onDisconnectGitHub={handleSignOutCurrentAccount}
/>
<SettingsPage
  ...
  onSignOutCurrentAccount={handleSignOutCurrentAccount}
  onPurgeCurrentAccountAndSignOut={handlePurgeCurrentAccountAndSignOut}
/>
```

- [ ] **Step 7: Run tests to verify they pass**

Run: `npm --prefix frontend run test -- src/App.test.tsx`
Expected: PASS

- [ ] **Step 8: Commit**

```bash
git add frontend/src/lib/api.ts frontend/src/types.ts frontend/src/App.tsx frontend/src/App.test.tsx
git commit -m "feat: wire account sign-out and purge flows"
```

### Task 5: Build Settings Purge UI

**Files:**
- Modify: `frontend/src/components/SettingsPage.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Test: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] **Step 1: Write the failing confirmation-word test for Chinese**

```tsx
test("keeps purge button disabled until zh-CN confirmation text matches exactly", async () => {
  render(
    <SettingsPage
      settings={configuredSettings}
      currentLocale="zh-CN"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onTestChatConnection={vi.fn()}
      onSignOutCurrentAccount={vi.fn()}
      onPurgeCurrentAccountAndSignOut={vi.fn()}
    />,
  );

  const button = screen.getByRole("button", { name: "清理并退出" });
  expect(button).toBeDisabled();
  await user.type(screen.getByLabelText("输入“确认”以继续"), "确认");
  expect(button).toBeEnabled();
});
```

- [ ] **Step 2: Write the failing confirmation-word test for English**

```tsx
test("keeps purge button disabled until en confirmation text matches exactly", async () => {
  render(
    <SettingsPage
      settings={configuredSettings}
      currentLocale="en"
      isSigningIn={false}
      isSyncing={false}
      isSavingAiSettings={false}
      isTestingChat={false}
      onLocaleChange={vi.fn()}
      onSignInWithGitHub={vi.fn()}
      onSyncStars={vi.fn()}
      onSaveAiSettings={vi.fn()}
      onTestChatConnection={vi.fn()}
      onSignOutCurrentAccount={vi.fn()}
      onPurgeCurrentAccountAndSignOut={vi.fn()}
    />,
  );

  const button = screen.getByRole("button", { name: "Purge and Sign out" });
  expect(button).toBeDisabled();
  await user.type(screen.getByLabelText('Type "CONFIRM" to continue'), "CONFIRM");
  expect(button).toBeEnabled();
});
```

- [ ] **Step 3: Run tests to verify they fail**

Run: `npm --prefix frontend run test -- src/__tests__/settings-page.test.tsx`
Expected: FAIL because the account-and-storage section and purge confirmation UI do not exist yet.

- [ ] **Step 4: Add the new Settings props and purge UI**

```tsx
interface SettingsPageProps {
  ...
  onSignOutCurrentAccount: () => void;
  onPurgeCurrentAccountAndSignOut: () => void;
}

const purgeConfirmationText = currentLocale === "zh-CN" ? "确认" : "CONFIRM";
const [purgeInput, setPurgeInput] = useState("");
const purgeEnabled = purgeInput.trim() === purgeConfirmationText;
```

```tsx
<div className="space-y-3 border-t pt-4">
  <div className="flex flex-wrap items-center justify-between gap-2">
    <h3 className="text-sm font-semibold">{t("settings.accountStorageSection")}</h3>
    <button className={buttonClassName} onClick={onSignOutCurrentAccount} type="button">
      {t("settings.signOut")}
    </button>
  </div>
  <p className="text-sm text-muted-foreground">{t("settings.accountStorageNotice")}</p>
  <label className="grid gap-1 text-sm">
    <span className="text-muted-foreground">{t("settings.purgeConfirmLabel", { text: purgeConfirmationText })}</span>
    <input
      className={fieldClassName}
      onChange={(event) => setPurgeInput(event.target.value)}
      type="text"
      value={purgeInput}
    />
  </label>
  <button
    className={`${buttonClassName} border-red-500 text-red-600`}
    disabled={!purgeEnabled}
    onClick={onPurgeCurrentAccountAndSignOut}
    type="button"
  >
    {t("settings.purgeAndSignOut")}
  </button>
</div>
```

- [ ] **Step 5: Add localized copy**

```ts
settings: {
  ...
  accountStorageSection: "账号与存储",
  accountStorageNotice: "退出登录不会删除当前账号的本地分析与向量数据，再次登录同账号会直接复用。",
  signOut: "退出登录",
  purgeAndSignOut: "清理并退出",
  purgeConfirmLabel: '输入“{{text}}”以继续',
  signOutSuccess: "已退出登录，当前账号本地数据已保留。",
  purgeSuccess: "已清理当前账号本地数据并退出登录。"
}
```

```ts
settings: {
  ...
  accountStorageSection: "Account and Storage",
  accountStorageNotice: "Signing out keeps the local analysis and vector data for this account so the same account can reuse it on the next login.",
  signOut: "Sign out",
  purgeAndSignOut: "Purge and Sign out",
  purgeConfirmLabel: 'Type "{{text}}" to continue',
  signOutSuccess: "Signed out. Local data for this account was kept.",
  purgeSuccess: "Purged local data for the current account and signed out."
}
```

- [ ] **Step 6: Run tests to verify they pass**

Run: `npm --prefix frontend run test -- src/__tests__/settings-page.test.tsx`
Expected: PASS

- [ ] **Step 7: Commit**

```bash
git add frontend/src/components/SettingsPage.tsx frontend/src/i18n/resources.ts frontend/src/__tests__/settings-page.test.tsx
git commit -m "feat: add account storage purge controls"
```

### Task 6: Final Verification

**Files:**
- Modify: none
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `frontend/src/App.test.tsx`
- Test: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] **Step 1: Run targeted backend tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests sign_out_clears_session_and_keeps_account_storage purge_rejects_when_sync_is_running purge_rejects_when_repository_tasks_are_running purge_deletes_active_account_storage_and_controller_row`
Expected: PASS

- [ ] **Step 2: Run targeted frontend tests**

Run: `npm --prefix frontend run test -- src/App.test.tsx src/__tests__/settings-page.test.tsx`
Expected: PASS

- [ ] **Step 3: Run broader regression tests**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests --test task_runner_tests --test github_sync_tests --lib`
Expected: PASS

- [ ] **Step 4: Record any spec coverage fixes before completion**

```text
Checklist:
- Normal sign-out keeps account library on disk
- Purge is blocked by running sync
- Purge is blocked by running repository tasks
- Purge deletes only the active account directory
- Settings requires locale-specific typed confirmation
- Top status area still exposes quick sign-out
```

- [ ] **Step 5: Commit final verification fixes if needed**

```bash
git add src-tauri/tests/command_contract_tests.rs frontend/src/App.test.tsx frontend/src/__tests__/settings-page.test.tsx
git commit -m "test: verify account session and purge flows"
```
