use std::collections::HashSet;

use serde_json::Value;
use sqlx::QueryBuilder;

use crate::{
    activity_events::now_ts,
    error::{AppError, AppResult},
    storage::Db,
};

const JOB_LOCK_TTL_SECONDS: i64 = 15 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    SyncStars,
    ModelDownload,
    RepositoryAnalysis,
    EmbeddingIndex,
    Maintenance,
}

impl JobKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SyncStars => "sync_stars",
            Self::ModelDownload => "model_download",
            Self::RepositoryAnalysis => "repository_analysis",
            Self::EmbeddingIndex => "embedding_index",
            Self::Maintenance => "maintenance",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStatus {
    Pending,
    Running,
    Waiting,
    Succeeded,
    Failed,
    Cancelled,
}

impl JobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobStage {
    ModelDownloadStarting,
    ModelDownloadDownloading,
    ModelDownloadFinished,
    EmbeddingPreparing,
    EmbeddingGenerating,
    EmbeddingWritingIndex,
    EmbeddingReady,
}

impl JobStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ModelDownloadStarting => "model_download_starting",
            Self::ModelDownloadDownloading => "model_download_downloading",
            Self::ModelDownloadFinished => "model_download_finished",
            Self::EmbeddingPreparing => "embedding_preparing",
            Self::EmbeddingGenerating => "embedding_generating",
            Self::EmbeddingWritingIndex => "embedding_writing_index",
            Self::EmbeddingReady => "embedding_ready",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobCenterFilter {
    All,
    Running,
    Failed,
}

