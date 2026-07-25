# GitHub Web OAuth and Build Credentials Design

**Date:** 2026-07-25
**Status:** Approved for planning

## Objective

Restore the browser-based GitHub OAuth experience for StarTools. A user clicks the GitHub sign-in button, authorizes StarTools in the browser, and returns to the application without entering a device code.

The OAuth Client ID and Client Secret are build credentials. Local maintainers can provide their own values through a repository-root `.env` file, while official release builds receive the official values from GitHub Actions Secrets.

## Accepted Security Trade-off

StarTools is an open-source desktop application and therefore cannot keep a credential embedded in its executable confidential. Loading the Client Secret from `.env` prevents accidental source-control disclosure, but it does not prevent extraction from a distributed binary.

This design accepts that limitation to recover the preferred browser login experience. The Client Secret must never be sent to the frontend, stored in SQLite, included in logs, committed to Git, or printed by build tooling. Any previously disclosed Client Secret must be revoked and replaced before an official build is published.

## Decisions

1. Web OAuth with a loopback callback is the only GitHub login flow.
2. GitHub Device Flow and its verification-code UI are removed.
3. OAuth credentials are compiled into builds and cannot be edited at runtime.
4. Release builds fail when either credential is missing or blank.
5. Debug, test, and Clippy builds may compile without credentials; GitHub login then reports that OAuth is unavailable in that development build.
6. Process environment variables take precedence over values in the repository-root `.env` file.
7. Client ID and Client Secret must be configured as a complete pair. A partial pair is invalid in every profile.
8. The application keeps the existing OS Keyring token storage and credential-reconciliation hardening.

## Build Configuration

The supported variables are:

```dotenv
STARTOOLS_GITHUB_CLIENT_ID=
STARTOOLS_GITHUB_CLIENT_SECRET=
```

The local workspace can contain an ignored `.env` for local values. The repository contains a tracked `.env.example` with empty placeholders and comments. Real credentials are never added to `.env.example`.

`src-tauri/build.rs` performs the following work before calling `tauri_build::build()`:

1. Read the two variables from the process environment.
2. Read the repository-root `.env` with a dotenv parser without overriding non-empty process values.
3. Trim values and reject a partial credential pair.
4. If `PROFILE=release`, reject a missing pair with a generic error that contains no credential values.
5. Generate a Rust configuration module under `OUT_DIR` containing either the validated pair or `None`.
6. Register `rerun-if-env-changed` for both variables and `rerun-if-changed` for `.env`.

The generated module avoids printing the Client Secret through `cargo:rustc-env`. It remains present in generated build artifacts and the final executable, which is part of the accepted trade-off.

Credential precedence is:

1. Non-empty process environment value.
2. Non-empty repository-root `.env` value.
3. Missing.

Whitespace-only values are treated as missing. Environment and `.env` values may be combined only when they produce a complete pair. An environment value for one field can be paired with a `.env` value for the other, but release CI will normally provide both through GitHub Actions Secrets.

The release workflow injects both variables into the Tauri build step. Fork maintainers create their own OAuth App and configure their own repository Secrets for releases.

## OAuth Application Configuration

The OAuth App callback URL is:

```text
http://127.0.0.1/github/oauth/callback
```

At runtime StarTools binds `127.0.0.1` on port `0`, obtains the dynamically allocated port, and supplies a callback URI such as:

```text
http://127.0.0.1:49152/github/oauth/callback
```

GitHub permits a dynamic port for a loopback callback when the registered callback uses the loopback host. `localhost` is not used.

## Authentication Flow

1. The user selects **Continue with GitHub**.
2. The Rust backend verifies that the compiled credential pair is available.
3. The backend binds the loopback callback listener before opening the browser.
4. The backend creates cryptographically random `state` and PKCE verifier values and derives an `S256` code challenge.
5. StarTools opens GitHub's authorization URL with the Client ID, dynamic callback URI, requested scopes, `state`, and PKCE challenge.
6. GitHub redirects the browser to the loopback listener after authorization.
7. The backend validates the HTTP method, callback path, query fields, and exact `state` equality before accepting the authorization code.
8. The backend exchanges the code using the Client ID, Client Secret, exact redirect URI, and PKCE verifier.
9. The backend fetches the authenticated GitHub identity and verifies account continuity.
10. The token is written to the controller and account-scoped OS Keyring entries, read back, and reconciled using the existing transactional safeguards.
11. The account storage is mounted and the frontend refreshes the authenticated state.
12. The callback page reports success or failure and tells the user they can return to StarTools.

The browser callback waits for at most five minutes. Closing the browser or abandoning authorization produces a timeout without changing the existing account or token state.

## Backend Boundaries

The restored Web OAuth implementation is based on the previous code but is not restored verbatim. It must retain or add the following hardening:

