# Manual Release Validation

These checks require a real desktop session, external services, or platform packaging. Automated
tests and CI do not replace this release gate.

## GitHub Device Flow

- Confirm Device Flow is enabled for the OAuth App used by the build.
- Confirm any previously exposed OAuth client secret has been revoked. Desktop builds do not use a
  callback URL or client secret.
- Start the Tauri app in a real Windows desktop session and select GitHub sign-in.
- Confirm the browser opens automatically and the dialog shows only the user code, verification
  URL, expiry, and safe status text.
- Copy the code, complete authorization on GitHub, and confirm the authenticated account is shown.
- Repeat with automatic browser opening blocked; use **Open GitHub** and complete authorization.
- Cancel a pending login and confirm the current account, jobs, and local library are unchanged.
- Exercise denied and expired authorization and confirm each produces the expected safe state.
- Confirm an existing account reuses its account-scoped database and vector directory after login.

## Persistence and Sync

- Restart the app and confirm the authorized account remains mounted.
- Run a real Star sync and confirm repositories, sync history, and background jobs update normally.
- Remove either the controller-scoped or account-scoped GitHub token from the test keyring, restart,
  and confirm reauthorization is requested while the account row and local library remain present.
- Reauthorize and confirm the retained library is mounted without recreating or deleting it.

## Credential Boundaries

- Inspect the controller and account SQLite databases. Confirm these legacy plaintext columns are
  empty or NULL: `app_settings.github_client_secret`, `app_settings.github_token`,
  `app_settings.chat_api_key`, `app_settings.embedding_api_key`, and `accounts.github_token`.
- Inspect the OS keyring. Confirm the GitHub token exists only in the expected controller-scoped and
  account-scoped entries, and both values match.
- Confirm no device code, access token, or client secret appears in WebView payloads, logs, error
  text, screenshots, or exported diagnostics.

## Ollama Without API Key

- Configure chat provider as Ollama with no chat API key.
- Configure an embedding provider that is ready for search.
- Run repository analysis for at least one repository.
- Confirm the analysis job starts and does not fail with a missing chat API key error.

## Release Installers

- Build the release installer for each supported platform.
- Install into a clean user profile and launch from the installed artifact.
- Confirm CSP and Tauri capability configuration do not block normal app commands.
- Run GitHub login, settings save, sync, repository browse, repository analysis, and AI finder smoke
  flows.
