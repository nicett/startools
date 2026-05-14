use std::collections::{BTreeSet, HashMap};

use crate::{
    error::{AppError, AppResult},
    search::{
        fastembed_store::is_supported_fastembed_model,
        local_embedding_runtime::{
            local_embedding_cache_dir_from_data_dir, local_embedding_data_dir,
        },
        local_model_manager::{
            local_model_statuses_for_app_data_dir, supported_local_models_for_app_data_dir,
        },
    },
    storage::{AppSettings, SettingsInput},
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

pub(super) async fn local_embedding_ready_for_catalog_model(
    embedding_provider: Option<&str>,
    embedding_model: Option<&str>,
    local_embedding_data_dir_override: Option<&std::path::Path>,
) -> bool {
    let Some(model_id) = embedding_model else {
        return false;
    };
    let Some(provider) = embedding_provider else {
        return false;
    };
    if !matches!(provider, "local-fastembed" | "local_fastembed")
        || !is_supported_fastembed_model(model_id)
    {
        return false;
    }

    let data_dir = match local_embedding_data_dir_override {
        Some(path) => path.to_path_buf(),
        None => match local_embedding_data_dir() {
            Ok(path) => path,
            Err(_) => return false,
        },
    };
    let cache_dir = local_embedding_cache_dir_from_data_dir(&data_dir);
    local_model_statuses_for_app_data_dir(&data_dir, &cache_dir)
        .await
        .map(|statuses| {
            statuses
                .into_iter()
                .any(|status| status.id == model_id && status.installed)
        })
        .unwrap_or(false)
}

pub(super) async fn validate_local_embedding_settings_for_persist(
    input: &SettingsInput,
    local_embedding_data_dir: &std::path::Path,
) -> AppResult<()> {
    let Some(provider) = input.embedding_provider.as_deref().map(str::trim) else {
        return Ok(());
    };
    if !matches!(provider, "local-fastembed" | "local_fastembed") {
        return Ok(());
    }

    let model_id = input
        .embedding_model
        .as_deref()
        .map(str::trim)
        .filter(|model| !model.is_empty())
        .ok_or_else(|| {
            AppError::Config(
                "local embedding model must be installed before it can be selected".to_string(),
            )
        })?;
    let cache_dir = local_embedding_cache_dir_from_data_dir(local_embedding_data_dir);
    let installed = local_model_statuses_for_app_data_dir(local_embedding_data_dir, &cache_dir)
        .await?
        .into_iter()
        .any(|status| status.id == model_id && status.installed);

    if installed {
        Ok(())
    } else {
        Err(AppError::Config(format!(
            "local embedding model '{model_id}' must be installed before it can be selected"
        )))
    }
}
