# GitHub Device Flow Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace GitHub web OAuth with a cancellable Device Flow that uses only a public client ID, verifies keyring persistence before account activation, preserves local account data, and leaves Star synchronization unchanged.

**Architecture:** Rust owns Device Flow HTTP calls, one memory-only pending session, polling, identity verification, secret persistence, rollback, and account mounting. React receives only an opaque local session ID and user-facing verification data, then renders an accessible dialog and invokes start, complete, and cancel commands. Legacy callback, PKCE, and client-secret paths are removed after the replacement path is covered by focused tests.

**Tech Stack:** Rust 2021, Tauri 2, Tokio, Reqwest, Serde, SQLx/SQLite, existing `SecretStore`/OS keyring, React 19, TypeScript 6, Vitest, Testing Library, i18next, lucide-react.

---

## File Responsibilities

- `src-tauri/src/github/oauth.rs`: Device Flow requests, bounded JSON reads, and typed poll outcomes.
- `src-tauri/src/github/models.rs`: Device code, token poll, and safe error types.
- `src-tauri/src/github/device_login.rs`: Single pending session, expiry, cancellation, and serialized starts.
- `src-tauri/src/app_state.rs`: Owns the shared pending-login store.
- `src-tauri/src/commands/oauth_config.rs`: Resolves a fork override or the official public client ID.
- `src-tauri/src/commands/oauth_login.rs`: Starts, polls, cancels, persists, rolls back, and mounts.
- `src-tauri/src/commands/command_payloads.rs`: Defines WebView-safe payloads and authorization state.
- `src-tauri/src/commands/settings_payload.rs`: Reports connected, disconnected, or reauthorization required.
- `src-tauri/src/storage/settings.rs` and `repositories.rs`: Verify controller/account token writes and restore snapshots.
- `frontend/src/hooks/useGithubAccountActions.ts`: Owns the frontend login state machine.
- `frontend/src/components/GitHubDeviceLoginDialog.tsx`: Accessible verification-code dialog.
- Project configuration and documentation: Remove callback/client-secret requirements and document Device Flow.

### Task 1: Public Client ID Resolution

**Files:**
- Modify: `src-tauri/src/commands/oauth_config.rs`
- Modify: `src-tauri/src/commands/tests.rs`

- [ ] **Step 1: Write failing resolver tests**

```rust
#[test]
fn github_client_id_override_wins_when_non_empty() {
    assert_eq!(resolve_github_client_id(Some("  fork-client  ")), "fork-client");
}

#[test]
fn github_client_id_uses_official_fallback() {
    assert_eq!(resolve_github_client_id(None), OFFICIAL_GITHUB_CLIENT_ID);
    assert_eq!(resolve_github_client_id(Some("   ")), OFFICIAL_GITHUB_CLIENT_ID);
}
```

- [ ] **Step 2: Run the tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml commands::tests::github_client_id -- --nocapture`

Expected: FAIL because the client-ID-only resolver does not exist.

- [ ] **Step 3: Implement client-ID-only resolution**

```rust
pub(super) const OFFICIAL_GITHUB_CLIENT_ID: &str = "Ov23li6lfP9lDSfpnrLW";

pub(super) fn resolve_github_client_id(embedded_override: Option<&str>) -> String {
    non_empty(embedded_override)
        .unwrap_or(OFFICIAL_GITHUB_CLIENT_ID)
        .to_string()
}

pub(super) fn embedded_github_client_id() -> String {
    resolve_github_client_id(option_env!("STARTOOLS_GITHUB_CLIENT_ID"))
}
```

Delete `EmbeddedGitHubOAuthConfig`, credential-pair resolution, settings fallback, and `STARTOOLS_GITHUB_CLIENT_SECRET` handling from this module.

- [ ] **Step 4: Run the focused tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml commands::tests::github_client_id -- --nocapture`

Expected: PASS for override trimming and official fallback.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/src/commands/oauth_config.rs src-tauri/src/commands/tests.rs
git commit -m "fix: resolve github login from public client id"
```

### Task 2: Device Flow HTTP Client

**Files:**
- Modify: `src-tauri/src/github/models.rs`
- Modify: `src-tauri/src/github/oauth.rs`
- Modify: `src-tauri/src/github/mod.rs`
- Modify: `src-tauri/tests/github_oauth_tests.rs`

- [ ] **Step 1: Replace web-flow tests with failing request-contract tests**

```rust
#[test]
fn device_code_request_contains_client_id_and_scope_only() {
    let client = GitHubOAuthClient::new("Iv1.local".to_string());
    let request = client.device_code_request().unwrap();
    let body = String::from_utf8(request.body().unwrap().as_bytes().unwrap().to_vec()).unwrap();
    assert_eq!(request.url().as_str(), "https://github.com/login/device/code");
    assert!(body.contains("client_id=Iv1.local"));
    assert!(body.contains("scope=read%3Auser+user%3Aemail"));
    for forbidden in ["client_secret", "redirect_uri", "code_verifier", "code_challenge"] {
        assert!(!body.contains(forbidden));
    }
}

