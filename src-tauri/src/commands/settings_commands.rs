use crate::{
    app_state::{AppState, MountedAccountState},
    error::{AppError, AppResult},
    search::{
        embedding_index_job::{
            start_or_resume_unified_embedding_index_job, unified_embedding_index_job_id,
        },
        embedding_index_readiness::promote_active_embedding_model_if_strictly_ready,
    },
    storage::{AppSettings, Db, JobStatus, SettingsInput},
    system::storage_usage::calculate_storage_usage_async,
};

use super::{
    local_embedding_payload::validate_local_embedding_settings_for_persist,
    settings_merge::{merge_settings, merge_settings_patch, normalize_settings_for_persist},
    settings_payload::build_settings_payload,
    state_access::{
        current_account_required_from_controller, mounted_account, mounted_storage_paths,
    },
    vector_index_payload::{embedding_key_from_input, embedding_key_from_settings},
    JobStartPayload, SettingsPatchInput, SettingsPayload, StorageUsagePayload,
};

pub(super) async fn load_settings_payload_for_state(
    state: &AppState,
) -> AppResult<SettingsPayload> {
    let (sqlite_db_path, vector_db_path) = mounted_storage_paths(state);
    let _ = state.controller_db.current_account().await?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let storage_usage = calculate_storage_usage_async(&sqlite_db_path, &vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    let local_embedding_data_dir = state.local_embedding_data_dir();
    let mounted = mounted_account(state);
    build_settings_payload(
        settings,
        storage_usage,
        Some(local_embedding_data_dir.as_path()),
        mounted.as_ref().map(|account| &account.db),
    )
    .await
}

pub async fn start_embedding_index_build_job_payload_for_state(
    state: &AppState,
) -> AppResult<JobStartPayload> {
    let _ = current_account_required_from_controller(state).await?;
    let account = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?
        .ok_or_else(|| AppError::Config("Embedding model is not configured".to_string()))?;
    let Some((provider, model)) = embedding_key_from_settings(Some(&settings)) else {
        return Err(AppError::Config(
            "Embedding model is not configured".to_string(),
        ));
    };

    let completed = start_or_resume_unified_embedding_index_job(
        &account.db,
        account.account_id,
        &provider,
        &model,
        None,
        Some(state.job_event_sink()),
    )
    .await?;
    state.notify_task_workers();

    if completed {
        promote_active_embedding_model_if_strictly_ready(
            &state.controller_db,
            &account.db,
            &provider,
            &model,
        )
        .await?;
    }

    Ok(JobStartPayload {
        job_id: unified_embedding_index_job_id(account.account_id, &provider, &model),
        accepted: true,
        status: if completed {
            JobStatus::Succeeded.as_str().to_string()
        } else {
            JobStatus::Running.as_str().to_string()
        },
        message: if completed {
            "Embedding index is ready.".to_string()
        } else {
            "Embedding index build started.".to_string()
        },
    })
}

pub async fn save_settings_payload_for_state(
    state: &AppState,
    input: SettingsInput,
) -> AppResult<SettingsPayload> {
    let previous = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let merged = normalize_settings_for_persist(merge_settings(previous.clone(), input));
    save_merged_settings_payload_for_state(state, previous, merged).await
}

pub async fn save_settings_patch_payload_for_state(
    state: &AppState,
    input: SettingsPatchInput,
) -> AppResult<SettingsPayload> {
    let previous = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let merged = normalize_settings_for_persist(merge_settings_patch(previous.clone(), input));
    save_merged_settings_payload_for_state(state, previous, merged).await
}

async fn save_merged_settings_payload_for_state(
    state: &AppState,
    previous: Option<AppSettings>,
    merged: SettingsInput,
) -> AppResult<SettingsPayload> {
    let (sqlite_db_path, vector_db_path) = mounted_storage_paths(state);
    let local_embedding_data_dir = state.local_embedding_data_dir();
    validate_local_embedding_settings_for_persist(&merged, &local_embedding_data_dir).await?;

    let embedding_changed =
        embedding_key_from_settings(previous.as_ref()) != embedding_key_from_input(&merged);
    let mounted = mounted_account(state);
    let target_embedding = embedding_key_from_input(&merged);

    state
        .controller_db
        .upsert_settings_with_secrets(merged, state.secret_store.as_ref())
        .await?;

    if embedding_changed {
        if let (Some(account), Some((provider, model))) = (mounted.as_ref(), target_embedding) {
            start_or_promote_embedding_index_job(state, account, &provider, &model).await?;
        }
    }

    let _ = state.controller_db.current_account().await?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let storage_usage = calculate_storage_usage_async(&sqlite_db_path, &vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    build_settings_payload(
        settings,
        storage_usage,
        Some(local_embedding_data_dir.as_path()),
        mounted.as_ref().map(|account| &account.db),
    )
    .await
}

async fn start_or_promote_embedding_index_job(
    state: &AppState,
    account: &MountedAccountState,
    embedding_provider: &str,
    embedding_model: &str,
) -> AppResult<()> {
    let completed = start_or_resume_unified_embedding_index_job(
        &account.db,
        account.account_id,
        embedding_provider,
        embedding_model,
        None,
        Some(state.job_event_sink()),
    )
    .await?;
    state.notify_task_workers();
    if completed {
        promote_active_embedding_model_if_strictly_ready(
            &state.controller_db,
            &account.db,
            embedding_provider,
            embedding_model,
        )
        .await?;
    }

    Ok(())
}

pub async fn save_settings_payload_with_storage_paths_and_local_embedding_data_dir(
    db: &Db,
    sqlite_db_path: &str,
    vector_db_path: &str,
    local_embedding_data_dir: &std::path::Path,
    input: SettingsInput,
) -> AppResult<SettingsPayload> {
    let merged = normalize_settings_for_persist(merge_settings(db.get_settings().await?, input));
    validate_local_embedding_settings_for_persist(&merged, local_embedding_data_dir).await?;
    db.upsert_settings(merged).await?;
    let _ = db.current_account().await?;
    let settings = db.get_settings().await?;
    let storage_usage = calculate_storage_usage_async(sqlite_db_path, vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    build_settings_payload(
        settings,
        storage_usage,
        Some(local_embedding_data_dir),
        Some(db),
    )
    .await
}

// Task 5 complete_github_login will consume this helper.
#[allow(dead_code)]
pub(super) async fn persist_settings_patch(
    state: &AppState,
    patch: SettingsInput,
) -> AppResult<()> {
    let merged = normalize_settings_for_persist(merge_settings(
        state
            .controller_db
            .get_settings_with_secrets(state.secret_store.as_ref())
            .await?,
        patch,
    ));
    state
        .controller_db
        .upsert_settings_with_secrets(merged, state.secret_store.as_ref())
        .await
}
