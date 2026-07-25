# GitHub Web OAuth Build Credentials Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace GitHub Device Flow with browser-based Web OAuth, load the OAuth credential pair at build time, and fail release builds that do not provide both credentials.

**Architecture:** A build-support module resolves process environment and repository-root `.env` values, while `build.rs` generates a private Rust configuration module under `OUT_DIR`. The Rust backend opens GitHub authorization with PKCE and a dynamic `127.0.0.1` callback, validates the callback, exchanges the code with the compiled Client Secret, and reuses the existing Keyring-only transactional session persistence. The frontend invokes one asynchronous Tauri command and displays only loading, success, or sanitized error status.

**Tech Stack:** Rust 2021, Tauri 2, Tokio, Reqwest 0.13, dotenvy, SHA-256, UUID, React 19, TypeScript 6, Vitest, GitHub Actions.

---

## File Structure

### Build configuration

- Create `src-tauri/build_support/github_oauth_env.rs`: pure credential resolution, redacted data model, and generated-module rendering.
- Create `src-tauri/tests/github_oauth_build_config_tests.rs`: direct tests of the shared build-support module.
- Modify `src-tauri/build.rs`: read environment and `.env`, validate release requirements, generate `OUT_DIR/github_oauth_config.rs`, then run Tauri build setup.
- Modify `src-tauri/Cargo.toml`: add `dotenvy` as a build dependency and `base64` as a runtime dependency.
- Modify `src-tauri/src/commands/oauth_config.rs`: expose only an optional compiled credential pair to backend code.

### OAuth and callback

- Create `src-tauri/src/github/web_oauth.rs`: Web OAuth URL generation, PKCE session generation, bounded code exchange, and redacted errors.
- Create `src-tauri/tests/github_web_oauth_tests.rs`: request-contract, response-boundary, and redaction tests.
- Create `src-tauri/src/commands/oauth_callback.rs`: bounded loopback callback parser and localized browser response.
- Modify `src-tauri/src/commands/oauth_login.rs`: orchestrate browser login and reuse hardened Keyring persistence.
- Modify `src-tauri/src/app_state.rs`: replace the Device Flow store with a shared single-login gate.
- Modify `src-tauri/src/commands.rs`: expose one `start_github_login` command returning `GitHubLoginPayload`.
- Modify `src-tauri/src/lib.rs`: register only the single login command.
- Modify `src-tauri/tests/command_contract_tests.rs`: replace Device Flow command tests with Web OAuth integration contracts.

### Frontend

- Modify `frontend/src/lib/api.ts`: keep one `startGitHubLogin()` invocation returning `GitHubLoginPayload`.
- Modify `frontend/src/types.ts`: remove Device Flow payload and state types.
- Modify `frontend/src/hooks/useGithubAccountActions.ts`: await one browser OAuth command and map stable error kinds.
- Modify `frontend/src/hooks/useGithubAccountActions.test.tsx`: cover deduplication, success refresh, and sanitized errors.
- Modify `frontend/src/App.tsx`: remove Device Flow dialog rendering.
- Modify `frontend/src/components/LoginPage.tsx`: use Web OAuth reauthorization copy.
- Delete `frontend/src/components/GitHubDeviceLoginDialog.tsx`.
- Delete `frontend/src/components/GitHubDeviceLoginDialog.test.tsx`.
- Modify `frontend/src/i18n/resources.ts`: replace device-code text with browser OAuth status and errors.

### Device Flow removal and release support

- Delete `src-tauri/src/github/device_login.rs`.
- Delete `src-tauri/src/github/oauth.rs` after Web OAuth callers are active.
- Modify `src-tauri/src/github/mod.rs` and `src-tauri/src/github/models.rs`: remove Device Flow exports and models.
- Modify `src-tauri/src/commands/command_payloads.rs`: remove Device Flow payloads.
- Modify `src-tauri/src/commands/tests.rs`: replace “no Web OAuth” assertions with credential-boundary assertions.
- Modify `.env.example`, `.gitignore`, `.github/workflows/release.yml`, `README.md`, `README.zh-CN.md`, `CONTRIBUTING.md`, `docs/release/manual-validation.md`, and `scripts/e2e-smoke.mjs`.
- Create local ignored `.env` with empty credential entries; never stage it.

---

### Task 1: Build Credential Resolution

**Files:**
- Create: `src-tauri/build_support/github_oauth_env.rs`
- Create: `src-tauri/tests/github_oauth_build_config_tests.rs`
- Modify: `src-tauri/Cargo.toml`

- [ ] **Step 1: Write failing build-configuration tests**

Create `src-tauri/tests/github_oauth_build_config_tests.rs`:

```rust
#[path = "../build_support/github_oauth_env.rs"]
mod github_oauth_env;

use github_oauth_env::{resolve_credentials, OAuthBuildCredentials};

#[test]
fn process_environment_takes_precedence_over_dotenv() {
    let result = resolve_credentials(
        Some(" env-client "),
        Some(" env-secret "),
        Some("file-client"),
        Some("file-secret"),
        "debug",
    )
    .unwrap()
    .unwrap();

    assert_eq!(result.client_id(), "env-client");
    assert_eq!(result.client_secret(), "env-secret");
}

#[test]
fn dotenv_fills_missing_environment_values() {
    let result = resolve_credentials(
        Some("env-client"),
        None,
        Some("file-client"),
        Some("file-secret"),
        "debug",
    )
    .unwrap()
    .unwrap();

    assert_eq!(result.client_id(), "env-client");
    assert_eq!(result.client_secret(), "file-secret");
}

#[test]
fn debug_allows_a_fully_missing_pair() {
    assert_eq!(resolve_credentials(None, None, None, None, "debug").unwrap(), None);
}

#[test]
fn partial_pairs_are_always_rejected() {
    for values in [
        (Some("client"), None, None, None),
        (None, Some("secret"), None, None),
        (None, None, Some("client"), None),
        (None, None, None, Some("secret")),
    ] {
        let error = resolve_credentials(values.0, values.1, values.2, values.3, "debug")
            .unwrap_err();
        assert_eq!(error, "GitHub OAuth Client ID and Client Secret must be configured together");
    }
}

#[test]
fn release_rejects_a_missing_pair_without_exposing_values() {
    let error = resolve_credentials(None, None, None, None, "release").unwrap_err();
    assert_eq!(error, "release builds require GitHub OAuth build credentials");
}

#[test]
fn credential_debug_output_is_redacted() {
    let credentials = OAuthBuildCredentials::new("client", "sensitive-fixture");
    let debug = format!("{credentials:?}");
    assert!(!debug.contains("sensitive-fixture"));
    assert!(debug.contains("<redacted>"));
}
```

- [ ] **Step 2: Run the test and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test github_oauth_build_config_tests
```

Expected: FAIL because `src-tauri/build_support/github_oauth_env.rs` does not exist.

- [ ] **Step 3: Implement the pure resolver**

Create `src-tauri/build_support/github_oauth_env.rs`:

```rust
#[derive(Clone, PartialEq, Eq)]
pub struct OAuthBuildCredentials {
    client_id: String,
    client_secret: String,
}

impl OAuthBuildCredentials {
    pub fn new(client_id: impl Into<String>, client_secret: impl Into<String>) -> Self {
        Self {
            client_id: client_id.into(),
            client_secret: client_secret.into(),
        }
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn client_secret(&self) -> &str {
        &self.client_secret
    }
}

impl std::fmt::Debug for OAuthBuildCredentials {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OAuthBuildCredentials")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .finish()
    }
}