#[derive(Debug, Clone)]
pub struct JobInput {
    pub id: String,
    pub account_id: Option<i64>,
    pub kind: JobKind,
    pub status: JobStatus,
    pub stage: String,
    pub title: String,
    pub message: Option<String>,
    pub current_count: i64,
    pub total_count: i64,
    pub failed_count: i64,
    pub payload_json: Value,
    pub result_json: Option<Value>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JobUpdateInput {
    pub id: String,
    pub status: JobStatus,
    pub stage: String,
    pub message: Option<String>,
    pub current_count: Option<i64>,
    pub total_count: Option<i64>,
    pub failed_count: Option<i64>,
    pub result_json: Option<Value>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JobRow {
    pub id: String,
    pub account_id: Option<i64>,
    pub kind: JobKind,
    pub status: JobStatus,
    pub stage: String,
    pub title: String,
    pub message: Option<String>,
    pub current_count: i64,
    pub total_count: i64,
    pub failed_count: i64,
    pub error_message: Option<String>,
    pub updated_at_ts: i64,
}

#[derive(Debug, Clone)]
pub struct JobItemInput {
    pub id: String,
    pub job_id: String,
    pub account_id: Option<i64>,
    pub kind: JobKind,
    pub target_type: String,
    pub target_id: String,
    pub target_label: Option<String>,
    pub status: JobStatus,
    pub stage: String,
    pub payload_json: Value,
    pub result_json: Option<Value>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JobItemUpdateInput {
    pub id: String,
    pub status: JobStatus,
    pub stage: String,
    pub result_json: Option<Value>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JobItemRow {
    pub id: String,
    pub job_id: String,
    pub account_id: Option<i64>,
    pub kind: JobKind,
    pub target_type: String,
    pub target_id: String,
    pub target_label: Option<String>,
    pub status: JobStatus,
    pub stage: String,
    pub payload_json: Value,
    pub result_json: Option<Value>,
    pub error_message: Option<String>,
    pub attempt_count: i64,
    pub updated_at_ts: i64,
}

#[derive(Debug, Clone)]
pub struct JobEventInput {
    pub job_id: String,
    pub item_id: Option<String>,
    pub kind: JobKind,
    pub status: JobStatus,
    pub stage: String,
    pub message: Option<String>,
    pub current_count: Option<i64>,
    pub total_count: Option<i64>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct JobEventRow {
    pub id: i64,
    pub job_id: String,
    pub item_id: Option<String>,
    pub kind: JobKind,
    pub status: JobStatus,
    pub stage: String,
    pub message: Option<String>,
    pub current_count: Option<i64>,
    pub total_count: Option<i64>,
    pub error_message: Option<String>,
    pub created_at_ts: i64,
}

type JobRowTuple = (
    String,
    Option<i64>,
    String,
    String,
    String,
    String,
    Option<String>,
    i64,
    i64,
    i64,
    Option<String>,
    i64,
);

type JobItemRowTuple = (
    String,
    String,
    Option<i64>,
    String,
    String,
    String,
    Option<String>,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    i64,
    i64,
);

type JobEventRowTuple = (
    i64,
    String,
    Option<String>,
    String,
    String,
    String,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<String>,
    i64,
);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct JobItemCounts {
    pub total_count: i64,
    pub pending_count: i64,
    pub running_count: i64,
    pub succeeded_count: i64,
    pub failed_count: i64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DashboardJobProgressCounts {
    pub running_repositories_count: i64,
    pub pending_repositories_count: i64,
    pub failed_repositories_count: i64,
    pub recent_completed_tasks_count: i64,
}

impl Db {
    pub async fn upsert_job(&self, input: JobInput) -> AppResult<JobRow> {
        let payload_json = serde_json::to_string(&input.payload_json)
            .map_err(|err| AppError::Storage(format!("serialize job payload: {err}")))?;
        let result_json = input
            .result_json
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|err| AppError::Storage(format!("serialize job result: {err}")))?;

        sqlx::query(
            r#"INSERT INTO jobs (
                id, account_id, kind, status, stage, title, message,
                current_count, total_count, failed_count, payload_json,
                result_json, error_message, started_at_ts, finished_at_ts
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                CASE WHEN ?4 = 'running' THEN unixepoch() ELSE NULL END,
                CASE WHEN ?4 IN ('succeeded', 'failed', 'cancelled') THEN unixepoch() ELSE NULL END
            )
            ON CONFLICT(id) DO UPDATE SET
                account_id = excluded.account_id,
                kind = excluded.kind,
                status = excluded.status,
                stage = excluded.stage,
                title = excluded.title,
                message = excluded.message,
                current_count = excluded.current_count,
                total_count = excluded.total_count,
                failed_count = excluded.failed_count,
                payload_json = excluded.payload_json,
                result_json = excluded.result_json,
                error_message = excluded.error_message,
                updated_at_ts = unixepoch(),
                started_at_ts = CASE
                    WHEN excluded.status = 'running' AND jobs.started_at_ts IS NULL THEN unixepoch()
                    ELSE jobs.started_at_ts
                END,
                finished_at_ts = CASE
                    WHEN excluded.status IN ('succeeded', 'failed', 'cancelled') THEN unixepoch()
                    ELSE NULL
                END"#,
        )
        .bind(&input.id)
        .bind(input.account_id)
        .bind(input.kind.as_str())
        .bind(input.status.as_str())
        .bind(&input.stage)
        .bind(&input.title)
        .bind(&input.message)
        .bind(input.current_count)
        .bind(input.total_count)
        .bind(input.failed_count)
        .bind(payload_json)
        .bind(result_json)
        .bind(&input.error_message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("upsert job {}: {err}", input.id)))?;

        self.job_by_id(&input.id)
            .await?
            .ok_or_else(|| AppError::Storage(format!("job {} was not saved", input.id)))
    }

    pub async fn update_job(&self, input: JobUpdateInput) -> AppResult<()> {
        let result_json = input
            .result_json
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|err| AppError::Storage(format!("serialize job result: {err}")))?;

        sqlx::query(
            r#"UPDATE jobs
            SET status = ?2,
                stage = ?3,
                message = ?4,
                current_count = COALESCE(?5, current_count),
                total_count = COALESCE(?6, total_count),
                failed_count = COALESCE(?7, failed_count),
                result_json = COALESCE(?8, result_json),
                error_message = ?9,
                updated_at_ts = unixepoch(),
                started_at_ts = CASE
                    WHEN ?2 = 'running' AND started_at_ts IS NULL THEN unixepoch()
                    ELSE started_at_ts
                END,
                finished_at_ts = CASE
                    WHEN ?2 IN ('succeeded', 'failed', 'cancelled') THEN unixepoch()
                    ELSE finished_at_ts
                END
            WHERE id = ?1"#,
        )
        .bind(&input.id)
        .bind(input.status.as_str())
        .bind(&input.stage)
        .bind(&input.message)
        .bind(input.current_count)
        .bind(input.total_count)
        .bind(input.failed_count)
        .bind(result_json)
        .bind(&input.error_message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("update job {}: {err}", input.id)))?;

        Ok(())
    }

    pub async fn job_by_id(&self, id: &str) -> AppResult<Option<JobRow>> {
        let row = sqlx::query_as::<_, JobRowTuple>(
            r#"SELECT id, account_id, kind, status, stage, title, message,
                current_count, total_count, failed_count, error_message, updated_at_ts
            FROM jobs WHERE id = ?1"#,
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load job {id}: {err}")))?;

        row.map(job_row_from_tuple).transpose()
    }

    pub async fn job_center_rows(&self, filter: JobCenterFilter) -> AppResult<Vec<JobRow>> {
        let status_filter = match filter {
            JobCenterFilter::All => "",
            JobCenterFilter::Running => "WHERE status IN ('pending', 'running', 'waiting')",
            JobCenterFilter::Failed => {
                r#"WHERE status = 'failed'
                    OR EXISTS (
                        SELECT 1
                        FROM job_items
                        WHERE job_items.job_id = jobs.id
                          AND job_items.status = 'failed'
                    )"#
            }
        };
        let sql = format!(
            r#"SELECT id, account_id, kind, status, stage, title, message,
                current_count, total_count, failed_count, error_message, updated_at_ts
            FROM jobs {status_filter}
            ORDER BY
                CASE status
                    WHEN 'running' THEN 0
                    WHEN 'pending' THEN 1
                    WHEN 'waiting' THEN 2
                    WHEN 'failed' THEN 3
                    ELSE 4
                END,
                updated_at_ts DESC"#
        );

        sqlx::query_as::<_, JobRowTuple>(&sql)
            .fetch_all(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("load job center rows: {err}")))?
            .into_iter()
            .map(job_row_from_tuple)
            .collect()
    }

    pub async fn try_acquire_job_lock(&self, lock_key: &str, job_id: &str) -> AppResult<bool> {
        let result = sqlx::query(
            r#"INSERT INTO job_locks (lock_key, job_id, acquired_at_ts, expires_at_ts)
            VALUES (?1, ?2, unixepoch(), unixepoch() + ?3)
            ON CONFLICT(lock_key) DO UPDATE SET
                job_id = excluded.job_id,
                acquired_at_ts = excluded.acquired_at_ts,
                expires_at_ts = excluded.expires_at_ts
            WHERE job_locks.expires_at_ts IS NULL
               OR job_locks.expires_at_ts < unixepoch()"#,
        )
        .bind(lock_key)
        .bind(job_id)
        .bind(JOB_LOCK_TTL_SECONDS)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("acquire job lock {lock_key}: {err}")))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn release_job_lock(&self, lock_key: &str, job_id: &str) -> AppResult<()> {
        sqlx::query("DELETE FROM job_locks WHERE lock_key = ?1 AND job_id = ?2")
            .bind(lock_key)
            .bind(job_id)
            .execute(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("release job lock {lock_key}: {err}")))?;
        Ok(())
    }

    pub async fn renew_job_lock(&self, lock_key: &str, job_id: &str) -> AppResult<bool> {
        let result = sqlx::query(
            r#"UPDATE job_locks
            SET expires_at_ts = unixepoch() + ?3
            WHERE lock_key = ?1 AND job_id = ?2"#,
        )
        .bind(lock_key)
        .bind(job_id)
        .bind(JOB_LOCK_TTL_SECONDS)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("renew job lock {lock_key}: {err}")))?;

        Ok(result.rows_affected() > 0)
    }

    pub async fn release_job_locks_for_kind(&self, kind: JobKind) -> AppResult<u64> {
        let result = sqlx::query(
            r#"DELETE FROM job_locks
            WHERE job_id IN (SELECT id FROM jobs WHERE kind = ?1)"#,
        )
        .bind(kind.as_str())
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("release {} job locks: {err}", kind.as_str())))?;

        Ok(result.rows_affected())
    }

    pub async fn upsert_job_item(&self, input: JobItemInput) -> AppResult<JobItemRow> {
        let payload_json = serde_json::to_string(&input.payload_json)
            .map_err(|err| AppError::Storage(format!("serialize job item payload: {err}")))?;
        let result_json = input
            .result_json
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|err| AppError::Storage(format!("serialize job item result: {err}")))?;

        sqlx::query(
            r#"INSERT INTO job_items (
                id, job_id, account_id, kind, target_type, target_id, target_label,
                status, stage, payload_json, result_json, error_message,
                started_at_ts, finished_at_ts
            )
            VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                CASE WHEN ?8 = 'running' THEN unixepoch() ELSE NULL END,
                CASE WHEN ?8 IN ('succeeded', 'failed', 'cancelled') THEN unixepoch() ELSE NULL END
            )
            ON CONFLICT(job_id, target_type, target_id) DO UPDATE SET
                account_id = excluded.account_id,
                kind = excluded.kind,
                target_label = excluded.target_label,
                status = excluded.status,
                stage = excluded.stage,
                payload_json = excluded.payload_json,
                result_json = excluded.result_json,
                error_message = excluded.error_message,
                updated_at_ts = unixepoch(),
                started_at_ts = CASE
                    WHEN excluded.status = 'running' AND job_items.started_at_ts IS NULL THEN unixepoch()
                    ELSE job_items.started_at_ts
                END,
                finished_at_ts = CASE
                    WHEN excluded.status IN ('succeeded', 'failed', 'cancelled') THEN unixepoch()
                    ELSE NULL
                END"#,
        )
        .bind(&input.id)
        .bind(&input.job_id)
        .bind(input.account_id)
        .bind(input.kind.as_str())
        .bind(&input.target_type)
        .bind(&input.target_id)
        .bind(&input.target_label)
        .bind(input.status.as_str())
        .bind(&input.stage)
        .bind(payload_json)
        .bind(result_json)
        .bind(&input.error_message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("upsert job item {}: {err}", input.id)))?;

        self.job_item_by_unique_target(&input.job_id, &input.target_type, &input.target_id)
            .await?
            .ok_or_else(|| AppError::Storage(format!("job item {} was not saved", input.id)))
    }

    pub async fn upsert_job_items_batch(&self, inputs: &[JobItemInput]) -> AppResult<u64> {
        if inputs.is_empty() {
            return Ok(0);
        }

        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!("begin bulk upsert job items transaction: {err}"))
        })?;
        let mut affected = 0_u64;
        for chunk in inputs.chunks(50) {
            if chunk.is_empty() {
                continue;
            }

            let now = now_ts();
            let rows = chunk
                .iter()
                .map(|input| {
                    let payload_json =
                        serde_json::to_string(&input.payload_json).map_err(|err| {
                            AppError::Storage(format!("serialize job item payload: {err}"))
                        })?;
                    let result_json = input
                        .result_json
                        .as_ref()
                        .map(serde_json::to_string)
                        .transpose()
                        .map_err(|err| {
                            AppError::Storage(format!("serialize job item result: {err}"))
                        })?;
                    let started_at_ts = if input.status == JobStatus::Running {
                        Some(now)
                    } else {
                        None
                    };
                    let finished_at_ts = if matches!(
                        input.status,
                        JobStatus::Succeeded | JobStatus::Failed | JobStatus::Cancelled
                    ) {
                        Some(now)
                    } else {
                        None
                    };
                    Ok((
                        input,
                        payload_json,
                        result_json,
                        started_at_ts,
                        finished_at_ts,
                    ))
                })
                .collect::<AppResult<Vec<_>>>()?;

            let mut builder = QueryBuilder::<sqlx::Sqlite>::new(
                r#"INSERT INTO job_items (
                    id, job_id, account_id, kind, target_type, target_id, target_label,
                    status, stage, payload_json, result_json, error_message,
                    started_at_ts, finished_at_ts
                ) "#,
            );
            builder.push_values(
                rows.iter(),
                |mut row_builder,
                 (input, payload_json, result_json, started_at_ts, finished_at_ts)| {
                    row_builder
                        .push_bind(&input.id)
                        .push_bind(&input.job_id)
                        .push_bind(input.account_id)
                        .push_bind(input.kind.as_str())
                        .push_bind(&input.target_type)
                        .push_bind(&input.target_id)
                        .push_bind(&input.target_label)
                        .push_bind(input.status.as_str())
                        .push_bind(&input.stage)
                        .push_bind(payload_json)
                        .push_bind(result_json)
                        .push_bind(&input.error_message)
                        .push_bind(started_at_ts)
                        .push_bind(finished_at_ts);
                },
            );
            builder.push(
                r#" ON CONFLICT(job_id, target_type, target_id) DO UPDATE SET
                    account_id = excluded.account_id,
                    kind = excluded.kind,
                    target_label = excluded.target_label,
                    status = excluded.status,
                    stage = excluded.stage,
                    payload_json = excluded.payload_json,
                    result_json = excluded.result_json,
                    error_message = excluded.error_message,
                    updated_at_ts = unixepoch(),
                    started_at_ts = CASE
                        WHEN excluded.status = 'running' AND job_items.started_at_ts IS NULL THEN unixepoch()
                        ELSE job_items.started_at_ts
                    END,
                    finished_at_ts = CASE
                        WHEN excluded.status IN ('succeeded', 'failed', 'cancelled') THEN unixepoch()
                        ELSE NULL
                    END"#,
            );

            let result = builder
                .build()
                .execute(&mut *tx)
                .await
                .map_err(|err| AppError::Storage(format!("bulk upsert job items: {err}")))?;
            affected += result.rows_affected();
        }

        tx.commit().await.map_err(|err| {
            AppError::Storage(format!("commit bulk upsert job items transaction: {err}"))
        })?;

        Ok(affected)
    }

    pub async fn repository_ids_with_unfinished_analysis_jobs(
        &self,
        account_id: i64,
        repository_ids: &[i64],
    ) -> AppResult<HashSet<i64>> {
        let mut queued = HashSet::new();
        for chunk in repository_ids.chunks(500) {
            if chunk.is_empty() {
                continue;
            }

            let mut builder = QueryBuilder::<sqlx::Sqlite>::new(
                r#"SELECT DISTINCT target_id
                FROM job_items
                WHERE account_id = "#,
            );
            builder.push_bind(account_id);
            builder.push(
                r#" AND kind = 'repository_analysis'
                AND target_type = 'repository'
                AND status IN ('pending', 'running', 'waiting', 'failed')
                AND target_id IN ("#,
            );
            let mut separated = builder.separated(", ");
            for repository_id in chunk {
                separated.push_bind(repository_id.to_string());
            }
            separated.push_unseparated(")");

            let rows = builder
                .build_query_as::<(String,)>()
                .fetch_all(self.pool())
                .await
                .map_err(|err| {
                    AppError::Storage(format!(
                        "bulk load repository analysis job item ids for account {account_id}: {err}"
                    ))
                })?;

            for (target_id,) in rows {
                if let Ok(repository_id) = target_id.parse::<i64>() {
                    queued.insert(repository_id);
                }
            }
        }

        Ok(queued)
    }

    pub async fn job_items_for_job(&self, job_id: &str) -> AppResult<Vec<JobItemRow>> {
        sqlx::query_as::<_, JobItemRowTuple>(
            r#"SELECT id, job_id, account_id, kind, target_type, target_id, target_label,
                status, stage, payload_json, result_json, error_message, attempt_count, updated_at_ts
            FROM job_items
            WHERE job_id = ?1
            ORDER BY created_at_ts ASC, id ASC"#,
        )
        .bind(job_id)
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load job items for {job_id}: {err}")))?
        .into_iter()
        .map(job_item_row_from_tuple)
        .collect()
    }

    pub async fn insert_job_event(&self, input: JobEventInput) -> AppResult<JobEventRow> {
        let id = sqlx::query_scalar::<_, i64>(
            r#"INSERT INTO job_events (
                job_id, item_id, kind, status, stage, message,
                current_count, total_count, error_message
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
            RETURNING id"#,
        )
        .bind(&input.job_id)
        .bind(&input.item_id)
        .bind(input.kind.as_str())
        .bind(input.status.as_str())
        .bind(&input.stage)
        .bind(&input.message)
        .bind(input.current_count)
        .bind(input.total_count)
        .bind(&input.error_message)
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("insert job event: {err}")))?;

        self.job_event_by_id(id)
            .await?
            .ok_or_else(|| AppError::Storage(format!("job event {id} was not saved")))
    }

    pub async fn job_events_for_job(
        &self,
        job_id: &str,
        limit: i64,
    ) -> AppResult<Vec<JobEventRow>> {
        let limit = limit.clamp(1, 500);
        sqlx::query_as::<_, JobEventRowTuple>(
            r#"SELECT id, job_id, item_id, kind, status, stage, message,
                current_count, total_count, error_message, created_at_ts
            FROM (
                SELECT id, job_id, item_id, kind, status, stage, message,
                    current_count, total_count, error_message, created_at_ts
                FROM job_events
                WHERE job_id = ?1
                ORDER BY created_at_ts DESC, id DESC
                LIMIT ?2
            )
            ORDER BY created_at_ts ASC, id ASC"#,
        )
        .bind(job_id)
        .bind(limit)
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("list job events for {job_id}: {err}")))?
        .into_iter()
        .map(job_event_row_from_tuple)
        .collect()
    }

    pub async fn claim_next_job_item(&self, job_id: &str) -> AppResult<Option<JobItemRow>> {
        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!(
                "begin claim job item transaction for {job_id}: {err}"
            ))
        })?;
        let row = sqlx::query_as::<_, (String,)>(
            r#"SELECT id
            FROM job_items
            WHERE job_id = ?1 AND status = 'pending'
            ORDER BY created_at_ts ASC, id ASC
            LIMIT 1"#,
        )
        .bind(job_id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("find pending job item for {job_id}: {err}")))?;

        let Some((item_id,)) = row else {
            tx.commit().await.map_err(|err| {
                AppError::Storage(format!("commit empty claim job item for {job_id}: {err}"))
            })?;
            return Ok(None);
        };

        let result = sqlx::query(
            r#"UPDATE job_items
            SET status = 'running',
                attempt_count = attempt_count + 1,
                updated_at_ts = unixepoch(),
                started_at_ts = COALESCE(started_at_ts, unixepoch()),
                finished_at_ts = NULL
            WHERE id = ?1 AND status = 'pending'"#,
        )
        .bind(&item_id)
        .execute(&mut *tx)
        .await
        .map_err(|err| AppError::Storage(format!("claim job item {item_id}: {err}")))?;

        if result.rows_affected() != 1 {
            tx.commit().await.map_err(|err| {
                AppError::Storage(format!(
                    "commit unclaimed job item transaction for {item_id}: {err}"
                ))
            })?;
            return Ok(None);
        }

        tx.commit().await.map_err(|err| {
            AppError::Storage(format!(
                "commit claim job item transaction for {item_id}: {err}"
            ))
        })?;

        self.job_item_by_id(&item_id).await
    }

    pub async fn update_job_item(&self, input: JobItemUpdateInput) -> AppResult<()> {
        let result_json = input
            .result_json
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|err| AppError::Storage(format!("serialize job item result: {err}")))?;

        sqlx::query(
            r#"UPDATE job_items
            SET status = ?2,
                stage = ?3,
                result_json = COALESCE(?4, result_json),
                error_message = ?5,
                updated_at_ts = unixepoch(),
                started_at_ts = CASE
                    WHEN ?2 = 'running' AND started_at_ts IS NULL THEN unixepoch()
                    ELSE started_at_ts
                END,
                finished_at_ts = CASE
                    WHEN ?2 IN ('succeeded', 'failed', 'cancelled') THEN unixepoch()
                    ELSE finished_at_ts
                END
            WHERE id = ?1"#,
        )
        .bind(&input.id)
        .bind(input.status.as_str())
        .bind(&input.stage)
        .bind(result_json)
        .bind(&input.error_message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("update job item {}: {err}", input.id)))?;

        Ok(())
    }

    pub async fn job_item_counts(&self, job_id: &str) -> AppResult<JobItemCounts> {
        let row = sqlx::query_as::<_, (i64, i64, i64, i64, i64)>(
            r#"SELECT
                COUNT(*) AS total_count,
                COALESCE(SUM(CASE WHEN status = 'pending' THEN 1 ELSE 0 END), 0) AS pending_count,
                COALESCE(SUM(CASE WHEN status = 'running' THEN 1 ELSE 0 END), 0) AS running_count,
                COALESCE(SUM(CASE WHEN status = 'succeeded' THEN 1 ELSE 0 END), 0) AS succeeded_count,
                COALESCE(SUM(CASE WHEN status = 'failed' THEN 1 ELSE 0 END), 0) AS failed_count
            FROM job_items
            WHERE job_id = ?1"#,
        )
        .bind(job_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("count job items for {job_id}: {err}")))?;

        Ok(JobItemCounts {
            total_count: row.0,
            pending_count: row.1,
            running_count: row.2,
            succeeded_count: row.3,
            failed_count: row.4,
        })
    }

    pub async fn dashboard_job_progress_counts(
        &self,
        account_id: Option<i64>,
    ) -> AppResult<DashboardJobProgressCounts> {
        let Some(account_id) = account_id else {
            return Ok(DashboardJobProgressCounts::default());
        };

        let (running_repositories_count, pending_repositories_count, failed_repositories_count) =
            sqlx::query_as::<_, (i64, i64, i64)>(
                r#"WITH repository_job_items AS (
                    SELECT
                        CAST(ji.target_id AS INTEGER) AS repository_id,
                        ji.status
                    FROM job_items ji
                    INNER JOIN repositories r
                        ON r.id = CAST(ji.target_id AS INTEGER)
                    WHERE ji.account_id = ?1
                      AND ji.target_type = 'repository'
                      AND ji.kind IN ('repository_analysis', 'embedding_index')
                      AND r.account_id = ?1
                ),
                per_repository AS (
                    SELECT
                        repository_id,
                        MAX(CASE WHEN status = 'running' THEN 1 ELSE 0 END) AS has_running,
                        MAX(CASE WHEN status IN ('pending', 'waiting') THEN 1 ELSE 0 END) AS has_pending,
                        MAX(CASE WHEN status = 'failed' THEN 1 ELSE 0 END) AS has_failed
                    FROM repository_job_items
                    GROUP BY repository_id
                )
                SELECT
                    COALESCE(SUM(has_running), 0) AS running_count,
                    COALESCE(SUM(CASE WHEN has_running = 0 THEN has_pending ELSE 0 END), 0) AS pending_count,
                    COALESCE(SUM(CASE WHEN has_running = 0 AND has_pending = 0 THEN has_failed ELSE 0 END), 0) AS failed_count
                FROM per_repository"#,
            )
            .bind(account_id)
            .fetch_one(self.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!(
                    "count dashboard repository job progress for account {account_id}: {err}"
                ))
            })?;

        let recent_completed_tasks_count = sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*)
            FROM job_items ji
            INNER JOIN repositories r
                ON r.id = CAST(ji.target_id AS INTEGER)
            WHERE ji.account_id = ?1
              AND ji.target_type = 'repository'
              AND ji.kind IN ('repository_analysis', 'embedding_index')
              AND ji.status = 'succeeded'
              AND r.account_id = ?1
              AND ji.updated_at_ts >= unixepoch() - 86400"#,
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "count recent completed repository job items for account {account_id}: {err}"
            ))
        })?;

        Ok(DashboardJobProgressCounts {
            running_repositories_count,
            pending_repositories_count,
            failed_repositories_count,
            recent_completed_tasks_count,
        })
    }

    pub async fn has_running_repository_jobs(&self, account_id: i64) -> AppResult<bool> {
        let count = sqlx::query_scalar::<_, i64>(
            r#"SELECT COUNT(*)
            FROM job_items ji
            INNER JOIN repositories r
                ON r.id = CAST(ji.target_id AS INTEGER)
            WHERE ji.account_id = ?1
              AND ji.target_type = 'repository'
              AND ji.kind IN ('repository_analysis', 'embedding_index')
              AND ji.status = 'running'
              AND r.account_id = ?1"#,
        )
        .bind(account_id)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "check running repository jobs for account {account_id}: {err}"
            ))
        })?;

        Ok(count > 0)
    }

    pub async fn recover_interrupted_job_items(&self, kind: JobKind) -> AppResult<u64> {
        let result = sqlx::query(
            r#"UPDATE job_items
            SET status = 'pending',
                stage = CASE
                    WHEN kind = 'embedding_index' THEN 'embedding_preparing'
                    ELSE stage
                END,
                updated_at_ts = unixepoch(),
                finished_at_ts = NULL,
                error_message = NULL
            WHERE kind = ?1 AND status = 'running'"#,
        )
        .bind(kind.as_str())
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "recover interrupted job items for {}: {err}",
                kind.as_str()
            ))
        })?;

        Ok(result.rows_affected())
    }

    pub async fn cancel_running_jobs(
        &self,
        kind: JobKind,
        stage: &str,
        message: &str,
    ) -> AppResult<u64> {
        let result = sqlx::query(
            r#"UPDATE jobs
            SET status = 'cancelled',
                stage = ?2,
                message = ?3,
                error_message = NULL,
                updated_at_ts = unixepoch(),
                finished_at_ts = CASE
                    WHEN finished_at_ts IS NULL THEN unixepoch()
                    ELSE finished_at_ts
                END
            WHERE kind = ?1 AND status = 'running'"#,
        )
        .bind(kind.as_str())
        .bind(stage)
        .bind(message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("cancel running jobs: {err}")))?;

        Ok(result.rows_affected())
    }

    pub async fn cancel_failed_jobs(&self, stage: &str, message: &str) -> AppResult<u64> {
        let result = sqlx::query(
            r#"UPDATE jobs
            SET status = 'cancelled',
                stage = ?1,
                message = ?2,
                error_message = NULL,
                failed_count = 0,
                updated_at_ts = unixepoch(),
                finished_at_ts = CASE
                    WHEN finished_at_ts IS NULL THEN unixepoch()
                    ELSE finished_at_ts
                END
            WHERE status = 'failed'"#,
        )
        .bind(stage)
        .bind(message)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("cancel failed jobs: {err}")))?;

        Ok(result.rows_affected())
    }

    pub async fn retry_failed_job_items(
        &self,
        kind: JobKind,
        item_stage: &str,
        job_stage: &str,
        message: &str,
    ) -> AppResult<u64> {
        let affected_job_ids = sqlx::query_as::<_, (String,)>(
            r#"SELECT DISTINCT job_id
            FROM job_items
            WHERE kind = ?1 AND status = 'failed'
            ORDER BY job_id ASC"#,
        )
        .bind(kind.as_str())
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("list retry failed job ids: {err}")))?
        .into_iter()
        .map(|(job_id,)| job_id)
        .collect::<Vec<_>>();

        let item_result = sqlx::query(
            r#"UPDATE job_items
            SET status = 'pending',
                stage = ?2,
                error_message = NULL,
                updated_at_ts = unixepoch(),
                finished_at_ts = NULL
            WHERE kind = ?1 AND status = 'failed'"#,
        )
        .bind(kind.as_str())
        .bind(item_stage)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("retry failed job items: {err}")))?;

        if item_result.rows_affected() > 0 {
            for job_id in affected_job_ids {
                self.recompute_parent_job_after_item_retry(&job_id, job_stage, message)
                    .await?;
            }
        }

        Ok(item_result.rows_affected())
    }

    pub async fn retry_failed_job_items_by_ids(
        &self,
        account_id: Option<i64>,
        kinds: &[JobKind],
        item_ids: &[String],
    ) -> AppResult<u64> {
        if kinds.is_empty() || item_ids.is_empty() {
            return Ok(0);
        }

        let mut affected = 0_u64;
        for item_id in item_ids {
            let Some(item) = self.job_item_by_id(item_id).await? else {
                continue;
            };
            if item.status != JobStatus::Failed {
                continue;
            }
            if !kinds.contains(&item.kind) {
                continue;
            }
            if let Some(expected_account_id) = account_id {
                if item.account_id != Some(expected_account_id) {
                    continue;
                }
            }

            let (item_stage, job_stage, message) = match item.kind {
                JobKind::RepositoryAnalysis => (
                    "analysis_pending",
                    "analysis_waiting",
                    "Selected repository analysis jobs requeued.",
                ),
                JobKind::EmbeddingIndex => (
                    "embedding_pending",
                    "embedding_pending",
                    "Selected vector index jobs requeued.",
                ),
                _ => (
                    item.stage.as_str(),
                    item.stage.as_str(),
                    "Selected jobs requeued.",
                ),
            };
            let result = sqlx::query(
                r#"UPDATE job_items
                SET status = 'pending',
                    stage = ?2,
                    error_message = NULL,
                    updated_at_ts = unixepoch(),
                    finished_at_ts = NULL
                WHERE id = ?1 AND status = 'failed'"#,
            )
            .bind(&item.id)
            .bind(item_stage)
            .execute(self.pool())
            .await
            .map_err(|err| {
                AppError::Storage(format!("retry selected job item {}: {err}", item.id))
            })?;
            if result.rows_affected() == 0 {
                continue;
            }

            self.recompute_parent_job_after_item_retry(&item.job_id, job_stage, message)
                .await?;
            affected += result.rows_affected();
        }

        Ok(affected)
    }

    async fn recompute_parent_job_after_item_retry(
        &self,
        job_id: &str,
        job_stage: &str,
        message: &str,
    ) -> AppResult<()> {
        let counts = self.job_item_counts(job_id).await?;
        let status = if counts.pending_count > 0 || counts.running_count > 0 {
            JobStatus::Running
        } else if counts.failed_count > 0 {
            JobStatus::Failed
        } else {
            JobStatus::Succeeded
        };
        let finished_at_expr = match status {
            JobStatus::Succeeded | JobStatus::Failed | JobStatus::Cancelled => "unixepoch()",
            _ => "NULL",
        };
        let sql = format!(
            r#"UPDATE jobs
            SET status = ?2,
                stage = ?3,
                message = ?4,
                current_count = ?5,
                total_count = ?6,
                failed_count = ?7,
                error_message = NULL,
                updated_at_ts = unixepoch(),
                finished_at_ts = {finished_at_expr}
            WHERE id = ?1"#
        );
        sqlx::query(&sql)
            .bind(job_id)
            .bind(status.as_str())
            .bind(job_stage)
            .bind(message)
            .bind(counts.succeeded_count)
            .bind(counts.total_count)
            .bind(counts.failed_count)
            .execute(self.pool())
            .await
            .map_err(|err| AppError::Storage(format!("recompute retried job {job_id}: {err}")))?;
        Ok(())
    }

    async fn job_item_by_id(&self, id: &str) -> AppResult<Option<JobItemRow>> {
        let row = sqlx::query_as::<_, JobItemRowTuple>(
            r#"SELECT id, job_id, account_id, kind, target_type, target_id, target_label,
                status, stage, payload_json, result_json, error_message, attempt_count, updated_at_ts
            FROM job_items
            WHERE id = ?1"#,
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load job item {id}: {err}")))?;

        row.map(job_item_row_from_tuple).transpose()
    }

    async fn job_event_by_id(&self, id: i64) -> AppResult<Option<JobEventRow>> {
        let row = sqlx::query_as::<_, JobEventRowTuple>(
            r#"SELECT id, job_id, item_id, kind, status, stage, message,
                current_count, total_count, error_message, created_at_ts
            FROM job_events
            WHERE id = ?1"#,
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load job event {id}: {err}")))?;

        row.map(job_event_row_from_tuple).transpose()
    }

    async fn job_item_by_unique_target(
        &self,
        job_id: &str,
        target_type: &str,
        target_id: &str,
    ) -> AppResult<Option<JobItemRow>> {
        let row = sqlx::query_as::<_, JobItemRowTuple>(
            r#"SELECT id, job_id, account_id, kind, target_type, target_id, target_label,
                status, stage, payload_json, result_json, error_message, attempt_count, updated_at_ts
            FROM job_items
            WHERE job_id = ?1 AND target_type = ?2 AND target_id = ?3"#,
        )
        .bind(job_id)
        .bind(target_type)
        .bind(target_id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load job item for {job_id}:{target_type}:{target_id}: {err}"
            ))
        })?;

        row.map(job_item_row_from_tuple).transpose()
    }
}

