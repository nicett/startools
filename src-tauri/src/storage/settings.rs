use serde::{Deserialize, Serialize};
use std::fmt;

use crate::error::{AppError, AppResult};

use super::Db;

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
        sqlx::query(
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
        .bind(input.github_client_secret)
        .bind(input.github_token)
        .bind(input.active_account_id)
        .bind(input.chat_provider)
        .bind(input.chat_base_url)
        .bind(input.chat_api_key)
        .bind(input.chat_model)
        .bind(input.embedding_provider)
        .bind(input.embedding_base_url)
        .bind(input.embedding_api_key)
        .bind(input.embedding_model)
        .bind(input.active_embedding_provider)
        .bind(input.active_embedding_model)
        .bind(input.input_price_per_million)
        .bind(input.output_price_per_million)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        Ok(())
    }

    pub async fn get_settings(&self) -> AppResult<Option<AppSettings>> {
        let row = sqlx::query_as::<
            _,
            (
                Option<String>,
                Option<String>,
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
            r#"SELECT github_client_id, github_client_secret, github_token, active_account_id, chat_provider, chat_base_url, chat_api_key, chat_model,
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
            github_client_secret,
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

        Ok(Some(AppSettings {
            github_client_id,
            github_client_secret,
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
        }))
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
}