pub fn resolve_credentials(
    environment_client_id: Option<&str>,
    environment_client_secret: Option<&str>,
    dotenv_client_id: Option<&str>,
    dotenv_client_secret: Option<&str>,
    profile: &str,
) -> Result<Option<OAuthBuildCredentials>, &'static str> {
    let client_id = non_empty(environment_client_id).or_else(|| non_empty(dotenv_client_id));
    let client_secret =
        non_empty(environment_client_secret).or_else(|| non_empty(dotenv_client_secret));

    match (client_id, client_secret) {
        (Some(client_id), Some(client_secret)) => Ok(Some(OAuthBuildCredentials::new(
            client_id,
            client_secret,
        ))),
        (None, None) if profile != "release" => Ok(None),
        (None, None) => Err("release builds require GitHub OAuth build credentials"),
        _ => Err("GitHub OAuth Client ID and Client Secret must be configured together"),
    }
}

pub fn render_generated_module(credentials: Option<&OAuthBuildCredentials>) -> String {
    match credentials {
        Some(credentials) => format!(
            "pub(super) const GITHUB_CLIENT_ID: Option<&str> = Some({:?});\n\
             pub(super) const GITHUB_CLIENT_SECRET: Option<&str> = Some({:?});\n",
            credentials.client_id(),
            credentials.client_secret(),
        ),
        None => "pub(super) const GITHUB_CLIENT_ID: Option<&str> = None;\n\
                 pub(super) const GITHUB_CLIENT_SECRET: Option<&str> = None;\n"
            .to_string(),
    }
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}
```

- [ ] **Step 4: Add the build dependency**

Add under `[build-dependencies]` in `src-tauri/Cargo.toml`:

```toml
dotenvy = "0.15"
tauri-build = { version = "2", features = [] }
```

- [ ] **Step 5: Run the focused test and verify GREEN**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test github_oauth_build_config_tests
```

Expected: 6 tests pass.

- [ ] **Step 6: Commit**

```powershell
git add src-tauri/build_support/github_oauth_env.rs src-tauri/tests/github_oauth_build_config_tests.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat: resolve github oauth build credentials"
```

### Task 2: Generate Compile-time OAuth Configuration

**Files:**
- Modify: `src-tauri/build.rs`
- Modify: `src-tauri/src/commands/oauth_config.rs`
- Modify: `src-tauri/tests/github_oauth_build_config_tests.rs`

- [ ] **Step 1: Add failing generated-module and compiled-config tests**

Append to `src-tauri/tests/github_oauth_build_config_tests.rs`:

```rust
use github_oauth_env::render_generated_module;

#[test]
fn generated_module_contains_a_complete_pair_or_none() {
    let credentials = OAuthBuildCredentials::new("client", "secret-fixture");
    let configured = render_generated_module(Some(&credentials));
    assert!(configured.contains("GITHUB_CLIENT_ID: Option<&str> = Some(\"client\")"));
    assert!(configured.contains("GITHUB_CLIENT_SECRET: Option<&str> = Some(\"secret-fixture\")"));

    let missing = render_generated_module(None);
    assert!(missing.contains("GITHUB_CLIENT_ID: Option<&str> = None"));
    assert!(missing.contains("GITHUB_CLIENT_SECRET: Option<&str> = None"));
}
```

Replace the current Client-ID-only tests in `src-tauri/src/commands/tests.rs` with:

```rust
#[test]
fn compiled_github_oauth_config_is_all_or_nothing() {
    let config = embedded_github_oauth_config();
    if let Some(config) = config {
        assert!(!config.client_id.trim().is_empty());
        assert!(!config.client_secret.trim().is_empty());
        assert!(!format!("{config:?}").contains(config.client_secret));
    }
}
```

- [ ] **Step 2: Run focused tests and verify RED**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml github_oauth_config
cargo test --manifest-path src-tauri/Cargo.toml --test github_oauth_build_config_tests
```

Expected: FAIL because `embedded_github_oauth_config` and generated constants do not exist.

- [ ] **Step 3: Implement `build.rs` dotenv loading and generation**

Replace `src-tauri/build.rs` with:

```rust
#[path = "build_support/github_oauth_env.rs"]
mod github_oauth_env;

use std::{collections::HashMap, env, fs, path::PathBuf};

use github_oauth_env::{render_generated_module, resolve_credentials};

const CLIENT_ID: &str = "STARTOOLS_GITHUB_CLIENT_ID";
const CLIENT_SECRET: &str = "STARTOOLS_GITHUB_CLIENT_SECRET";

fn main() {
    println!("cargo:rerun-if-env-changed={CLIENT_ID}");
    println!("cargo:rerun-if-env-changed={CLIENT_SECRET}");
    println!("cargo:rerun-if-changed=../.env");

    let manifest_dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let dotenv_path = manifest_dir.join("..").join(".env");
    let dotenv = load_dotenv(&dotenv_path);
    let environment_client_id = env::var(CLIENT_ID).ok();
    let environment_client_secret = env::var(CLIENT_SECRET).ok();
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());

    let credentials = resolve_credentials(
        environment_client_id.as_deref(),
        environment_client_secret.as_deref(),
        dotenv.get(CLIENT_ID).map(String::as_str),
        dotenv.get(CLIENT_SECRET).map(String::as_str),
        &profile,
    )
    .unwrap_or_else(|message| panic!("{message}"));

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("build output directory"))
        .join("github_oauth_config.rs");
    fs::write(output, render_generated_module(credentials.as_ref()))
        .expect("write generated GitHub OAuth configuration");

    tauri_build::build();
}

fn load_dotenv(path: &std::path::Path) -> HashMap<String, String> {
    if !path.exists() {
        return HashMap::new();
    }
    dotenvy::from_path_iter(path)
        .unwrap_or_else(|_| panic!("repository .env is invalid"))
        .map(|entry| entry.unwrap_or_else(|_| panic!("repository .env is invalid")))
        .collect()
}
```

- [ ] **Step 4: Replace Client-ID-only runtime config**

Replace `src-tauri/src/commands/oauth_config.rs` with:

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct EmbeddedGitHubOAuthConfig {
    pub client_id: &'static str,
    pub client_secret: &'static str,
}

impl std::fmt::Debug for EmbeddedGitHubOAuthConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EmbeddedGitHubOAuthConfig")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .finish()
    }
}

include!(concat!(env!("OUT_DIR"), "/github_oauth_config.rs"));

pub(super) fn embedded_github_oauth_config() -> Option<EmbeddedGitHubOAuthConfig> {
    match (GITHUB_CLIENT_ID, GITHUB_CLIENT_SECRET) {
        (Some(client_id), Some(client_secret)) => Some(EmbeddedGitHubOAuthConfig {
            client_id,
            client_secret,
        }),
        _ => None,
    }
}
```

During this task only, retain the existing `OFFICIAL_GITHUB_CLIENT_ID` constant and add this compatibility function so Device Flow callers compile:

```rust
pub(super) fn embedded_github_client_id() -> String {
    embedded_github_oauth_config()
        .map(|config| config.client_id)
        .unwrap_or(OFFICIAL_GITHUB_CLIENT_ID)
        .to_string()
}
```

Delete the function and hard-coded public ID in Task 5 when commands switch to Web OAuth.

