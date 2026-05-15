# Manual Release Validation

These checks require a real desktop session, external services, or platform packaging. They are not replaced by unit tests, smoke checks, or CI.

## GitHub OAuth

- Start the Tauri app in a desktop session.
- Sign in with GitHub.
- Confirm the browser callback returns to the app without using a fixed callback port.
- Confirm the settings screen reports GitHub as configured without displaying the token.
- Restart the app and confirm the active account remains mounted.

## Ollama Without API Key

- Configure chat provider as Ollama with no chat API key.
- Configure an embedding provider that is ready for search.
- Run repository analysis for at least one repository.
- Confirm the analysis job starts and does not fail with a missing chat API key error.

## OS Keyring Persistence

- On Windows, macOS, and Linux, save GitHub and AI provider credentials from the settings UI.
- Restart the app.
- Confirm credentials remain configured without being displayed in the UI.
- Inspect the active SQLite database and confirm legacy plaintext fields are empty or NULL:
  `app_settings.github_client_secret`, `app_settings.github_token`, `app_settings.chat_api_key`,
  `app_settings.embedding_api_key`, and `accounts.github_token`.

## Release Installers

- Build the release installer for each supported platform.
- Install into a clean user profile.
- Launch the app from the installed artifact.
- Confirm CSP and Tauri capability configuration do not block normal app commands.
- Run GitHub login, settings save, sync, repository browse, repository analysis, and AI finder smoke flows.
