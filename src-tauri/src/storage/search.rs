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
}

fn deserialize_document_kind(value: &str) -> AppResult<VectorDocumentKind> {
    VectorDocumentKind::from_str(value)
        .map_err(|err| AppError::Storage(format!("parse vector document kind '{value}': {err}")))
}

fn deserialize_vector_index_status(value: &str) -> AppResult<VectorIndexStatus> {
    VectorIndexStatus::from_str(value)
        .map_err(|err| AppError::Storage(format!("parse vector index status '{value}': {err}")))
}
