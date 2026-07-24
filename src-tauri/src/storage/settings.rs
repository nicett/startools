use serde::{Deserialize, Serialize};
use std::fmt;

use crate::error::{AppError, AppResult};

use super::{secrets::secret_key_for, Db, SecretStore};

#[derive(Clone, PartialEq, Deserialize)]
pub struct SettingsInput {
    pub github_client_id: Option<String>,
    pub github_client_secret: Option<String>,
    pub github_token: Option<String>,
    pub active_account_id: Option<i64>,
    pub chat_provider: Option<String>,
    pub chat_base_url: Option<String>,
    pub chat_api_key: Option<String>,
    pub chat_model: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_base_url: Option<String>,
    pub embedding_api_key: Option<String>,
    pub embedding_model: Option<String>,
    pub active_embedding_provider: Option<String>,
    pub active_embedding_model: Option<String>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

impl fmt::Debug for SettingsInput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SettingsInput")
            .field("github_client_id", &self.github_client_id)
            .field("github_client_secret", &"<redacted>")
            .field("github_token", &"<redacted>")
            .field("active_account_id", &self.active_account_id)
            .field("chat_provider", &self.chat_provider)
            .field("chat_base_url", &self.chat_base_url)
            .field("chat_api_key", &"<redacted>")
            .field("chat_model", &self.chat_model)
            .field("embedding_provider", &self.embedding_provider)
            .field("embedding_base_url", &self.embedding_base_url)
            .field("embedding_api_key", &"<redacted>")
            .field("embedding_model", &self.embedding_model)
            .field("active_embedding_provider", &self.active_embedding_provider)
            .field("active_embedding_model", &self.active_embedding_model)
            .field("input_price_per_million", &self.input_price_per_million)
            .field("output_price_per_million", &self.output_price_per_million)
            .finish()
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub github_client_id: Option<String>,
    #[serde(skip_serializing)]
    pub github_client_secret: Option<String>,
    #[serde(skip_serializing)]
    pub github_token: Option<String>,
    pub active_account_id: Option<i64>,
    pub chat_provider: Option<String>,
    pub chat_base_url: Option<String>,
    #[serde(skip_serializing)]
    pub chat_api_key: Option<String>,
    pub chat_model: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_base_url: Option<String>,
    #[serde(skip_serializing)]
    pub embedding_api_key: Option<String>,
    pub embedding_model: Option<String>,
    pub active_embedding_provider: Option<String>,
    pub active_embedding_model: Option<String>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

impl fmt::Debug for AppSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppSettings")
            .field("github_client_id", &self.github_client_id)
            .field("github_client_secret", &"<redacted>")
            .field("github_token", &"<redacted>")
            .field("active_account_id", &self.active_account_id)
            .field("chat_provider", &self.chat_provider)
            .field("chat_base_url", &self.chat_base_url)
            .field("chat_api_key", &"<redacted>")
            .field("chat_model", &self.chat_model)
            .field("embedding_provider", &self.embedding_provider)
            .field("embedding_base_url", &self.embedding_base_url)
            .field("embedding_api_key", &"<redacted>")
            .field("embedding_model", &self.embedding_model)
            .field("active_embedding_provider", &self.active_embedding_provider)
            .field("active_embedding_model", &self.active_embedding_model)
            .field("input_price_per_million", &self.input_price_per_million)
            .field("output_price_per_million", &self.output_price_per_million)
            .finish()
    }
}

impl Db {
    pub async fn upsert_settings(&self, input: SettingsInput) -> AppResult<()> {
        let secret_store = self.secret_store();
        self.upsert_settings_with_secret_key(
            input,
            secret_store.as_ref(),
            controller_settings_secret_key,
        )
        .await
    }

    pub async fn upsert_settings_with_secrets(
        &self,
        input: SettingsInput,
        secret_store: &dyn SecretStore,
    ) -> AppResult<()> {
        self.upsert_settings_with_secret_key(input, secret_store, controller_settings_secret_key)
            .await
    }

