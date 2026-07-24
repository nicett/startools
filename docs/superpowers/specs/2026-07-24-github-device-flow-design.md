# GitHub Device Flow Design

Date: 2026-07-24
Status: Approved

## Problem

StarTools currently uses GitHub OAuth web application flow with PKCE. GitHub still requires a client secret when the authorization code is exchanged for an access token. A desktop application cannot keep that secret confidential.

The existing installation previously synchronized successfully. Local history records 66 sync runs, including a successful run after credentials were migrated from SQLite to the OS keyring. The current installation now has an active account and a legacy client ID, but no client secret or access token in the OS keyring. The web flow therefore cannot reauthorize the account.

The original product design selected GitHub Device Flow. This design returns to that model and adds explicit token persistence verification so a successful authorization cannot leave a partially configured account.

## Goals

- Authenticate a desktop user without a GitHub client secret.
- Preserve the existing GitHub account, token, sync, repository, and job data model.
- Preserve valid access tokens across upgrades and application restarts.
- Give users an actionable, cancellable login experience.
- Detect an active account whose token is missing and request reauthorization without deleting account data.
- Keep GitHub device codes and access tokens out of the WebView, logs, SQLite, and error messages.
- Keep forks able to override the official public client ID at build time.

## Non-Goals

- Changing GitHub Star synchronization, pagination, repository persistence, or analysis scheduling.
- Adding multiple simultaneous GitHub login sessions.
- Replacing the OS keyring.
- Dropping legacy SQLite columns in this change.
- Revoking old OAuth credentials through GitHub APIs.

## Decision

Use GitHub OAuth Device Flow exclusively. Remove the web authorization callback listener, PKCE exchange, and client secret dependency.

The Rust backend owns all communication with GitHub. The frontend receives only the user-facing verification code, verification URL, expiry metadata, and an opaque local session ID. The short-lived GitHub `device_code` stays in backend memory.

## Client ID Configuration

The GitHub OAuth client ID is public and is shipped with the official desktop application.

Resolution order:

1. A non-empty compile-time `STARTOOLS_GITHUB_CLIENT_ID` override.
2. The official StarTools client ID compiled into the application.

Legacy `app_settings.github_client_id` remains in SQLite for migration compatibility but is no longer required for official builds. `STARTOOLS_GITHUB_CLIENT_SECRET`, the client secret keyring entry, and client secret runtime fields are removed from active configuration paths.

Forks can provide their own client ID through `STARTOOLS_GITHUB_CLIENT_ID`. Their OAuth App must have Device Flow enabled.

## Backend Architecture

### Device Flow Client

Replace the current web-flow-specific OAuth client with a device-flow client that supports:

- `POST https://github.com/login/device/code`
- `POST https://github.com/login/oauth/access_token`

The device-code request sends:

- `client_id`
- `scope=read:user user:email`

The token poll sends:

- `client_id`
- `device_code`
- `grant_type=urn:ietf:params:oauth:grant-type:device_code`

No request contains a client secret, redirect URI, authorization code, PKCE verifier, or PKCE challenge.

The client parses GitHub's success and error payloads into typed results. HTTP timeouts and response-size limits continue to use the shared bounded HTTP client.

### Pending Login State

`AppState` owns at most one pending GitHub device login. The pending session contains:

- An opaque random local session ID.
- The GitHub `device_code`.
- The user-facing `user_code`.
- A validated GitHub verification URL.
- The expiry instant.
- The current polling interval.
- A cancellation signal.

The state is memory-only. Restarting the application cancels the pending authorization and does not alter the current account.

Starting a second login while one is active returns the existing non-expired session and does not issue another GitHub request. An expired or cancelled session is removed before a new session is created.

### Tauri Commands

`start_github_login` changes from a blocking web-flow command to a device-flow start command. It:

1. Resolves the client ID.
2. Requests a GitHub device code.
3. Stores the pending backend session.
4. Attempts to open the verification URL in the system browser.
5. Returns `GitHubDeviceLoginStartPayload` immediately.

The payload contains:

- `session_id`
- `user_code`
- `verification_uri`
- `expires_at_ts`
- `interval_seconds`
- `browser_opened`

`complete_github_login(session_id)` polls GitHub until authorization succeeds, is cancelled, expires, or fails. On success it returns the existing `GitHubLoginPayload` containing the authenticated login.

`cancel_github_login(session_id)` signals cancellation and removes the pending session immediately. A completion command that already holds the session observes the shared cancellation signal and returns a cancelled result. Cancellation is idempotent.

Only the opaque local session ID crosses back into completion and cancellation commands. The frontend never submits a GitHub device code or access token.

## Authorization Completion

After GitHub returns an access token, completion follows the existing account path:

1. Create `GitHubClient` with the new access token.
2. Fetch the current GitHub user and validate the token identity.
3. Snapshot any existing account and controller token secrets needed for rollback.
4. Persist the account identity and account-scoped token.
5. Persist the controller-scoped token and active account ID.
6. Read the persisted token back from the OS keyring.
7. Mount the active account only after the read-back succeeds.
8. Remove the pending login session.

If keyring persistence, read-back, database persistence, or account mounting fails, the operation restores prior secret values and does not report a successful login. Existing account libraries are not deleted.

The existing valid token path is unchanged. An already authenticated installation does not run Device Flow during startup.

## Frontend Experience

Clicking `Connect GitHub` starts Device Flow and opens a focused dialog.

The dialog contains:

- The user verification code in a stable, selectable code field.
- A copy-code icon button with accessible label and feedback.
- An open-browser button.
- Waiting, success, cancelled, expired, and failure states.
- A cancel button.
- Expiry feedback without high-frequency visual updates.

