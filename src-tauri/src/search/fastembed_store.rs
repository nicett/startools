use std::sync::{Arc, Mutex};

use arrow_array::{Array, Float32Array, RecordBatch, StringArray};
use async_trait::async_trait;
use fastembed::{EmbeddingModel, TextEmbedding, TextInitOptions};
use futures::TryStreamExt;
use lancedb::query::{ExecutableQuery, QueryBase};

use crate::error::{AppError, AppResult};
use crate::search::lancedb_store::{
    documents_schema, upsert_batch, VectorSearchHit, VectorStore, VectorStoreConfig, VectorUpsert,
    DOCUMENTS_TABLE, VECTOR_DOC_ID_COLUMN,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalEmbeddingProvider {
    FastEmbed,
}

const SUPPORTED_LOCAL_EMBEDDING_MODELS: &[(&str, EmbeddingModel)] = &[
    (
        "intfloat/multilingual-e5-small",
        EmbeddingModel::MultilingualE5Small,
    ),
    (
        "intfloat/multilingual-e5-base",
        EmbeddingModel::MultilingualE5Base,
    ),
    ("BAAI/bge-m3", EmbeddingModel::BGEM3),
    ("Alibaba-NLP/gte-base-en-v1.5", EmbeddingModel::GTEBaseENV15),
];

pub const DEFAULT_LOCAL_EMBEDDING_MODEL: &str = SUPPORTED_LOCAL_EMBEDDING_MODELS[0].0;

pub fn default_local_embedding_model() -> &'static str {
    DEFAULT_LOCAL_EMBEDDING_MODEL
}

pub fn recognize_local_embedding_provider(provider: &str) -> Option<LocalEmbeddingProvider> {
    match provider.trim() {
        "local-fastembed" | "local_fastembed" => Some(LocalEmbeddingProvider::FastEmbed),
        _ => None,
    }
}

pub fn local_embedding_requires_api_key(_provider: &str) -> bool {
    false
}

pub fn resolve_fastembed_model(model: &str) -> AppResult<EmbeddingModel> {
    let model = model.trim();

    SUPPORTED_LOCAL_EMBEDDING_MODELS
        .iter()
        .find(|(supported_model, _)| *supported_model == model)
        .map(|(_, embedding_model)| embedding_model.clone())
        .ok_or_else(|| AppError::Config(format!("unsupported local embedding model '{model}'")))
}

pub trait LocalEmbeddingBackend: Send + Sync {
    fn embed_texts(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f64>>>;
}

struct FastEmbedBackend {
    model: EmbeddingModel,
    text_embedding: Mutex<Option<TextEmbedding>>,
}

impl FastEmbedBackend {
    fn new(model: EmbeddingModel) -> Self {
        Self {
            model,
            text_embedding: Mutex::new(None),
        }
    }

    fn text_embedding(&self) -> AppResult<std::sync::MutexGuard<'_, Option<TextEmbedding>>> {
        self.text_embedding
            .lock()
            .map_err(|_| AppError::Search("local fastembed model state is unavailable".to_string()))
    }
}

impl LocalEmbeddingBackend for FastEmbedBackend {
    fn embed_texts(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f64>>> {
        let mut text_embedding = self.text_embedding()?;
        if text_embedding.is_none() {
            let options = TextInitOptions::new(self.model.clone());
            *text_embedding = Some(TextEmbedding::try_new(options).map_err(|err| {
                AppError::Search(format!(
                    "initialize local fastembed model '{:?}': {err}",
                    self.model
                ))
            })?);
        }

        text_embedding
            .as_mut()
            .expect("text embedding initialized")
            .embed(texts, None)
            .map_err(|err| {
                AppError::Search(format!(
                    "embed text with local fastembed model '{:?}': {err}",
                    self.model
                ))
            })
            .map(|embeddings| {
                embeddings
                    .into_iter()
                    .map(|embedding| embedding.into_iter().map(f64::from).collect())
                    .collect()
            })
    }
}

pub struct FastEmbedVectorStore {
    db_path: String,
    model: EmbeddingModel,
    backend: Arc<dyn LocalEmbeddingBackend>,
}

impl FastEmbedVectorStore {
    pub fn new(db_path: impl Into<String>, embedding: VectorStoreConfig) -> AppResult<Self> {
        let model = validate_local_embedding_config(&embedding)?;
        let backend = Arc::new(FastEmbedBackend::new(model.clone()));

        Ok(Self {
            db_path: db_path.into(),
            model,
            backend,
        })
    }

    pub fn with_backend(
        db_path: impl Into<String>,
        embedding: VectorStoreConfig,
        backend: Arc<dyn LocalEmbeddingBackend>,
    ) -> AppResult<Self> {
        let model = validate_local_embedding_config(&embedding)?;

        Ok(Self {
            db_path: db_path.into(),
            model,
            backend,
        })
    }

