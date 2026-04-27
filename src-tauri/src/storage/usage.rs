use crate::{
    domain::UsageRecord,
    error::{AppError, AppResult},
};
use serde::{Deserialize, Serialize};

use super::Db;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageInput {
    pub task_id: Option<i64>,
    pub provider: String,
    pub model: String,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub raw_usage_json: Option<serde_json::Value>,
    pub input_price_per_million: Option<f64>,
    pub output_price_per_million: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UsageTotals {
    pub total_tokens: i64,
    pub estimated_cost_usd: f64,
}

impl Db {
    pub async fn insert_usage(&self, input: UsageInput) -> AppResult<i64> {
        insert_usage_with_connection(self.pool(), input).await
    }

    pub async fn usage_totals(&self) -> AppResult<UsageTotals> {
        let row = sqlx::query_as::<_, (i64, f64)>(
            r#"SELECT
                COALESCE(SUM(COALESCE(total_tokens, 0)), 0) AS total_tokens,
                COALESCE(SUM(
                    CASE
                        WHEN input_tokens IS NOT NULL
                         AND output_tokens IS NOT NULL
                         AND input_price_per_million IS NOT NULL
                         AND output_price_per_million IS NOT NULL
                        THEN ((CAST(input_tokens AS REAL) / 1000000.0) * input_price_per_million) +
                             ((CAST(output_tokens AS REAL) / 1000000.0) * output_price_per_million)
                        ELSE 0.0
                    END
                ), 0.0) AS estimated_cost_usd
            FROM usage_records
            "#,
        )
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        Ok(UsageTotals {
            total_tokens: row.0,
            estimated_cost_usd: row.1,
        })
    }
}

pub(super) async fn insert_usage_with_connection(
    conn: impl sqlx::Executor<'_, Database = sqlx::Sqlite>,
    input: UsageInput,
) -> AppResult<i64> {
    let result = sqlx::query(
        r#"INSERT INTO usage_records (
            task_id, provider, model, input_tokens, output_tokens, total_tokens, raw_usage_json,
            input_price_per_million, output_price_per_million
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)"#,
    )
    .bind(input.task_id)
    .bind(input.provider)
    .bind(input.model)
    .bind(input.input_tokens)
    .bind(input.output_tokens)
    .bind(input.total_tokens)
    .bind(input.raw_usage_json.map(|value| value.to_string()))
    .bind(input.input_price_per_million)
    .bind(input.output_price_per_million)
    .execute(conn)
    .await
    .map_err(|err| AppError::Storage(err.to_string()))?;

    Ok(result.last_insert_rowid())
}

impl From<&UsageInput> for UsageRecord {
    fn from(value: &UsageInput) -> Self {
        Self {
            input_tokens: value.input_tokens,
            output_tokens: value.output_tokens,
            total_tokens: value.total_tokens,
            input_price_per_million: value.input_price_per_million,
            output_price_per_million: value.output_price_per_million,
        }
    }
}