The application attempts to open GitHub automatically. If browser opening fails, the dialog remains usable and the user can open the validated verification URL manually.

The dialog traps focus. Escape invokes cancellation. Closing or unmounting the dialog attempts cancellation, while backend expiry remains the final cleanup mechanism.

On success, the existing local-state refresh, job-center refresh, account mount, AI configuration routing, and repository browser refresh continue unchanged.

## Error Handling

GitHub Device Flow errors map as follows:

- `authorization_pending`: continue polling at the current interval.
- `slow_down`: increase the interval by GitHub's required amount before polling again.
- `expired_token`: clear the pending session and show an expired authorization message.
- `access_denied`: clear the pending session and show that authorization was declined.
- `device_flow_disabled`: stop immediately and explain that Device Flow must be enabled for the configured OAuth App.
- `incorrect_client_credentials`: stop and report an invalid client ID configuration.
- Network or bounded HTTP timeout: preserve the current account, clear the pending session, and show a retryable connection error.
- Cancellation: clear only the pending session and show a neutral cancelled state.
- Keyring write or read-back failure: preserve the previous account state and report a local credential storage error.

Raw GitHub response bodies are not forwarded to the frontend. Stable error kinds and safe messages replace the current generic `Failed to sign in with GitHub` response.

An active account with no readable token is treated as `reauthorization_required`, not as a configured account and not as a request to purge local data.

## Synchronization Compatibility

GitHub synchronization continues to consume the persisted access token through `GitHubClient`. Device Flow changes only how a new token is obtained.

The following behavior remains unchanged:

- Star pagination and API scopes.
- GitHub identity verification before sync.
- Account-scoped repository storage.
- Sync run and job creation.
- Repository upsert and metadata comparison.
- Analysis and vector-index job enqueueing.
- Startup and manual sync entry points.

Cancelling or failing login does not stop an already running sync for a separately valid current token.

## Security

- Remove all client secret inputs, environment variables, keyring reads, and token-exchange fields from the login flow.
- Keep GitHub `device_code` and access tokens in Rust memory only until persisted to the OS keyring.
- Never log device codes, access tokens, keyring payloads, or raw OAuth responses.
- Validate the verification URL before opening it. Only HTTPS GitHub verification origins are accepted.
- Enforce one pending login, GitHub-provided expiry, minimum poll intervals, and bounded HTTP requests.
- Keep access tokens out of serialized Tauri payloads and SQLite plaintext columns.
- Remove the previously disclosed client secret from use and require its revocation in the OAuth App.

## Legacy Cleanup

- Delete the loopback callback listener and callback HTML modules.
- Delete web-flow PKCE session code and tests.
- Remove unused PKCE dependencies when no other module uses them.
- Remove `STARTOOLS_GITHUB_CLIENT_SECRET` from `.env.example`, release workflows, README files, and contributing documentation.
- Remove client secret fields from frontend and command patch contracts.
- Stop reading and writing the legacy client secret setting.
- Best-effort delete the legacy client secret keyring entry after the new application version starts.
- Retain legacy SQLite columns as empty migration-compatible columns in this change.
- Update OAuth documentation to require `Enable Device Flow` and remove callback URL instructions.

## Testing

### Rust Unit and HTTP Tests

- Device-code requests contain client ID and scope.
- Token polls contain client ID, device code, and device grant type.
- No Device Flow request contains a client secret.
- Successful token responses parse correctly.
- Pending, slow-down, expiry, denial, disabled-flow, invalid-client, malformed-response, and HTTP-failure cases map correctly.
- Polling respects the initial interval and slow-down adjustments using paused Tokio time where practical.

### Rust Command and Storage Tests

- Starting login returns a frontend-safe payload while retaining the device code only in backend state.
- Only one pending login is active.
- Cancellation is idempotent and does not modify account data.
- Expiry removes pending state.
- Successful completion persists identity and both the controller-scoped and account-scoped token entries.
- Token persistence is read back before login succeeds.
- A simulated keyring write or read-back failure restores prior state.
- Recreating application state with the same durable secret store can read the token and request sync.
- An active account without a token reports reauthorization required and preserves its account library.
- Existing GitHub sync tests remain unchanged and pass.

### Frontend Tests

- Connect opens the device login dialog.
- The dialog renders code, copy, browser, waiting, and cancel controls.
- Copy and browser-open feedback are accessible.
- Cancel, expiry, denial, backend error, and success states render correctly.
- Success follows the existing refresh and AI configuration routing.
- Focus is trapped and Escape cancels.
- Duplicate connect actions are blocked while login is active.

### Manual Desktop Validation

- Enable Device Flow in the official GitHub OAuth App.
- Revoke the previously disclosed client secret.
- Complete real authorization on Windows.
- Confirm the existing account library is reused.
- Restart the application and confirm the account remains authenticated.
- Run a real Star sync after restart.
- Confirm SQLite secret columns remain empty and the token remains in the OS keyring.
- Repeat browser-open failure and user-cancel paths.

## Acceptance Criteria

- A clean official build can sign in with only the shipped public client ID.
- No runtime or build path requires a GitHub client secret.
- A user can complete, cancel, retry, and recover from Device Flow authorization.
- Login success is reported only after token persistence read-back succeeds.
- Existing authenticated users remain authenticated when their token is present.
- Existing account data is preserved when the token is missing.
- GitHub Star synchronization works after application restart without OAuth reauthorization.
- Automated Rust and frontend suites pass, followed by the documented real desktop validation.
