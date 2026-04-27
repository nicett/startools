use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::error::AppResult;
use crate::search::fastembed_store::{
    is_supported_fastembed_model, recognize_local_embedding_provider, FastEmbedVectorStore,
};
use crate::search::lancedb_store::{LanceDbVectorStore, VectorStore, VectorStoreConfig};
use crate::search::local_embedding_runtime::{
    local_embedding_cache_dir_from_data_dir, local_embedding_data_dir,
};
use crate::search::local_model_manager::local_model_statuses_for_app_data_dir;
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

pub fn vector_db_path_for_embedding_model(
    vector_root_path: impl AsRef<Path>,
    provider: &str,
    model: &str,
) -> PathBuf {
    vector_root_path
        .as_ref()
        .join("indexes")
        .join(sanitize_path_segment(provider))
        .join(sanitize_path_segment(model))
}

fn sanitize_path_segment(value: &str) -> String {
    let mut sanitized = String::new();
    for ch in value.trim().chars() {
        if matches!(ch, '/' | '\\') {
            sanitized.push_str("__");
        } else {
            sanitized.push(
                if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.') {
                    ch
                } else {
                    '_'
                },
            );
        }
    }

    sanitized.trim_matches('_').to_string()
}

pub async fn build_vector_store_from_settings(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    let local_embedding_data_dir = local_embedding_data_dir()?;
    build_vector_store_from_settings_with_local_embedding_data_dir(
        settings,
        vector_db_path,
        &local_embedding_data_dir,
    )
    .await
}

pub async fn build_vector_store_from_settings_with_local_embedding_data_dir(
    settings: Option<&AppSettings>,
    vector_db_path: &str,
    local_embedding_data_dir: &std::path::Path,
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
    let model_vector_db_path = vector_db_path_for_embedding_model(vector_db_path, provider, model);
    let model_vector_db_path = model_vector_db_path.to_string_lossy().into_owned();

    if recognize_local_embedding_provider(provider).is_some() {
        if !is_supported_fastembed_model(model) {
            return Ok(None);
        }
        let cache_dir = local_embedding_cache_dir_from_data_dir(local_embedding_data_dir);
        let installed =
            local_model_statuses_for_app_data_dir(&local_embedding_data_dir, &cache_dir)
                .await?
                .into_iter()
                .find(|status| status.id == model)
                .is_some_and(|status| status.installed);
        if !installed {
            return Ok(None);
        }

        let vector_store: Arc<dyn VectorStore> = Arc::new(FastEmbedVectorStore::new(
            model_vector_db_path,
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
            model_vector_db_path,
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

pub async fn build_vector_store_from_embedding_model_with_local_embedding_data_dir(
    provider: &str,
    model: &str,
    base_url: Option<&str>,
    api_key: Option<&str>,
    vector_db_path: &str,
    local_embedding_data_dir: &std::path::Path,
) -> AppResult<Option<Arc<dyn VectorStore>>> {
    let settings = AppSettings {
        github_client_id: None,
        github_client_secret: None,
        github_token: None,
        active_account_id: None,
        chat_provider: None,
        chat_base_url: None,
        chat_api_key: None,
        chat_model: None,
        embedding_provider: Some(provider.to_string()),
        embedding_base_url: base_url.map(str::to_string),
        embedding_api_key: api_key.map(str::to_string),
        embedding_model: Some(model.to_string()),
        active_embedding_provider: None,
        active_embedding_model: None,
        input_price_per_million: None,
        output_price_per_million: None,
    };

    build_vector_store_from_settings_with_local_embedding_data_dir(
        Some(&settings),
        vector_db_path,
        local_embedding_data_dir,
    )
    .await
}