- [ ] **Step 5: Verify debug and release behavior**

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test github_oauth_build_config_tests
cargo test --manifest-path src-tauri/Cargo.toml compiled_github_oauth_config_is_all_or_nothing
```

Expected: PASS.

Run with credentials absent from both the process and `.env`:

```powershell
cargo check --manifest-path src-tauri/Cargo.toml --release
```

Expected: FAIL early with `release builds require GitHub OAuth build credentials` and no credential values.

Run with non-sensitive build fixtures:

```powershell
$env:STARTOOLS_GITHUB_CLIENT_ID='release-check-client'
$env:STARTOOLS_GITHUB_CLIENT_SECRET='release-check-secret'
cargo check --manifest-path src-tauri/Cargo.toml --release
Remove-Item Env:STARTOOLS_GITHUB_CLIENT_ID
Remove-Item Env:STARTOOLS_GITHUB_CLIENT_SECRET
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add src-tauri/build.rs src-tauri/src/commands/oauth_config.rs src-tauri/src/commands/tests.rs src-tauri/tests/github_oauth_build_config_tests.rs
git commit -m "feat: generate github oauth build config"
```

### Task 3: Add Hardened Web OAuth Client

**Files:**
- Create: `src-tauri/src/github/web_oauth.rs`
- Create: `src-tauri/tests/github_web_oauth_tests.rs`
- Modify: `src-tauri/src/github/mod.rs`
- Modify: `src-tauri/src/github/models.rs`
- Modify: `src-tauri/Cargo.toml`

- [ ] **Step 1: Write failing Web OAuth request tests**

Create `src-tauri/tests/github_web_oauth_tests.rs` with tests that construct `GitHubWebOAuthClient::with_endpoint_urls` and assert:

```rust
#[test]
fn authorization_url_contains_redirect_state_scope_and_pkce() {
    let client = test_client();
    let url = client.authorize_url("state-fixture", "challenge-fixture").unwrap();
    let fields = url.query_pairs().into_owned().collect::<Vec<_>>();

    assert!(fields.contains(&("client_id".into(), "client-fixture".into())));
    assert!(fields.contains(&(
        "redirect_uri".into(),
        "http://127.0.0.1:49152/github/oauth/callback".into(),
    )));
    assert!(fields.contains(&("scope".into(), "read:user user:email".into())));
    assert!(fields.contains(&("state".into(), "state-fixture".into())));
    assert!(fields.contains(&("code_challenge".into(), "challenge-fixture".into())));
    assert!(fields.contains(&("code_challenge_method".into(), "S256".into())));
    assert!(!url.as_str().contains("secret-fixture"));
}

#[test]
fn exchange_request_contains_secret_code_redirect_and_verifier() {
    let request = test_client()
        .exchange_request("code-fixture", "verifier-fixture")
        .unwrap();
    let form = decode_request_form(&request);

    assert_eq!(form.get("client_id").unwrap(), "client-fixture");
    assert!(form
        .get("client_secret")
        .is_some_and(|value| value == "secret-fixture"));
    assert_eq!(form.get("code").unwrap(), "code-fixture");
    assert_eq!(form.get("code_verifier").unwrap(), "verifier-fixture");
    assert_eq!(
        form.get("redirect_uri").unwrap(),
        "http://127.0.0.1:49152/github/oauth/callback"
    );
}

#[test]
fn login_session_uses_s256_pkce_and_redacted_debug() {
    let session = create_login_session();
    assert_eq!(session.state.len(), 32);
    assert!(session.code_verifier.len() >= 64);
    assert_eq!(session.code_challenge, pkce_code_challenge(&session.code_verifier));
    let debug = format!("{session:?}");
    assert!(!debug.contains(&session.state));
    assert!(!debug.contains(&session.code_verifier));
}

fn test_client() -> GitHubWebOAuthClient {
    GitHubWebOAuthClient::with_endpoint_urls(
        "client-fixture".to_string(),
        "secret-fixture".to_string(),
        "http://127.0.0.1:49152/github/oauth/callback".to_string(),
        Url::parse("https://github.com/login/oauth/authorize").unwrap(),
        Url::parse("https://github.com/login/oauth/access_token").unwrap(),
    )
}

fn decode_request_form(request: &reqwest::Request) -> std::collections::HashMap<String, String> {
    let bytes = request.body().unwrap().as_bytes().unwrap();
    url::form_urlencoded::parse(bytes).into_owned().collect()
}
```

Add asynchronous local-server tests for a valid token response, non-2xx response, redirect, mixed success/error JSON, wrong token type, response larger than 64 KiB, chunked overflow, and transport failure. Every error assertion must verify that `secret-fixture`, `code-fixture`, and returned token fixtures are absent from `Display` and `Debug`.

- [ ] **Step 2: Run tests and verify RED**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test github_web_oauth_tests
```

Expected: FAIL because `GitHubWebOAuthClient` and session helpers do not exist.

- [ ] **Step 3: Add Web OAuth models and exports**

Add to `src-tauri/src/github/models.rs`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubOAuthErrorKind {
    Transport,
    Http,
    ResponseTooLarge,
    MalformedResponse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubOAuthError {
    kind: GitHubOAuthErrorKind,
    safe_message: &'static str,
}

impl GitHubOAuthError {
    pub(crate) fn new(kind: GitHubOAuthErrorKind, safe_message: &'static str) -> Self {
        Self { kind, safe_message }
    }

    pub fn kind(&self) -> GitHubOAuthErrorKind {
        self.kind
    }
}

impl std::fmt::Display for GitHubOAuthError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.safe_message)
    }
}

impl std::error::Error for GitHubOAuthError {}
```

Export the new models and module from `src-tauri/src/github/mod.rs`:

```rust
mod web_oauth;

pub use models::{GitHubOAuthError, GitHubOAuthErrorKind};
pub use web_oauth::{
    create_login_session, pkce_code_challenge, GitHubLoginSession, GitHubWebOAuthClient,
};
```

- [ ] **Step 4: Implement the Web OAuth client**

Create `src-tauri/src/github/web_oauth.rs` with:

```rust
use base64::Engine;
use reqwest::header::ACCEPT;
use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;

use crate::http_client::{DEFAULT_CONNECT_TIMEOUT, OAUTH_REQUEST_TIMEOUT};

use super::{GitHubAccessToken, GitHubOAuthError, GitHubOAuthErrorKind};

const DEFAULT_AUTHORIZE_URL: &str = "https://github.com/login/oauth/authorize";
const DEFAULT_ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const MAX_RESPONSE_BYTES: usize = 64 * 1024;

pub struct GitHubWebOAuthClient {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    authorize_url: Url,
    access_token_url: Url,
    http: reqwest::Client,
}

pub struct GitHubLoginSession {
    pub state: String,
    pub code_verifier: String,
    pub code_challenge: String,
}

impl std::fmt::Debug for GitHubLoginSession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GitHubLoginSession")
            .field("credentials", &"<redacted>")
            .finish()
    }
}

impl GitHubWebOAuthClient {
    pub fn new(client_id: String, client_secret: String, redirect_uri: String) -> Self {
        Self::with_endpoint_urls(
            client_id,
            client_secret,
            redirect_uri,
            Url::parse(DEFAULT_AUTHORIZE_URL).expect("valid GitHub authorize URL"),
            Url::parse(DEFAULT_ACCESS_TOKEN_URL).expect("valid GitHub token URL"),
        )
    }

    pub fn with_endpoint_urls(
        client_id: String,
        client_secret: String,
        redirect_uri: String,
        authorize_url: Url,
        access_token_url: Url,
    ) -> Self {
        Self {
            client_id,
            client_secret,
            redirect_uri,
            authorize_url,
            access_token_url,
            http: reqwest::Client::builder()
                .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
                .timeout(OAUTH_REQUEST_TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("bounded GitHub OAuth client"),
        }
    }

    pub fn authorize_url(&self, state: &str, code_challenge: &str) -> Result<Url, GitHubOAuthError> {
        let mut url = self.authorize_url.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("scope", "read:user user:email")
            .append_pair("state", state)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");
        Ok(url)
    }

    pub fn exchange_request(
        &self,
        code: &str,
        code_verifier: &str,
    ) -> Result<reqwest::Request, GitHubOAuthError> {
        self.http
            .post(self.access_token_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("code", code),
                ("redirect_uri", self.redirect_uri.as_str()),
                ("code_verifier", code_verifier),
            ])
            .build()
            .map_err(|_| oauth_error(GitHubOAuthErrorKind::Transport, "Could not connect to GitHub"))
    }
}
```

Add the bounded exchange and session helpers to the same file:

```rust
impl GitHubWebOAuthClient {
    pub async fn exchange_code(
        &self,
        code: &str,
        code_verifier: &str,
    ) -> Result<GitHubAccessToken, GitHubOAuthError> {
        let response = self
            .http
            .execute(self.exchange_request(code, code_verifier)?)
            .await
            .map_err(|_| oauth_error(GitHubOAuthErrorKind::Transport, "Could not connect to GitHub"))?;
        let (status, body) = read_response(response).await?;
        if !status.is_success() {
            return Err(oauth_error(
                GitHubOAuthErrorKind::Http,
                "GitHub returned an unsuccessful OAuth response",
            ));
        }

        let serde_json::Value::Object(mut fields) = serde_json::from_slice(&body)
            .map_err(|_| malformed_response())?
        else {
            return Err(malformed_response());
        };
        if fields.contains_key("error") {
            return Err(malformed_response());
        }

        let access_token = required_string(&mut fields, "access_token")?;
        let token_type = required_string(&mut fields, "token_type")?;
        let scope = required_string(&mut fields, "scope")?;
        if !token_type.eq_ignore_ascii_case("bearer") {
            return Err(malformed_response());
        }

        Ok(GitHubAccessToken {
            access_token,
            token_type,
            scope,
        })
    }
}

