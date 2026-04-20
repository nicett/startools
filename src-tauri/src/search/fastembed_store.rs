use fastembed::EmbeddingModel;

use crate::error::{AppError, AppResult};

pub const DEFAULT_LOCAL_EMBEDDING_MODEL: &str = "intfloat/multilingual-e5-small";

pub fn default_local_embedding_model() -> &'static str {
    DEFAULT_LOCAL_EMBEDDING_MODEL
}

pub fn local_embedding_requires_api_key(provider: &str) -> bool {
    !matches!(provider.trim(), "local-fastembed" | "local_fastembed")
}

pub fn resolve_fastembed_model(model: &str) -> AppResult<EmbeddingModel> {
    match model.trim() {
        "intfloat/multilingual-e5-small" => Ok(EmbeddingModel::MultilingualE5Small),
        "intfloat/multilingual-e5-base" => Ok(EmbeddingModel::MultilingualE5Base),
        "BAAI/bge-m3" => Ok(EmbeddingModel::BGEM3),
        "Alibaba-NLP/gte-base-en-v1.5" => Ok(EmbeddingModel::GTEBaseENV15),
        other => Err(AppError::Config(format!(
            "unsupported local embedding model '{other}'"
        ))),
    }
}
