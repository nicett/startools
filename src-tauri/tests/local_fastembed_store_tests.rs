use fastembed::EmbeddingModel;
use startools_lib::{
    error::AppError,
    search::fastembed_store::{
        default_local_embedding_model, local_embedding_requires_api_key,
        recognize_local_embedding_provider, resolve_fastembed_model, DEFAULT_LOCAL_EMBEDDING_MODEL,
    },
};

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