async fn read_response(
    mut response: reqwest::Response,
) -> Result<(reqwest::StatusCode, Vec<u8>), GitHubOAuthError> {
    let status = response.status();
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES as u64)
    {
        return Err(oauth_error(
            GitHubOAuthErrorKind::ResponseTooLarge,
            "GitHub returned an oversized OAuth response",
        ));
    }

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| {
        oauth_error(GitHubOAuthErrorKind::Transport, "Could not connect to GitHub")
    })? {
        if chunk.len() > MAX_RESPONSE_BYTES.saturating_sub(body.len()) {
            return Err(oauth_error(
                GitHubOAuthErrorKind::ResponseTooLarge,
                "GitHub returned an oversized OAuth response",
            ));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((status, body))
}

fn required_string(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    name: &str,
) -> Result<String, GitHubOAuthError> {
    let Some(serde_json::Value::String(value)) = fields.remove(name) else {
        return Err(malformed_response());
    };
    if value.is_empty() || value != value.trim() {
        return Err(malformed_response());
    }
    Ok(value)
}

fn malformed_response() -> GitHubOAuthError {
    oauth_error(
        GitHubOAuthErrorKind::MalformedResponse,
        "GitHub returned an invalid OAuth response",
    )
}

fn oauth_error(kind: GitHubOAuthErrorKind, message: &'static str) -> GitHubOAuthError {
    GitHubOAuthError::new(kind, message)
}

pub fn create_login_session() -> GitHubLoginSession {
    let state = Uuid::new_v4().simple().to_string();
    let code_verifier = format!(
        "{}{}",
        Uuid::new_v4().simple(),
        Uuid::new_v4().simple()
    );
    let code_challenge = pkce_code_challenge(&code_verifier);
    GitHubLoginSession {
        state,
        code_verifier,
        code_challenge,
    }
}

pub fn pkce_code_challenge(code_verifier: &str) -> String {
    let digest = Sha256::digest(code_verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}
```

- [ ] **Step 5: Add the Base64 dependency and run tests**

Add under `[dependencies]`:

```toml
base64 = "0.22"
```

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test github_web_oauth_tests
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
```

Expected: all Web OAuth tests and Clippy pass.

- [ ] **Step 6: Commit**

```powershell
git add src-tauri/src/github/web_oauth.rs src-tauri/src/github/mod.rs src-tauri/src/github/models.rs src-tauri/tests/github_web_oauth_tests.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git commit -m "feat: add github web oauth client"
```

### Task 4: Restore Bounded Loopback Callback

**Files:**
- Create: `src-tauri/src/commands/oauth_callback.rs`
- Modify: `src-tauri/src/commands.rs`

- [ ] **Step 1: Write failing callback tests inside the new module**

Create the module with a `#[cfg(test)]` section first. Tests must bind `TcpListener` on port `0`, call `accept_github_callback`, and send requests covering:

```rust
#[tokio::test]
async fn accepts_valid_loopback_callback() {
    let (listener, address) = listener().await;
    let server = tokio::spawn(accept_github_callback(listener));
    send_request(
        address,
        "GET /github/oauth/callback?code=code-fixture&state=state-fixture HTTP/1.1\r\n\
         Host: 127.0.0.1\r\nAccept-Language: zh-CN\r\n\r\n",
    )
    .await;

    let (_, callback) = server.await.unwrap().unwrap();
    assert_eq!(callback.code.as_deref(), Some("code-fixture"));
    assert_eq!(callback.state.as_deref(), Some("state-fixture"));
    assert_eq!(callback.accept_language.as_deref(), Some("zh-CN"));
}
```

Add separate tests for wrong method, wrong path, malformed target, missing header terminator, request larger than 8 KiB, read timeout with paused Tokio time, and localized success/failure HTML.

- [ ] **Step 2: Register the module and verify RED**

Add to `src-tauri/src/commands.rs`:

```rust
mod oauth_callback;
```

Run:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml oauth_callback
```

Expected: FAIL until callback types and functions are implemented.

- [ ] **Step 3: Implement bounded callback parsing**

Implement the callback module with these constants, types, and bounded parser:

```rust
pub(super) const GITHUB_CALLBACK_HOST: &str = "127.0.0.1";
pub(super) const GITHUB_CALLBACK_PATH: &str = "/github/oauth/callback";
const MAX_CALLBACK_REQUEST_BYTES: usize = 8 * 1024;
const CALLBACK_ACCEPT_TIMEOUT: Duration = Duration::from_secs(300);
const CALLBACK_READ_TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GitHubCallbackError {
    Timeout,
    Invalid,
    Io,
}

impl std::fmt::Display for GitHubCallbackError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::Timeout => "GitHub authorization callback timed out",
            Self::Invalid => "GitHub authorization callback was invalid",
            Self::Io => "GitHub authorization callback failed",
        };
        formatter.write_str(message)
    }
}

pub(super) struct GitHubCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub accept_language: Option<String>,
}

pub(super) fn github_callback_url_for_port(port: u16) -> String {
    format!("http://{GITHUB_CALLBACK_HOST}:{port}{GITHUB_CALLBACK_PATH}")
}

pub(super) async fn accept_github_callback(
    listener: TcpListener,
) -> Result<(TcpStream, GitHubCallbackQuery), GitHubCallbackError> {
    let (mut stream, _) = timeout(CALLBACK_ACCEPT_TIMEOUT, listener.accept())
        .await
        .map_err(|_| GitHubCallbackError::Timeout)?
        .map_err(|_| GitHubCallbackError::Io)?;

    let mut request = Vec::new();
    loop {
        let mut chunk = [0_u8; 1024];
        let bytes_read = timeout(CALLBACK_READ_TIMEOUT, stream.read(&mut chunk))
            .await
            .map_err(|_| GitHubCallbackError::Timeout)?
            .map_err(|_| GitHubCallbackError::Io)?;
        if bytes_read == 0 {
            return Err(GitHubCallbackError::Invalid);
        }
        if bytes_read > MAX_CALLBACK_REQUEST_BYTES.saturating_sub(request.len()) {
            return Err(GitHubCallbackError::Invalid);
        }
        request.extend_from_slice(&chunk[..bytes_read]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }

    let request = std::str::from_utf8(&request).map_err(|_| GitHubCallbackError::Invalid)?;
    let request_line = request.lines().next().ok_or(GitHubCallbackError::Invalid)?;
    let mut parts = request_line.split_whitespace();
    let method = parts.next().ok_or(GitHubCallbackError::Invalid)?;
    let target = parts.next().ok_or(GitHubCallbackError::Invalid)?;
    if method != "GET" || parts.next() != Some("HTTP/1.1") || parts.next().is_some() {
        return Err(GitHubCallbackError::Invalid);
    }

    let url = Url::parse(&format!("http://{GITHUB_CALLBACK_HOST}{target}"))
        .map_err(|_| GitHubCallbackError::Invalid)?;
    if url.path() != GITHUB_CALLBACK_PATH {
        return Err(GitHubCallbackError::Invalid);
    }

    let value = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    let accept_language = request
        .lines()
        .skip(1)
        .take_while(|line| !line.is_empty())
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("accept-language")
                .then(|| value.trim().to_string())
        });

    Ok((
        stream,
        GitHubCallbackQuery {
            code: value("code"),
            state: value("state"),
            error: value("error"),
            accept_language,
        },
    ))
}

