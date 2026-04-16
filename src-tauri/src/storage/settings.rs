use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

use super::Db;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SettingsInput {
    pub github_token: Option<String>,
    pub chat_provider: Option<String>,
    pub chat_base_url: Option<String>,
    pub chat_api_key: Option<String>,
    pub chat_model: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_base_url: Option<String>,
    pub embedding_api_key: Option<String>,
    pub embedding_model: Option<String>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppSettings {
    pub github_token: Option<String>,
    pub chat_provider: Option<String>,
    pub chat_base_url: Option<String>,
    pub chat_api_key: Option<String>,
    pub chat_model: Option<String>,
    pub embedding_provider: Option<String>,
    pub embedding_base_url: Option<String>,
    pub embedding_api_key: Option<String>,
    pub embedding_model: Option<String>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

impl Db {
    pub async fn upsert_settings(&self, input: SettingsInput) -> AppResult<()> {
        sqlx::query(
            r#"INSERT INTO app_settings (
                id, github_token, chat_provider, chat_base_url, chat_api_key, chat_model,
                embedding_provider, embedding_base_url, embedding_api_key, embedding_model,
                input_price_per_million, output_price_per_million
            ) VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
            ON CONFLICT(id) DO UPDATE SET
                github_token = excluded.github_token,
                chat_provider = excluded.chat_provider,
                chat_base_url = excluded.chat_base_url,
                chat_api_key = excluded.chat_api_key,
                chat_model = excluded.chat_model,
                embedding_provider = excluded.embedding_provider,
                embedding_base_url = excluded.embedding_base_url,
                embedding_api_key = excluded.embedding_api_key,
                embedding_model = excluded.embedding_model,
                input_price_per_million = excluded.input_price_per_million,
                output_price_per_million = excluded.output_price_per_million"#,
        )
        .bind(input.github_token)
        .bind(input.chat_provider)
        .bind(input.chat_base_url)
        .bind(input.chat_api_key)
        .bind(input.chat_model)
        .bind(input.embedding_provider)
        .bind(input.embedding_base_url)
        .bind(input.embedding_api_key)
        .bind(input.embedding_model)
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
            r#"SELECT github_token, chat_provider, chat_base_url, chat_api_key, chat_model,
                embedding_provider, embedding_base_url, embedding_api_key, embedding_model,
                input_price_per_million, output_price_per_million
            FROM app_settings
            WHERE id = 1"#,
        )
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        let Some(
            (
                github_token,
                chat_provider,
                chat_base_url,
                chat_api_key,
                chat_model,
                embedding_provider,
                embedding_base_url,
                embedding_api_key,
                embedding_model,
                input_price_per_million,
                output_price_per_million,
            ),
        ) = row else {
            return Ok(None);
        };

        Ok(Some(AppSettings {
            github_token,
            chat_provider,
            chat_base_url,
            chat_api_key,
            chat_model,
            embedding_provider,
            embedding_base_url,
            embedding_api_key,
            embedding_model,
            input_price_per_million,
            output_price_per_million,
        }))
    }
}
