use crate::{
    error::AppResult,
    search::embedding_index_readiness::{
        active_index_unavailable_reason, embedding_index_readiness,
    },
    storage::{
        search::{VectorIndexStatus, VectorIndexStatusRow},
        AppSettings, Db, SettingsInput,
    },
};

use super::{
    local_embedding_payload::local_embedding_ready_for_catalog_model, non_empty,
    EmbeddingSearchPayload, VectorIndexPayload,
};

impl VectorIndexPayload {
    pub(super) fn missing(
        embedding_provider: Option<String>,
        embedding_model: Option<String>,
    ) -> Self {
        Self {
            status: VectorIndexStatus::Missing.as_str().to_string(),
            embedding_provider,
            embedding_model,
            indexed_repositories: 0,
            total_repositories: 0,
            last_error: None,
        }
    }
}

impl EmbeddingSearchPayload {
    pub(super) fn empty() -> Self {
        Self {
            desired_provider: None,
            desired_model: None,
            active_provider: None,
            active_model: None,
            desired_index: VectorIndexPayload::missing(None, None),
            active_index: VectorIndexPayload::missing(None, None),
            active_search_available: false,
            search_provider: None,
            search_model: None,
            search_unavailable_reason: Some("no_active_embedding_model".to_string()),
            pending_promotion: false,
        }
    }
}

impl From<VectorIndexStatusRow> for VectorIndexPayload {
    fn from(row: VectorIndexStatusRow) -> Self {
        Self {
            status: row.status.as_str().to_string(),
            embedding_provider: Some(row.embedding_provider),
            embedding_model: Some(row.embedding_model),
            indexed_repositories: row.indexed_repositories,
            total_repositories: row.total_repositories,
            last_error: row.last_error,
        }
    }
}

pub(super) async fn vector_index_payload_for_settings(
    account_db: Option<&Db>,
    embedding_provider: Option<&str>,
    embedding_model: Option<&str>,
) -> AppResult<VectorIndexPayload> {
    let provider = embedding_provider.map(str::to_string);
    let model = embedding_model.map(str::to_string);
    let (Some(db), Some(provider_ref), Some(model_ref)) =
        (account_db, embedding_provider, embedding_model)
    else {
        return Ok(VectorIndexPayload::missing(provider, model));
    };

    match db
        .embedding_index_job_for_model(provider_ref, model_ref)
        .await?
    {
        Some(job) => {
            let (indexed_repositories, total_repositories) = if job.status.as_str() == "completed" {
                let counts = db
                    .embedding_dependency_counts(provider_ref, model_ref)
                    .await?;
                if counts.starred_total > 0 || counts.embedded_count > 0 {
                    (counts.embedded_count, counts.starred_total)
                } else {
                    (job.completed_count, job.total_count)
                }
            } else {
                (job.completed_count, job.total_count)
            };

            Ok(VectorIndexPayload {
                status: job.status.as_str().to_string(),
                embedding_provider: Some(job.embedding_provider),
                embedding_model: Some(job.embedding_model),
                indexed_repositories,
                total_repositories,
                last_error: job.error_message,
            })
        }
        None => Ok(VectorIndexPayload::missing(provider, model)),
    }
}

pub(super) async fn embedding_search_payload_for_settings(
    account_db: Option<&Db>,
    settings: &AppSettings,
    local_embedding_data_dir_override: Option<&std::path::Path>,
) -> AppResult<EmbeddingSearchPayload> {
    let desired = embedding_key_from_settings(Some(settings));
    let active = active_embedding_key_from_settings(Some(settings));

    let desired_index = match desired.as_ref() {
        Some((provider, model)) => {
            vector_index_payload_for_settings(account_db, Some(provider), Some(model)).await?
        }
        None => VectorIndexPayload::missing(None, None),
    };
    let active_index = match active.as_ref() {
        Some((provider, model)) => {
            vector_index_payload_for_settings(account_db, Some(provider), Some(model)).await?
        }
        None => VectorIndexPayload::missing(None, None),
    };

    let active_model_installed = match active.as_ref() {
        Some((provider, model)) => {
            local_embedding_ready_for_catalog_model(
                Some(provider),
                Some(model),
                local_embedding_data_dir_override,
            )
            .await
        }
        None => false,
    };
    let active_is_local = active.as_ref().is_some_and(|(provider, _)| {
        matches!(provider.as_str(), "local-fastembed" | "local_fastembed")
    });
    let active_is_openai_compatible = active.as_ref().is_some_and(|(provider, _)| {
        matches!(
            provider.as_str(),
            "openai" | "openai-compatible" | "openai_compatible"
        )
    });
    let active_provider_supported = active_is_local || active_is_openai_compatible;
    let active_remote_missing_credentials =
        active_is_openai_compatible && non_empty(settings.embedding_api_key.as_deref()).is_none();
    let active_index_readiness = match (account_db, active.as_ref()) {
        (Some(db), Some((provider, model))) => {
            Some(embedding_index_readiness(db, provider, model).await?)
        }
        _ => None,
    };
    let active_index_ready =
        active_index_readiness.is_some_and(|state| state.is_search_available());

    let search_unavailable_reason = if active.is_none() {
        Some("no_active_embedding_model".to_string())
    } else if !active_provider_supported {
        Some("active_index_unavailable".to_string())
    } else if active_is_local && !active_model_installed {
        Some("active_model_not_installed".to_string())
    } else if active_remote_missing_credentials {
        Some("active_index_unavailable".to_string())
    } else if !active_index_ready {
        Some(
            active_index_unavailable_reason(
                active_index_readiness,
                Some(active_index.status.as_str()),
            )
            .to_string(),
        )
    } else {
        None
    };

    let active_search_available = search_unavailable_reason.is_none();
    let (search_provider, search_model) = if active_search_available {
        active.clone().map_or((None, None), |(provider, model)| {
            (Some(provider), Some(model))
        })
    } else {
        (None, None)
    };
    let pending_promotion = desired.is_some() && active.is_some() && desired != active;

    Ok(EmbeddingSearchPayload {
        desired_provider: desired.as_ref().map(|(provider, _)| provider.clone()),
        desired_model: desired.as_ref().map(|(_, model)| model.clone()),
        active_provider: active.as_ref().map(|(provider, _)| provider.clone()),
        active_model: active.as_ref().map(|(_, model)| model.clone()),
        desired_index,
        active_index,
        active_search_available,
        search_provider,
        search_model,
        search_unavailable_reason,
        pending_promotion,
    })
}

pub(super) fn embedding_key_from_settings(
    settings: Option<&AppSettings>,
) -> Option<(String, String)> {
    let settings = settings?;
    let provider = non_empty(settings.embedding_provider.as_deref())?;
    let model = non_empty(settings.embedding_model.as_deref())?;
    Some((provider.to_string(), model.to_string()))
}

pub(super) fn active_embedding_key_from_settings(
    settings: Option<&AppSettings>,
) -> Option<(String, String)> {
    let settings = settings?;
    let provider = non_empty(settings.active_embedding_provider.as_deref())?;
    let model = non_empty(settings.active_embedding_model.as_deref())?;
    Some((provider.to_string(), model.to_string()))
}

pub(super) fn embedding_key_from_input(input: &SettingsInput) -> Option<(String, String)> {
    let provider = non_empty(input.embedding_provider.as_deref())?;
    let model = non_empty(input.embedding_model.as_deref())?;
    Some((provider.to_string(), model.to_string()))
}