pub(super) async fn write_html_response(
    stream: &mut TcpStream,
    success: bool,
    accept_language: Option<&str>,
) -> Result<(), GitHubCallbackError> {
    let (status, body) = match (success, callback_locale(accept_language)) {
        (true, "zh-CN") => ("200 OK", "<h1>GitHub 登录完成</h1><p>可以返回 StarTools 继续操作。</p>"),
        (false, "zh-CN") => ("400 Bad Request", "<h1>GitHub 登录失败</h1><p>请返回 StarTools 后重试。</p>"),
        (true, _) => ("200 OK", "<h1>GitHub login complete</h1><p>You can return to StarTools.</p>"),
        (false, _) => ("400 Bad Request", "<h1>GitHub login failed</h1><p>Return to StarTools and try again.</p>"),
    };
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'none'; img-src 'none'\"><title>StarTools</title></head><body>{body}</body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{html}",
        html.len()
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|_| GitHubCallbackError::Io)
}

fn callback_locale(accept_language: Option<&str>) -> &'static str {
    if accept_language
        .unwrap_or_default()
        .to_ascii_lowercase()
        .contains("zh")
    {
        "zh-CN"
    } else {
        "en"
    }
}
```

Import `tokio::io::{AsyncReadExt, AsyncWriteExt}`, `tokio::net::{TcpListener, TcpStream}`, `tokio::time::{timeout, Duration}`, and `url::Url`. The module intentionally does not retain or display `error_description`.

- [ ] **Step 4: Run callback tests and Clippy**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml oauth_callback
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
```

Expected: callback tests and Clippy pass.

- [ ] **Step 5: Commit**

```powershell
git add src-tauri/src/commands/oauth_callback.rs src-tauri/src/commands.rs
git commit -m "feat: restore github oauth loopback callback"
```

### Task 5: Switch Backend Commands to Web OAuth

**Files:**
- Modify: `src-tauri/src/app_state.rs`
- Modify: `src-tauri/src/commands/oauth_login.rs`
- Modify: `src-tauri/src/commands/oauth_config.rs`
- Modify: `src-tauri/src/commands/command_payloads.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/tests/command_contract_tests.rs`

- [ ] **Step 1: Replace Device Flow command tests with failing Web OAuth tests**

Delete the Device Flow test block in `src-tauri/tests/command_contract_tests.rs`. Add tests using local OAuth and GitHub API listeners. The main success test must:

```rust
#[tokio::test]
async fn github_web_login_opens_browser_accepts_callback_and_persists_session() {
    let state = github_login_state().await;
    let app_data_dir = unique_temp_path("github-web-login");
    let credentials = EmbeddedGitHubOAuthConfig {
        client_id: "client-fixture",
        client_secret: "secret-fixture",
    };
    let (token_url, github_api_base, servers) = oauth_and_api_servers(
        r#"{"access_token":"token-fixture","token_type":"bearer","scope":"read:user,user:email"}"#,
        r#"{"id":701,"login":"octo"}"#,
    )
    .await;
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let callback_address = listener.local_addr().unwrap();
    let authorize_url = Url::parse("https://github.com/login/oauth/authorize").unwrap();
    let opened = Arc::new(Mutex::new(None));

    let login = github_login_payload_with_dependencies(
        &state,
        &app_data_dir,
        credentials,
        listener,
        authorize_url,
        token_url,
        github_api_base,
        capture_authorize_url(opened.clone()),
    );
    let callback = send_oauth_callback(callback_address, opened.clone(), "code-fixture");
    let (payload, _) = tokio::join!(login, callback);
    let payload = payload.unwrap();

    assert_eq!(payload.github_login, "octo");
    assert_eq!(state.controller_db.current_account().await.unwrap().unwrap().github_user_id, 701);
    assert_eq!(state.mounted_account().unwrap().account_id, 1);
    let serialized = serde_json::to_string(&payload).unwrap();
    for sensitive in ["secret-fixture", "code-fixture", "token-fixture"] {
        assert!(!serialized.contains(sensitive));
    }
    for server in servers {
        server.await.unwrap();
    }
}
```

Add focused tests for missing compiled credentials, browser-open failure, mismatched state before token exchange, GitHub denial, callback timeout, concurrent login rejection, token exchange network error, successful reauthorization preserving the library, and mount failure restoring the previous session.

- [ ] **Step 2: Run command tests and verify RED**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests github_web_login
```

Expected: FAIL because Web OAuth command dependencies do not exist.

- [ ] **Step 3: Replace the Device Flow store with a login gate**

In `src-tauri/src/app_state.rs`, replace `github_device_logins` with:

```rust
github_login_gate: Arc<tokio::sync::Mutex<()>>,
```

Initialize it with `Arc::new(tokio::sync::Mutex::new(()))` in both constructors and add:

```rust
pub fn try_begin_github_login(&self) -> Option<tokio::sync::OwnedMutexGuard<()>> {
    Arc::clone(&self.github_login_gate).try_lock_owned().ok()
}
```

Replace the Device Flow AppState test with a clone-sharing test that holds the first guard and asserts clones cannot acquire another until it is dropped.

- [ ] **Step 4: Implement one Web OAuth command flow**

Replace the Device Flow start/complete/cancel orchestration in `src-tauri/src/commands/oauth_login.rs`. Keep `persist_and_mount_github_session`, `read_account_secret`, and `restore_target_account_secret` unchanged except for imports.

The production entry point must:

```rust
pub(super) async fn github_login_payload(
    app: &AppHandle,
    state: &AppState,
) -> Result<GitHubLoginPayload, CommandError> {
    let credentials = embedded_github_oauth_config().ok_or_else(github_login_unavailable)?;
    let app_data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| github_login_storage())?;
    let listener = TcpListener::bind((GITHUB_CALLBACK_HOST, 0))
        .await
        .map_err(|_| github_login_callback())?;
    let authorize_url = Url::parse("https://github.com/login/oauth/authorize").unwrap();
    let token_url = Url::parse("https://github.com/login/oauth/access_token").unwrap();
    let github_api_base = Url::parse("https://api.github.com/").unwrap();

    github_login_payload_with_dependencies(
        state,
        &app_data_dir,
        credentials,
        listener,
        authorize_url,
        token_url,
        github_api_base,
        |authorize_url| {
            app.opener()
                .open_url(authorize_url.as_str(), None::<&str>)
                .map_err(|_| github_login_browser())
        },
    )
    .await
}
```

Implement the dependency-injected helper and callback completion as follows:

```rust
#[doc(hidden)]
pub async fn github_login_payload_with_dependencies<F>(
    state: &AppState,
    app_data_dir: &Path,
    credentials: EmbeddedGitHubOAuthConfig,
    listener: TcpListener,
    authorize_endpoint: Url,
    token_endpoint: Url,
    github_api_base: Url,
    open_browser: F,
) -> Result<GitHubLoginPayload, CommandError>
where
    F: FnOnce(&Url) -> Result<(), CommandError>,
{
    let _login_guard = state
        .try_begin_github_login()
        .ok_or_else(github_login_in_progress)?;
    let callback_port = listener
        .local_addr()
        .map_err(|_| github_login_callback())?
        .port();
    let callback_url = github_callback_url_for_port(callback_port);
    let oauth_client = GitHubWebOAuthClient::with_endpoint_urls(
        credentials.client_id.to_string(),
        credentials.client_secret.to_string(),
        callback_url,
        authorize_endpoint,
        token_endpoint,
    );
    let session = create_login_session();
    let authorize_url = oauth_client
        .authorize_url(&session.state, &session.code_challenge)
        .map_err(map_oauth_error)?;
    open_browser(&authorize_url)?;

    let (mut stream, callback) = accept_github_callback(listener)
        .await
        .map_err(map_callback_error)?;
    let accept_language = callback.accept_language.clone();
    let outcome = finish_github_callback(
        state,
        app_data_dir,
        &oauth_client,
        &session,
        callback,
        github_api_base,
    )
    .await;
    let _ = write_html_response(&mut stream, outcome.is_ok(), accept_language.as_deref()).await;
    outcome
}

