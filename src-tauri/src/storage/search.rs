use crate::{
    error::{AppError, AppResult},
    search::{VectorDocumentInput, VectorDocumentKind, VectorDocumentRow},
};

use super::Db;

impl Db {
    pub async fn upsert_vector_document(&self, input: VectorDocumentInput) -> AppResult<()> {
        let document_kind = serialize_document_kind(input.document_kind)?;

        sqlx::query(
            r#"INSERT INTO vector_documents (
                entity_type, entity_id, document_kind, vector_doc_id, source_text
            ) VALUES (?1, ?2, ?3, ?4, ?5)
            ON CONFLICT(entity_type, entity_id, document_kind) DO UPDATE SET
                vector_doc_id = excluded.vector_doc_id,
                source_text = excluded.source_text,
                indexed_at = CURRENT_TIMESTAMP"#,
        )
        .bind(input.entity_type)
        .bind(input.entity_id)
        .bind(document_kind)
        .bind(input.vector_doc_id)
        .bind(input.source_text)
        .execute(self.pool())
        .await
        .map_err(|err| AppError::Storage(format!("upsert vector document: {err}")))?;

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
            ORDER BY id ASC"#,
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

fn serialize_document_kind(kind: VectorDocumentKind) -> AppResult<String> {
    serde_json::to_string(&kind)
        .map(|value| value.trim_matches('"').to_string())
        .map_err(|err| AppError::Storage(format!("serialize vector document kind: {err}")))
}

fn deserialize_document_kind(value: &str) -> AppResult<VectorDocumentKind> {
    serde_json::from_str(&format!("\"{value}\""))
        .map_err(|err| AppError::Storage(format!("parse vector document kind '{value}': {err}")))
}
