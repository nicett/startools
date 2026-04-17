use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::{TaskKind, TaskStatus};
use crate::error::{AppError, AppResult};

use super::Db;

#[derive(Debug, Clone)]
pub struct NewTask {
    pub kind: TaskKind,
    pub payload: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredTask {
    pub id: i64,
    pub kind: TaskKind,
    pub status: TaskStatus,
    pub payload: Value,
    pub retry_count: i64,
    pub last_error: Option<String>,
}

impl Db {
    pub async fn enqueue_task(&self, input: NewTask) -> AppResult<i64> {
        let kind = serde_json::to_string(&input.kind)
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let kind = kind.trim_matches('"').to_string();
        let payload =
            serde_json::to_string(&input.payload).map_err(|err| AppError::Storage(err.to_string()))?;
        let result = sqlx::query(
            "INSERT INTO tasks (kind, status, payload_json) VALUES (?1, 'pending', ?2)",
        )
        .bind(kind)
        .bind(payload)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(result.last_insert_rowid())
    }

    pub async fn claim_next_task(&self) -> AppResult<Option<StoredTask>> {
        let mut tx = self
            .pool()
            .begin()
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let row: Option<(i64,)> = sqlx::query_as(
            "SELECT id FROM tasks WHERE status = 'pending' ORDER BY id LIMIT 1",
        )
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        let Some((id,)) = row else {
            tx.commit()
                .await
                .map_err(|err| AppError::Storage(err.to_string()))?;
            return Ok(None);
        };

        sqlx::query(
            "UPDATE tasks SET status = 'running', started_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        tx.commit()
            .await
            .map_err(|err| AppError::Storage(err.to_string()))?;
        self.get_task(id).await
    }

    pub async fn recover_interrupted_tasks(&self) -> AppResult<u64> {
        let result = sqlx::query(
            "UPDATE tasks SET status = 'pending', updated_at = CURRENT_TIMESTAMP WHERE status = 'running'",
        )
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(result.rows_affected())
    }

    pub async fn get_task(&self, id: i64) -> AppResult<Option<StoredTask>> {
        let row: Option<(i64, String, String, String, i64, Option<String>)> = sqlx::query_as(
            "SELECT id, kind, status, payload_json, retry_count, last_error FROM tasks WHERE id = ?1",
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        row.map(|(id, kind, status, payload_json, retry_count, last_error)| {
            let kind = serde_json::from_str::<TaskKind>(&format!("\"{kind}\""))
                .map_err(|err| AppError::Storage(err.to_string()))?;
            let status = serde_json::from_str::<TaskStatus>(&format!("\"{status}\""))
                .map_err(|err| AppError::Storage(err.to_string()))?;
            let payload =
                serde_json::from_str(&payload_json).map_err(|err| AppError::Storage(err.to_string()))?;
            Ok(StoredTask {
                id,
                kind,
                status,
                payload,
                retry_count,
                last_error,
            })
        })
        .transpose()
    }

    pub async fn mark_task_succeeded(&self, id: i64) -> AppResult<()> {
        sqlx::query(
            "UPDATE tasks SET status = 'succeeded', completed_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
        )
        .bind(id)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(())
    }

    pub async fn mark_task_failed(&self, id: i64, error: &str) -> AppResult<()> {
        sqlx::query(
            "UPDATE tasks SET status = 'failed', retry_count = retry_count + 1, last_error = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1",
        )
        .bind(id)
        .bind(error)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        Ok(())
    }
}