async fn finish_github_callback(
    state: &AppState,
    app_data_dir: &Path,
    oauth_client: &GitHubWebOAuthClient,
    session: &GitHubLoginSession,
    callback: GitHubCallbackQuery,
    github_api_base: Url,
) -> Result<GitHubLoginPayload, CommandError> {
    if callback.error.is_some() {
        return Err(github_login_denied());
    }
    let code = callback
        .code
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(github_login_failed)?;
    let callback_state = callback
        .state
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(github_login_failed)?;
    if callback_state != session.state {
        return Err(github_login_failed());
    }

    let access_token = oauth_client
        .exchange_code(code, &session.code_verifier)
        .await
        .map_err(map_oauth_error)?;
    persist_and_mount_github_session(
        state,
        app_data_dir,
        access_token.access_token,
        github_api_base,
    )
    .await
}

fn map_callback_error(error: GitHubCallbackError) -> CommandError {
    match error {
        GitHubCallbackError::Timeout => github_login_timeout(),
        GitHubCallbackError::Invalid | GitHubCallbackError::Io => github_login_callback(),
    }
}

fn map_oauth_error(error: GitHubOAuthError) -> CommandError {
    match error.kind() {
        GitHubOAuthErrorKind::Transport => github_login_network(),
        GitHubOAuthErrorKind::Http
        | GitHubOAuthErrorKind::ResponseTooLarge
        | GitHubOAuthErrorKind::MalformedResponse => github_login_failed(),
    }
}
```

Create each named `github_login_*` constructor with `command_error(kind, static_message)`. None may accept or format external text.

Use stable command error kinds:

```text
github_login_unavailable
github_login_in_progress
github_login_browser
github_login_callback
github_login_timeout
github_login_denied
github_login_network
github_login_storage
github_login_failed
```

Messages must be static and must not contain callback query values, OAuth response bodies, Client Secret, code, verifier, or token.

- [ ] **Step 5: Collapse the Tauri command surface**

In `src-tauri/src/commands.rs`, keep only:

```rust
#[tauri::command]
pub async fn start_github_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<GitHubLoginPayload, CommandError> {
    oauth_login::github_login_payload(&app, &state).await
}
```

Expose only the injected test boundary from the private modules:

```rust
#[doc(hidden)]
pub use oauth_config::EmbeddedGitHubOAuthConfig;
#[doc(hidden)]
pub use oauth_login::github_login_payload_with_dependencies;
```

Remove `complete_github_login`, `cancel_github_login`, and Device Flow payload reexports. Remove those two command names from `tauri::generate_handler!` in `src-tauri/src/lib.rs`. Remove `GitHubDeviceLoginStartPayload` and `GitHubDeviceLoginCancelPayload` from `command_payloads.rs`.

Delete the temporary `embedded_github_client_id` fallback and hard-coded official Client ID from `oauth_config.rs`.

- [ ] **Step 6: Run backend tests**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --test command_contract_tests github_web_login
cargo test --manifest-path src-tauri/Cargo.toml app_state::tests
cargo test --manifest-path src-tauri/Cargo.toml commands::tests
```

Expected: all focused tests pass.

- [ ] **Step 7: Commit**

```powershell
git add src-tauri/src/app_state.rs src-tauri/src/commands/oauth_login.rs src-tauri/src/commands/oauth_config.rs src-tauri/src/commands/command_payloads.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/tests/command_contract_tests.rs
git commit -m "feat: restore github browser oauth login"
```

### Task 6: Simplify the Frontend Login Flow

**Files:**
- Modify: `frontend/src/lib/api.ts`
- Modify: `frontend/src/types.ts`
- Modify: `frontend/src/hooks/useGithubAccountActions.ts`
- Modify: `frontend/src/hooks/useGithubAccountActions.test.tsx`
- Modify: `frontend/src/App.tsx`
- Modify: `frontend/src/components/LoginPage.tsx`
- Modify: `frontend/src/i18n/resources.ts`
- Delete: `frontend/src/components/GitHubDeviceLoginDialog.tsx`
- Delete: `frontend/src/components/GitHubDeviceLoginDialog.test.tsx`

- [ ] **Step 1: Replace hook tests with failing one-command tests**

Rewrite the GitHub login portion of `useGithubAccountActions.test.tsx`:

```tsx
test("starts one browser login and refreshes state after success", async () => {
  const completion = deferred<GitHubLoginPayload>();
  apiMocks.startGitHubLogin.mockReturnValue(completion.promise);
  const input = makeInput();
  const { result } = renderHook(() => useGithubAccountActions(input));

  act(() => {
    void result.current.handleGitHubLogin();
    void result.current.handleGitHubLogin();
  });

  expect(apiMocks.startGitHubLogin).toHaveBeenCalledTimes(1);
  expect(result.current.isSigningIn).toBe(true);

  completion.resolve({ github_login: "octo" });
  await waitFor(() => expect(result.current.isSigningIn).toBe(false));
  expect(input.onRefreshLocalState).toHaveBeenCalledTimes(1);
  expect(input.onRefreshJobCenter).toHaveBeenCalledTimes(1);
  expect(input.onCurrentStage).toHaveBeenCalledWith({
    key: "app.githubConnected",
    values: { login: "octo" },
  });
});

test.each([
  ["github_login_unavailable", "login.oauth.failure.unavailable"],
  ["github_login_in_progress", "login.oauth.failure.inProgress"],
  ["github_login_browser", "login.oauth.failure.browser"],
  ["github_login_callback", "login.oauth.failure.callback"],
  ["github_login_timeout", "login.oauth.failure.timeout"],
  ["github_login_denied", "login.oauth.failure.denied"],
  ["github_login_network", "login.oauth.failure.network"],
  ["github_login_storage", "login.oauth.failure.storage"],
  ["github_login_failed", "login.oauth.failure.generic"],
])("maps %s without displaying backend text", async (kind, key) => {
  apiMocks.startGitHubLogin.mockRejectedValue({ kind, message: "backend English" });
  const input = makeInput();
  const { result } = renderHook(() => useGithubAccountActions(input));

  await act(async () => result.current.handleGitHubLogin());

  expect(input.onStatusMessage).toHaveBeenLastCalledWith({ key });
  expect(input.onStatusMessage).not.toHaveBeenCalledWith("backend English");
});
```

- [ ] **Step 2: Run hook tests and verify RED**

```powershell
npm --prefix frontend test -- useGithubAccountActions.test.tsx
```

Expected: FAIL because the hook still expects Device Flow start/complete/cancel state.

- [ ] **Step 3: Collapse API and hook state**

In `frontend/src/lib/api.ts`, use:

```ts
export function startGitHubLogin(): Promise<GitHubLoginPayload> {
  return invoke<GitHubLoginPayload>("start_github_login");
}
```

