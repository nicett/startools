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

pub(crate) fn task_kind_to_db_value(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::SyncStars => "sync_stars",
        TaskKind::FetchRepoContext => "fetch_repo_context",
        TaskKind::AnalyzeRepo => "analyze_repo",
        TaskKind::BuildRepoVectorIndex => "build_repo_vector_index",
        TaskKind::EmbedRepoAnalysis => "embed_repo_analysis",
        TaskKind::EmbedReadmeSummary => "embed_readme_summary",
        TaskKind::GenerateCollections => "generate_collections",
        TaskKind::SummarizeCollection => "summarize_collection",
        TaskKind::EmbedCollectionSummary => "embed_collection_summary",
    }
}

fn task_kind_from_db_value(value: &str) -> AppResult<TaskKind> {
    match value {
        "sync_stars" => Ok(TaskKind::SyncStars),
        "fetch_repo_context" => Ok(TaskKind::FetchRepoContext),
        "analyze_repo" => Ok(TaskKind::AnalyzeRepo),
        "build_repo_vector_index" => Ok(TaskKind::BuildRepoVectorIndex),
        "embed_repo_analysis" => Ok(TaskKind::EmbedRepoAnalysis),
        "embed_readme_summary" => Ok(TaskKind::EmbedReadmeSummary),
        "generate_collections" => Ok(TaskKind::GenerateCollections),
        "summarize_collection" => Ok(TaskKind::SummarizeCollection),
        "embed_collection_summary" => Ok(TaskKind::EmbedCollectionSummary),
        other => Err(AppError::Storage(format!("unknown task kind: {other}"))),
    }
}

fn task_status_from_db_value(value: &str) -> AppResult<TaskStatus> {
    match value {
        "pending" => Ok(TaskStatus::Pending),
        "running" => Ok(TaskStatus::Running),
        "succeeded" => Ok(TaskStatus::Succeeded),
        "failed" => Ok(TaskStatus::Failed),
        "paused" => Ok(TaskStatus::Paused),
        other => Err(AppError::Storage(format!("unknown task status: {other}"))),
    }
}

fn invalid_transition_error(action: &str, id: i64) -> AppError {
    AppError::Storage(format!(
        "cannot {action} task {id}: expected status = 'running' and row to exist"
    ))
}

impl Db {
    pub async fn enqueue_task(&self, input: NewTask) -> AppResult<i64> {
        let kind = task_kind_to_db_value(input.kind);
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
        let row: Option<(i64, String, String, String, i64, Option<String>)> = sqlx::query_as(
            r#"UPDATE tasks
            SET status = 'running', started_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
            WHERE id = (
              SELECT id FROM tasks WHERE status = 'pending' ORDER BY id LIMIT 1
            )
            AND status = 'pending'
            RETURNING id, kind, status, payload_json, retry_count, last_error"#,
        )
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        let Some((id, kind, status, payload_json, retry_count, last_error)) = row else {
            return Ok(None);
        };

        Ok(Some(stored_task_from_row(
            id,
            kind,
            status,
            payload_json,
            retry_count,
            last_error,
        )?))
    }

    pub async fn claim_next_task_of_kinds(
        &self,
        supported_kinds: &[TaskKind],
    ) -> AppResult<Option<StoredTask>> {
        if supported_kinds.is_empty() {
            return Ok(None);
        }

        let supported = supported_kinds
            .iter()
            .map(|kind| format!("'{}'", task_kind_to_db_value(*kind)))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            r#"UPDATE tasks
            SET status = 'running', started_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
            WHERE id = (
              SELECT id FROM tasks
              WHERE status = 'pending'
                AND kind IN ({supported})
              ORDER BY id
              LIMIT 1
            )
            AND status = 'pending'
            RETURNING id, kind, status, payload_json, retry_count, last_error"#
        );
        let row: Option<(i64, String, String, String, i64, Option<String>)> =
            sqlx::query_as(&sql)
                .fetch_optional(self.pool())
                .await
                .map_err(|err| AppError::Storage(err.to_string()))?;

        row.map(
            |(id, kind, status, payload_json, retry_count, last_error)| {
                stored_task_from_row(id, kind, status, payload_json, retry_count, last_error)
            },
        )
        .transpose()
    }

    pub async fn claim_task(&self, id: i64) -> AppResult<Option<StoredTask>> {
        let row: Option<(i64, String, String, String, i64, Option<String>)> = sqlx::query_as(
            r#"UPDATE tasks
            SET status = 'running', started_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
            WHERE id = ?1 AND status = 'pending'
            RETURNING id, kind, status, payload_json, retry_count, last_error"#,
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;

        row.map(
            |(id, kind, status, payload_json, retry_count, last_error)| {
                stored_task_from_row(id, kind, status, payload_json, retry_count, last_error)
            },
        )
        .transpose()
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

        row.map(
            |(id, kind, status, payload_json, retry_count, last_error)| {
                stored_task_from_row(id, kind, status, payload_json, retry_count, last_error)
            },
        )
        .transpose()
    }

    pub async fn has_active_repository_task(
        &self,
        kind: TaskKind,
        repository_id: i64,
    ) -> AppResult<bool> {
        let row = sqlx::query_as::<_, (i64,)>(
            r#"SELECT 1
            FROM tasks
            WHERE kind = ?1
              AND status IN ('pending', 'running')
              AND json_extract(payload_json, '$.repository_id') = ?2
            LIMIT 1"#,
        )
        .bind(task_kind_to_db_value(kind))
        .bind(repository_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!(
            "check active task for repository {repository_id}: {err}"
        )))?;

        Ok(row.is_some())
    }

    pub async fn mark_task_succeeded(&self, id: i64) -> AppResult<()> {
        let result = sqlx::query(
            "UPDATE tasks SET status = 'succeeded', completed_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP WHERE id = ?1 AND status = 'running'",
        )
        .bind(id)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        if result.rows_affected() == 0 {
            return Err(invalid_transition_error("mark as succeeded", id));
        }
        Ok(())
    }

    pub async fn mark_task_failed(&self, id: i64, error: &str) -> AppResult<()> {
        let result = sqlx::query(
            "UPDATE tasks SET status = 'failed', retry_count = retry_count + 1, last_error = ?2, updated_at = CURRENT_TIMESTAMP WHERE id = ?1 AND status = 'running'",
        )
        .bind(id)
        .bind(error)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(err.to_string()))?;
        if result.rows_affected() == 0 {
            return Err(invalid_transition_error("mark as failed", id));
        }
        Ok(())
    }
}

fn stored_task_from_row(
    id: i64,
    kind: String,
    status: String,
    payload_json: String,
    retry_count: i64,
    last_error: Option<String>,
) -> AppResult<StoredTask> {
    let kind = task_kind_from_db_value(&kind)?;
    let status = task_status_from_db_value(&status)?;
    let payload = serde_json::from_str(&payload_json).map_err(|err| {
        AppError::Storage(format!("failed to parse task payload for task {id}: {err}"))
    })?;

    Ok(StoredTask {
        id,
        kind,
        status,
        payload,
        retry_count,
        last_error,
    })
}
