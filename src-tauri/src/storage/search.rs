use crate::{
    error::{AppError, AppResult},
    search::{VectorDocumentInput, VectorDocumentKind, VectorDocumentRow},
};
use std::str::FromStr;

use super::Db;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VectorIndexStatus {
    Missing,
    Ready,
    Rebuilding,
    Failed,
}

impl VectorIndexStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Ready => "ready",
            Self::Rebuilding => "rebuilding",
            Self::Failed => "failed",
        }
    }
}

impl FromStr for VectorIndexStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "missing" => Ok(Self::Missing),
            "ready" => Ok(Self::Ready),
            "rebuilding" => Ok(Self::Rebuilding),
            "failed" => Ok(Self::Failed),
            other => Err(format!("unknown vector index status: {other}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct VectorIndexStateInput {
    pub embedding_provider: String,
    pub embedding_model: String,
    pub status: VectorIndexStatus,
    pub total_repositories: i64,
    pub indexed_repositories: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorIndexStatusRow {
    pub embedding_provider: String,
    pub embedding_model: String,
    pub status: VectorIndexStatus,
    pub total_repositories: i64,
    pub indexed_repositories: i64,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddingIndexJobStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

impl EmbeddingIndexJobStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Completed => "completed",
            Self::Failed => "failed",
        }
    }
}

impl FromStr for EmbeddingIndexJobStatus {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "pending" => Ok(Self::Pending),
            "running" => Ok(Self::Running),
            "completed" => Ok(Self::Completed),
            "failed" => Ok(Self::Failed),
            other => Err(format!("unknown embedding index job status: {other}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoEmbeddingStatusKind {
    Pending,
    Embedded,
    Failed,
    Stale,
}

impl RepoEmbeddingStatusKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Embedded => "embedded",
            Self::Failed => "failed",
            Self::Stale => "stale",
        }
    }
}

impl FromStr for RepoEmbeddingStatusKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "pending" => Ok(Self::Pending),
            "embedded" => Ok(Self::Embedded),
            "failed" => Ok(Self::Failed),
            "stale" => Ok(Self::Stale),
            other => Err(format!("unknown repo embedding status: {other}")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct EmbeddingIndexJobInput {
    pub id: String,
    pub embedding_provider: String,
    pub embedding_model: String,
    pub embedding_dim: Option<i64>,
    pub status: EmbeddingIndexJobStatus,
    pub total_count: i64,
    pub completed_count: i64,
    pub failed_count: i64,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddingIndexJobRow {
    pub id: String,
    pub embedding_provider: String,
    pub embedding_model: String,
    pub embedding_dim: Option<i64>,
    pub status: EmbeddingIndexJobStatus,
    pub total_count: i64,
    pub completed_count: i64,
    pub failed_count: i64,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RepoEmbeddingStatusInput {
    pub repo_id: i64,
    pub embedding_provider: String,
    pub embedding_model: String,
    pub embedding_dim: Option<i64>,
    pub embedding_text_hash: String,
    pub status: RepoEmbeddingStatusKind,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoEmbeddingStatusRow {
    pub repo_id: i64,
    pub embedding_provider: String,
    pub embedding_model: String,
    pub embedding_dim: Option<i64>,
    pub embedding_text_hash: String,
    pub status: RepoEmbeddingStatusKind,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmbeddingDependencyCounts {
    pub starred_total: i64,
    pub embedded_count: i64,
    pub ready_to_index_count: i64,
    pub waiting_for_analysis_count: i64,
    pub failed_count: i64,
}

impl Db {
    pub async fn upsert_vector_document(&self, input: VectorDocumentInput) -> AppResult<()> {
        let VectorDocumentInput {
            entity_type,
            entity_id,
            document_kind,
            vector_doc_id,
            source_text,
            embedding_provider,
            embedding_model,
        } = input;
        let document_kind = document_kind.as_str();
        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!(
                "begin upsert vector document transaction for {}:{}:{}:{}:{}: {err}",
                entity_type, entity_id, document_kind, embedding_provider, embedding_model
            ))
        })?;

        sqlx::query(
            r#"DELETE FROM vector_documents
            WHERE vector_doc_id = ?1
              AND NOT (
                  entity_type = ?2
                  AND entity_id = ?3
                  AND document_kind = ?4
                  AND embedding_provider = ?5
                  AND embedding_model = ?6
              )"#,
        )
        .bind(&vector_doc_id)
        .bind(&entity_type)
        .bind(entity_id)
        .bind(document_kind)
        .bind(&embedding_provider)
        .bind(&embedding_model)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "delete conflicting vector document '{}' before upsert for {}:{}:{}:{}:{}: {err}",
                vector_doc_id,
                entity_type,
                entity_id,
                document_kind,
                embedding_provider,
                embedding_model
            ))
        })?;

        sqlx::query(
            r#"INSERT INTO vector_documents (
                entity_type, entity_id, document_kind, embedding_provider, embedding_model, vector_doc_id, source_text
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            ON CONFLICT(entity_type, entity_id, document_kind, embedding_provider, embedding_model) DO UPDATE SET
                vector_doc_id = excluded.vector_doc_id,
                source_text = excluded.source_text,
                indexed_at = CURRENT_TIMESTAMP"#,
        )
        .bind(&entity_type)
        .bind(entity_id)
        .bind(document_kind)
        .bind(&embedding_provider)
        .bind(&embedding_model)
        .bind(&vector_doc_id)
        .bind(&source_text)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "upsert vector document for {}:{}:{}:{}:{} with id '{}': {err}",
                entity_type,
                entity_id,
                document_kind,
                embedding_provider,
                embedding_model,
                vector_doc_id
            ))
        })?;

        tx.commit().await.map_err(|err| {
            AppError::Storage(format!(
                "commit upsert vector document transaction for {}:{}:{}:{}:{} with id '{}': {err}",
                entity_type,
                entity_id,
                document_kind,
                embedding_provider,
                embedding_model,
                vector_doc_id
            ))
        })?;

        Ok(())
    }

    pub async fn vector_documents_for_entity(
        &self,
        entity_type: &str,
        entity_id: i64,
    ) -> AppResult<Vec<VectorDocumentRow>> {
        let rows = sqlx::query_as::<_, (String, i64, String, String, String, String, String)>(
            r#"SELECT entity_type, entity_id, document_kind, vector_doc_id, source_text, embedding_provider, embedding_model
            FROM vector_documents
            WHERE entity_type = ?1 AND entity_id = ?2
            ORDER BY document_kind ASC, embedding_provider ASC, embedding_model ASC, vector_doc_id ASC"#,
        )
        .bind(entity_type)
        .bind(entity_id)
        .fetch_all(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "list vector documents for entity {entity_type}:{entity_id}: {err}"
            ))
        })?;

        rows.into_iter()
            .map(
                |(
                    entity_type,
                    entity_id,
                    document_kind,
                    vector_doc_id,
                    source_text,
                    embedding_provider,
                    embedding_model,
                )| {
                    Ok(VectorDocumentRow {
                        entity_type,
                        entity_id,
                        document_kind: deserialize_document_kind(&document_kind)?,
                        vector_doc_id,
                        source_text,
                        embedding_provider,
                        embedding_model,
                    })
                },
            )
            .collect()
    }

    pub async fn vector_documents_for_entity_and_model(
        &self,
        entity_type: &str,
        entity_id: i64,
        embedding_provider: &str,
        embedding_model: &str,
    ) -> AppResult<Vec<VectorDocumentRow>> {
        let rows = sqlx::query_as::<_, (String, i64, String, String, String, String, String)>(
            r#"SELECT entity_type, entity_id, document_kind, vector_doc_id, source_text, embedding_provider, embedding_model
            FROM vector_documents
            WHERE entity_type = ?1
              AND entity_id = ?2
              AND embedding_provider = ?3
              AND embedding_model = ?4
            ORDER BY document_kind ASC, vector_doc_id ASC"#,
        )
        .bind(entity_type)
        .bind(entity_id)
        .bind(embedding_provider)
        .bind(embedding_model)
        .fetch_all(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "list vector documents for entity/model {entity_type}:{entity_id}:{embedding_provider}:{embedding_model}: {err}"
            ))
        })?;

        rows.into_iter()
            .map(
                |(
                    entity_type,
                    entity_id,
                    document_kind,
                    vector_doc_id,
                    source_text,
                    embedding_provider,
                    embedding_model,
                )| {
                    Ok(VectorDocumentRow {
                        entity_type,
                        entity_id,
                        document_kind: deserialize_document_kind(&document_kind)?,
                        vector_doc_id,
                        source_text,
                        embedding_provider,
                        embedding_model,
                    })
                },
            )
            .collect()
    }

    pub async fn upsert_vector_index_state(&self, input: VectorIndexStateInput) -> AppResult<()> {
        let status = input.status.as_str();
        sqlx::query(
            r#"INSERT INTO vector_indexes (
                embedding_provider,
                embedding_model,
                status,
                total_repositories,
                indexed_repositories,
                last_error,
                started_at_ts,
                completed_at_ts,
                updated_at_ts
            ) VALUES (
                ?1,
                ?2,
                ?3,
                ?4,
                ?5,
                ?6,
                CASE WHEN ?3 = 'rebuilding' THEN unixepoch() ELSE NULL END,
                CASE WHEN ?3 = 'ready' THEN unixepoch() ELSE NULL END,
                unixepoch()
            )
            ON CONFLICT(embedding_provider, embedding_model) DO UPDATE SET
                status = excluded.status,
                total_repositories = excluded.total_repositories,
                indexed_repositories = excluded.indexed_repositories,
                last_error = excluded.last_error,
                started_at_ts = CASE
                    WHEN excluded.status = 'rebuilding' THEN COALESCE(vector_indexes.started_at_ts, unixepoch())
                    ELSE vector_indexes.started_at_ts
                END,
                completed_at_ts = CASE
                    WHEN excluded.status = 'ready' THEN unixepoch()
                    ELSE NULL
                END,
                updated_at_ts = unixepoch()"#,
        )
        .bind(&input.embedding_provider)
        .bind(&input.embedding_model)
        .bind(status)
        .bind(input.total_repositories)
        .bind(input.indexed_repositories)
        .bind(&input.last_error)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "upsert vector index state for {}:{}: {err}",
                input.embedding_provider, input.embedding_model
            ))
        })?;

        Ok(())
    }

    pub async fn has_rebuilding_vector_index(&self) -> AppResult<bool> {
        let (count,): (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM vector_indexes WHERE status = 'rebuilding'")
                .fetch_one(self.pool())
                .await
                .map_err(|err| {
                    AppError::Storage(format!("count rebuilding vector indexes: {err}"))
                })?;

        Ok(count > 0)
    }

    pub async fn delete_vector_documents_for_model(
        &self,
        embedding_provider: &str,
        embedding_model: &str,
    ) -> AppResult<u64> {
        let result = sqlx::query(
            r#"DELETE FROM vector_documents
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(embedding_provider)
        .bind(embedding_model)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "delete vector documents for {embedding_provider}:{embedding_model}: {err}"
            ))
        })?;

        Ok(result.rows_affected())
    }

    pub async fn increment_vector_index_progress(
        &self,
        embedding_provider: &str,
        embedding_model: &str,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE vector_indexes
            SET indexed_repositories = indexed_repositories + 1,
                updated_at_ts = unixepoch()
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(embedding_provider)
        .bind(embedding_model)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "increment vector index progress for {embedding_provider}:{embedding_model}: {err}"
            ))
        })?;

        Ok(())
    }

    pub async fn mark_vector_index_ready(
        &self,
        embedding_provider: &str,
        embedding_model: &str,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE vector_indexes
            SET status = 'ready',
                indexed_repositories = CASE
                    WHEN indexed_repositories > total_repositories THEN indexed_repositories
                    ELSE total_repositories
                END,
                last_error = NULL,
                completed_at_ts = unixepoch(),
                updated_at_ts = unixepoch()
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(embedding_provider)
        .bind(embedding_model)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "mark vector index ready for {embedding_provider}:{embedding_model}: {err}"
            ))
        })?;

        Ok(())
    }

    pub async fn mark_vector_index_failed(
        &self,
        embedding_provider: &str,
        embedding_model: &str,
        last_error: &str,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE vector_indexes
            SET status = 'failed',
                last_error = ?3,
                completed_at_ts = unixepoch(),
                updated_at_ts = unixepoch()
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(embedding_provider)
        .bind(embedding_model)
        .bind(last_error)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "mark vector index failed for {embedding_provider}:{embedding_model}: {err}"
            ))
        })?;

        Ok(())
    }

    pub async fn has_pending_or_running_vector_index_tasks(
        &self,
        embedding_provider: &str,
        embedding_model: &str,
    ) -> AppResult<bool> {
        let (count,): (i64,) = sqlx::query_as(
            r#"SELECT COUNT(*)
            FROM tasks
            WHERE kind = 'build_repo_vector_index'
              AND status IN ('pending', 'running')
              AND json_extract(payload_json, '$.embedding_provider') = ?1
              AND json_extract(payload_json, '$.embedding_model') = ?2"#,
        )
        .bind(embedding_provider)
        .bind(embedding_model)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "count pending vector index tasks for {embedding_provider}:{embedding_model}: {err}"
            ))
        })?;

        Ok(count > 0)
    }

    pub async fn embedding_dependency_counts(
        &self,
        provider: &str,
        model: &str,
    ) -> AppResult<EmbeddingDependencyCounts> {
        let row = sqlx::query_as::<_, (i64, i64, i64, i64, i64)>(
            r#"SELECT
                COUNT(*) AS starred_total,
                COALESCE(SUM(CASE WHEN s.status = 'embedded' THEN 1 ELSE 0 END), 0) AS embedded_count,
                COALESCE(SUM(CASE
                    WHEN a.repository_id IS NOT NULL
                     AND (s.repo_id IS NULL OR s.status IN ('pending', 'failed', 'stale'))
                    THEN 1 ELSE 0 END
                ), 0) AS ready_to_index_count,
                COALESCE(SUM(CASE WHEN a.repository_id IS NULL THEN 1 ELSE 0 END), 0) AS waiting_for_analysis_count,
                COALESCE(SUM(CASE WHEN s.status = 'failed' THEN 1 ELSE 0 END), 0) AS failed_count
            FROM repositories r
            LEFT JOIN repo_analyses a ON a.repository_id = r.id
            LEFT JOIN repo_embedding_status s
              ON s.repo_id = r.id
             AND s.embedding_provider = ?1
             AND s.embedding_model = ?2
            WHERE r.is_starred = 1"#,
        )
        .bind(provider)
        .bind(model)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load embedding dependency counts for {provider}:{model}: {err}"
            ))
        })?;

        Ok(EmbeddingDependencyCounts {
            starred_total: row.0,
            embedded_count: row.1,
            ready_to_index_count: row.2,
            waiting_for_analysis_count: row.3,
            failed_count: row.4,
        })
    }

    pub async fn vector_index_state(
        &self,
        embedding_provider: &str,
        embedding_model: &str,
    ) -> AppResult<Option<VectorIndexStatusRow>> {
        let row = sqlx::query_as::<_, (String, String, String, i64, i64, Option<String>)>(
            r#"SELECT
                embedding_provider,
                embedding_model,
                status,
                total_repositories,
                indexed_repositories,
                last_error
            FROM vector_indexes
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(embedding_provider)
        .bind(embedding_model)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load vector index state for {embedding_provider}:{embedding_model}: {err}"
            ))
        })?;

        row.map(
            |(
                embedding_provider,
                embedding_model,
                status,
                total_repositories,
                indexed_repositories,
                last_error,
            )| {
                Ok(VectorIndexStatusRow {
                    embedding_provider,
                    embedding_model,
                    status: deserialize_vector_index_status(&status)?,
                    total_repositories,
                    indexed_repositories,
                    last_error,
                })
            },
        )
        .transpose()
    }

    pub async fn upsert_embedding_index_job(&self, input: EmbeddingIndexJobInput) -> AppResult<()> {
        let status = input.status.as_str();
        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!(
                "begin upsert embedding index job transaction for '{}': {err}",
                input.id
            ))
        })?;

        sqlx::query(
            r#"DELETE FROM embedding_index_jobs
            WHERE embedding_provider = ?1
              AND embedding_model = ?2
              AND id <> ?3"#,
        )
        .bind(&input.embedding_provider)
        .bind(&input.embedding_model)
        .bind(&input.id)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "delete superseded embedding index jobs for {}:{} before upsert '{}': {err}",
                input.embedding_provider, input.embedding_model, input.id
            ))
        })?;

        sqlx::query(
            r#"INSERT INTO embedding_index_jobs (
                id,
                embedding_provider,
                embedding_model,
                embedding_dim,
                status,
                total_count,
                completed_count,
                failed_count,
                started_at,
                finished_at,
                error_message
            ) VALUES (
                ?1,
                ?2,
                ?3,
                ?4,
                ?5,
                ?6,
                ?7,
                ?8,
                CASE WHEN ?5 = 'running' THEN CURRENT_TIMESTAMP ELSE NULL END,
                CASE WHEN ?5 IN ('completed', 'failed') THEN CURRENT_TIMESTAMP ELSE NULL END,
                ?9
            )
            ON CONFLICT(id) DO UPDATE SET
                embedding_provider = excluded.embedding_provider,
                embedding_model = excluded.embedding_model,
                embedding_dim = excluded.embedding_dim,
                status = excluded.status,
                total_count = excluded.total_count,
                completed_count = excluded.completed_count,
                failed_count = excluded.failed_count,
                started_at = CASE
                    WHEN excluded.status = 'running' THEN COALESCE(embedding_index_jobs.started_at, CURRENT_TIMESTAMP)
                    ELSE embedding_index_jobs.started_at
                END,
                finished_at = CASE
                    WHEN excluded.status IN ('completed', 'failed') THEN CURRENT_TIMESTAMP
                    ELSE NULL
                END,
                error_message = excluded.error_message"#,
        )
        .bind(&input.id)
        .bind(&input.embedding_provider)
        .bind(&input.embedding_model)
        .bind(input.embedding_dim)
        .bind(status)
        .bind(input.total_count)
        .bind(input.completed_count)
        .bind(input.failed_count)
        .bind(&input.error_message)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!("upsert embedding index job '{}': {err}", input.id))
        })?;

        tx.commit().await.map_err(|err| {
            AppError::Storage(format!(
                "commit upsert embedding index job transaction for '{}': {err}",
                input.id
            ))
        })?;

        Ok(())
    }

    pub async fn embedding_index_job(&self, id: &str) -> AppResult<Option<EmbeddingIndexJobRow>> {
        let row = sqlx::query_as::<
            _,
            (
                String,
                String,
                String,
                Option<i64>,
                String,
                i64,
                i64,
                i64,
                Option<String>,
            ),
        >(
            r#"SELECT
                id,
                embedding_provider,
                embedding_model,
                embedding_dim,
                status,
                total_count,
                completed_count,
                failed_count,
                error_message
            FROM embedding_index_jobs
            WHERE id = ?1"#,
        )
        .bind(id)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("load embedding index job '{id}': {err}")))?;

        row.map(embedding_index_job_row_from_tuple).transpose()
    }

    pub async fn embedding_index_job_for_model(
        &self,
        provider: &str,
        model: &str,
    ) -> AppResult<Option<EmbeddingIndexJobRow>> {
        let row = sqlx::query_as::<
            _,
            (
                String,
                String,
                String,
                Option<i64>,
                String,
                i64,
                i64,
                i64,
                Option<String>,
            ),
        >(
            r#"SELECT
                id,
                embedding_provider,
                embedding_model,
                embedding_dim,
                status,
                total_count,
                completed_count,
                failed_count,
                error_message
            FROM embedding_index_jobs
            WHERE embedding_provider = ?1 AND embedding_model = ?2
            ORDER BY CASE status
                WHEN 'pending' THEN 0
                WHEN 'running' THEN 1
                WHEN 'failed' THEN 2
                WHEN 'completed' THEN 3
                ELSE 4
            END ASC,
            COALESCE(started_at, finished_at, '') DESC,
            id DESC
            LIMIT 1"#,
        )
        .bind(provider)
        .bind(model)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load embedding index job for {provider}:{model}: {err}"
            ))
        })?;

        row.map(embedding_index_job_row_from_tuple).transpose()
    }

    pub async fn resumable_embedding_index_jobs(&self) -> AppResult<Vec<EmbeddingIndexJobRow>> {
        let rows = sqlx::query_as::<
            _,
            (
                String,
                String,
                String,
                Option<i64>,
                String,
                i64,
                i64,
                i64,
                Option<String>,
            ),
        >(
            r#"SELECT
                id,
                embedding_provider,
                embedding_model,
                embedding_dim,
                status,
                total_count,
                completed_count,
                failed_count,
                error_message
            FROM embedding_index_jobs
            WHERE status IN ('pending', 'running')
            ORDER BY COALESCE(started_at, finished_at, '') ASC, id ASC"#,
        )
        .fetch_all(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("list resumable embedding index jobs: {err}")))?;

        rows.into_iter()
            .map(embedding_index_job_row_from_tuple)
            .collect()
    }

    pub async fn upsert_repo_embedding_status(
        &self,
        input: RepoEmbeddingStatusInput,
    ) -> AppResult<()> {
        let status = input.status.as_str();
        sqlx::query(
            r#"INSERT INTO repo_embedding_status (
                repo_id,
                embedding_provider,
                embedding_model,
                embedding_dim,
                embedding_text_hash,
                status,
                embedded_at,
                error_message
            ) VALUES (
                ?1,
                ?2,
                ?3,
                ?4,
                ?5,
                ?6,
                CASE WHEN ?6 = 'embedded' THEN CURRENT_TIMESTAMP ELSE NULL END,
                ?7
            )
            ON CONFLICT(repo_id, embedding_provider, embedding_model) DO UPDATE SET
                embedding_dim = excluded.embedding_dim,
                embedding_text_hash = excluded.embedding_text_hash,
                status = excluded.status,
                embedded_at = CASE
                    WHEN excluded.status = 'embedded' THEN CURRENT_TIMESTAMP
                    ELSE repo_embedding_status.embedded_at
                END,
                error_message = excluded.error_message"#,
        )
        .bind(input.repo_id)
        .bind(&input.embedding_provider)
        .bind(&input.embedding_model)
        .bind(input.embedding_dim)
        .bind(&input.embedding_text_hash)
        .bind(status)
        .bind(&input.error_message)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "upsert repo embedding status for {}:{}:{}: {err}",
                input.repo_id, input.embedding_provider, input.embedding_model
            ))
        })?;

        Ok(())
    }

    pub async fn repo_embedding_status(
        &self,
        repo_id: i64,
        provider: &str,
        model: &str,
    ) -> AppResult<Option<RepoEmbeddingStatusRow>> {
        let row = sqlx::query_as::<
            _,
            (
                i64,
                String,
                String,
                Option<i64>,
                String,
                String,
                Option<String>,
            ),
        >(
            r#"SELECT
                repo_id,
                embedding_provider,
                embedding_model,
                embedding_dim,
                embedding_text_hash,
                status,
                error_message
            FROM repo_embedding_status
            WHERE repo_id = ?1
              AND embedding_provider = ?2
              AND embedding_model = ?3"#,
        )
        .bind(repo_id)
        .bind(provider)
        .bind(model)
        .fetch_optional(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "load repo embedding status for {repo_id}:{provider}:{model}: {err}"
            ))
        })?;

        row.map(repo_embedding_status_row_from_tuple).transpose()
    }

    pub async fn repo_ids_requiring_embedding(
        &self,
        provider: &str,
        model: &str,
    ) -> AppResult<Vec<i64>> {
        let rows = sqlx::query_as::<_, (i64,)>(
            r#"SELECT a.repository_id
            FROM repo_analyses a
            INNER JOIN repositories r ON r.id = a.repository_id
            LEFT JOIN repo_embedding_status s
              ON s.repo_id = a.repository_id
             AND s.embedding_provider = ?1
             AND s.embedding_model = ?2
            WHERE r.is_starred = 1
              AND (
                  s.repo_id IS NULL
                  OR s.status IN ('pending', 'failed', 'stale')
              )
            ORDER BY a.repository_id ASC"#,
        )
        .bind(provider)
        .bind(model)
        .fetch_all(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "list repo ids requiring embedding for {provider}:{model}: {err}"
            ))
        })?;

        Ok(rows.into_iter().map(|(repo_id,)| repo_id).collect())
    }

    pub async fn has_pending_repository_vector_index_task_for_model(
        &self,
        repo_id: i64,
        provider: &str,
        model: &str,
    ) -> AppResult<bool> {
        let (count,): (i64,) = sqlx::query_as(
            r#"SELECT COUNT(*)
            FROM tasks
            WHERE kind = 'build_repo_vector_index'
              AND status IN ('pending', 'running')
              AND json_valid(payload_json)
              AND CAST(json_extract(payload_json, '$.repository_id') AS INTEGER) = ?1
              AND json_extract(payload_json, '$.embedding_provider') = ?2
              AND json_extract(payload_json, '$.embedding_model') = ?3"#,
        )
        .bind(repo_id)
        .bind(provider)
        .bind(model)
        .fetch_one(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "check pending repository vector index task for {repo_id}:{provider}:{model}: {err}"
            ))
        })?;

        Ok(count > 0)
    }

    pub async fn increment_embedding_index_job_completed(
        &self,
        provider: &str,
        model: &str,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE embedding_index_jobs
            SET completed_count = completed_count + 1
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(provider)
        .bind(model)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "increment embedding index job completed for {provider}:{model}: {err}"
            ))
        })?;

        Ok(())
    }

    pub async fn mark_embedding_index_job_completed(
        &self,
        provider: &str,
        model: &str,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE embedding_index_jobs
            SET status = 'completed',
                completed_count = CASE
                    WHEN completed_count < total_count THEN total_count
                    ELSE completed_count
                END,
                finished_at = CURRENT_TIMESTAMP,
                error_message = NULL
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(provider)
        .bind(model)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "mark embedding index job completed for {provider}:{model}: {err}"
            ))
        })?;

        Ok(())
    }

    pub async fn mark_embedding_index_job_failed(
        &self,
        provider: &str,
        model: &str,
        error: &str,
    ) -> AppResult<()> {
        sqlx::query(
            r#"UPDATE embedding_index_jobs
            SET status = 'failed',
                failed_count = failed_count + 1,
                finished_at = CURRENT_TIMESTAMP,
                error_message = ?3
            WHERE embedding_provider = ?1 AND embedding_model = ?2"#,
        )
        .bind(provider)
        .bind(model)
        .bind(error)
        .execute(self.pool())
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "mark embedding index job failed for {provider}:{model}: {err}"
            ))
        })?;

        Ok(())
    }
}

