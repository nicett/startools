use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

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
use crate::search::local_embedding_runtime::local_embedding_cache_dir;

type RuntimeSlot = Arc<Mutex<Option<TextEmbedding>>>;
type RuntimeSlots = Mutex<HashMap<String, RuntimeSlot>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalEmbeddingProvider {
    FastEmbed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FastEmbedModelMetadata {
    pub id: &'static str,
    pub label: &'static str,
    pub recommended: bool,
    pub total_bytes: Option<u64>,
    pub embedding_model: EmbeddingModel,
}

const SUPPORTED_LOCAL_EMBEDDING_MODELS: &[FastEmbedModelMetadata] = &[
    FastEmbedModelMetadata {
        id: "intfloat/multilingual-e5-small",
        label: "Multilingual E5 Small",
        recommended: true,
        total_bytes: Some(487_352_505),
        embedding_model: EmbeddingModel::MultilingualE5Small,
    },
    FastEmbedModelMetadata {
        id: "intfloat/multilingual-e5-base",
        label: "Multilingual E5 Base",
        recommended: false,
        total_bytes: Some(1_127_143_136),
        embedding_model: EmbeddingModel::MultilingualE5Base,
    },
    FastEmbedModelMetadata {
        id: "BAAI/bge-m3",
        label: "BGE M3",
        recommended: false,
        total_bytes: Some(2_284_711_286),
        embedding_model: EmbeddingModel::BGEM3,
    },
    FastEmbedModelMetadata {
        id: "Alibaba-NLP/gte-base-en-v1.5",
        label: "GTE Base EN v1.5",
        recommended: false,
        total_bytes: Some(556_569_658),
        embedding_model: EmbeddingModel::GTEBaseENV15,
    },
];

pub const DEFAULT_LOCAL_EMBEDDING_MODEL: &str = SUPPORTED_LOCAL_EMBEDDING_MODELS[0].id;

pub fn supported_fastembed_models() -> &'static [FastEmbedModelMetadata] {
    SUPPORTED_LOCAL_EMBEDDING_MODELS
}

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
        .find(|supported_model| supported_model.id == model)
        .map(|supported_model| supported_model.embedding_model.clone())
        .ok_or_else(|| AppError::Config(format!("unsupported local embedding model '{model}'")))
}

pub fn is_supported_fastembed_model(model: &str) -> bool {
    resolve_fastembed_model(model).is_ok()
}

fn shared_runtime_slot(model_name: &str) -> RuntimeSlot {
    static RUNTIME_SLOTS: OnceLock<RuntimeSlots> = OnceLock::new();

    let cache = RUNTIME_SLOTS.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache.lock().expect("fastembed runtime cache lock");
    cache
        .entry(model_name.to_string())
        .or_insert_with(|| Arc::new(Mutex::new(None)))
        .clone()
}

trait LocalEmbeddingBackend: Send + Sync {
    fn embed_texts(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f64>>>;
    #[cfg(test)]
    fn runtime_slot_id(&self) -> usize;
}

struct FastEmbedBackend {
    model: EmbeddingModel,
    cache_dir: PathBuf,
    text_embedding: Arc<Mutex<Option<TextEmbedding>>>,
}

impl FastEmbedBackend {
    fn new(model_name: &str, model: EmbeddingModel, cache_dir: PathBuf) -> Self {
        Self {
            model,
            cache_dir,
            text_embedding: shared_runtime_slot(model_name),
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
            let options = TextInitOptions::new(self.model.clone())
                .with_cache_dir(self.cache_dir.clone())
                .with_show_download_progress(false);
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

    #[cfg(test)]
    fn runtime_slot_id(&self) -> usize {
        Arc::as_ptr(&self.text_embedding) as usize
    }
}

pub struct FastEmbedVectorStore {
    db_path: String,
    model: EmbeddingModel,
    backend: Arc<dyn LocalEmbeddingBackend>,
    upsert_lock: tokio::sync::Mutex<()>,
}

impl FastEmbedVectorStore {
    pub fn new(db_path: impl Into<String>, embedding: VectorStoreConfig) -> AppResult<Self> {
        let db_path = db_path.into();
        let (model_name, model) = validate_local_embedding_config(&embedding)?;
        let backend = Arc::new(FastEmbedBackend::new(
            &model_name,
            model.clone(),
            local_embedding_cache_dir()?,
        ));

        Ok(Self {
            db_path,
            model,
            backend,
            upsert_lock: tokio::sync::Mutex::new(()),
        })
    }

    #[cfg(test)]
    fn with_backend(
        db_path: impl Into<String>,
        embedding: VectorStoreConfig,
        backend: Arc<dyn LocalEmbeddingBackend>,
    ) -> AppResult<Self> {
        let (_model_name, model) = validate_local_embedding_config(&embedding)?;

        Ok(Self {
            db_path: db_path.into(),
            model,
            backend,
            upsert_lock: tokio::sync::Mutex::new(()),
        })
    }

    #[cfg(test)]
    fn runtime_slot_id(&self) -> usize {
        self.backend.runtime_slot_id()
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
        let _upsert_guard = self.upsert_lock.lock().await;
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

fn validate_local_embedding_config(
    embedding: &VectorStoreConfig,
) -> AppResult<(String, EmbeddingModel)> {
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

    let model = embedding.model.trim();
    if model.is_empty() {
        return Err(AppError::Config("embedding model is required".to_string()));
    }

    Ok((model.to_string(), resolve_fastembed_model(model)?))
}

pub fn fastembed_cache_dir_for_db_path(db_path: &str) -> PathBuf {
    Path::new(db_path)
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(|parent| parent.join("fastembed-cache"))
        .unwrap_or_else(|| PathBuf::from("fastembed-cache"))
}

pub fn fastembed_model_cache_dir(cache_dir: &Path, model_id: &str) -> PathBuf {
    let repo_dir_name = format!("models--{}", model_id.replace('/', "--"));
    cache_dir.join(repo_dir_name)
}

pub fn fastembed_model_blobs_dir(cache_dir: &Path, model_id: &str) -> PathBuf {
    fastembed_model_cache_dir(cache_dir, model_id).join("blobs")
}

pub fn install_fastembed_model(model_name: &str, cache_dir: &Path) -> AppResult<()> {
    let model = resolve_fastembed_model(model_name)?;
    let options = TextInitOptions::new(model)
        .with_cache_dir(cache_dir.to_path_buf())
        .with_show_download_progress(false);

    let _ = TextEmbedding::try_new(options).map_err(|err| {
        AppError::Search(format!(
            "initialize local fastembed model '{model_name}': {err}"
        ))
    })?;

    Ok(())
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
                score: (!distances.is_null(row))
                    .then(|| normalize_lancedb_distance(distances.value(row)))
                    .flatten(),
            });
        }
    }

