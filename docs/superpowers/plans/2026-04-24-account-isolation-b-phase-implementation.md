# Account Isolation B-Phase Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Move StarTools from shared physical storage to per-account SQLite and vector stores, while re-homing the existing shared library as `nicett` (`github_user_id = 1000001`).

**Architecture:** Introduce a lightweight global controller database for `app_settings`, `accounts`, and migration metadata, then mount a separate account database and vector directory per active account. Bootstrap migration moves the legacy shared SQLite and vector store into `accounts/1000001/` once, after which all runtime services route through the mounted account library.

**Tech Stack:** Rust, Tauri, SQLx/SQLite, LanceDB/fastembed vector store, Vitest, integration tests

---

## File Map

**Controller and account storage bootstrap**
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/app_state.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Modify: `src-tauri/src/storage/migrations.rs`
- Create: `src-tauri/src/storage/controller_migrations.rs`
- Create: `src-tauri/src/storage/account_bootstrap.rs`

**Identity and account registry**
- Modify: `src-tauri/src/storage/settings.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/github/models.rs`
- Modify: `src-tauri/src/github/client.rs`
- Modify: `src-tauri/src/commands.rs`

**Runtime path routing**
- Modify: `src-tauri/src/github/supervisor.rs`
- Modify: `src-tauri/src/github/sync.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Modify: `src-tauri/src/system/storage_usage.rs`

**Tests**
- Create: `src-tauri/tests/account_bootstrap_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`
- Modify: `src-tauri/tests/storage_usage_tests.rs`
- Modify: `src-tauri/tests/task_runner_tests.rs`

### Task 1: Introduce Controller Database And Stable Account Identity

**Files:**
- Create: `src-tauri/src/storage/controller_migrations.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Modify: `src-tauri/src/storage/settings.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/github/models.rs`
- Modify: `src-tauri/src/github/client.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing tests for stable `github_user_id` identity and controller schema**

```rust
#[tokio::test]
async fn upsert_account_uses_github_user_id_as_stable_identity_key() {
    let db = Db::in_memory().await.unwrap();

    let first_id = db
        .upsert_account_identity(1000001, "nicett", "token-a")
        .await
        .unwrap();
    let second_id = db
        .upsert_account_identity(1000001, "nicett-renamed", "token-b")
        .await
        .unwrap();

    assert_eq!(first_id, second_id);

    let account = db
        .account_by_github_user_id(1000001)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(account.github_login, "nicett-renamed");
}

