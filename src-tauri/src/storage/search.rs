use crate::{
    error::{AppError, AppResult},
    search::{VectorDocumentInput, VectorDocumentKind, VectorDocumentRow},
};
use std::str::FromStr;

use super::Db;

impl Db {
    pub async fn upsert_vector_document(&self, input: VectorDocumentInput) -> AppResult<()> {
        let VectorDocumentInput {
            entity_type,
            entity_id,
            document_kind,
            vector_doc_id,
            source_text,
        } = input;
        let document_kind = document_kind.as_str();
        let mut tx = self.pool().begin().await.map_err(|err| {
            AppError::Storage(format!(
                "begin upsert vector document transaction for {}:{}:{}: {err}",
                entity_type, entity_id, document_kind
            ))
        })?;

        sqlx::query(
            r#"DELETE FROM vector_documents
            WHERE vector_doc_id = ?1
              AND NOT (
                  entity_type = ?2
                  AND entity_id = ?3
                  AND document_kind = ?4
              )"#,
        )
        .bind(&vector_doc_id)
        .bind(&entity_type)
        .bind(entity_id)
        .bind(document_kind)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "delete conflicting vector document '{}' before upsert for {}:{}:{}: {err}",
                vector_doc_id, entity_type, entity_id, document_kind
            ))
        })?;

        sqlx::query(
            r#"INSERT INTO vector_documents (
                entity_type, entity_id, document_kind, vector_doc_id, source_text
            ) VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(entity_type, entity_id, document_kind) DO UPDATE SET
                vector_doc_id = excluded.vector_doc_id,
                source_text = excluded.source_text,
                indexed_at = CURRENT_TIMESTAMP"#,
        )
        .bind(&entity_type)
        .bind(entity_id)
        .bind(document_kind)
        .bind(&vector_doc_id)
        .bind(&source_text)
        .execute(&mut *tx)
        .await
        .map_err(|err| {
            AppError::Storage(format!(
                "upsert vector document for {}:{}:{} with id '{}': {err}",
                entity_type, entity_id, document_kind, vector_doc_id
            ))
        })?;

        tx.commit().await.map_err(|err| {
            AppError::Storage(format!(
                "commit upsert vector document transaction for {}:{}:{} with id '{}': {err}",
                entity_type, entity_id, document_kind, vector_doc_id
            ))
        })?;

        Ok(())
    }

    pub async fn vector_documents_for_entity(
        &self,
        entity_type: &str,
        entity_id: i64,
    ) -> AppResult<Vec<VectorDocumentRow>> {
        let rows = sqlx::query_as::<_, (String, i64, String, String, String)>(
            r#"SELECT entity_type, entity_id, document_kind, vector_doc_id, source_text
            FROM vector_documents
            WHERE entity_type = ?1 AND entity_id = ?2
            ORDER BY document_kind ASC, vector_doc_id ASC"#,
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
                |(entity_type, entity_id, document_kind, vector_doc_id, source_text)| {
                    Ok(VectorDocumentRow {
                        entity_type,
                        entity_id,
                        document_kind: deserialize_document_kind(&document_kind)?,
                        vector_doc_id,
                        source_text,
                    })
                },
            )
            .collect()
    }
}

fn deserialize_document_kind(value: &str) -> AppResult<VectorDocumentKind> {
    VectorDocumentKind::from_str(value)
        .map_err(|err| AppError::Storage(format!("parse vector document kind '{value}': {err}")))
}
