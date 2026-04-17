use async_trait::async_trait;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone)]
pub struct VectorUpsert {
    pub vector_doc_id: String,
    pub text: String,
    pub entity_type: String,
    pub entity_id: i64,
    pub document_kind: String,
}

#[derive(Debug, Clone)]
pub struct VectorSearchHit {
    pub vector_doc_id: String,
    pub score: Option<f32>,
}

#[async_trait]
pub trait VectorStore: Send + Sync {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()>;
    async fn search(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>>;
}

pub struct LanceDbVectorStore {
    pub db_path: String,
}

#[async_trait]
impl VectorStore for LanceDbVectorStore {
    async fn upsert_text(&self, _input: VectorUpsert) -> AppResult<()> {
        Err(AppError::Search(
            "LanceDB adapter not configured in this task".to_string(),
        ))
    }

    async fn search(&self, _query: &str, _limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        Err(AppError::Search(
            "LanceDB adapter not configured in this task".to_string(),
        ))
    }
}
