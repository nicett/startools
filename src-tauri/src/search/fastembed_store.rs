use fastembed::EmbeddingModel;

use crate::error::{AppError, AppResult};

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
    (
        "Alibaba-NLP/gte-base-en-v1.5",
        EmbeddingModel::GTEBaseENV15,
    ),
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
        .ok_or_else(|| {
            AppError::Config(format!("unsupported local embedding model '{model}'"))
        })
}
