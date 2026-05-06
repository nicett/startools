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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskCenterFilter {
    All,
    Running,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DashboardProgressCounts {
    pub running_repositories_count: i64,
    pub pending_repositories_count: i64,
    pub failed_repositories_count: i64,
    pub recent_completed_tasks_count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskCenterOverviewCounts {
    pub running_count: i64,
    pub pending_count: i64,
    pub failed_count: i64,
    pub completed_recent_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskCenterRow {
    pub task_id: i64,
    pub task_kind: String,
    pub task_label: String,
    pub task_detail: String,
    pub repository_id: Option<i64>,
    pub repository_full_name: Option<String>,
    pub status: String,
    pub updated_at_ts: i64,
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

fn task_label_from_db_value(value: &str) -> String {
    match value {
        "sync_stars" => "Sync Stars".to_string(),
        "fetch_repo_context" => "Fetch Repository Context".to_string(),
        "analyze_repo" => "Analyze Repository".to_string(),
        "build_repo_vector_index" => "Build Index".to_string(),
        "embed_repo_analysis" => "Embed Repo Analysis".to_string(),
        "embed_readme_summary" => "Embed Readme Summary".to_string(),
        "generate_collections" => "Generate Collections".to_string(),
        "summarize_collection" => "Summarize Collection".to_string(),
        "embed_collection_summary" => "Embed Collection Summary".to_string(),
        _ => "Unknown Task".to_string(),
    }
}

fn task_detail_from_db_value(kind: &str, payload: &Value) -> String {
    let repository_full_name = payload
        .get("repository_full_name")
        .and_then(Value::as_str)
        .filter(|value| !value.trim().is_empty());

    let repository_id = payload.get("repository_id").and_then(Value::as_i64);
    let target = repository_full_name
        .map(ToString::to_string)
        .or_else(|| repository_id.map(|repository_id| format!("repository #{repository_id}")));

    match kind {
        "analyze_repo" => target
            .map(|target| format!("Analyze repository: {target}"))
            .unwrap_or_else(|| "Analyze repository".to_string()),
        "build_repo_vector_index" => target
            .map(|target| format!("Build index for: {target}"))
            .unwrap_or_else(|| "Build index".to_string()),
        other => task_label_from_db_value(other),
    }
}

fn invalid_transition_error(action: &str, id: i64) -> AppError {
    AppError::Storage(format!(
        "cannot {action} task {id}: expected status = 'running' and row to exist"
    ))
}

impl Db {
    pub async fn dashboard_progress_counts(
        &self,
        account_id: Option<i64>,
    ) -> AppResult<DashboardProgressCounts> {
        let Some(account_id) = account_id else {
            return Ok(DashboardProgressCounts {
                running_repositories_count: 0,
                pending_repositories_count: 0,
                failed_repositories_count: 0,
                recent_completed_tasks_count: 0,
            });
        };

        let (running_repositories_count, pending_repositories_count, failed_repositories_count) =
            sqlx::query_as::<_, (i64, i64, i64)>(
                r#"WITH validated_tasks AS (
                    SELECT DISTINCT
                        t.status AS status,
                        CASE
                            WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                            ELSE NULL
                        END AS repository_id
                    FROM tasks t
                    WHERE t.kind IN ('analyze_repo', 'build_repo_vector_index')
                ),
                repo_tasks AS (
                    SELECT DISTINCT
                        vt.status,
                        vt.repository_id
                    FROM validated_tasks vt
                    INNER JOIN repositories r ON r.id = vt.repository_id
                    WHERE r.account_id = ?1
                      AND vt.repository_id IS NOT NULL
                )
                SELECT
                    COALESCE(COUNT(DISTINCT CASE WHEN status = 'running' THEN repository_id END), 0),
                    COALESCE(COUNT(DISTINCT CASE WHEN status = 'pending' THEN repository_id END), 0),
                    COALESCE(COUNT(DISTINCT CASE WHEN status = 'failed' THEN repository_id END), 0)
                FROM repo_tasks"#,
            )
            .bind(account_id)
            .fetch_one(self.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!(
                    "load dashboard task progress counts for account {account_id}: {err}"
                ))
            })?;

        let recent_completed_tasks_count = sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*)
            FROM tasks t
            INNER JOIN repositories r
                ON r.id = CASE
                    WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                    ELSE NULL
                END
            WHERE t.kind IN ('analyze_repo', 'build_repo_vector_index')
              AND t.status = 'succeeded'
              AND t.completed_at >= datetime('now', '-24 hours')
              AND r.account_id = ?1"#,
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load recent completed task count for account {account_id}: {err}"
            ))
        })?;

        Ok(DashboardProgressCounts {
            running_repositories_count,
            pending_repositories_count,
            failed_repositories_count,
            recent_completed_tasks_count,
        })
    }

    pub async fn task_center_overview_counts(
        &self,
        account_id: Option<i64>,
    ) -> AppResult<TaskCenterOverviewCounts> {
        let Some(account_id) = account_id else {
            return Ok(TaskCenterOverviewCounts {
                running_count: 0,
                pending_count: 0,
                failed_count: 0,
                completed_recent_count: 0,
            });
        };

        let (running_count, pending_count, failed_count) = sqlx::query_as::<_, (i64, i64, i64)>(
            r#"SELECT
                    COALESCE(SUM(CASE WHEN status = 'running' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN status = 'pending' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END), 0)
                FROM (
                    SELECT t.id, t.status
                    FROM tasks t
                    INNER JOIN repositories r
                        ON r.id = CASE
                            WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                            ELSE NULL
                        END
                    WHERE t.kind IN ('analyze_repo', 'build_repo_vector_index')
                      AND r.account_id = ?1
                ) scoped_tasks"#,
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load task center overview counts for account {account_id}: {err}"
            ))
        })?;

        let completed_recent_count = sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*)
            FROM tasks t
            INNER JOIN repositories r
                ON r.id = CASE
                    WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                    ELSE NULL
                END
            WHERE t.kind IN ('analyze_repo', 'build_repo_vector_index')
              AND t.status = 'succeeded'
              AND t.completed_at >= datetime('now', '-24 hours')
              AND r.account_id = ?1"#,
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load recent completed task count for account {account_id}: {err}"
            ))
        })?;

        Ok(TaskCenterOverviewCounts {
            running_count,
            pending_count,
            failed_count,
            completed_recent_count,
        })
    }

    pub async fn task_center_rows(
        &self,
        account_id: Option<i64>,
        filter: TaskCenterFilter,
    ) -> AppResult<Vec<TaskCenterRow>> {
        let Some(account_id) = account_id else {
            return Ok(Vec::new());
        };

        let status_clause = match filter {
            TaskCenterFilter::All => "",
            TaskCenterFilter::Running => "AND t.status = 'running'",
            TaskCenterFilter::Failed => "AND t.status = 'failed'",
        };
        let sql = format!(
            r#"SELECT
                t.id,
                t.kind,
                t.status,
                COALESCE(t.updated_at_ts, unixepoch(t.updated_at)),
                t.last_error,
                t.payload_json,
                CASE
                    WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                    ELSE NULL
                END AS repository_id,
                r.full_name
            FROM tasks t
            INNER JOIN repositories r
                ON r.id = CASE
                    WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                    ELSE NULL
                END
            WHERE t.kind IN ('analyze_repo', 'build_repo_vector_index')
              AND r.account_id = ?1
              {status_clause}
            ORDER BY t.updated_at DESC, t.id DESC"#,
        );

        let rows = sqlx::query_as::<
            _,
            (
                i64,
                String,
                String,
                i64,
                Option<String>,
                String,
                Option<i64>,
                Option<String>,
            ),
        >(&sql)
        .bind(account_id)
        .fetch_all(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load task center rows for account {account_id}: {err}"
            ))
        })?;

        Ok(rows
            .into_iter()
            .map(
                |(
                    task_id,
                    task_kind,
                    status,
                    updated_at_ts,
                    last_error,
                    payload_json,
                    repository_id,
                    repository_full_name,
                )| {
                    let mut payload: Value =
                        serde_json::from_str(&payload_json).unwrap_or(Value::Null);
                    if let (Some(repository_full_name), Value::Object(payload_map)) =
                        (repository_full_name.as_deref(), &mut payload)
                    {
                        payload_map.insert(
                            "repository_full_name".to_string(),
                            Value::String(repository_full_name.to_string()),
                        );
                    }
                    let task_detail = task_detail_from_db_value(&task_kind, &payload);
                    TaskCenterRow {
                        task_id,
                        task_label: task_label_from_db_value(&task_kind),
                        task_kind,
                        task_detail,
                        repository_id,
                        repository_full_name,
                        status,
                        updated_at_ts,
                        last_error,
                    }
                },
            )
            .collect())
    }

    pub async fn enqueue_task(&self, input: NewTask) -> AppResult<i64> {
        let kind = task_kind_to_db_value(input.kind);
        let payload = serde_json::to_string(&input.payload)
            .map_err(|err| AppError::Storage(err.to_string()))?;
        let result = sqlx::query(
            r#"INSERT INTO tasks (kind, status, payload_json, updated_at_ts)
            VALUES (?1, 'pending', ?2, unixepoch())"#,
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
            SET status = 'running',
                started_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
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
            SET status = 'running',
                started_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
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
        let row: Option<(i64, String, String, String, i64, Option<String>)> = sqlx::query_as(&sql)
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
            SET status = 'running',
                started_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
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
            r#"UPDATE tasks
            SET status = 'pending',
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE status = 'running'"#,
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
        .map_err(|err| {
            AppError::Storage(format!(
                "check active task for repository {repository_id}: {err}"
            ))
        })?;

        Ok(row.is_some())
    }

    pub async fn has_running_repository_tasks(&self) -> AppResult<bool> {
        let count = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM tasks WHERE status = 'running' AND kind != 'sync_stars'",
        )
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count running repository tasks: {err}")))?;

        Ok(count > 0)
    }

    pub async fn clear_failed_repository_tasks(&self, account_id: i64) -> AppResult<u64> {
        let result = sqlx::query(
            r#"DELETE FROM tasks
            WHERE status = 'failed'
              AND kind IN ('analyze_repo', 'build_repo_vector_index')
              AND id IN (
                SELECT t.id
                FROM tasks t
                INNER JOIN repositories r
                    ON r.id = CASE
                        WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                        ELSE NULL
                    END
                WHERE r.account_id = ?1
              )"#,
        )
        .bind(account_id)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "clear failed repository tasks for account {account_id}: {err}"
            ))
        })?;

        Ok(result.rows_affected())
    }

    pub async fn retry_failed_repository_tasks(&self, account_id: i64) -> AppResult<u64> {
        let result = sqlx::query(
            r#"UPDATE tasks
            SET status = 'pending',
                started_at = NULL,
                completed_at = NULL,
                last_error = NULL,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE status = 'failed'
              AND kind IN ('analyze_repo', 'build_repo_vector_index')
              AND id IN (
                SELECT t.id
                FROM tasks t
                INNER JOIN repositories r
                    ON r.id = CASE
                        WHEN json_valid(t.payload_json) THEN CAST(json_extract(t.payload_json, '$.repository_id') AS INTEGER)
                        ELSE NULL
                    END
                WHERE r.account_id = ?1
              )"#,
        )
        .bind(account_id)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "retry failed repository tasks for account {account_id}: {err}"
            ))
        })?;

        Ok(result.rows_affected())
    }

    pub async fn mark_task_succeeded(&self, id: i64) -> AppResult<()> {
        let result = sqlx::query(
            r#"UPDATE tasks
            SET status = 'succeeded',
                completed_at = CURRENT_TIMESTAMP,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE id = ?1 AND status = 'running'"#,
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
            r#"UPDATE tasks
            SET status = 'failed',
                retry_count = retry_count + 1,
                last_error = ?2,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE id = ?1 AND status = 'running'"#,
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

    pub async fn mark_legacy_task_converted(&self, id: i64) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE tasks
            SET status = 'succeeded',
                completed_at = CURRENT_TIMESTAMP,
                last_error = NULL,
                updated_at = CURRENT_TIMESTAMP,
                updated_at_ts = unixepoch()
            WHERE id = ?1
              AND status IN ('pending', 'running', 'failed')"#,
        )
        .bind(id)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("mark legacy task {id} converted: {err}")))?;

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