fn deserialize_document_kind(value: &str) -> AppResult<VectorDocumentKind> {
    VectorDocumentKind::from_str(value)
        .map_err(|err| AppError::Storage(format!("parse vector document kind '{value}': {err}")))
}

fn deserialize_vector_index_status(value: &str) -> AppResult<VectorIndexStatus> {
    VectorIndexStatus::from_str(value)
        .map_err(|err| AppError::Storage(format!("parse vector index status '{value}': {err}")))
}

fn deserialize_embedding_index_job_status(value: &str) -> AppResult<EmbeddingIndexJobStatus> {
    EmbeddingIndexJobStatus::from_str(value).map_err(|err| {
        AppError::Storage(format!("parse embedding index job status '{value}': {err}"))
    })
}

fn deserialize_repo_embedding_status_kind(value: &str) -> AppResult<RepoEmbeddingStatusKind> {
    RepoEmbeddingStatusKind::from_str(value)
        .map_err(|err| AppError::Storage(format!("parse repo embedding status '{value}': {err}")))
}

fn embedding_index_job_row_from_tuple(
    (
        id,
        embedding_provider,
        embedding_model,
        embedding_dim,
        status,
        total_count,
        completed_count,
        failed_count,
        error_message,
    ): (
        String,
        String,
        String,
        Option<i64>,
        String,
        i64,
        i64,
        i64,
        Option<String>,
    ),
) -> AppResult<EmbeddingIndexJobRow> {
    Ok(EmbeddingIndexJobRow {
        id,
        embedding_provider,
        embedding_model,
        embedding_dim,
        status: deserialize_embedding_index_job_status(&status)?,
        total_count,
        completed_count,
        failed_count,
        error_message,
    })
}

fn repo_embedding_status_row_from_tuple(
    (
        repo_id,
        embedding_provider,
        embedding_model,
        embedding_dim,
        embedding_text_hash,
        status,
        error_message,
    ): (
        i64,
        String,
        String,
        Option<i64>,
        String,
        String,
        Option<String>,
    ),
) -> AppResult<RepoEmbeddingStatusRow> {
    Ok(RepoEmbeddingStatusRow {
        repo_id,
        embedding_provider,
        embedding_model,
        embedding_dim,
        embedding_text_hash,
        status: deserialize_repo_embedding_status_kind(&status)?,
        error_message,
    })
}
