use serde_json::Value;

use crate::{
    error::{AppError, AppResult},
    storage::Db,
};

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
}

impl JobStage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ModelDownloadStarting => "model_download_starting",
            Self::ModelDownloadDownloading => "model_download_downloading",
            Self::ModelDownloadFinished => "model_download_finished",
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
        let row = sqlx::query_as::<
            _,
            (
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
            ),
        >(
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
            JobCenterFilter::Failed => "WHERE status = 'failed'",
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
                updated_at_ts DESC
            LIMIT 100"#
        );

        sqlx::query_as::<
            _,
            (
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
            ),
        >(&sql)
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load job center rows: {err}")))?
        .into_iter()
        .map(job_row_from_tuple)
        .collect()
    }

    pub async fn try_acquire_job_lock(&self, lock_key: &str, job_id: &str) -> AppResult<bool> {
        let result = sqlx::query(
            r#"INSERT INTO job_locks (lock_key, job_id, acquired_at_ts)
            VALUES (?1, ?2, unixepoch())
            ON CONFLICT(lock_key) DO NOTHING"#,
        )
        .bind(lock_key)
        .bind(job_id)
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

fn job_row_from_tuple(
    row: (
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
    ),
) -> AppResult<JobRow> {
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
