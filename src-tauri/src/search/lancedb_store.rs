use std::sync::Arc;

use arrow_array::{
    types::Float32Type, FixedSizeListArray, Int64Array, RecordBatch, RecordBatchIterator,
    StringArray,
};
use arrow_schema::{DataType, Field, Schema};
use async_trait::async_trait;
use rig::{
    client::embeddings::EmbeddingsClient, embeddings::embedding::EmbeddingModel, providers::openai,
    vector_store::request::VectorSearchRequest, vector_store::VectorStoreIndex,
};
use rig_lancedb::{LanceDbVectorIndex, SearchParams};

use crate::{
    error::{AppError, AppResult},
    http_client::{build_bounded_http_client, DEFAULT_CONNECT_TIMEOUT, EMBEDDING_REQUEST_TIMEOUT},
};

pub(crate) const DOCUMENTS_TABLE: &str = "documents";
pub(crate) const VECTOR_DOC_ID_COLUMN: &str = "vector_doc_id";
pub(crate) const VECTOR_COLUMN: &str = "embedding";
const STARTOOLS_USER_AGENT: &str = concat!("StarTools/", env!("CARGO_PKG_VERSION"));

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

#[derive(Clone)]
pub struct VectorStoreConfig {
    pub provider: String,
    pub base_url: Option<String>,
    pub api_key: String,
    pub model: String,
}

impl std::fmt::Debug for VectorStoreConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VectorStoreConfig")
            .field("provider", &self.provider)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .finish()
    }
}

impl VectorStoreConfig {
    fn validate(&self) -> AppResult<()> {
        if self.provider.trim().is_empty() {
            return Err(AppError::Config(
                "embedding provider is required".to_string(),
            ));
        }
        if self.api_key.trim().is_empty() {
            return Err(AppError::Config(
                "embedding api key is required".to_string(),
            ));
        }
        if self.model.trim().is_empty() {
            return Err(AppError::Config("embedding model is required".to_string()));
        }
        Ok(())
    }
}

pub struct LanceDbVectorStore {
    pub db_path: String,
    pub embedding: VectorStoreConfig,
}

impl LanceDbVectorStore {
    pub fn new(db_path: impl Into<String>, embedding: VectorStoreConfig) -> Self {
        Self {
            db_path: db_path.into(),
            embedding,
        }
    }

    fn build_openai_client(&self) -> AppResult<openai::Client> {
        self.embedding.validate()?;

        let provider = self.embedding.provider.trim();
        if !matches!(
            provider,
            "openai" | "openai-compatible" | "openai_compatible"
        ) {
            return Err(AppError::Config(format!(
                "embedding provider '{provider}' is not supported for LanceDB search"
            )));
        }

        let mut builder = openai::Client::builder().api_key(self.embedding.api_key.trim());
        if let Some(base_url) = self
            .embedding
            .base_url
            .as_deref()
            .map(str::trim)
            .filter(|base_url| !base_url.is_empty())
        {
            builder = builder.base_url(base_url);
        }

        let http_client = build_bounded_http_client(
            Some(STARTOOLS_USER_AGENT),
            DEFAULT_CONNECT_TIMEOUT,
            EMBEDDING_REQUEST_TIMEOUT,
        )
        .map_err(|err| AppError::Search(format!("build embedding HTTP client: {err}")))?;

        builder
            .http_client(http_client)
            .build()
            .map_err(|err| AppError::Search(format!("build OpenAI embedding client: {err}")))
    }

    async fn connect(&self) -> AppResult<lancedb::Connection> {
        lancedb::connect(&self.db_path)
            .execute()
            .await
            .map_err(|err| AppError::Search(format!("open LanceDB at '{}': {err}", self.db_path)))
    }

    async fn open_documents_table(&self) -> AppResult<Option<lancedb::Table>> {
        let db = self.connect().await?;
        let table_names = db.table_names().execute().await.map_err(|err| {
            AppError::Search(format!("list LanceDB tables at '{}': {err}", self.db_path))
        })?;

        if !table_names.iter().any(|name| name == DOCUMENTS_TABLE) {
            return Ok(None);
        }

        db.open_table(DOCUMENTS_TABLE)
            .execute()
            .await
            .map(Some)
            .map_err(|err| {
                AppError::Search(format!(
                    "open LanceDB table '{DOCUMENTS_TABLE}' at '{}': {err}",
                    self.db_path
                ))
            })
    }

    async fn create_documents_table(&self, dimensions: usize) -> AppResult<lancedb::Table> {
        let db = self.connect().await?;
        let schema = documents_schema(dimensions)?;
        db.create_empty_table(DOCUMENTS_TABLE, schema)
            .execute()
            .await
            .map_err(|err| {
                AppError::Search(format!(
                    "create LanceDB table '{DOCUMENTS_TABLE}' at '{}': {err}",
                    self.db_path
                ))
            })
    }

    async fn ensure_documents_table(&self, dimensions: usize) -> AppResult<lancedb::Table> {
        if let Some(table) = self.open_documents_table().await? {
            return Ok(table);
        }

        self.create_documents_table(dimensions).await
    }

