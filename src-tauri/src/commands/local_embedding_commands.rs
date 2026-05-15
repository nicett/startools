use std::{future::Future, path::PathBuf};

use crate::{
    activity_events::{
        model_download_job_id, now_ts, ActivityEventKind, ActivityEventPayload, ActivityEventStage,
        ActivityEventStatus,
    },
    app_state::AppState,
    error::{AppError, AppResult},
    search::{
        local_embedding_runtime::local_embedding_cache_dir_from_data_dir,
        local_model_manager::{
            delete_local_model_cache_for_app_data_dir, install_local_model,
            local_model_statuses_for_app_data_dir,
        },
    },
    storage::{JobInput, JobKind, JobStage, JobStatus, JobUpdateInput},
};

use super::{
    local_embedding_events::{
        model_download_job_event_payload, model_download_lock_key, model_download_unified_job_id,
        ModelDownloadJobEventInput,
    },
    local_embedding_payload::local_embedding_models_payload_from_settings,
    JobStartPayload, LocalEmbeddingModelInstallProgressPayload, LocalEmbeddingModelsPayload,
};

fn local_embedding_cache_dir_for_state(state: &AppState) -> std::path::PathBuf {
    local_embedding_cache_dir_from_data_dir(&state.local_embedding_data_dir())
}

pub async fn get_local_embedding_models_payload_for_state(
    state: &AppState,
) -> AppResult<LocalEmbeddingModelsPayload> {
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    local_embedding_models_payload_from_settings(
        settings.as_ref(),
        &local_embedding_data_dir,
        &cache_dir,
    )
    .await
}

pub async fn get_local_embedding_model_install_progress_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<LocalEmbeddingModelInstallProgressPayload> {
    let model_id = model_id.trim();
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    let status = local_model_statuses_for_app_data_dir(&local_embedding_data_dir, &cache_dir)
        .await?
        .into_iter()
        .find(|status| status.id == model_id)
        .ok_or_else(|| {
            AppError::Config(format!("unsupported local embedding model '{model_id}'"))
        })?;

    Ok(LocalEmbeddingModelInstallProgressPayload {
        model_id: status.id,
        installed: status.installed,
        downloaded_bytes: status.downloaded_bytes,
        total_bytes: status.total_bytes,
    })
}

pub async fn install_local_embedding_model_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<LocalEmbeddingModelsPayload> {
    install_local_embedding_model_payload_with_installer(
        state,
        model_id,
        |model_id, local_embedding_data_dir, cache_dir| async move {
            install_local_model(&model_id, &local_embedding_data_dir, &cache_dir).await
        },
    )
    .await
}

async fn install_local_embedding_model_payload_with_installer<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<LocalEmbeddingModelsPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut,
    Fut: Future<Output = AppResult<()>>,
{
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    let model_id = model_id.trim().to_string();
    let job_id = model_download_job_id(&model_id);
    let embedding_provider = Some("local-fastembed".to_string());
    let embedding_model = Some(model_id.clone());

    state.emit_activity_event(ActivityEventPayload {
        job_id: job_id.clone(),
        kind: ActivityEventKind::ModelDownload,
        status: ActivityEventStatus::Running,
        stage: ActivityEventStage::ModelDownloadStarting,
        title: "Model download".to_string(),
        message: format!("Installing local embedding model {model_id}"),
        current: None,
        total: None,
        repository_id: None,
        repository_full_name: None,
        embedding_provider: embedding_provider.clone(),
        embedding_model: embedding_model.clone(),
        error: None,
        updated_at_ts: now_ts(),
    });

    let result = installer(
        model_id.clone(),
        local_embedding_data_dir.clone(),
        cache_dir.clone(),
    )
    .await;

    if let Err(error) = result {
        let error_message = error.to_string();
        state.emit_activity_event(ActivityEventPayload {
            job_id: job_id.clone(),
            kind: ActivityEventKind::ModelDownload,
            status: ActivityEventStatus::Failed,
            stage: ActivityEventStage::ModelDownloadDownloading,
            title: "Model download".to_string(),
            message: format!("Failed to install local embedding model {model_id}"),
            current: None,
            total: None,
            repository_id: None,
            repository_full_name: None,
            embedding_provider: embedding_provider.clone(),
            embedding_model: embedding_model.clone(),
            error: Some(error_message),
            updated_at_ts: now_ts(),
        });
        return Err(error);
    }

    state.emit_activity_event(ActivityEventPayload {
        job_id,
        kind: ActivityEventKind::ModelDownload,
        status: ActivityEventStatus::Completed,
        stage: ActivityEventStage::ModelDownloadFinished,
        title: "Model download".to_string(),
        message: format!("Installed local embedding model {model_id}"),
        current: None,
        total: None,
        repository_id: None,
        repository_full_name: None,
        embedding_provider,
        embedding_model,
        error: None,
        updated_at_ts: now_ts(),
    });

    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    local_embedding_models_payload_from_settings(
        settings.as_ref(),
        &local_embedding_data_dir,
        &cache_dir,
    )
    .await
}

