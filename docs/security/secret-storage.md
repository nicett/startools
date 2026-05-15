# Secret Storage

StarTools stores GitHub tokens, GitHub OAuth client secrets, chat API keys, and embedding API keys in the OS keyring through `src-tauri/src/storage/secrets.rs`.

SQLite columns with historical secret names remain in the schema for migration compatibility. Current write paths store non-secret settings in SQLite, write secrets to the keyring, and clear legacy plaintext columns after hydration or upsert. The legacy columns must stay empty or NULL after normal application startup.

Manual release validation:

1. Save GitHub and AI provider credentials from the settings UI.
2. Restart the app and verify the settings UI reports the credentials as configured without displaying secret values.
3. Inspect the active SQLite database and verify these fields are empty or NULL: `app_settings.github_client_secret`, `app_settings.github_token`, `app_settings.chat_api_key`, `app_settings.embedding_api_key`, and `accounts.github_token`.
4. Verify the credentials still work after restart, proving they were loaded from the OS keyring.