fn parse_job_kind(value: &str) -> AppResult<JobKind> {
    match value {
        "sync_stars" => Ok(JobKind::SyncStars),
        "model_download" => Ok(JobKind::ModelDownload),
        "repository_analysis" => Ok(JobKind::RepositoryAnalysis),
        "embedding_index" => Ok(JobKind::EmbeddingIndex),
        "maintenance" => Ok(JobKind::Maintenance),
        _ => Err(AppError::Storage(format!("unknown job kind '{value}'"))),
    }
}

fn parse_job_status(value: &str) -> AppResult<JobStatus> {
    match value {
        "pending" => Ok(JobStatus::Pending),
        "running" => Ok(JobStatus::Running),
        "waiting" => Ok(JobStatus::Waiting),
        "succeeded" => Ok(JobStatus::Succeeded),
        "failed" => Ok(JobStatus::Failed),
        "cancelled" => Ok(JobStatus::Cancelled),
        _ => Err(AppError::Storage(format!("unknown job status '{value}'"))),
    }
}

fn job_row_from_tuple(row: JobRowTuple) -> AppResult<JobRow> {
    Ok(JobRow {
        id: row.0,
        account_id: row.1,
        kind: parse_job_kind(&row.2)?,
        status: parse_job_status(&row.3)?,
        stage: row.4,
        title: row.5,
        message: row.6,
        current_count: row.7,
        total_count: row.8,
        failed_count: row.9,
        error_message: row.10,
        updated_at_ts: row.11,
    })
}