    Ok(hits)
}

fn normalize_lancedb_distance(distance: f32) -> Option<f32> {
    if !distance.is_finite() {
        return None;
    }

    Some(1.0 / (1.0 + distance.max(0.0)))
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;

    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    };

    #[derive(Debug, Default)]
    struct FakeLocalEmbeddingBackend {
        seen_inputs: Mutex<Vec<String>>,
    }

    impl LocalEmbeddingBackend for FakeLocalEmbeddingBackend {
        fn embed_texts(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f64>>> {
            self.seen_inputs
                .lock()
                .unwrap()
                .extend(texts.iter().cloned());

            texts.into_iter().map(fake_embedding_for).collect()
        }

        #[cfg(test)]
        fn runtime_slot_id(&self) -> usize {
            self as *const _ as usize
        }
    }

    fn fake_embedding_for(text: String) -> AppResult<Vec<f64>> {
        match text.as_str() {
            "passage: alpha document" => Ok(vec![1.0, 0.0, 0.0]),
            "passage: beta document" => Ok(vec![0.0, 1.0, 0.0]),
            "query: alpha" => Ok(vec![1.0, 0.0, 0.0]),
            other => Err(AppError::Search(format!(
                "missing fake embedding for '{other}'"
            ))),
        }
    }

    #[derive(Default)]
    struct ConcurrentLocalEmbeddingBackend {
        active_calls: AtomicUsize,
        max_active_calls: AtomicUsize,
    }

    impl LocalEmbeddingBackend for ConcurrentLocalEmbeddingBackend {
        fn embed_texts(&self, texts: Vec<String>) -> AppResult<Vec<Vec<f64>>> {
            let active = self.active_calls.fetch_add(1, Ordering::SeqCst) + 1;
            self.max_active_calls.fetch_max(active, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(50));
            self.active_calls.fetch_sub(1, Ordering::SeqCst);
            Ok(texts.into_iter().map(|_| vec![1.0, 0.0, 0.0]).collect())
        }

        #[cfg(test)]
        fn runtime_slot_id(&self) -> usize {
            self as *const _ as usize
        }
    }

    #[test]
    fn normalize_lancedb_distance_is_bounded_and_monotonic() {
        let best = normalize_lancedb_distance(0.0).unwrap();
        let middling = normalize_lancedb_distance(1.0).unwrap();
        let worse = normalize_lancedb_distance(3.0).unwrap();

        assert_eq!(best, 1.0);
        assert!(best.is_finite());
        assert!((0.0..=1.0).contains(&best));
        assert!((0.0..=1.0).contains(&middling));
        assert!((0.0..=1.0).contains(&worse));
        assert!(best > middling);
        assert!(middling > worse);
        assert_eq!(normalize_lancedb_distance(f32::INFINITY), None);
        assert_eq!(normalize_lancedb_distance(f32::NAN), None);
    }

    #[test]
    fn fastembed_cache_dir_is_derived_from_vector_db_parent() {
        let vector_db_path = std::env::temp_dir()
            .join("startools-app-data")
            .join("startools-search.lancedb");

        assert_eq!(
            fastembed_cache_dir_for_db_path(&vector_db_path.to_string_lossy()),
            vector_db_path
                .parent()
                .expect("vector db parent")
                .join("fastembed-cache")
        );
    }

