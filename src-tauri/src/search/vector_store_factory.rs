use std::sync::Arc;

use crate::error::AppResult;
use crate::search::fastembed_store::{
    is_supported_fastembed_model, recognize_local_embedding_provider, FastEmbedVectorStore,
};
use crate::search::lancedb_store::{LanceDbVectorStore, VectorStore, VectorStoreConfig};
use crate::storage::AppSettings;

fn trimmed_non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn normalized_base_url(value: Option<&str>) -> Option<String> {
    trimmed_non_empty(value).map(str::to_owned)
}

fn openai_embedding_provider(provider: &str) -> bool {
    matches!(
        provider.trim(),
        "openai" | "openai-compatible" | "openai_compatible"
    )
}

pub async fn build_vector_store_from_settings(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    let Some(settings) = settings else {
        return Ok(None);
    };

    let Some(provider) = trimmed_non_empty(settings.embedding_provider.as_deref()) else {
        return Ok(None);
    };
    let Some(model) = trimmed_non_empty(settings.embedding_model.as_deref()) else {
        return Ok(None);
    };

    if recognize_local_embedding_provider(provider).is_some() {
        if !is_supported_fastembed_model(model) {
            return Ok(None);
        }

        let vector_store: Arc<dyn VectorStore> = Arc::new(FastEmbedVectorStore::new(
            vector_db_path.to_string(),
            VectorStoreConfig {
                provider: provider.to_string(),
                base_url: normalized_base_url(settings.embedding_base_url.as_deref()),
                api_key: String::new(),
                model: model.to_string(),
            },
        )?);

        return Ok(Some(vector_store));
    }

    if openai_embedding_provider(provider) {
        let Some(api_key) = trimmed_non_empty(settings.embedding_api_key.as_deref()) else {
            return Ok(None);
        };

        let vector_store: Arc<dyn VectorStore> = Arc::new(LanceDbVectorStore::new(
            vector_db_path.to_string(),
            VectorStoreConfig {
                provider: provider.to_string(),
                base_url: normalized_base_url(settings.embedding_base_url.as_deref()),
                api_key: api_key.to_string(),
                model: model.to_string(),
            },
        ));

        return Ok(Some(vector_store));
    }

    Ok(None)
}