Delete `completeGitHubLogin` and `cancelGitHubLogin`. Delete all `GitHubDevice*` types from `frontend/src/types.ts`.

In `useGithubAccountActions.ts`, retain the `githubLoginInFlightRef` and `isSigningIn` state but remove device-session state, cancellation refs, completion helpers, and dialog functions. Map command kinds with:

```ts
function githubLoginStatusMessage(kind: string | null): MessageDescriptor {
  const suffix = new Map<string, string>([
    ["github_login_unavailable", "unavailable"],
    ["github_login_in_progress", "inProgress"],
    ["github_login_browser", "browser"],
    ["github_login_callback", "callback"],
    ["github_login_timeout", "timeout"],
    ["github_login_denied", "denied"],
    ["github_login_network", "network"],
    ["github_login_storage", "storage"],
  ]).get(kind ?? "") ?? "generic";
  return { key: `login.oauth.failure.${suffix}` };
}
```

`handleGitHubLogin` invokes `startGitHubLogin()` once, performs the existing success refresh/routing behavior, maps stable errors, and clears the in-flight guard in `finally`.

- [ ] **Step 4: Remove Device Flow UI and update copy**

Delete both `GitHubDeviceLoginDialog` files. Remove its import and both render sites from `App.tsx`. Remove Device Flow types from API imports.

Replace the login i18n block with:

```json
"waitingForBrowser": "Waiting for GitHub authorization",
"reauthorization": "Your local library is still available. Authorize GitHub again to resume syncing.",
"oauth": {
  "failure": {
    "unavailable": "This development build has no GitHub OAuth credentials",
    "inProgress": "GitHub authorization is already in progress",
    "browser": "Could not open GitHub in the browser",
    "callback": "Could not receive the GitHub authorization response",
    "timeout": "GitHub authorization timed out",
    "denied": "GitHub authorization was denied",
    "network": "Could not connect to GitHub",
    "storage": "Could not store the GitHub authorization securely",
    "generic": "GitHub authorization could not be completed"
  }
}
```

Use this Chinese block for the same keys:

```json
"waitingForBrowser": "正在等待 GitHub 授权",
"reauthorization": "本地资料库仍然保留。请重新授权 GitHub 以恢复同步。",
"oauth": {
  "failure": {
    "unavailable": "此开发构建未配置 GitHub OAuth 凭据",
    "inProgress": "GitHub 授权已在进行中",
    "browser": "无法在浏览器中打开 GitHub",
    "callback": "无法接收 GitHub 授权响应",
    "timeout": "GitHub 授权已超时",
    "denied": "GitHub 授权已被拒绝",
    "network": "无法连接 GitHub",
    "storage": "无法安全保存 GitHub 授权",
    "generic": "无法完成 GitHub 授权"
  }
}
```

Update `LoginPage.tsx` to use `login.reauthorization` instead of `login.device.reauthorization`.

- [ ] **Step 5: Run frontend tests and build**

```powershell
npm --prefix frontend test -- useGithubAccountActions.test.tsx
npm --prefix frontend run build
```

Expected: hook tests and TypeScript/Vite build pass.

- [ ] **Step 6: Commit**

```powershell
git add frontend/src/App.tsx frontend/src/components/LoginPage.tsx frontend/src/hooks/useGithubAccountActions.ts frontend/src/hooks/useGithubAccountActions.test.tsx frontend/src/lib/api.ts frontend/src/types.ts frontend/src/i18n/resources.ts
git rm frontend/src/components/GitHubDeviceLoginDialog.tsx frontend/src/components/GitHubDeviceLoginDialog.test.tsx
git commit -m "refactor: restore browser github login ui"
```

### Task 7: Remove Device Flow Backend and Update Smoke Contracts

**Files:**
- Delete: `src-tauri/src/github/device_login.rs`
- Delete: `src-tauri/src/github/oauth.rs`
- Delete: `src-tauri/tests/github_oauth_tests.rs`
- Modify: `src-tauri/src/github/mod.rs`
- Modify: `src-tauri/src/github/models.rs`
- Modify: `src-tauri/src/commands/tests.rs`
- Modify: `scripts/e2e-smoke.mjs`

- [ ] **Step 1: Write failing architecture assertions**

Replace the current “no Web OAuth” tests in `src-tauri/src/commands/tests.rs` with:

```rust
#[test]
fn active_github_login_uses_web_oauth_without_frontend_credentials() {
    let oauth = include_str!("../github/web_oauth.rs");
    let commands = include_str!("../commands.rs");
    let config = include_str!("oauth_config.rs");

    for required in ["client_secret", "redirect_uri", "code_verifier", "code_challenge"] {
        assert!(oauth.contains(required));
    }
    assert!(commands.contains("mod oauth_callback"));
    assert!(config.contains("GITHUB_CLIENT_SECRET"));
    assert!(!commands.contains("complete_github_login"));
    assert!(!commands.contains("cancel_github_login"));
}

#[test]
fn device_flow_sources_are_absent() {
    assert!(!std::path::Path::new("src/github/device_login.rs").exists());
    assert!(!std::path::Path::new("src/github/oauth.rs").exists());
}
```

Update `scripts/e2e-smoke.mjs` so required files include `src-tauri/src/github/web_oauth.rs` and `src-tauri/src/commands/oauth_callback.rs`, while forbidden paths include the two Device Flow backend files and frontend dialog.

- [ ] **Step 2: Run tests and verify RED**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml commands::tests::device_flow_sources_are_absent
npm run smoke
```

Expected: FAIL because Device Flow files still exist and smoke still requires them.

- [ ] **Step 3: Delete Device Flow implementation and models**

Delete the two Device Flow source files and `src-tauri/tests/github_oauth_tests.rs`. Remove these exports from `github/mod.rs` and definitions from `github/models.rs`:

```text
GitHubDeviceLoginStore
PendingGitHubLogin
GitHubPollWaitOutcome
GitHubDeviceCode
GitHubDeviceTokenPoll
GitHubDeviceFlowError
GitHubDeviceFlowErrorKind
```

Keep `GitHubAccessToken` with its redacted `Debug` implementation.

- [ ] **Step 4: Update smoke credential boundaries**

In `scripts/e2e-smoke.mjs`:

- Require both `STARTOOLS_GITHUB_CLIENT_ID` and `STARTOOLS_GITHUB_CLIENT_SECRET` in `.env.example` and the release workflow.
- Require callback, PKCE, and Client Secret symbols only in backend/build files.
- Fail if `client_secret`, `code_verifier`, `authorization code`, or `access_token` appears in `frontend/src`.
- Fail if Device Flow strings, commands, modules, or dialog files remain.
- Require the manual validation heading `GitHub Web OAuth`.

- [ ] **Step 5: Run cleanup tests**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml commands::tests
npm run smoke
Get-ChildItem frontend/src -Recurse -File | Select-String -Pattern 'device_code|client_secret|code_verifier|access_token'
```

Expected: Rust tests and smoke pass; the frontend scan returns no matches.

- [ ] **Step 6: Commit**

```powershell
git rm src-tauri/src/github/device_login.rs src-tauri/src/github/oauth.rs src-tauri/tests/github_oauth_tests.rs
git add src-tauri/src/github/mod.rs src-tauri/src/github/models.rs src-tauri/src/commands/tests.rs scripts/e2e-smoke.mjs
git commit -m "refactor: remove github device flow"
```

### Task 8: Configure Local and Release Credentials

**Files:**
- Modify: `.env.example`
- Modify: `.gitignore`
- Modify: `.github/workflows/release.yml`
- Modify: `README.md`
- Modify: `README.zh-CN.md`
- Modify: `CONTRIBUTING.md`
- Modify: `docs/release/manual-validation.md`
- Create locally but do not stage: `.env`

- [ ] **Step 1: Write failing distribution-source assertions**

