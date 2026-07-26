# Manual Release Validation

These checks require a real desktop session, external services, or platform packaging. Automated
tests and CI do not replace this release gate.

## GitHub Web OAuth

- Confirm the OAuth App used by the build registers exactly
  `http://127.0.0.1/github/oauth/callback` and that the build contains both the Client ID and Client
  Secret for that app.
- Start the Tauri app in a real desktop session, select GitHub sign-in, and confirm the default
  browser opens automatically.
- Authorize the app and confirm the loopback callback returns to StarTools automatically without
  requiring the user to copy or enter a code.
- **Authorization denial:** Deny authorization and confirm StarTools reports a safe, actionable error
  without changing the current account, jobs, tokens, or local library.
- **Authorization timeout:** Abandon authorization for at least five minutes and confirm the login
  times out without changing the current account, jobs, tokens, or local library.
- **Concurrent sign-in click:** Click GitHub sign-in repeatedly while authorization is pending and
  confirm only one attempt remains active and the app does not open overlapping authorization
  sessions.
- Complete authorization for an existing account and confirm its account-scoped database and vector
  directory are reused.

## Persistence and Sync

- **Restart persistence:** Restart the app and confirm the authorized account remains mounted.
- **Real sync:** Run a real Star sync and confirm repositories, sync history, and background jobs
  update normally.
- **Missing-token reauthorization preserves library:** Remove either GitHub token from the test
  Keyring, restart, and confirm reauthorization is requested while the account row and local library
  remain present. Reauthorize and confirm the retained library is mounted without recreating or
  deleting it, then run another real Star sync.

## Credential Boundaries

- **SQLite legacy columns empty:** Inspect the controller and account SQLite databases. Confirm these
  legacy plaintext columns are empty or NULL: `app_settings.github_client_secret`,
  `app_settings.github_token`, `app_settings.chat_api_key`, `app_settings.embedding_api_key`, and
  `accounts.github_token`.
- **Keyring equality:** Inspect the OS Keyring. Confirm the GitHub token exists only in the expected
  controller-scoped and account-scoped entries, and both values match.
- **No credentials in WebView or logs:** Confirm no Client Secret, authorization code, PKCE verifier,
  access token, or callback query appears in WebView payloads, logs, error text, screenshots, or
  exported diagnostics.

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