    async fn upsert_settings_with_secret_key(
        &self,
        input: SettingsInput,
        secret_store: &dyn SecretStore,
        secret_key: fn(&str) -> String,
    ) -> AppResult<()> {
        let secret_updates = [
            (secret_key("github_token"), input.github_token.as_deref()),
            (secret_key("chat_api_key"), input.chat_api_key.as_deref()),
            (
                secret_key("embedding_api_key"),
                input.embedding_api_key.as_deref(),
            ),
        ];
        let secret_snapshots = snapshot_secrets(secret_store, &secret_updates)?;
        for (key, value) in &secret_updates {
            if let Err(error) = persist_input_secret(secret_store, key, *value) {
                return Err(rollback_secrets_after_error(
                    secret_store,
                    &secret_snapshots,
                    error,
                ));
            }
        }

        let write_result = sqlx::query(
            r#"INSERT INTO app_settings (
                id, github_client_id, github_client_secret, github_token, active_account_id, chat_provider, chat_base_url, chat_api_key, chat_model,
                embedding_provider, embedding_base_url, embedding_api_key, embedding_model,
                active_embedding_provider, active_embedding_model,
                input_price_per_million, output_price_per_million
            ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
            ON CONFLICT(id) DO UPDATE SET
                github_client_id = excluded.github_client_id,
                github_client_secret = excluded.github_client_secret,
                github_token = excluded.github_token,
                active_account_id = excluded.active_account_id,
                chat_provider = excluded.chat_provider,
                chat_base_url = excluded.chat_base_url,
                chat_api_key = excluded.chat_api_key,
                chat_model = excluded.chat_model,
                embedding_provider = excluded.embedding_provider,
                embedding_base_url = excluded.embedding_base_url,
                embedding_api_key = excluded.embedding_api_key,
                embedding_model = excluded.embedding_model,
                active_embedding_provider = excluded.active_embedding_provider,
                active_embedding_model = excluded.active_embedding_model,
                input_price_per_million = excluded.input_price_per_million,
                output_price_per_million = excluded.output_price_per_million"#,
        )
            .bind(input.github_client_id)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(input.active_account_id)
        .bind(input.chat_provider)
        .bind(input.chat_base_url)
        .bind(None::<String>)
        .bind(input.chat_model)
        .bind(input.embedding_provider)
        .bind(input.embedding_base_url)
        .bind(None::<String>)
        .bind(input.embedding_model)
        .bind(input.active_embedding_provider)
        .bind(input.active_embedding_model)
        .bind(input.input_price_per_million)
        .bind(input.output_price_per_million)
        .execute(self.pool())
        .await;

        if let Err(error) = write_result {
            return Err(rollback_secrets_after_error(
                secret_store,
                &secret_snapshots,
                AppError::Storage(error.to_string()),
            ));
        }

        Ok(())
    }

    pub async fn get_settings(&self) -> AppResult<Option<AppSettings>> {
        let secret_store = self.secret_store();
        self.get_settings_with_secret_key(secret_store.as_ref(), controller_settings_secret_key)
            .await
    }

    pub async fn get_settings_with_secrets(
        &self,
        secret_store: &dyn SecretStore,
    ) -> AppResult<Option<AppSettings>> {
        self.get_settings_with_secret_key(secret_store, controller_settings_secret_key)
            .await
    }

    async fn get_settings_with_secret_key(
        &self,
        secret_store: &dyn SecretStore,
        secret_key: fn(&str) -> String,
    ) -> AppResult<Option<AppSettings>> {
        let row = sqlx::query_as::<
            _,
            (
                Option<String>,
                bool,
                Option<String>,
                Option<i64>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<String>,
                Option<f64>,
                Option<f64>,
            ),
        >(
            r#"SELECT github_client_id, github_client_secret IS NOT NULL, github_token, active_account_id, chat_provider, chat_base_url, chat_api_key, chat_model,
                embedding_provider, embedding_base_url, embedding_api_key, embedding_model,
                active_embedding_provider, active_embedding_model,
                input_price_per_million, output_price_per_million
            FROM app_settings
            WHERE id = 1"#,
        )
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        let Some((
            github_client_id,
            has_github_client_secret_plaintext,
            github_token,
            active_account_id,
            chat_provider,
            chat_base_url,
            chat_api_key,
            chat_model,
            embedding_provider,
            embedding_base_url,
            embedding_api_key,
            embedding_model,
            active_embedding_provider,
            active_embedding_model,
            input_price_per_million,
            output_price_per_million,
        )) = row
        else {
            return Ok(None);
        };

        if has_github_client_secret_plaintext {
            self.clear_retired_github_client_secret_plaintext().await?;
        }
        let has_plaintext_secret =
            github_token.is_some() || chat_api_key.is_some() || embedding_api_key.is_some();

        let mut settings = AppSettings {
            github_client_id,
            github_client_secret: None,
            github_token,
            active_account_id,
            chat_provider,
            chat_base_url,
            chat_api_key,
            chat_model,
            embedding_provider,
            embedding_base_url,
            embedding_api_key,
            embedding_model,
            active_embedding_provider,
            active_embedding_model,
            input_price_per_million,
            output_price_per_million,
        };

        migrate_and_hydrate_secret(
            secret_store,
            &secret_key("github_token"),
            &mut settings.github_token,
        )?;
        migrate_and_hydrate_secret(
            secret_store,
            &secret_key("chat_api_key"),
            &mut settings.chat_api_key,
        )?;
        migrate_and_hydrate_secret(
            secret_store,
            &secret_key("embedding_api_key"),
            &mut settings.embedding_api_key,
        )?;

        if has_plaintext_secret {
            self.clear_settings_plaintext_secrets().await?;
        }

        Ok(Some(settings))
    }

