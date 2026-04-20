use fastembed::EmbeddingModel;
use startools_lib::{
    error::AppError,
    search::{
        fastembed_store::{
            default_local_embedding_model, local_embedding_requires_api_key,
            recognize_local_embedding_provider, resolve_fastembed_model, FastEmbedVectorStore,
            LocalEmbeddingBackend, DEFAULT_LOCAL_EMBEDDING_MODEL,
        },
        VectorStore, VectorStoreConfig, VectorUpsert,
    },
};
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[test]
fn local_fastembed_defaults_to_multilingual_e5_small() {
    assert_eq!(
        DEFAULT_LOCAL_EMBEDDING_MODEL,
        "intfloat/multilingual-e5-small"
    );
    assert_eq!(
        default_local_embedding_model(),
        "intfloat/multilingual-e5-small"
    );
    assert!(matches!(
        resolve_fastembed_model(default_local_embedding_model()).unwrap(),
        EmbeddingModel::MultilingualE5Small
    ));
}

#[test]
fn local_fastembed_provider_does_not_require_api_key() {
    assert!(!local_embedding_requires_api_key("local-fastembed"));
    assert!(!local_embedding_requires_api_key(" local-fastembed "));
    assert!(!local_embedding_requires_api_key("local_fastembed"));
}

#[test]
fn local_fastembed_unknown_provider_is_not_recognized() {
    assert!(recognize_local_embedding_provider("unknown-provider").is_none());
    assert!(recognize_local_embedding_provider(" local-fastfembed ").is_none());
    assert!(!local_embedding_requires_api_key("unknown-provider"));
}

#[test]
fn local_fastembed_resolves_supported_model_names() {
    assert!(matches!(
        resolve_fastembed_model("intfloat/multilingual-e5-small").unwrap(),
        EmbeddingModel::MultilingualE5Small
    ));
    assert!(matches!(
        resolve_fastembed_model("intfloat/multilingual-e5-base").unwrap(),
        EmbeddingModel::MultilingualE5Base
    ));
    assert!(matches!(
        resolve_fastembed_model("BAAI/bge-m3").unwrap(),
        EmbeddingModel::BGEM3
    ));
    assert!(matches!(
        resolve_fastembed_model("Alibaba-NLP/gte-base-en-v1.5").unwrap(),
        EmbeddingModel::GTEBaseENV15
    ));
}

#[test]
fn local_fastembed_rejects_unknown_model_name() {
    let err = resolve_fastembed_model("not-a-real-model").unwrap_err();

    assert!(matches!(err, AppError::Config(_)));
    assert!(err
        .to_string()
        .contains("unsupported local embedding model"));
}

#[derive(Debug, Default)]
struct FakeLocalEmbeddingBackend {
    seen_inputs: Mutex<Vec<String>>,
}

impl LocalEmbeddingBackend for FakeLocalEmbeddingBackend {
    fn embed_texts(&self, texts: Vec<String>) -> Result<Vec<Vec<f64>>, AppError> {
        self.seen_inputs
            .lock()
            .unwrap()
            .extend(texts.iter().cloned());

        texts.into_iter().map(fake_embedding_for).collect()
    }
}

fn fake_embedding_for(text: String) -> Result<Vec<f64>, AppError> {
    match text.as_str() {
        "passage: alpha document" => Ok(vec![1.0, 0.0, 0.0]),
        "passage: beta document" => Ok(vec![0.0, 1.0, 0.0]),
        "query: alpha" => Ok(vec![1.0, 0.0, 0.0]),
        other => Err(AppError::Search(format!(
            "missing fake embedding for '{other}'"
        ))),
    }
}

#[tokio::test]
async fn fastembed_vector_store_upserts_and_searches_lancedb() {
    let temp_lancedb_path =
        std::env::temp_dir().join(format!("startools-fastembed-test-{}", Uuid::new_v4()));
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
    assert!(hits[0].score.is_some());
    assert_eq!(hits[1].vector_doc_id, "doc-beta");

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