fn job_item_row_from_tuple(row: JobItemRowTuple) -> AppResult<JobItemRow> {
    Ok(JobItemRow {
        id: row.0,
        job_id: row.1,
        account_id: row.2,
        kind: parse_job_kind(&row.3)?,
        target_type: row.4,
        target_id: row.5,
        target_label: row.6,
        status: parse_job_status(&row.7)?,
        stage: row.8,
        payload_json: parse_job_item_payload_json(&row.9),
        result_json: parse_job_item_result_json(row.10.as_deref()),
        error_message: row.11,
        attempt_count: row.12,
        updated_at_ts: row.13,
    })
}

fn job_event_row_from_tuple(row: JobEventRowTuple) -> AppResult<JobEventRow> {
    Ok(JobEventRow {
        id: row.0,
        job_id: row.1,
        item_id: row.2,
        kind: parse_job_kind(&row.3)?,
        status: parse_job_status(&row.4)?,
        stage: row.5,
        message: row.6,
        current_count: row.7,
        total_count: row.8,
        error_message: row.9,
        created_at_ts: row.10,
    })
}

fn parse_job_item_payload_json(value: &str) -> Value {
    serde_json::from_str(value).unwrap_or_else(|_| serde_json::json!({}))
}

fn parse_job_item_result_json(value: Option<&str>) -> Option<Value> {
    value.and_then(|value| serde_json::from_str(value).ok())
}