    async fn embed_texts(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f64>>> {
        let backend = Arc::clone(&self.backend);
        tokio::task::spawn_blocking(move || backend.embed_texts(texts))
            .await
            .map_err(|err| AppError::Search(format!("run local fastembed task: {err}")))?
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

    fn document_text_for_embedding(&self, text: &str) -> String {
        prefix_e5_text(&self.model, "passage: ", text)
    }

    fn query_text_for_embedding(&self, query: &str) -> String {
        prefix_e5_text(&self.model, "query: ", query)
    }

    async fn upsert_local(&self, input: VectorUpsert) -> AppResult<()> {
        let embedding_input = self.document_text_for_embedding(&input.text);
        let mut embeddings = self.embed_texts(vec![embedding_input]).await?;
        let embedding = embeddings.pop().ok_or_else(|| {
            AppError::Search("local fastembed backend returned no embedding".to_string())
        })?;
        let dimensions = embedding.len();
        let table = self.ensure_documents_table(dimensions).await?;
        let data = upsert_batch(input, embedding, dimensions)?;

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

    async fn search_local(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        if query.trim().is_empty() || limit == 0 {
            return Ok(vec![]);
        }

        let Some(table) = self.open_documents_table().await? else {
            return Ok(vec![]);
        };

        let query_input = self.query_text_for_embedding(query);
        let mut embeddings = self.embed_texts(vec![query_input]).await?;
        let query_vector = embeddings.pop().ok_or_else(|| {
            AppError::Search("local fastembed backend returned no query embedding".to_string())
        })?;

        let batches = table
            .vector_search(query_vector.as_slice())
            .map_err(|err| {
                AppError::Search(format!(
                    "build LanceDB vector query for table '{DOCUMENTS_TABLE}': {err}"
                ))
            })?
            .limit(limit)
            .execute()
            .await
            .map_err(|err| {
                AppError::Search(format!("search LanceDB table '{DOCUMENTS_TABLE}': {err}"))
            })?
            .try_collect::<Vec<_>>()
            .await
            .map_err(|err| {
                AppError::Search(format!(
                    "read LanceDB search results from table '{DOCUMENTS_TABLE}': {err}"
                ))
            })?;

        vector_search_hits_from_batches(batches)
    }
}

fn validate_local_embedding_config(embedding: &VectorStoreConfig) -> AppResult<EmbeddingModel> {
    let provider = embedding.provider.trim();
    if provider.is_empty() {
        return Err(AppError::Config(
            "embedding provider is required".to_string(),
        ));
    }

    if recognize_local_embedding_provider(provider).is_none() {
        return Err(AppError::Config(format!(
            "embedding provider '{provider}' is not supported for local fastembed search"
        )));
    }

    if embedding.model.trim().is_empty() {
        return Err(AppError::Config("embedding model is required".to_string()));
    }

    resolve_fastembed_model(&embedding.model)
}

fn prefix_e5_text(model: &EmbeddingModel, prefix: &str, text: &str) -> String {
    if uses_e5_prefix(model) {
        format!("{prefix}{text}")
    } else {
        text.to_string()
    }
}

fn uses_e5_prefix(model: &EmbeddingModel) -> bool {
    matches!(
        model,
        EmbeddingModel::MultilingualE5Small
            | EmbeddingModel::MultilingualE5Base
            | EmbeddingModel::MultilingualE5Large
    )
}

fn vector_search_hits_from_batches(batches: Vec<RecordBatch>) -> AppResult<Vec<VectorSearchHit>> {
    let mut hits = Vec::new();

    for batch in batches {
        let vector_doc_ids = batch
            .column_by_name(VECTOR_DOC_ID_COLUMN)
            .ok_or_else(|| {
                AppError::Search(format!(
                    "LanceDB search results are missing '{VECTOR_DOC_ID_COLUMN}'"
                ))
            })?
            .as_any()
            .downcast_ref::<StringArray>()
            .ok_or_else(|| {
                AppError::Search(format!(
                    "LanceDB search column '{VECTOR_DOC_ID_COLUMN}' has an unexpected type"
                ))
            })?;
        let distances = batch
            .column_by_name("_distance")
            .ok_or_else(|| {
                AppError::Search("LanceDB search results are missing '_distance'".to_string())
            })?
            .as_any()
            .downcast_ref::<Float32Array>()
            .ok_or_else(|| {
                AppError::Search(
                    "LanceDB search column '_distance' has an unexpected type".to_string(),
                )
            })?;

        for row in 0..batch.num_rows() {
            hits.push(VectorSearchHit {
                vector_doc_id: vector_doc_ids.value(row).to_string(),
                score: (!distances.is_null(row)).then(|| distances.value(row)),
            });
        }
    }

    Ok(hits)
}

#[async_trait]
impl VectorStore for FastEmbedVectorStore {
    async fn upsert_text(&self, input: VectorUpsert) -> AppResult<()> {
        self.upsert_local(input).await
    }

    async fn search(&self, query: &str, limit: usize) -> AppResult<Vec<VectorSearchHit>> {
        self.search_local(query, limit).await
    }
}