- Dynamic loopback port and `127.0.0.1` binding.
- Redirect denial on outbound token-exchange HTTP requests.
- Bounded response bodies and existing connection/request timeouts.
- Strict token response schema validation.
- No raw GitHub response body in user-facing errors or logs.
- Client Secret, authorization code, PKCE verifier, access token, and callback query redaction in `Debug` and error paths.
- Exact callback path and method validation.
- Random `state` validation before token exchange.
- One active login attempt at a time.
- No runtime fallback to SQLite settings for Client ID or Client Secret.
- Legacy SQLite columns and Keyring entries are cleared for migration compatibility but are never hydrated into active settings.

The Tauri command surface returns only status and sanitized error kinds. It never returns build credentials, authorization codes, PKCE values, or access tokens to the WebView.

## Frontend Experience

The Device Flow dialog, verification code, copy action, polling state, and device-flow-specific error messages are removed.

The existing GitHub sign-in button enters a stable loading state while the browser authorization is pending. On success, the application refreshes the account and dashboard. On cancellation, timeout, browser-open failure, configuration absence, storage failure, or GitHub rejection, it shows a localized and actionable error.

The frontend receives no Client ID or Client Secret. Development builds without credentials show a configuration error when the user attempts GitHub login. Release builds cannot reach that state because credential absence stops the build.

## Repository and Documentation Changes

The implementation updates:

- `.env.example` with both OAuth variables.
- `.gitignore` to continue excluding `.env` and `.env.*` while explicitly allowing `.env.example` if needed.
- GitHub Actions release workflow with both repository Secrets.
- English and Chinese README setup instructions.
- `CONTRIBUTING.md` local build instructions.
- Release manual validation instructions.
- Smoke checks to require Web OAuth configuration and reject Device Flow artifacts.

Documentation must state that `.env` is a source-control safeguard, not a way to make a desktop Client Secret confidential.

## Migration Scope

The following Device Flow components are removed:

- Device-code request and token-polling client behavior.
- Pending device-login session store and polling lifecycle.
- Device Flow Tauri commands and payloads.
- Verification-code dialog and frontend state machine.
- Device Flow i18n strings and tests.
- Device Flow documentation and release checks.

The following work from the current branch remains:

- OS Keyring-only GitHub token storage.
- Exact read-back verification and cross-entry equality checks.
- Transactional account/session reconciliation.
- Local-library preservation when reauthorization is required.
- Sanitized command errors and sensitive-model redaction.
- Dynamic account mounting and GitHub identity checks.

## Testing Strategy

### Build configuration

- Environment values override `.env` values.
- `.env` fills missing environment values.
- Blank values are treated as missing.
- Partial pairs are rejected.
- Missing debug credentials produce an unavailable configuration without failing compilation.
- Missing release credentials cause a deterministic, redacted build failure.
- Generated build configuration never appears in frontend output or source-controlled files.

### OAuth client

- Authorization URL contains Client ID, exact dynamic redirect URI, scopes, random state, and PKCE challenge.
- Token exchange contains the credential pair, exact redirect URI, code, and verifier.
- Tests inspect sensitive requests without printing fixture secrets on failure.
- Redirects, non-success responses, malformed JSON, mixed success/error bodies, and oversized bodies produce sanitized errors.
- Token values and Client Secret are absent from `Debug` output and error strings.

### Callback listener

- Dynamic port callback URL generation.
- Valid callback parsing.
- Rejection of wrong method, path, missing code, missing state, mismatched state, oversized request, malformed request, and timeout.
- Localized success and failure HTML.

### Command and persistence

- Missing development credentials return the configuration error.
- Browser-open failure does not mutate login state.
- Concurrent login attempts are rejected or serialized.
- Successful login validates identity and persists matching Keyring entries.
- Any persistence failure restores the prior account and token state.
- Restart mounts the authorized account and allows a real Star sync.

### Frontend and release

- Login opens the Web OAuth flow without rendering a verification code.
- Loading, success, timeout, cancellation, and configuration errors are localized.
- Frontend tests assert that no credential, authorization code, verifier, or token reaches WebView state.
- Release workflow and smoke tests require both OAuth build secrets.

## Acceptance Criteria

1. Clicking GitHub sign-in opens GitHub authorization in the default browser.
2. Successful browser authorization returns automatically to StarTools without a device code.
3. Official release builds fail before packaging when either OAuth build credential is missing.
4. Local `.env` and release Secrets can supply different OAuth Apps without source changes.
5. Device Flow code, UI, documentation, and configuration are absent.
6. No build credential or GitHub token is serialized to the frontend, stored in SQLite, committed, or logged.
7. The previous account library remains intact across reauthorization.
8. Automated Rust, frontend, Clippy, build, smoke, and sensitive-boundary checks pass.
9. Manual release validation confirms browser callback login, restart persistence, real Star synchronization, empty plaintext credential columns, and matching Keyring token entries.

## Non-goals

- Operating a backend OAuth token-exchange service.
- Making an embedded desktop Client Secret confidential.
- Supporting Device Flow as a fallback.
- Allowing end users to edit OAuth credentials from the application UI.
- Migrating from an OAuth App to a GitHub App in this change.
