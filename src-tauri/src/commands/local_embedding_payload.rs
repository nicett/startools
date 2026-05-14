use std::collections::{BTreeSet, HashMap};

use crate::{
    error::AppResult,
    search::local_model_manager::{
        local_model_statuses_for_app_data_dir, supported_local_models_for_app_data_dir,
    },
    storage::AppSettings,
};

use super::{LocalEmbeddingModelPayload, LocalEmbeddingModelsPayload};

fn normalize_local_embedding_provider(provider: Option<&str>) -> String {
    match provider.map(str::trim) {
        Some("local-fastembed") | Some("local_fastembed") => "local-fastembed".to_string(),
        _ => "local-fastembed".to_string(),
    }
}

fn selected_local_embedding_model(settings: Option<&AppSettings>) -> Option<String> {
    let settings = settings?;
    match settings.embedding_provider.as_deref().map(str::trim) {
        Some("local-fastembed") | Some("local_fastembed") => settings
            .embedding_model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        _ => None,
    }
}

pub(super) async fn local_embedding_models_payload_from_settings(
    settings: Option<&AppSettings>,
    app_data_dir: &std::path::Path,
    cache_dir: &std::path::Path,
) -> AppResult<LocalEmbeddingModelsPayload> {
    let supported_models = supported_local_models_for_app_data_dir(app_data_dir).await?;
    let statuses = local_model_statuses_for_app_data_dir(app_data_dir, cache_dir).await?;
    let supported_model_ids = supported_models
        .iter()
        .map(|model| model.id.as_str())
        .collect::<BTreeSet<_>>();
    let selected_model = selected_local_embedding_model(settings)
        .filter(|model_id| supported_model_ids.contains(model_id.as_str()));
    let status_by_id = statuses
        .into_iter()
        .map(|status| (status.id.clone(), status))
        .collect::<HashMap<_, _>>();

    Ok(LocalEmbeddingModelsPayload {
        provider: normalize_local_embedding_provider(
            settings.and_then(|value| value.embedding_provider.as_deref()),
        ),
        selected_model: selected_model.clone(),
        cache_dir: cache_dir.to_string_lossy().into_owned(),
        models: supported_models
            .into_iter()
            .map(|model| {
                let status = status_by_id.get(&model.id);
                LocalEmbeddingModelPayload {
                    id: model.id.clone(),
                    label: model.label.clone(),
                    recommended: model.recommended,
                    installed: status.is_some_and(|value| value.installed),
                    downloaded_bytes: status.map(|value| value.downloaded_bytes).unwrap_or(0),
                    total_bytes: model
                        .total_bytes
                        .or_else(|| status.and_then(|value| value.total_bytes)),
                    selected: selected_model.as_deref() == Some(model.id.as_str()),
                }
            })
            .collect(),
    })
}