    pub async fn clear_user_profile_settings(&self) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE app_settings
            SET github_token = NULL,
                active_account_id = NULL,
                chat_provider = NULL,
                chat_base_url = NULL,
                chat_api_key = NULL,
                chat_model = NULL,
                embedding_provider = NULL,
                embedding_base_url = NULL,
                embedding_api_key = NULL,
                embedding_model = NULL,
                active_embedding_provider = NULL,
                active_embedding_model = NULL,
                input_price_per_million = NULL,
                output_price_per_million = NULL
            WHERE id = 1"#,
        )
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("clear user profile settings: {err}")))?;

        Ok(())
    }

    pub async fn clear_user_profile_settings_with_secrets(
        &self,
        secret_store: &dyn SecretStore,
    ) -> AppResult<()> {
        self.clear_user_profile_settings().await?;
        let db_secret_store = self.secret_store();
        for key in [
            controller_settings_secret_key("github_token"),
            controller_settings_secret_key("chat_api_key"),
            controller_settings_secret_key("embedding_api_key"),
        ] {
            secret_store.delete_secret(&key)?;
            db_secret_store.delete_secret(&key)?;
        }
        Ok(())
    }

    pub async fn set_active_embedding_model(&self, provider: &str, model: &str) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO app_settings (
                id,
                active_embedding_provider,
                active_embedding_model
            ) VALUES (1, ?1, ?2)
            ON CONFLICT(id) DO UPDATE SET
                active_embedding_provider = excluded.active_embedding_provider,
                active_embedding_model = excluded.active_embedding_model"#,
        )
        .bind(provider)
        .bind(model)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        Ok(())
    }

    async fn clear_settings_plaintext_secrets(&self) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE app_settings
            SET github_client_secret = NULL,
                github_token = NULL,
                chat_api_key = NULL,
                embedding_api_key = NULL
            WHERE id = 1"#,
        )
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("clear plaintext settings secrets: {err}")))?;

        Ok(())
    }

    async fn clear_retired_github_client_secret_plaintext(&self) -> AppResult<()> {
        sqlx::query("UPDATE app_settings SET github_client_secret = NULL WHERE id = 1")
            .execute(self.pool())
            .await
            .map_err(|_| {
                AppError::Storage("clear retired GitHub client secret failed".to_string())
            })?;

        Ok(())
    }
}

fn controller_settings_secret_key(kind: &str) -> String {
    secret_key_for(None, kind)
}

fn persist_input_secret(
    secret_store: &dyn SecretStore,
    key: &str,
    value: Option<&str>,
) -> AppResult<()> {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => secret_store.set_secret(key, value),
        None => secret_store.delete_secret(key),
    }
}

fn snapshot_secrets(
    secret_store: &dyn SecretStore,
    updates: &[(String, Option<&str>)],
) -> AppResult<Vec<(String, Option<String>)>> {
    updates
        .iter()
        .map(|(key, _)| Ok((key.clone(), secret_store.get_secret(key)?)))
        .collect()
}

fn rollback_secrets_after_error(
    secret_store: &dyn SecretStore,
    snapshots: &[(String, Option<String>)],
    error: AppError,
) -> AppError {
    match restore_secrets(secret_store, snapshots) {
        Ok(()) => error,
        Err(rollback_error) => AppError::Storage(format!(
            "{error}; restoring previous secrets also failed: {rollback_error}"
        )),
    }
}

fn restore_secrets(
    secret_store: &dyn SecretStore,
    snapshots: &[(String, Option<String>)],
) -> AppResult<()> {
    let mut first_error = None;
    for (key, value) in snapshots {
        let result = match value {
            Some(value) => secret_store.set_secret(key, value),
            None => secret_store.delete_secret(key),
        };
        if first_error.is_none() {
            first_error = result.err();
        }
    }
    match first_error {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

fn migrate_and_hydrate_secret(
    secret_store: &dyn SecretStore,
    key: &str,
    value: &mut Option<String>,
) -> AppResult<()> {
    if let Some(plaintext) = value
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        secret_store.set_secret(key, plaintext)?;
    }
    *value = secret_store.get_secret(key)?;
    Ok(())
}