#[doc(hidden)]
pub async fn install_local_embedding_model_payload_with_installer_for_test<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<LocalEmbeddingModelsPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut,
    Fut: Future<Output = AppResult<()>>,
{
    install_local_embedding_model_payload_with_installer(state, model_id, installer).await
}

pub async fn start_model_download_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<JobStartPayload> {
    start_model_download_payload_with_installer(
        state,
        model_id,
        |model_id, local_embedding_data_dir, cache_dir| async move {
            install_local_model(&model_id, &local_embedding_data_dir, &cache_dir).await
        },
    )
    .await
}

async fn start_model_download_payload_with_installer<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<JobStartPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<()>> + Send + 'static,
{
    let model_id = model_id.trim().to_string();
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    let status = local_model_statuses_for_app_data_dir(&local_embedding_data_dir, &cache_dir)
        .await?
        .into_iter()
        .find(|status| status.id == model_id)
        .ok_or_else(|| {
            AppError::Config(format!("unsupported local embedding model '{model_id}'"))
        })?;
    let total_count = status
        .total_bytes
        .map(|bytes| bytes.min(i64::MAX as u64) as i64)
        .unwrap_or(0);
    let current_count = status.downloaded_bytes.min(i64::MAX as u64) as i64;
    let job_id = model_download_unified_job_id(&model_id);
    let lock_key = model_download_lock_key(&model_id);

    state
        .controller_db
        .upsert_job(JobInput {
            id: job_id.clone(),
            account_id: None,
            kind: JobKind::ModelDownload,
            status: JobStatus::Running,
            stage: JobStage::ModelDownloadStarting.as_str().to_string(),
            title: "Model download".to_string(),
            message: Some(format!("Installing local embedding model {model_id}")),
            current_count,
            total_count,
            failed_count: 0,
            payload_json: serde_json::json!({ "model_id": model_id.clone() }),
            result_json: None,
            error_message: None,
        })
        .await?;

    if !state
        .controller_db
        .try_acquire_job_lock(&lock_key, &job_id)
        .await?
    {
        return Ok(JobStartPayload {
            job_id,
            accepted: false,
            status: JobStatus::Running.as_str().to_string(),
            message: "Model download is already running.".to_string(),
        });
    }

    state.emit_job_event(model_download_job_event_payload(
        ModelDownloadJobEventInput {
            job_id: &job_id,
            model_id: &model_id,
            status: JobStatus::Running,
            stage: JobStage::ModelDownloadStarting,
            message: format!("Installing local embedding model {model_id}"),
            current: Some(current_count),
            total: Some(total_count),
            failed: Some(0),
            error: None,
        },
    ));

    let db = state.controller_db.clone();
    let sink = state.job_event_sink();
    let background_job_id = job_id.clone();
    let background_lock_key = lock_key.clone();
    tauri::async_runtime::spawn(async move {
        let _ = db
            .update_job(JobUpdateInput {
                id: background_job_id.clone(),
                status: JobStatus::Running,
                stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
                message: Some(format!("Downloading local embedding model {model_id}")),
                current_count: None,
                total_count: None,
                failed_count: Some(0),
                result_json: None,
                error_message: None,
            })
            .await;
        sink.emit_job_event(model_download_job_event_payload(
            ModelDownloadJobEventInput {
                job_id: &background_job_id,
                model_id: &model_id,
                status: JobStatus::Running,
                stage: JobStage::ModelDownloadDownloading,
                message: format!("Downloading local embedding model {model_id}"),
                current: None,
                total: None,
                failed: Some(0),
                error: None,
            },
        ));

        let result = installer(model_id.clone(), local_embedding_data_dir, cache_dir).await;

        match result {
            Ok(()) => {
                let _ = db
                    .update_job(JobUpdateInput {
                        id: background_job_id.clone(),
                        status: JobStatus::Succeeded,
                        stage: JobStage::ModelDownloadFinished.as_str().to_string(),
                        message: Some(format!("Installed local embedding model {model_id}")),
                        current_count: None,
                        total_count: None,
                        failed_count: Some(0),
                        result_json: Some(serde_json::json!({ "model_id": model_id.clone() })),
                        error_message: None,
                    })
                    .await;
                sink.emit_job_event(model_download_job_event_payload(
                    ModelDownloadJobEventInput {
                        job_id: &background_job_id,
                        model_id: &model_id,
                        status: JobStatus::Succeeded,
                        stage: JobStage::ModelDownloadFinished,
                        message: format!("Installed local embedding model {model_id}"),
                        current: None,
                        total: None,
                        failed: Some(0),
                        error: None,
                    },
                ));
            }
            Err(error) => {
                let error_message = error.to_string();
                let _ = db
                    .update_job(JobUpdateInput {
                        id: background_job_id.clone(),
                        status: JobStatus::Failed,
                        stage: JobStage::ModelDownloadDownloading.as_str().to_string(),
                        message: Some(format!(
                            "Failed to install local embedding model {model_id}"
                        )),
                        current_count: None,
                        total_count: None,
                        failed_count: Some(1),
                        result_json: None,
                        error_message: Some(error_message.clone()),
                    })
                    .await;
                sink.emit_job_event(model_download_job_event_payload(
                    ModelDownloadJobEventInput {
                        job_id: &background_job_id,
                        model_id: &model_id,
                        status: JobStatus::Failed,
                        stage: JobStage::ModelDownloadDownloading,
                        message: format!("Failed to install local embedding model {model_id}"),
                        current: None,
                        total: None,
                        failed: Some(1),
                        error: Some(error_message),
                    },
                ));
            }
        }

        let _ = db
            .release_job_lock(&background_lock_key, &background_job_id)
            .await;
    });

    Ok(JobStartPayload {
        job_id,
        accepted: true,
        status: JobStatus::Running.as_str().to_string(),
        message: "Model download started.".to_string(),
    })
}

#[doc(hidden)]
pub async fn start_model_download_payload_with_installer_for_test<F, Fut>(
    state: &AppState,
    model_id: &str,
    installer: F,
) -> AppResult<JobStartPayload>
where
    F: FnOnce(String, PathBuf, PathBuf) -> Fut + Send + 'static,
    Fut: Future<Output = AppResult<()>> + Send + 'static,
{
    start_model_download_payload_with_installer(state, model_id, installer).await
}

pub async fn delete_local_embedding_model_payload_for_state(
    state: &AppState,
    model_id: &str,
) -> AppResult<LocalEmbeddingModelsPayload> {
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let cache_dir = local_embedding_cache_dir_for_state(state);
    delete_local_model_cache_for_app_data_dir(model_id, &local_embedding_data_dir, &cache_dir)
        .await?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    local_embedding_models_payload_from_settings(
        settings.as_ref(),
        &local_embedding_data_dir,
        &cache_dir,
    )
    .await
}