#[test]
fn token_poll_uses_device_grant_without_client_secret() {
    let client = GitHubOAuthClient::new("Iv1.local".to_string());
    let request = client.token_poll_request("device-secret").unwrap();
    let body = String::from_utf8(request.body().unwrap().as_bytes().unwrap().to_vec()).unwrap();
    assert!(body.contains("client_id=Iv1.local"));
    assert!(body.contains("device_code=device-secret"));
    assert!(body.contains("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code"));
    assert!(!body.contains("client_secret"));
}
```

- [ ] **Step 2: Add failing response-mapping tests**

Use the existing local `TcpListener` pattern. Cover successful device-code/token JSON, `authorization_pending`, `slow_down`, `expired_token`, `access_denied`, `device_flow_disabled`, `incorrect_client_credentials`, non-success HTTP, invalid JSON, and responses above 64 KiB.

Define `client_with_json` in the test file as a one-request server: bind `127.0.0.1:0`, spawn a task that accepts one socket, reads the HTTP request through its declared content length, writes an `application/json` response with the supplied body, and construct `GitHubOAuthClient::with_endpoint_urls` with that local URL for both endpoints. Return the spawned server handle alongside the client so every test awaits it and cannot leave background work running.

```rust
#[tokio::test]
async fn token_poll_maps_non_terminal_errors() {
    let pending = client_with_json(r#"{"error":"authorization_pending"}"#).await;
    assert_eq!(pending.poll_access_token("code").await.unwrap(), GitHubDeviceTokenPoll::Pending);
    let slow = client_with_json(r#"{"error":"slow_down"}"#).await;
    assert_eq!(slow.poll_access_token("code").await.unwrap(), GitHubDeviceTokenPoll::SlowDown);
}

#[tokio::test]
async fn token_poll_maps_terminal_errors_without_raw_body() {
    let client = client_with_json(r#"{"error":"access_denied","error_description":"raw detail"}"#).await;
    let error = client.poll_access_token("code").await.unwrap_err();
    assert_eq!(error.kind(), GitHubDeviceFlowErrorKind::AccessDenied);
    assert!(!error.safe_message().contains("raw detail"));
}
```

- [ ] **Step 3: Run the OAuth test target and verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test github_oauth_tests -- --nocapture`

Expected: FAIL because the current client implements authorization-code exchange.

- [ ] **Step 4: Add typed Device Flow models**

```rust
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubDeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "default_device_poll_interval")]
    pub interval: u64,
}

fn default_device_poll_interval() -> u64 { 5 }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubDeviceTokenPoll {
    Pending,
    SlowDown,
    Authorized(GitHubAccessToken),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubDeviceFlowErrorKind {
    Expired,
    AccessDenied,
    DeviceFlowDisabled,
    InvalidClient,
    Transport,
    Http,
    ResponseTooLarge,
    MalformedResponse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubDeviceFlowError {
    kind: GitHubDeviceFlowErrorKind,
    safe_message: &'static str,
}
```

Provide `kind()` and `safe_message()` methods. Do not retain raw bodies, request forms, device codes, or tokens in errors.

- [ ] **Step 5: Implement bounded Device Flow requests**

```rust
const DEFAULT_DEVICE_CODE_URL: &str = "https://github.com/login/device/code";
const DEFAULT_ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const MAX_OAUTH_RESPONSE_BYTES: usize = 64 * 1024;

pub struct GitHubOAuthClient {
    client_id: String,
    device_code_url: Url,
    access_token_url: Url,
    http: reqwest::Client,
}

impl GitHubOAuthClient {
    pub fn new(client_id: String) -> Self {
        Self::with_endpoint_urls(
            client_id,
            Url::parse(DEFAULT_DEVICE_CODE_URL).expect("valid GitHub device-code URL"),
            Url::parse(DEFAULT_ACCESS_TOKEN_URL).expect("valid GitHub access-token URL"),
        )
    }

    pub fn with_endpoint_urls(client_id: String, device_code_url: Url, access_token_url: Url) -> Self {
        Self { client_id, device_code_url, access_token_url, http: oauth_http_client() }
    }

    pub fn device_code_request(&self) -> AppResult<reqwest::Request> {
        self.http.post(self.device_code_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[("client_id", self.client_id.as_str()), ("scope", "read:user user:email")])
            .build()
            .map_err(|error| AppError::GitHub(error.to_string()))
    }

    pub fn token_poll_request(&self, device_code: &str) -> AppResult<reqwest::Request> {
        self.http.post(self.access_token_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("device_code", device_code),
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ])
            .build()
            .map_err(|error| AppError::GitHub(error.to_string()))
    }
}
```

Add `request_device_code` and `poll_access_token` around these builders. The shared response reader must consume `response.chunk()` into a byte vector, check cumulative length before extending it, and return `ResponseTooLarge` above `MAX_OAUTH_RESPONSE_BYTES`. Reject non-success statuses before JSON deserialization, map the GitHub error strings exactly as listed in Step 2, and classify missing required success fields as `MalformedResponse`. Every request sends `Accept: application/json`. Export only the new types and `GitHubOAuthClient` from `github/mod.rs`; remove PKCE session exports.

- [ ] **Step 6: Run tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test github_oauth_tests -- --nocapture`

Expected: PASS for all request fields, success responses, error mappings, malformed/oversized responses, and raw-body redaction.

- [ ] **Step 7: Commit**

```bash
git add src-tauri/src/github/models.rs src-tauri/src/github/oauth.rs src-tauri/src/github/mod.rs src-tauri/tests/github_oauth_tests.rs
git commit -m "feat: add github device flow client"
```

### Task 3: Single Pending Login Store

**Files:**
- Create: `src-tauri/src/github/device_login.rs`
- Modify: `src-tauri/src/github/mod.rs`
- Modify: `src-tauri/src/app_state.rs`

- [ ] **Step 1: Write failing store tests**

```rust
#[tokio::test]
async fn store_returns_only_a_live_session() {
    let store = GitHubDeviceLoginStore::default();
    let pending = Arc::new(PendingGitHubLogin::new_for_test("one", 300));
    store.install(pending.clone());
    assert!(Arc::ptr_eq(&store.active().unwrap(), &pending));
    pending.cancel();
    assert!(store.active().is_none());
}

#[test]
fn cancellation_is_scoped_and_idempotent() {
    let store = GitHubDeviceLoginStore::default();
    store.install(Arc::new(PendingGitHubLogin::new_for_test("one", 300)));
    assert!(!store.cancel("other"));
    assert!(store.cancel("one"));
    assert!(!store.cancel("one"));
}
```

Add a Tokio test proving a second start guard waits until the first guard is released.

- [ ] **Step 2: Run focused tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml github_device_login -- --nocapture`

Expected: FAIL because no pending-login store exists.

- [ ] **Step 3: Implement the memory-only store**

```rust
pub struct PendingGitHubLogin {
    pub session_id: String,
    pub(crate) device_code: String,
    pub user_code: String,
    pub verification_uri: Url,
    pub expires_at: tokio::time::Instant,
    pub expires_at_ts: i64,
    pub interval: Duration,
    cancelled: AtomicBool,
}

#[derive(Clone, Default)]
pub struct GitHubDeviceLoginStore {
    start_gate: Arc<tokio::sync::Mutex<()>>,
    pending: Arc<parking_lot::Mutex<Option<Arc<PendingGitHubLogin>>>>,
}

impl GitHubDeviceLoginStore {
    pub async fn lock_start(&self) -> OwnedMutexGuard<()> { self.start_gate.clone().lock_owned().await }
    pub fn active(&self) -> Option<Arc<PendingGitHubLogin>> {
        let mut slot = self.pending.lock();
        if slot.as_ref().is_some_and(|login| login.is_expired() || login.is_cancelled()) {
            slot.take();
        }
        slot.clone()
    }

    pub fn install(&self, pending: Arc<PendingGitHubLogin>) { *self.pending.lock() = Some(pending); }

    pub fn get(&self, session_id: &str) -> Option<Arc<PendingGitHubLogin>> {
        self.active().filter(|login| login.session_id == session_id)
    }

    pub fn remove(&self, session_id: &str) -> bool {
        let mut slot = self.pending.lock();
        if slot.as_ref().is_some_and(|login| login.session_id == session_id) {
            slot.take();
            return true;
        }
        false
    }

    pub fn cancel(&self, session_id: &str) -> bool {
        let mut slot = self.pending.lock();
        if let Some(login) = slot.as_ref().filter(|login| login.session_id == session_id) {
            login.cancel();
            slot.take();
            return true;
        }
        false
    }
}
```

Generate `session_id` with `Uuid::new_v4().simple()`. Do not derive `Serialize` or `Debug` for the pending session. Keep `device_code` crate-private. `PendingGitHubLogin::from_device_code` must reject zero expiry, calculate monotonic and Unix expiries from `expires_in`, and clamp polling to at least five seconds with `Duration::from_secs(code.interval.max(5))`.

- [ ] **Step 4: Add the store to AppState**

Add `github_device_logins: GitHubDeviceLoginStore`, initialize it in both AppState constructors, and expose `github_device_logins(&self) -> &GitHubDeviceLoginStore`.

- [ ] **Step 5: Run tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml github_device_login -- --nocapture`

Expected: PASS for live reuse, expiry cleanup, start serialization, wrong IDs, and idempotent cancellation.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/github/device_login.rs src-tauri/src/github/mod.rs src-tauri/src/app_state.rs
git commit -m "feat: track pending github device login"
```

### Task 4: Verified Token Persistence and Authorization State

**Files:**
- Modify: `src-tauri/src/storage/repositories.rs`
- Modify: `src-tauri/src/storage/settings.rs`
- Modify: `src-tauri/src/storage/secrets.rs`
- Modify: `src-tauri/src/commands/command_payloads.rs`
- Modify: `src-tauri/src/commands/settings_merge.rs`
- Modify: `src-tauri/src/commands/settings_payload.rs`
- Modify: `src-tauri/src/commands/tests.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/tests/settings_secret_tests.rs`
- Modify: `src-tauri/tests/storage_tests.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing persistence tests**

Extend the test secret store so a write can return success while the next read returns no value.

```rust
#[tokio::test]
async fn account_token_must_be_readable_before_identity_commit() {
    let store = Arc::new(ReadBackMissingSecretStore::default());
    let db = Db::in_memory().await.unwrap().with_secret_store(store);
    assert!(db.upsert_account_identity(7, "octo", "new-token").await.is_err());
    assert!(db.account_by_github_user_id(7).await.unwrap().is_none());
}

#[tokio::test]
async fn controller_activation_failure_restores_token_and_account() {
    let store = Arc::new(FailReadBackSecretStore::with_token("old-token"));
    let db = seeded_controller(store.clone()).await;
    assert!(db.activate_github_session(22, "new-token", store.as_ref()).await.is_err());
    assert_eq!(db.current_account().await.unwrap().unwrap().id, 11);
    assert_eq!(store.controller_token().as_deref(), Some("old-token"));
}
```

- [ ] **Step 2: Write failing settings/startup state tests**

```rust
assert_eq!(connected.github_authorization_state, GitHubAuthorizationState::Connected);
assert!(connected.github_configured);
assert_eq!(missing_token.github_authorization_state, GitHubAuthorizationState::ReauthorizationRequired);
assert!(!missing_token.github_configured);
assert!(controller.current_account().await.unwrap().is_some());
assert_eq!(signed_out.github_authorization_state, GitHubAuthorizationState::Disconnected);
```

Add a test for the extracted startup mounting helper: an active account missing either controller or account token is not mounted and neither its account row nor storage directory is removed. Add a restart test that creates a second `Db`/`AppState` with the same durable test secret store, confirms both tokens are readable, mounts the same account library, and accepts a sync request without another authorization. Add the complementary case proving readable tokens mount the existing account without issuing a Device Flow request.

- [ ] **Step 3: Run focused tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test settings_secret_tests --test command_contract_tests github -- --nocapture`

Expected: FAIL because read-back verification, session activation, and authorization state are absent.

- [ ] **Step 4: Verify account token before SQL commit**

After `store_account_github_token`, read `account_token_secret_key(account_id)` and compare it to the input. On missing/mismatched read-back, roll back the transaction and restore the prior secret before returning a storage error.

- [ ] **Step 5: Implement controller session snapshots**

```rust
pub struct GitHubSessionSnapshot {
    pub active_account_id: Option<i64>,
    pub controller_token: Option<String>,
}

pub async fn activate_github_session(
    &self,
    account_id: i64,
    token: &str,
    secret_store: &dyn SecretStore,
) -> AppResult<GitHubSessionSnapshot> {
    let snapshot = self.github_session_snapshot(secret_store).await?;
    let key = secret_key_for(None, "github_token");
    secret_store.set_secret(&key, token)?;
    if secret_store.get_secret(&key)?.as_deref() != Some(token) {
        self.restore_github_session(&snapshot, secret_store).await?;
        return Err(AppError::Storage("verify controller GitHub token persistence".into()));
    }
    if let Err(error) = self.set_active_account_id(account_id).await {
        match &snapshot.controller_token {
            Some(previous) => secret_store.set_secret(&key, previous)?,
            None => secret_store.delete_secret(&key)?,
        }
        return Err(error);
    }
    Ok(snapshot)
}
```

Implement an async `restore_github_session` that restores both the active account ID and controller token. Keep AI settings untouched.

- [ ] **Step 6: Remove client-secret and auth fields from the WebView patch contract**

Remove `GithubClientSecret` from `SecretKind`. Stop writing/hydrating the legacy client-secret key and always write `NULL` to its SQLite column. Remove `github_client_id`, `github_client_secret`, `github_token`, and `active_account_id` from `SettingsPatchInput`; `merge_settings_patch` must preserve internal auth fields and set `github_client_secret: None`. Keep legacy internal fields/schema for migration compatibility.

- [ ] **Step 7: Add explicit authorization state**

```rust
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum GitHubAuthorizationState {
    Disconnected,
    Connected,
    ReauthorizationRequired,
}
```

Add it to `SettingsPayload`. Compute `Connected` only when an active account ID and non-empty hydrated controller token both exist; active ID without token is `ReauthorizationRequired`; no active ID is `Disconnected`. Keep `github_configured` as a compatibility boolean true only for `Connected`.

- [ ] **Step 8: Guard startup mounting and clean the legacy key**

Extract `active_account_is_authorized`. Require a readable non-empty controller token and account token before mounting. If either is missing, leave account rows, active ID, and account files intact. At startup, best-effort delete `startools:controller:github_client_secret` without exposing keyring details to the UI.

- [ ] **Step 9: Run focused tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test settings_secret_tests --test command_contract_tests github -- --nocapture`

Expected: PASS for read-back, rollback, all authorization states, startup preservation, and legacy-secret cleanup.

- [ ] **Step 10: Commit**

```bash
git add src-tauri/src/storage/repositories.rs src-tauri/src/storage/settings.rs src-tauri/src/storage/secrets.rs src-tauri/src/commands/command_payloads.rs src-tauri/src/commands/settings_merge.rs src-tauri/src/commands/settings_payload.rs src-tauri/src/commands/tests.rs src-tauri/src/lib.rs src-tauri/tests/settings_secret_tests.rs src-tauri/tests/storage_tests.rs src-tauri/tests/command_contract_tests.rs
git commit -m "fix: verify github token persistence"
```

### Task 5: Start, Complete, and Cancel Tauri Commands

**Files:**
- Modify: `src-tauri/src/commands/oauth_login.rs`
- Modify: `src-tauri/src/commands/command_payloads.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Write failing start-command tests**

Inject endpoint URLs and a browser-opener closure so the command core is testable without a window.

Define `DeviceFlowHarness` in `command_contract_tests.rs` with an in-memory controller DB, shared `InMemorySecretStore`, isolated temporary app-data directory, local Device Flow/current-user HTTP servers, request counters, and a `GitHubOAuthClient` pointed at those servers. Its `start`, `start_with_opener`, `spawn_complete`, `current_account_id`, and `account_database_exists` methods must call the same injected command-core functions used by production wrappers; `Drop` removes only the harness directory.

```rust
#[tokio::test]
async fn start_returns_safe_payload_and_reuses_live_session() {
    let harness = DeviceFlowHarness::new().await;
    let first = harness.start_with_opener(|_| Ok(())).await.unwrap();
    let second = harness.start_with_opener(|_| Ok(())).await.unwrap();
    assert_eq!(first.session_id, second.session_id);
    assert_eq!(harness.device_code_request_count(), 1);
    let serialized = serde_json::to_string(&first).unwrap();
    assert!(!serialized.contains("device-secret"));
    assert!(!serialized.contains("access_token"));
}

#[tokio::test]
async fn browser_failure_keeps_device_session_usable() {
    let harness = DeviceFlowHarness::new().await;
    let payload = harness.start_with_opener(|_| Err(AppError::Config("blocked".into()))).await.unwrap();
    assert!(!payload.browser_opened);
    assert!(!payload.user_code.is_empty());
}
```

- [ ] **Step 2: Write failing polling/cancellation tests**

Cover pending then success, slow-down, expiry, denial, disabled flow, invalid client, wrong session ID, cancellation while sleeping, and idempotent cancellation. With an existing valid account, start a sync before a separate login attempt, cancel login, and assert the existing sync run remains pending or running.

```rust
#[tokio::test(start_paused = true)]
async fn completion_respects_interval_and_slow_down() {
    let harness = DeviceFlowHarness::with_poll_sequence([
        r#"{"error":"authorization_pending"}"#,
        r#"{"error":"slow_down"}"#,
        r#"{"access_token":"token","token_type":"bearer","scope":"read:user,user:email"}"#,
    ]).await;
    let session = harness.start().await;
    let completion = harness.spawn_complete(session.session_id.clone());
    tokio::time::advance(Duration::from_secs(session.interval_seconds)).await;
    tokio::time::advance(Duration::from_secs(session.interval_seconds)).await;
    tokio::time::advance(Duration::from_secs(session.interval_seconds + 5)).await;
    assert_eq!(completion.await.unwrap().unwrap().github_login, "octo");
}

#[tokio::test]
async fn cancel_is_idempotent_and_preserves_account_data() {
    let harness = DeviceFlowHarness::with_existing_account().await;
    let session = harness.start().await;
    assert!(cancel_github_login_payload(&harness.state, &session.session_id).cancelled);
    assert!(!cancel_github_login_payload(&harness.state, &session.session_id).cancelled);
    assert_eq!(harness.current_account_id().await, Some(harness.original_account_id));
    assert!(harness.account_database_exists());
}
```

- [ ] **Step 3: Run focused command tests and verify they fail**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests github_device_login -- --nocapture`

Expected: FAIL because the three command cores and payloads are absent.

- [ ] **Step 4: Enable deterministic Tokio time in tests**

Add `"test-util"` to the existing Tokio feature list in `src-tauri/Cargo.toml`. This enables `#[tokio::test(start_paused = true)]` and `tokio::time::advance` without changing production polling behavior.

- [ ] **Step 5: Define frontend-safe payloads**

```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitHubDeviceLoginStartPayload {
    pub session_id: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_at_ts: i64,
    pub interval_seconds: u64,
    pub browser_opened: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GitHubDeviceLoginCancelPayload {
    pub cancelled: bool,
}
```

Retain `GitHubLoginPayload { github_login }` for successful completion. No payload contains `device_code` or a token.

- [ ] **Step 6: Implement non-blocking start**

```rust
let _start_guard = state.github_device_logins().lock_start().await;
if let Some(existing) = state.github_device_logins().active() {
    let browser_opened = open_browser(existing.verification_uri.as_str()).is_ok();
    return Ok(start_payload(&existing, browser_opened));
}
let code = oauth_client.request_device_code().await.map_err(device_flow_app_error)?;
let verification_uri = validate_github_verification_uri(&code.verification_uri)?;
let pending = Arc::new(PendingGitHubLogin::from_device_code(code, verification_uri));
state.github_device_logins().install(pending.clone());
let browser_opened = open_browser(pending.verification_uri.as_str()).is_ok();
Ok(start_payload(&pending, browser_opened))
```

`validate_github_verification_uri` must accept only HTTPS, no credentials/fragment, host `github.com`, and path `/login/device`.

- [ ] **Step 7: Implement completion and safe terminal errors**

Wait the current interval before each poll. Check cancellation and expiry before and after sleeping. Increase later waits by five seconds after `SlowDown`. Remove the matching pending session on every terminal result.

Return stable `CommandError.kind` values: `github_login_cancelled`, `github_login_expired`, `github_login_denied`, `github_device_flow_disabled`, `github_invalid_client`, `github_login_network`, `github_login_storage`, and `github_login_failed`. Messages must be fixed, safe text rather than raw GitHub/keyring errors.

- [ ] **Step 8: Verify identity, persist, roll back, and mount**

```rust
let client = GitHubClient::new(access_token.access_token.clone());
let user = client.fetch_current_user().await?;
let prior_account_secret = snapshot_target_account_secret(state, user.id).await?;
let account_id = state.controller_db
    .upsert_account_identity_with_adoption(user.id, &user.login, client.token(), adopt_account_id)
    .await?;
let session_snapshot = match state.controller_db
    .activate_github_session(account_id, client.token(), state.secret_store.as_ref()).await {
        Ok(snapshot) => snapshot,
        Err(error) => {
            restore_target_account_secret(state, account_id, prior_account_secret)?;
            return Err(error);
        }
    };
if let Err(error) = mount_active_account_into_state(state, app_data_dir).await {
    state.controller_db.restore_github_session(&session_snapshot, state.secret_store.as_ref()).await?;
    restore_target_account_secret(state, account_id, prior_account_secret)?;
    return Err(error);
}
```

Only report success after both token read-backs and mounting. Failures may leave a non-active identity row but must not delete account rows, libraries, or prior secrets.

- [ ] **Step 9: Register three commands**

```rust
#[tauri::command]
pub async fn start_github_login(app: AppHandle, state: State<'_, AppState>)
    -> Result<GitHubDeviceLoginStartPayload, CommandError> {
    start_github_login_payload(&app, &state).await
}

#[tauri::command]
pub async fn complete_github_login(app: AppHandle, state: State<'_, AppState>, session_id: String)
    -> Result<GitHubLoginPayload, CommandError> {
    complete_github_login_payload(&app, &state, &session_id).await
}

#[tauri::command]
pub fn cancel_github_login(state: State<'_, AppState>, session_id: String)
    -> Result<GitHubDeviceLoginCancelPayload, CommandError> {
    Ok(cancel_github_login_payload(&state, &session_id))
}
```

Add completion and cancellation to `tauri::generate_handler!`.

- [ ] **Step 10: Run tests and verify they pass**

Run: `cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests github_device_login -- --nocapture`

Expected: PASS for safe start, one session, browser failure, polling cadence, terminal mappings, persistence rollback, mounting, and cancellation.

- [ ] **Step 11: Commit**

```bash
git add src-tauri/src/commands/oauth_login.rs src-tauri/src/commands/command_payloads.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/tests/command_contract_tests.rs
git commit -m "feat: complete github login with device flow"
```

### Task 6: Frontend API and Login State Machine

**Files:**
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/lib/errors.ts`
- Modify: `frontend/src/hooks/useGithubAccountActions.ts`
- Create: `frontend/src/hooks/useGithubAccountActions.test.tsx`
- Modify: `frontend/src/__tests__/settings-page.test.tsx`

- [ ] **Step 1: Write failing hook tests**

```tsx
it("starts once, exposes the session, and completes login", async () => {
  api.startGitHubLogin.mockResolvedValue(deviceSession);
  api.completeGitHubLogin.mockResolvedValue({ github_login: "octo" });
  const { result } = renderHook(() => useGithubAccountActions(input));
  act(() => {
    void result.current.handleGitHubLogin();
    void result.current.handleGitHubLogin();
  });
  await waitFor(() => expect(result.current.githubDeviceLogin.status).toBe("waiting"));
  expect(api.startGitHubLogin).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(input.onRefreshLocalState).toHaveBeenCalled());
});

it("closes a waiting dialog by cancelling the opaque session", async () => {
  api.startGitHubLogin.mockResolvedValue(deviceSession);
  api.completeGitHubLogin.mockReturnValue(new Promise(() => undefined));
  const { result } = renderHook(() => useGithubAccountActions(input));
  act(() => { void result.current.handleGitHubLogin(); });
  await waitFor(() => expect(result.current.githubDeviceLogin.status).toBe("waiting"));
  await act(async () => result.current.closeGitHubLoginDialog());
  expect(api.cancelGitHubLogin).toHaveBeenCalledWith(deviceSession.session_id);
  expect(result.current.githubDeviceLogin.status).toBe("cancelled");
});
```

Also test expired, denied, network, storage, disabled-flow, invalid-client, generic errors, and existing AI-settings routing after success.

- [ ] **Step 2: Run the hook tests and verify they fail**

Run: `npm --prefix frontend test -- useGithubAccountActions.test.tsx`

Expected: FAIL because the Device Flow API and state machine do not exist.

- [ ] **Step 3: Mirror Rust contracts in TypeScript**

```ts
export type GitHubAuthorizationState = "disconnected" | "connected" | "reauthorization_required";

export interface GitHubDeviceLoginStartPayload {
  session_id: string;
  user_code: string;
  verification_uri: string;
  expires_at_ts: number;
  interval_seconds: number;
  browser_opened: boolean;
}

export type GitHubDeviceLoginFailureReason =
  | "device_flow_disabled"
  | "invalid_client"
  | "network"
  | "storage"
  | "generic";

export type GitHubDeviceLoginState =
  | { status: "idle" }
  | { status: "waiting"; session: GitHubDeviceLoginStartPayload }
  | { status: "success"; session: GitHubDeviceLoginStartPayload; github_login: string }
  | { status: "cancelled"; session: GitHubDeviceLoginStartPayload }
  | { status: "expired" | "denied"; session: GitHubDeviceLoginStartPayload }
  | { status: "failed"; session: GitHubDeviceLoginStartPayload; reason: GitHubDeviceLoginFailureReason };
```

Add `github_authorization_state` to `SettingsPayload`. Remove auth/client fields from `SaveSettingsInput`. Update all concrete settings fixtures in `useAppSessionState.ts`, `App.test.tsx`, and `settings-page.test.tsx` with the matching authorization state.

- [ ] **Step 4: Add APIs and error-kind extraction**

```ts
export const startGitHubLogin = () => invoke<GitHubDeviceLoginStartPayload>("start_github_login");
export const completeGitHubLogin = (sessionId: string) =>
  invoke<GitHubLoginPayload>("complete_github_login", { sessionId });
export const cancelGitHubLogin = (sessionId: string) =>
  invoke<GitHubDeviceLoginCancelPayload>("cancel_github_login", { sessionId });

export function getErrorKind(error: unknown): string | null {
  if (typeof error === "object" && error !== null && "kind" in error) {
    const kind = Reflect.get(error, "kind");
    return typeof kind === "string" ? kind : null;
  }
  return null;
}
```

- [ ] **Step 5: Implement the hook state machine**

Use `useRef` to block duplicate starts before state updates. Store only the safe start payload. Map stable backend error kinds to the typed failure reasons rather than displaying backend English directly. Move the existing successful refresh, activity/job refresh, AI-settings routing, status updates, and browse reload into a helper without changing behavior.

Expose `closeGitHubLoginDialog()`. When state is `waiting`, mark the session cancelled locally before invoking the backend so a racing completion rejection cannot replace the neutral cancelled state. For success or terminal states, close by setting state to `idle` without invoking cancellation. Keep the success state visible until the user closes it after the refresh completes.

- [ ] **Step 6: Run tests and verify they pass**

Run: `npm --prefix frontend test -- useGithubAccountActions.test.tsx`

Expected: PASS for state transitions, duplicate blocking, cancellation races, terminal errors, and post-login refresh.

- [ ] **Step 7: Commit**

```bash
git add frontend/src/types.ts frontend/src/lib/api.ts frontend/src/lib/errors.ts frontend/src/hooks/useGithubAccountActions.ts frontend/src/hooks/useGithubAccountActions.test.tsx frontend/src/__tests__/settings-page.test.tsx
git commit -m "feat: manage github device login state"
```

### Task 7: Accessible Device Login Dialog and App Integration

**Files:**
- Create: `frontend/src/components/GitHubDeviceLoginDialog.tsx`
- Create: `frontend/src/components/GitHubDeviceLoginDialog.test.tsx`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/App.test.tsx`
- Modify: `frontend/src/components/LoginPage.tsx`
- Modify: `frontend/src/hooks/useAppSessionState.ts`
- Modify: `frontend/src/i18n/resources.ts`

- [ ] **Step 1: Write failing dialog tests**

```tsx
it("shows code and supports copy, browser reopen, and Escape", async () => {
  const user = userEvent.setup();
  const onClose = vi.fn();
  const onOpenBrowser = vi.fn();
  render(
    <GitHubDeviceLoginDialog
      state={{ status: "waiting", session }}
      onClose={onClose}
      onOpenBrowser={onOpenBrowser}
    />,
  );
  expect(screen.getByText("ABCD-EFGH")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Copy code" }));
  expect(navigator.clipboard.writeText).toHaveBeenCalledWith("ABCD-EFGH");
  expect(screen.getByText("Code copied")).toBeInTheDocument();
  await user.click(screen.getByRole("button", { name: "Open GitHub" }));
  expect(onOpenBrowser).toHaveBeenCalledWith(session.verification_uri);
  await user.keyboard("{Escape}");
  expect(onClose).toHaveBeenCalledTimes(1);
});
```

Add cases for `browser_opened: false`, copy failure, explicit Cancel, expiry, denial, backend failure, initial focus, forward/reverse Tab wrap, and focus restoration.

- [ ] **Step 2: Write failing App integration tests**

Update API mocks to include start, complete, and cancel. Assert that Connect opens the dialog as soon as start resolves, completion opens Settings when AI is incomplete, `reauthorization_required` shows retained-library guidance, duplicate clicks call start once, and closing the dialog invokes cancellation.

- [ ] **Step 3: Run frontend tests and verify they fail**

Run: `npm --prefix frontend test -- GitHubDeviceLoginDialog.test.tsx App.test.tsx`

Expected: FAIL because the dialog and Device Flow integration are absent.

- [ ] **Step 4: Implement the accessible modal**

Reuse `useDrawerA11y` for focus trap, Escape, and focus restoration. Use lucide `Copy`, `Check`, `ExternalLink`, and `X` icons.

```tsx
export function GitHubDeviceLoginDialog({ state, onClose, onOpenBrowser }: Props) {
  const { t } = useTranslation();
  const dialogRef = useRef<HTMLElement>(null);
  const [copyStatus, setCopyStatus] = useState<"idle" | "copied" | "failed">("idle");
  const open = state.status !== "idle";
  useDrawerA11y(dialogRef, open, onClose);
  if (!open) return null;
  const session = "session" in state ? state.session : null;
  const statusKey = state.status === "failed"
    ? `login.device.failure.${state.reason}`
    : `login.device.status.${state.status}`;

  async function copyCode(code: string) {
    try {
      await navigator.clipboard.writeText(code);
      setCopyStatus("copied");
    } catch {
      setCopyStatus("failed");
    }
  }

  return (
    <div className="fixed inset-0 z-50 grid place-items-center bg-black/45 p-4">
      <section
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="github-device-login-title"
        aria-describedby="github-device-login-description"
        className="grid w-full max-w-md gap-4 rounded-md border bg-background p-5 shadow-2xl"
        tabIndex={-1}
      >
        <header className="flex items-start justify-between gap-3">
          <div>
            <h2 id="github-device-login-title">{t("login.device.title")}</h2>
            <p id="github-device-login-description">{t("login.device.description")}</p>
          </div>
          <button aria-label={t("login.device.close")} onClick={onClose} type="button"><X /></button>
        </header>
        {session ? <code className="select-all font-mono text-2xl">{session.user_code}</code> : null}
        <p aria-live="polite">
          {copyStatus === "idle"
            ? t(statusKey)
            : t(`login.device.copyStatus.${copyStatus}`)}
        </p>
        {session ? (
          <div className="flex gap-2">
            <button aria-label={t("login.device.copy")} onClick={() => void copyCode(session.user_code)} type="button"><Copy /></button>
            <button onClick={() => void onOpenBrowser(session.verification_uri)} type="button"><ExternalLink />{t("login.device.openGithub")}</button>
          </div>
        ) : null}
        <button onClick={onClose} type="button">
          {state.status === "waiting" ? t("login.device.cancel") : t("login.device.close")}
        </button>
      </section>
    </div>
  );
}
```

Render the code with selectable monospaced text and stable dimensions. Use `aria-live="polite"` for copy/status feedback. Show a formatted absolute expiry time rather than a per-second countdown.
While state is `waiting`, component cleanup must invoke `onClose` once so navigation or unmount cannot leave a frontend-owned session running; backend expiry remains the final cleanup mechanism. Cleanup for success or terminal states only dismisses local UI.

- [ ] **Step 5: Integrate in login and workspace views**

Create one shared dialog node in `App` and include it in both conditional branches.

```tsx
<GitHubDeviceLoginDialog
  state={githubAccount.githubDeviceLogin}
  onClose={githubAccount.closeGitHubLoginDialog}
  onOpenBrowser={handleOpenExternalUrl}
/>
```

Keep `LoginPage` Connect as the start action. Change callback/browser waiting wording to device authorization. When settings report `reauthorization_required`, state clearly that the saved library remains and GitHub permission must be granted again.

- [ ] **Step 6: Add complete English and Chinese resources**

Under matching `login.device` trees, add title, description, code label, copy, copied, copy failure, open GitHub, waiting, browser-open failure, cancel, close, cancelled, success, expired, denied, disabled flow, invalid client, network failure, storage failure, generic failure, expiry label, and reauthorization explanation. Components must not introduce hard-coded user-facing text.

- [ ] **Step 7: Run frontend tests and verify they pass**

Run: `npm --prefix frontend test -- GitHubDeviceLoginDialog.test.tsx App.test.tsx useGithubAccountActions.test.tsx`

Expected: PASS for accessibility, all visible states, reauthorization, duplicate blocking, cancellation, and successful routing.

- [ ] **Step 8: Commit**

```bash
git add frontend/src/components/GitHubDeviceLoginDialog.tsx frontend/src/components/GitHubDeviceLoginDialog.test.tsx frontend/src/App.tsx frontend/src/App.test.tsx frontend/src/components/LoginPage.tsx frontend/src/hooks/useAppSessionState.ts frontend/src/i18n/resources.ts
git commit -m "feat: add github device login dialog"
```

### Task 8: Remove Web OAuth and Client-Secret Paths

**Files:**
- Delete: `src-tauri/src/commands/oauth_callback.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/commands/tests.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `.env.example`
- Modify: `.github/workflows/release.yml`
- Modify: `README.md`
- Modify: `README.zh-CN.md`
- Modify: `CONTRIBUTING.md`
- Modify: `docs/release/manual-validation.md`

- [ ] **Step 1: Add a failing active-source regression test**

```rust
#[test]
fn active_github_login_has_no_web_flow_or_client_secret() {
    let oauth = include_str!("../github/oauth.rs");
    let commands = include_str!("../commands.rs");
    let config = include_str!("oauth_config.rs");
    for forbidden in ["client_secret", "redirect_uri", "code_verifier", "code_challenge"] {
        assert!(!oauth.contains(forbidden));
    }
    assert!(!commands.contains("mod oauth_callback"));
    assert!(!config.contains("STARTOOLS_GITHUB_CLIENT_SECRET"));
}
```

Scope this to active login files because legacy SQLite columns intentionally remain in migrations and compatibility tests.

- [ ] **Step 2: Run the regression test and verify it fails**

Run: `cargo test --manifest-path src-tauri/Cargo.toml active_github_login_has_no_web_flow_or_client_secret -- --nocapture`

Expected: FAIL while callback and old credential references remain.

- [ ] **Step 3: Delete callback and PKCE code**

Delete the callback module, module declaration, callback HTML/locale tests, listener imports, and PKCE helpers. Remove `base64` from Cargo dependencies after confirming no remaining source imports it. Keep `sha2` because repository indexing uses SHA-256.

- [ ] **Step 4: Remove client-secret build/configuration inputs**

Make the OAuth portion of `.env.example` contain:

```dotenv
# Optional public client ID override for forks. Enable Device Flow on the OAuth App.
# This value is read at Rust compile time.
STARTOOLS_GITHUB_CLIENT_ID=
```

Remove `STARTOOLS_GITHUB_CLIENT_SECRET` from release workflow environment. Keep the client ID override optional because official builds compile the public ID directly.

- [ ] **Step 5: Replace callback documentation**

Both READMEs and `CONTRIBUTING.md` must explain: StarTools uses GitHub OAuth Device Flow; fork maintainers create an OAuth App, enable Device Flow, and compile with `STARTOOLS_GITHUB_CLIENT_ID`; desktop builds do not use a callback URL or client secret. The maintainer section must require revocation of any previously exposed secret.

- [ ] **Step 6: Rewrite manual validation**

Include Device Flow enablement, automatic browser open, code copy/manual reopen, cancellation, denial/expiry, real Windows authorization, existing-library reuse, restart persistence, real Star sync, missing-token reauthorization without deletion, SQLite inspection, and OS keyring inspection.

- [ ] **Step 7: Run cleanup checks and focused tests**

Run:

```powershell
$activeFiles = @(
  Get-ChildItem src-tauri/src,frontend/src,.github -Recurse -File
  Get-Item .env.example,README.md,README.zh-CN.md,CONTRIBUTING.md,docs/release/manual-validation.md
)
$activeFiles | Select-String -Pattern 'STARTOOLS_GITHUB_CLIENT_SECRET|github/oauth/callback|code_verifier|code_challenge'
cargo test --manifest-path src-tauri/Cargo.toml active_github_login_has_no_web_flow_or_client_secret -- --nocapture
```

Expected: no active code/config/documentation matches; the regression test passes. Legacy database column names remain only in storage/migration code and tests.

- [ ] **Step 8: Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/commands/tests.rs src-tauri/src/commands/oauth_callback.rs src-tauri/Cargo.toml .env.example .github/workflows/release.yml README.md README.zh-CN.md CONTRIBUTING.md docs/release/manual-validation.md
git commit -m "refactor: remove github web oauth flow"
```

### Task 9: Full Verification and Manual Release Gate

**Files:**
- Modify only when a verification failure requires a scoped correction.

- [ ] **Step 1: Check formatting and patch integrity**

Run: `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check`

Expected: exit code 0.

Run: `git diff --check`

Expected: exit code 0 with no whitespace errors.

- [ ] **Step 2: Run all frontend tests and build**

Run: `npm --prefix frontend test`

Expected: all Vitest tests pass.

Run: `npm --prefix frontend run build`

Expected: TypeScript and Vite production build succeed.

- [ ] **Step 3: Run all Rust tests and lints**

Run: `cargo test --manifest-path src-tauri/Cargo.toml`

Expected: all Rust unit and integration tests pass.

Run: `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings`

Expected: exit code 0 with no warnings.

- [ ] **Step 4: Run repository smoke checks**

Run: `npm run smoke`

Expected: smoke checks pass, including capability, CSP, and source-contract checks.

- [ ] **Step 5: Recheck secret/request boundaries**

Search for client-secret environment variables, callback paths, PKCE fields, serialized `device_code`, and token-bearing frontend payloads. Expected: no active secret/callback/PKCE path; `device_code` exists only in Rust memory and GitHub request code; neither access token nor device code can serialize to the WebView.

- [ ] **Step 6: Perform real Windows desktop validation**

Follow `docs/release/manual-validation.md`:

1. Confirm Device Flow is enabled for the official OAuth App and the previously disclosed secret is revoked.
2. Connect GitHub, copy the code, complete authorization, and verify the existing library is reused.
3. Restart and verify the account remains connected.
4. Run a real Star sync and verify repositories and jobs update normally.
5. Exercise cancellation, browser-open failure, denial, and expiry without deleting account data.
6. Remove the token from the test keyring entry, restart, and verify reauthorization is requested while account storage remains present.
7. Inspect SQLite and keyring entries: plaintext secret columns are empty and tokens exist only in the expected keyring entries.

Expected: every item passes. Automated tests do not replace this release gate.

- [ ] **Step 7: Commit only verification corrections**

If verification requires changes, rerun the affected focused test and Steps 1-5, then stage only corrected files and commit with `fix: address github device flow verification`. If no correction is needed, do not create an empty commit.