In `src-tauri/src/commands/tests.rs`, replace `distribution_files_have_no_web_oauth_build_inputs` with a test requiring:

```rust
#[test]
fn distribution_files_document_web_oauth_build_inputs() {
    let env_example = include_str!("../../../.env.example");
    let release = include_str!("../../../.github/workflows/release.yml");
    let readme = include_str!("../../../README.md");
    let readme_zh = include_str!("../../../README.zh-CN.md");
    let contributing = include_str!("../../../CONTRIBUTING.md");
    let manual = include_str!("../../../docs/release/manual-validation.md");

    for source in [env_example, release, contributing] {
        assert!(source.contains("STARTOOLS_GITHUB_CLIENT_ID"));
        assert!(source.contains("STARTOOLS_GITHUB_CLIENT_SECRET"));
    }
    for source in [readme, readme_zh, contributing, manual] {
        assert!(source.contains("127.0.0.1"));
        assert!(source.contains("Client Secret"));
    }
    assert!(manual.contains("GitHub Web OAuth"));
    assert!(!manual.contains("GitHub Device Flow"));
}
```

- [ ] **Step 2: Run the test and verify RED**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml distribution_files_document_web_oauth_build_inputs
```

Expected: FAIL because distribution files still describe Device Flow.

- [ ] **Step 3: Update environment and release workflow**

Set `.env.example` to:

```dotenv
# Optional local development bootstrap account.
STARTOOLS_BOOTSTRAP_GITHUB_USER_ID=
STARTOOLS_BOOTSTRAP_GITHUB_LOGIN=

# GitHub OAuth App credentials, read only at Rust build time.
# Register the callback URL as http://127.0.0.1/github/oauth/callback.
STARTOOLS_GITHUB_CLIENT_ID=
STARTOOLS_GITHUB_CLIENT_SECRET=
```

Add `!.env.example` after `.env.*` in `.gitignore`.

Add to the release build step:

```yaml
env:
  STARTOOLS_GITHUB_CLIENT_ID: ${{ secrets.STARTOOLS_GITHUB_CLIENT_ID }}
  STARTOOLS_GITHUB_CLIENT_SECRET: ${{ secrets.STARTOOLS_GITHUB_CLIENT_SECRET }}
```

- [ ] **Step 4: Update contributor and release documentation**

Document the exact local flow in both READMEs and `CONTRIBUTING.md`:

```powershell
Copy-Item .env.example .env
# Edit only the ignored .env file, then rebuild Rust/Tauri.
npm run dev
```

State all of the following explicitly:

- Callback URL: `http://127.0.0.1/github/oauth/callback`.
- Process environment overrides `.env`.
- Release builds require both values.
- `.env` prevents accidental Git commits but does not make a desktop Client Secret confidential.
- Forks and official releases use their own OAuth Apps.
- Previously disclosed Secrets must be revoked.

Rewrite `docs/release/manual-validation.md` around Web OAuth: automatic browser opening, automatic loopback return, denial, timeout, concurrent click, restart persistence, real sync, Keyring equality, empty SQLite legacy columns, and absence of credentials from WebView/logs.

- [ ] **Step 5: Create the ignored local `.env`**

Create repository-root `.env` with the same empty keys as `.env.example`. Do not stage it and do not place a real Secret in commands, logs, tests, commits, or chat. The maintainer fills this local file directly.

Verify:

```powershell
git check-ignore .env
git status --short
```

Expected: `.env` is ignored and absent from `git status`.

- [ ] **Step 6: Run distribution tests and smoke**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml distribution_files_document_web_oauth_build_inputs
npm run smoke
```

Expected: PASS.

- [ ] **Step 7: Commit tracked files only**

```powershell
git add .env.example .gitignore .github/workflows/release.yml README.md README.zh-CN.md CONTRIBUTING.md docs/release/manual-validation.md src-tauri/src/commands/tests.rs scripts/e2e-smoke.mjs
git commit -m "docs: configure github web oauth builds"
```

### Task 9: Full Verification and Manual Release Gate

**Files:**
- Verify all modified files
- Update: `docs/release/manual-validation.md` only if an observed manual step needs correction

- [ ] **Step 1: Stop the running development binary**

Identify only the binary from this worktree and stop it so Cargo can replace `target/debug/startools.exe`:

```powershell
Get-Process startools -ErrorAction SilentlyContinue | Select-Object Id,Path,MainWindowTitle
```

Stop only the process whose path is under `.worktrees/github-device-flow/src-tauri/target`.

- [ ] **Step 2: Run the complete automated gate**

```powershell
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
git diff --check
npm --prefix frontend test
npm --prefix frontend run build
cargo test --manifest-path src-tauri/Cargo.toml --all-targets --all-features
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --all-features -- -D warnings
npm run smoke
```

Expected: all commands exit `0`; frontend reports all test files passing; Rust reports zero failures; Clippy reports no warnings.

- [ ] **Step 3: Run sensitive-boundary scans**

```powershell
Get-ChildItem frontend/src -Recurse -File | Select-String -Pattern 'client_secret|code_verifier|access_token|github_token'
Get-ChildItem src-tauri/src -Recurse -File | Select-String -Pattern 'device_code|device_flow_disabled|GitHubDevice'
git grep -n 'STARTOOLS_GITHUB_CLIENT_SECRET' -- ':!docs/superpowers' ':!.env.example' ':!.github/workflows/release.yml' ':!CONTRIBUTING.md' ':!README.md' ':!README.zh-CN.md' ':!src-tauri/build.rs' ':!src-tauri/build_support/github_oauth_env.rs' ':!src-tauri/src/commands/oauth_config.rs' ':!src-tauri/src/commands/tests.rs' ':!scripts/e2e-smoke.mjs'
```

Expected: no frontend sensitive fields, no Device Flow symbols, and no unexpected Secret configuration references.

- [ ] **Step 4: Start the real Tauri app with local `.env` credentials**

After the maintainer fills `.env` directly, start the app without printing the file:

```powershell
npm run dev
```

Expected: the StarTools window opens and no credential value appears in logs.

- [ ] **Step 5: Complete the manual OAuth and persistence gate**

Verify in order:

1. Click **Continue with GitHub** once; the default browser opens the GitHub OAuth authorization page.
2. Confirm no device code or verification dialog appears.
3. Authorize; the browser loads the fixed StarTools callback page and the app signs in automatically.
4. Restart StarTools; the same account and local library mount without authorization.
5. Run a real Star sync and confirm repository/job state updates.
6. Confirm controller and account SQLite legacy credential columns are NULL/empty.
7. Confirm controller-scoped and account-scoped Keyring token entries match.
8. Remove one Keyring token, restart, and confirm reauthorization preserves the local library.
9. Reauthorize and confirm the retained account data mounts.

- [ ] **Step 6: Verify release credential enforcement**

Run once with build fixtures, never real values in shell history:

```powershell
$env:STARTOOLS_GITHUB_CLIENT_ID='release-verification-client'
$env:STARTOOLS_GITHUB_CLIENT_SECRET='release-verification-secret'
npm run build
Remove-Item Env:STARTOOLS_GITHUB_CLIENT_ID
Remove-Item Env:STARTOOLS_GITHUB_CLIENT_SECRET
```

Expected: Tauri release packaging completes with the fixture configuration. Do not publish that artifact.

Confirm the real repository Secrets are configured through the GitHub UI without displaying their values before triggering an official release workflow.

- [ ] **Step 7: Final review and commit any verification-only correction**

```powershell
git status --short
git diff --check
git log --oneline -10
```

If manual validation required a documentation correction, commit only that correction:

```powershell
git add docs/release/manual-validation.md
git commit -m "docs: clarify github oauth release validation"
```

Do not merge until every automated command passes and the real browser login, restart, sync, SQLite, and Keyring checks are complete.