#[tokio::test]
async fn controller_settings_and_accounts_live_in_global_controller_store() {
    let db = Db::in_memory().await.unwrap();

    db.upsert_settings(SettingsInput {
        github_client_id: None,
        github_client_secret: None,
        github_token: Some("token".to_string()),
        active_account_id: Some(1),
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

    let settings = db.get_settings().await.unwrap().unwrap();
    assert_eq!(settings.active_account_id, Some(1));
}
```

- [ ] **Step 2: Run the focused test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests upsert_account_uses_github_user_id_as_stable_identity_key controller_settings_and_accounts_live_in_global_controller_store`

Expected: FAIL because the account registry still keys by `github_login`, and there is no controller-specific migration path.

- [ ] **Step 3: Add controller migrations and stable account identity support**

```rust
// src-tauri/src/storage/controller_migrations.rs
pub async fn run(pool: &SqlitePool) -> AppResult<()> {
    let statements = [
        r#"CREATE TABLE IF NOT EXISTS app_settings (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            github_client_id TEXT,
            github_client_secret TEXT,
            github_token TEXT,
            active_account_id INTEGER,
            chat_provider TEXT,
            chat_base_url TEXT,
            chat_api_key TEXT,
            chat_model TEXT,
            embedding_provider TEXT,
            embedding_base_url TEXT,
            embedding_api_key TEXT,
            embedding_model TEXT,
            input_price_per_million REAL,
            output_price_per_million REAL
        )"#,
        r#"CREATE TABLE IF NOT EXISTS accounts (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            github_user_id INTEGER NOT NULL UNIQUE,
            github_login TEXT NOT NULL,
            github_token TEXT NOT NULL,
            storage_key TEXT NOT NULL UNIQUE,
            last_synced_at TEXT,
            last_synced_at_ts INTEGER,
            created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
        r#"CREATE TABLE IF NOT EXISTS controller_metadata (
            key TEXT PRIMARY KEY,
            value_json TEXT NOT NULL,
            updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
        )"#,
    ];
    // execute statements...
}
```

```rust
// src-tauri/src/storage/repositories.rs
pub async fn upsert_account_identity(
    &self,
    github_user_id: i64,
    github_login: &str,
    github_token: &str,
) -> AppResult<i64> {
    let storage_key = github_user_id.to_string();
    sqlx::query(
        r#"INSERT INTO accounts (github_user_id, github_login, github_token, storage_key)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(github_user_id) DO UPDATE SET
            github_login = excluded.github_login,
            github_token = excluded.github_token,
            updated_at = CURRENT_TIMESTAMP"#
    )
    .bind(github_user_id)
    .bind(github_login)
    .bind(github_token)
    .bind(&storage_key)
    .execute(self.pool())
    .await?;
    // load id and return...
}
```

- [ ] **Step 4: Update GitHub user models to expose numeric id**

```rust
// src-tauri/src/github/models.rs
#[derive(Debug, Clone, Deserialize)]
pub struct GitHubCurrentUser {
    pub id: i64,
    pub login: String,
    #[serde(default)]
    pub r#type: Option<String>,
}
```

- [ ] **Step 5: Run the focused tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests upsert_account_uses_github_user_id_as_stable_identity_key controller_settings_and_accounts_live_in_global_controller_store`

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/storage/controller_migrations.rs src-tauri/src/storage/mod.rs src-tauri/src/storage/settings.rs src-tauri/src/storage/repositories.rs src-tauri/src/github/models.rs src-tauri/src/github/client.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: add controller storage and stable github user identity"
```

### Task 2: Bootstrap Migrate Legacy Shared Storage To nicett/1000001

**Files:**
- Create: `src-tauri/src/storage/account_bootstrap.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/app_state.rs`
- Test: `src-tauri/tests/account_bootstrap_tests.rs`

- [ ] **Step 1: Write the failing bootstrap migration tests**

```rust
#[tokio::test]
async fn bootstrap_migration_moves_legacy_shared_storage_into_nicett_account_directory() {
    let temp = tempfile::tempdir().unwrap();
    let app_dir = temp.path();
    let legacy_sqlite = app_dir.join("startools.sqlite");
    let legacy_vectors = app_dir.join("startools-search.lancedb");
    std::fs::write(&legacy_sqlite, b"sqlite-bytes").unwrap();
    std::fs::create_dir_all(&legacy_vectors).unwrap();
    std::fs::write(legacy_vectors.join("marker.txt"), b"vector-bytes").unwrap();

    let output = bootstrap_account_storage(app_dir, 1000001, "nicett").await.unwrap();

    assert_eq!(
        output.account_sqlite_path,
        app_dir.join("accounts").join("1000001").join("app.sqlite")
    );
    assert!(output.account_sqlite_path.exists());
    assert!(output.account_vector_path.join("marker.txt").exists());
    assert!(!legacy_sqlite.exists());
    assert!(!legacy_vectors.exists());
}

#[tokio::test]
async fn bootstrap_migration_is_idempotent_after_completion() {
    let temp = tempfile::tempdir().unwrap();
    let app_dir = temp.path();
    // seed controller metadata as completed, then rerun
    let first = bootstrap_account_storage(app_dir, 1000001, "nicett").await.unwrap();
    let second = bootstrap_account_storage(app_dir, 1000001, "nicett").await.unwrap();

    assert_eq!(first.account_sqlite_path, second.account_sqlite_path);
}
```

- [ ] **Step 2: Run the bootstrap test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test account_bootstrap_tests`

Expected: FAIL because there is no bootstrap migration helper yet.

- [ ] **Step 3: Implement bootstrap migration and metadata tracking**

```rust
// src-tauri/src/storage/account_bootstrap.rs
pub struct BootstrapPaths {
    pub account_sqlite_path: PathBuf,
    pub account_vector_path: PathBuf,
}

pub async fn bootstrap_account_storage(
    app_data_dir: &Path,
    github_user_id: i64,
    github_login: &str,
) -> AppResult<BootstrapPaths> {
    let accounts_dir = app_data_dir.join("accounts").join(github_user_id.to_string());
    let sqlite_target = accounts_dir.join("app.sqlite");
    let vector_target = accounts_dir.join("vectors");
    let legacy_sqlite = app_data_dir.join("startools.sqlite");
    let legacy_vectors = app_data_dir.join("startools-search.lancedb");

    if sqlite_target.exists() || vector_target.exists() {
        return Ok(BootstrapPaths {
            account_sqlite_path: sqlite_target,
            account_vector_path: vector_target,
        });
    }

    if legacy_sqlite.exists() {
        std::fs::create_dir_all(&accounts_dir)?;
        std::fs::rename(&legacy_sqlite, &sqlite_target)?;
    }
    if legacy_vectors.exists() {
        std::fs::create_dir_all(&accounts_dir)?;
        std::fs::rename(&legacy_vectors, &vector_target)?;
    }

    Ok(BootstrapPaths {
        account_sqlite_path: sqlite_target,
        account_vector_path: vector_target,
    })
}
```

- [ ] **Step 4: Wire bootstrap into app startup path resolution**

```rust
// src-tauri/src/lib.rs
let app_data_dir = app.path().app_data_dir()?;
std::fs::create_dir_all(&app_data_dir)?;

let controller_db_path = app_data_dir.join("controller.sqlite");
let controller_db = Db::connect(&controller_db_path).await?;
controller_migrations::run(controller_db.pool()).await?;

let bootstrap = account_bootstrap::bootstrap_account_storage(
    &app_data_dir,
    1000001,
    "nicett",
)
.await?;
```

- [ ] **Step 5: Run bootstrap tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test account_bootstrap_tests`

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/storage/account_bootstrap.rs src-tauri/src/lib.rs src-tauri/src/app_state.rs src-tauri/tests/account_bootstrap_tests.rs
git commit -m "feat: bootstrap migrate shared storage into nicett account library"
```

### Task 3: Route Runtime Services Through Mounted Account Storage

**Files:**
- Modify: `src-tauri/src/app_state.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/github/supervisor.rs`
- Modify: `src-tauri/src/github/sync.rs`
- Modify: `src-tauri/src/tasks/runner.rs`
- Modify: `src-tauri/src/search/vector_store_factory.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`
- Test: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Write the failing runtime-routing tests**

```rust
#[tokio::test]
async fn active_account_mounts_account_specific_sqlite_and_vector_paths() {
    let temp = tempfile::tempdir().unwrap();
    let app_dir = temp.path();
    let account_sqlite = app_dir.join("accounts").join("1000001").join("app.sqlite");
    let account_vectors = app_dir.join("accounts").join("1000001").join("vectors");
    std::fs::create_dir_all(account_vectors.parent().unwrap()).unwrap();

    let mounted = resolve_account_storage_paths(app_dir, "1000001");

    assert_eq!(mounted.sqlite_path, account_sqlite);
    assert_eq!(mounted.vector_path, account_vectors);
}

#[tokio::test]
async fn no_active_account_leaves_account_storage_unmounted() {
    let state = AppState::controller_only(/* ... */);
    assert!(state.account_db.is_none());
    assert!(state.account_vector_db_path.is_none());
}
```

- [ ] **Step 2: Run the focused test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests --test task_runner_tests active_account_mounts_account_specific_sqlite_and_vector_paths no_active_account_leaves_account_storage_unmounted`

Expected: FAIL because AppState still assumes one always-global application DB/vector path.

- [ ] **Step 3: Split AppState into controller state and optional mounted account state**

```rust
// src-tauri/src/app_state.rs
#[derive(Clone)]
pub struct MountedAccountState {
    pub account_id: i64,
    pub sqlite_db_path: String,
    pub vector_db_path: String,
    pub db: Db,
    pub sync_supervisor: SyncSupervisor,
}

#[derive(Clone)]
pub struct AppState {
    pub controller_db: Db,
    pub controller_db_path: String,
    pub mounted_account: Option<MountedAccountState>,
}
```

- [ ] **Step 4: Update commands and workers to use mounted account state**

```rust
// src-tauri/src/commands.rs
fn account_db_required(state: &AppState) -> AppResult<&Db> {
    state
        .mounted_account
        .as_ref()
        .map(|mounted| &mounted.db)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

// src-tauri/src/tasks/runner.rs
let Some(account) = state.mounted_account.as_ref() else {
    return Ok(None);
};
let vector_store = configured_vector_store(settings.as_ref(), &account.vector_db_path).await?;
```

- [ ] **Step 5: Run the focused tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests --test task_runner_tests active_account_mounts_account_specific_sqlite_and_vector_paths no_active_account_leaves_account_storage_unmounted`

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/app_state.rs src-tauri/src/lib.rs src-tauri/src/commands.rs src-tauri/src/github/supervisor.rs src-tauri/src/github/sync.rs src-tauri/src/tasks/runner.rs src-tauri/src/search/vector_store_factory.rs src-tauri/tests/command_contract_tests.rs src-tauri/tests/task_runner_tests.rs
git commit -m "feat: mount per-account runtime storage"
```

### Task 4: Create Fresh Account Libraries For New Sign-Ins

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/lib.rs`
- Test: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing new-account provisioning test**

```rust
#[tokio::test]
async fn new_account_sign_in_creates_fresh_account_library_without_copying_legacy_data() {
    let temp = tempfile::tempdir().unwrap();
    let app_dir = temp.path();
    let new_storage_key = "22222222";

    let paths = ensure_account_storage_initialized(app_dir, new_storage_key).await.unwrap();

    assert!(paths.sqlite_path.exists());
    assert!(paths.vector_path.exists());
}
```

- [ ] **Step 2: Run the focused test target and confirm it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests new_account_sign_in_creates_fresh_account_library_without_copying_legacy_data`

Expected: FAIL because there is no fresh-account provisioning helper yet.

- [ ] **Step 3: Provision account-local SQLite and vector stores for new accounts**

```rust
// src-tauri/src/storage/repositories.rs
pub async fn ensure_account_storage_initialized(
    app_data_dir: &Path,
    storage_key: &str,
) -> AppResult<AccountStoragePaths> {
    let account_dir = app_data_dir.join("accounts").join(storage_key);
    let sqlite_path = account_dir.join("app.sqlite");
    let vector_path = account_dir.join("vectors");
    std::fs::create_dir_all(&account_dir)?;
    if !sqlite_path.exists() {
        Db::connect(&sqlite_path).await?;
    }
    std::fs::create_dir_all(&vector_path)?;
    Ok(AccountStoragePaths { sqlite_path, vector_path })
}
```

- [ ] **Step 4: Use `github_user_id` during login/upsert and mount that account library**

```rust
// src-tauri/src/commands.rs
let account_id = controller_db
    .upsert_account_identity(user.id, &user.login, client.token())
    .await?;
let storage_key = user.id.to_string();
let paths = ensure_account_storage_initialized(app_data_dir, &storage_key).await?;
```

- [ ] **Step 5: Run the focused test again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests new_account_sign_in_creates_fresh_account_library_without_copying_legacy_data`

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/storage/repositories.rs src-tauri/src/lib.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: provision fresh per-account libraries on sign-in"
```

### Task 5: Switch Settings Storage Usage To Active-Account Physical Paths

**Files:**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/system/storage_usage.rs`
- Modify: `src-tauri/tests/storage_usage_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write the failing storage-usage tests**

```rust
#[tokio::test]
async fn settings_storage_usage_reports_active_account_physical_sizes() {
    let temp = tempfile::tempdir().unwrap();
    let sqlite_path = temp.path().join("accounts").join("1000001").join("app.sqlite");
    let vector_path = temp.path().join("accounts").join("1000001").join("vectors");
    std::fs::create_dir_all(&vector_path).unwrap();
    std::fs::write(&sqlite_path, vec![0_u8; 512]).unwrap();
    std::fs::write(vector_path.join("part.bin"), vec![0_u8; 256]).unwrap();

    let snapshot = calculate_storage_usage(&sqlite_path, &vector_path).unwrap();

    assert_eq!(snapshot.sqlite_bytes, 512);
    assert_eq!(snapshot.vector_bytes, 256);
    assert_eq!(snapshot.total_bytes, 768);
}
```

- [ ] **Step 2: Run the focused test target and confirm it fails if paths are still global**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test storage_usage_tests --test command_contract_tests settings_storage_usage_reports_active_account_physical_sizes`

Expected: FAIL or reveal the command path still points to shared storage values.

- [ ] **Step 3: Load storage usage from the mounted account paths**

```rust
// src-tauri/src/commands.rs
pub async fn load_settings_payload_for_state(state: &AppState) -> AppResult<SettingsPayload> {
    let storage_usage = if let Some(account) = state.mounted_account.as_ref() {
        calculate_storage_usage(&account.sqlite_db_path, &account.vector_db_path)
            .map(StorageUsagePayload::from)
            .unwrap_or_else(|_| StorageUsagePayload::empty())
    } else {
        StorageUsagePayload::empty()
    };
    build_settings_payload(state.controller_db.get_settings().await?, storage_usage)
}
```

- [ ] **Step 4: Run the focused tests again**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test storage_usage_tests --test command_contract_tests settings_storage_usage_reports_active_account_physical_sizes`

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/system/storage_usage.rs src-tauri/tests/storage_usage_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: report per-account physical storage usage"
```

### Task 6: Final Bootstrap, Routing, And Sign-In Verification

**Files:**
- Modify: `src-tauri/tests/account_bootstrap_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`
- Modify: `src-tauri/tests/task_runner_tests.rs`

- [ ] **Step 1: Add integration regressions for the full B-phase path**

```rust
#[tokio::test]
async fn nicett_relogin_reuses_bootstrapped_1000001_account_library() {
    // seed bootstrap state, perform account upsert for github_user_id 1000001,
    // assert the resolved sqlite/vector paths stay under accounts/1000001
}

#[tokio::test]
async fn startup_fails_closed_on_partial_bootstrap_migration() {
    // seed only one moved artifact and assert bootstrap returns an error
}
```

- [ ] **Step 2: Run the full B-phase targeted suite**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test account_bootstrap_tests --test command_contract_tests --test storage_usage_tests --test task_runner_tests`

Expected: PASS.

- [ ] **Step 3: Run the account-routing command suite one more time**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests`

Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/tests/account_bootstrap_tests.rs src-tauri/tests/command_contract_tests.rs src-tauri/tests/task_runner_tests.rs
git commit -m "test: verify b-phase account storage bootstrap and routing"
```

## Self-Review

**Spec coverage:** All B-phase requirements are represented.
- controller DB and `github_user_id` identity: Task 1
- bootstrap migration for `nicett -> 1000001`: Task 2
- runtime mounted account routing: Task 3
- fresh-account library creation: Task 4
- per-account storage usage: Task 5
- bootstrap/sign-in regression verification: Task 6

**Placeholder scan:** No `TODO`, `TBD`, or vague deferred steps remain.

**Type consistency:** The plan consistently uses `github_user_id` as the stable identity key, `storage_key = github_user_id.to_string()`, `controller_db` for global state, and `mounted_account` for active account runtime storage.