    async fn upsert_openai(&self, input: VectorUpsert) -> AppResult<()> {
        let client = self.build_openai_client()?;
        let model = client.embedding_model(&self.embedding.model);
        let embedding = model.embed_text(&input.text).await.map_err(|err| {
            AppError::Search(format!(
                "embed vector document '{}' for LanceDB upsert: {err}",
                input.vector_doc_id
            ))
        })?;
        let dimensions = match model.ndims() {
            0 => embedding.vec.len(),
            ndims => ndims,
        };
        let table = self.ensure_documents_table(dimensions).await?;
        let data = upsert_batch(input, embedding.vec, dimensions)?;

        let mut merge = table.merge_insert(&[VECTOR_DOC_ID_COLUMN]);
        merge
            .when_matched_update_all(None)
            .when_not_matched_insert_all();
        merge.execute(data).await.map_err(|err| {
            AppError::Search(format!(
                "upsert LanceDB document in table '{DOCUMENTS_TABLE}': {err}"
            ))
        })?;

        Ok(())
    }

    async fn search_openai(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        if query.trim().is_empty() || limit == 0 {
            return Ok(vec![]);
        }

        let Some(table) = self.open_documents_table().await? else {
            return Ok(vec![]);
        };

        let client = self.build_openai_client()?;
        let model = client.embedding_model(&self.embedding.model);
        let index =
            LanceDbVectorIndex::new(table, model, VECTOR_DOC_ID_COLUMN, SearchParams::default())
                .await
                .map_err(|err| {
                    AppError::Search(format!(
                        "build rig-lancedb index for table '{DOCUMENTS_TABLE}': {err}"
                    ))
                })?;

        let request = VectorSearchRequest::builder()
            .query(query)
            .samples(limit as u64)
            .build()
            .map_err(|err| {
                AppError::Search(format!(
                    "build LanceDB vector search request for table '{DOCUMENTS_TABLE}': {err}"
                ))
            })?;

        index
            .top_n_ids(request)
            .await
            .map_err(|err| {
                AppError::Search(format!("search LanceDB table '{DOCUMENTS_TABLE}': {err}"))
            })
            .map(|hits| {
                hits.into_iter()
                    .map(|(score, vector_doc_id)| VectorSearchHit {
                        vector_doc_id,
                        score: Some(score as f32),
                    })
                    .collect()
            })
    }
}

pub(crate) fn documents_schema(dimensions: usize) -> AppResult<Arc<Schema>> {
    let dimensions = i32::try_from(dimensions).map_err(|_| {
        AppError::Search(format!(
            "embedding dimension {dimensions} exceeds LanceDB limits"
        ))
    })?;

    Ok(Arc::new(Schema::new(vec![
        Field::new(VECTOR_DOC_ID_COLUMN, DataType::Utf8, false),
        Field::new("text", DataType::Utf8, false),
        Field::new("entity_type", DataType::Utf8, false),
        Field::new("entity_id", DataType::Int64, false),
        Field::new("document_kind", DataType::Utf8, false),
        Field::new(
            VECTOR_COLUMN,
            DataType::FixedSizeList(
                Arc::new(Field::new("item", DataType::Float32, true)),
                dimensions,
            ),
            true,
        ),
    ])))
}

pub(crate) fn upsert_batch(
    input: VectorUpsert,
    embedding: Vec<f64>,
    dimensions: usize,
) -> AppResult<Box<dyn arrow_array::RecordBatchReader + Send>> {
    let VectorUpsert {
        vector_doc_id,
        text,
        entity_type,
        entity_id,
        document_kind,
    } = input;
    let schema = documents_schema(dimensions)?;
    let vector = embedding_values(embedding, dimensions)?;
    let vector_array = FixedSizeListArray::from_iter_primitive::<Float32Type, _, _>(
        std::iter::once(Some(vector)),
        i32::try_from(dimensions).map_err(|_| {
            AppError::Search(format!(
                "embedding dimension {dimensions} exceeds LanceDB limits"
            ))
        })?,
    );
    let batch = RecordBatch::try_new(
        schema.clone(),
        vec![
            Arc::new(StringArray::from(vec![vector_doc_id])),
            Arc::new(StringArray::from(vec![text])),
            Arc::new(StringArray::from(vec![entity_type])),
            Arc::new(Int64Array::from(vec![entity_id])),
            Arc::new(StringArray::from(vec![document_kind])),
            Arc::new(vector_array),
        ],
    )
    .map_err(|err| AppError::Search(format!("build LanceDB record batch: {err}")))?;

    Ok(Box::new(RecordBatchIterator::new(
        vec![Ok(batch)].into_iter(),
        schema,
    )))
}

pub(crate) fn embedding_values(
    embedding: Vec<f64>,
    dimensions: usize,
) -> AppResult<Vec<Option<f32>>> {
    if embedding.len() != dimensions {
        return Err(AppError::Search(format!(
            "embedding dimension mismatch: expected {dimensions}, got {}",
            embedding.len()
        )));
    }

    embedding
        .into_iter()
        .map(|value| {
            if !value.is_finite() {
                return Err(AppError::Search(
                    "embedding vector contains non-finite value".to_string(),
                ));
            }

            if value < f32::MIN as f64 || value > f32::MAX as f64 {
                return Err(AppError::Search(
                    "embedding vector value exceeds f32 range".to_string(),
                ));
            }

            Ok(Some(value as f32))
        })
        .collect()
}

#[async_trait]
impl VectorStore for LanceDbVectorStore {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()> {
        self.upsert_openai(input).await
    }

    async fn search(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        self.search_openai(query, limit).await
    }
}