    #[tokio::test]
    async fn fastembed_vector_store_scores_follow_similarity_contract() {
        let temp_lancedb_path =
            std::env::temp_dir().join(format!("startools-fastembed-test-{}", uuid::Uuid::new_v4()));
        let backend = Arc::new(FakeLocalEmbeddingBackend::default());
        let store = FastEmbedVectorStore::with_backend(
            temp_lancedb_path.to_string_lossy().into_owned(),
            VectorStoreConfig {
                provider: "local-fastembed".to_string(),
                base_url: None,
                api_key: String::new(),
                model: "intfloat/multilingual-e5-small".to_string(),
            },
            backend.clone(),
        )
        .unwrap();

        store
            .upsert_text(VectorUpsert {
                vector_doc_id: "doc-alpha".to_string(),
                text: "alpha document".to_string(),
                entity_type: "repository".to_string(),
                entity_id: 1,
                document_kind: "summary".to_string(),
            })
            .await
            .unwrap();
        store
            .upsert_text(VectorUpsert {
                vector_doc_id: "doc-beta".to_string(),
                text: "beta document".to_string(),
                entity_type: "repository".to_string(),
                entity_id: 2,
                document_kind: "summary".to_string(),
            })
            .await
            .unwrap();

        let hits = store.search("alpha", 2).await.unwrap();

        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].vector_doc_id, "doc-alpha");
        assert_eq!(hits[1].vector_doc_id, "doc-beta");

        let first_score = hits[0].score.expect("top hit score");
        let second_score = hits[1].score.expect("second hit score");
        for score in [first_score, second_score] {
            assert!(score.is_finite());
            assert!((0.0..=1.0).contains(&score));
        }
        assert!(first_score > second_score);

        let seen_inputs = backend.seen_inputs.lock().unwrap().clone();
        assert_eq!(
            seen_inputs,
            vec![
                "passage: alpha document".to_string(),
                "passage: beta document".to_string(),
                "query: alpha".to_string()
            ]
        );

        let _ = std::fs::remove_dir_all(&temp_lancedb_path);
    }

    #[tokio::test]
    async fn fastembed_vector_store_serializes_concurrent_upserts_for_same_store() {
        let temp_lancedb_path =
            std::env::temp_dir().join(format!("startools-fastembed-test-{}", uuid::Uuid::new_v4()));
        let backend = Arc::new(ConcurrentLocalEmbeddingBackend::default());
        let store = Arc::new(
            FastEmbedVectorStore::with_backend(
                temp_lancedb_path.to_string_lossy().into_owned(),
                VectorStoreConfig {
                    provider: "local-fastembed".to_string(),
                    base_url: None,
                    api_key: String::new(),
                    model: "intfloat/multilingual-e5-small".to_string(),
                },
                backend.clone(),
            )
            .unwrap(),
        );

        let first_store = Arc::clone(&store);
        let second_store = Arc::clone(&store);
        let (first, second) = tokio::join!(
            async move {
                first_store
                    .upsert_text(VectorUpsert {
                        vector_doc_id: "doc-alpha".to_string(),
                        text: "alpha document".to_string(),
                        entity_type: "repository".to_string(),
                        entity_id: 1,
                        document_kind: "summary".to_string(),
                    })
                    .await
            },
            async move {
                second_store
                    .upsert_text(VectorUpsert {
                        vector_doc_id: "doc-beta".to_string(),
                        text: "beta document".to_string(),
                        entity_type: "repository".to_string(),
                        entity_id: 2,
                        document_kind: "summary".to_string(),
                    })
                    .await
            }
        );

        first.unwrap();
        second.unwrap();
        assert_eq!(backend.max_active_calls.load(Ordering::SeqCst), 1);

        let _ = std::fs::remove_dir_all(&temp_lancedb_path);
    }

    #[tokio::test]
    async fn fastembed_vector_store_reuses_runtime_slot_for_same_model() {
        let temp_lancedb_path_1 =
            std::env::temp_dir().join(format!("startools-fastembed-test-{}", uuid::Uuid::new_v4()));
        let temp_lancedb_path_2 =
            std::env::temp_dir().join(format!("startools-fastembed-test-{}", uuid::Uuid::new_v4()));

        let store_1 = FastEmbedVectorStore::new(
            temp_lancedb_path_1.to_string_lossy().into_owned(),
            VectorStoreConfig {
                provider: "local-fastembed".to_string(),
                base_url: None,
                api_key: String::new(),
                model: "intfloat/multilingual-e5-small".to_string(),
            },
        )
        .unwrap();
        let store_2 = FastEmbedVectorStore::new(
            temp_lancedb_path_2.to_string_lossy().into_owned(),
            VectorStoreConfig {
                provider: "local-fastembed".to_string(),
                base_url: None,
                api_key: String::new(),
                model: "intfloat/multilingual-e5-small".to_string(),
            },
        )
        .unwrap();

        assert_eq!(store_1.runtime_slot_id(), store_2.runtime_slot_id());

        let _ = std::fs::remove_dir_all(&temp_lancedb_path_1);
        let _ = std::fs::remove_dir_all(&temp_lancedb_path_2);
    }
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
