use tauri::{AppHandle, State};

use crate::activity::{load_activity_center_payload_for_state, ActivityCenterPayload};
use crate::app_state::AppState;
use crate::error::CommandError;
pub use crate::search::ai_finder::{
    AiFinderCandidatePayload, AiFinderInput, AiFinderPayload, AiFinderReasonGroupPayload,
};
pub use crate::storage::repositories::RepositoryListInput;

mod account_session;
mod account_storage;
mod ai_commands;
mod command_errors;
mod command_payloads;
mod dashboard_payload;
mod external_url;
mod job_center_helpers;
mod job_maintenance_commands;
mod local_embedding_commands;
mod local_embedding_events;
mod local_embedding_payload;
mod oauth_config;
// wired by Web OAuth command task
#[allow(dead_code)]
mod oauth_callback;
mod oauth_login;
mod repository_payloads;
mod settings_commands;
mod settings_merge;
mod settings_payload;
mod state_access;
mod storage_usage_payload;
mod sync_payload;
mod vector_index_payload;

pub use account_session::{
    purge_current_account_and_sign_out_payload, sign_out_current_account_payload,
};
use ai_commands::test_chat_model_payload;
pub use ai_commands::{
    run_ai_finder_command_payload_for_state, semantic_search_payloads,
    semantic_search_payloads_for_state,
};
use command_errors::{sanitize_command_error, sanitize_purge_command_error};
pub use command_payloads::*;
pub use dashboard_payload::load_dashboard_payload;
use dashboard_payload::load_dashboard_payload_for_state;
use external_url::open_external_url_payload;
pub use job_center_helpers::get_job_center_payload_for_state;
pub use job_maintenance_commands::{
    clear_failed_jobs_payload_for_state, retry_failed_jobs_payload_for_state,
    retry_job_items_payload_for_state,
};
pub use local_embedding_commands::{
    delete_local_embedding_model_payload_for_state,
    get_local_embedding_model_install_progress_payload_for_state,
    get_local_embedding_models_payload_for_state, install_local_embedding_model_payload_for_state,
    install_local_embedding_model_payload_with_installer_for_test,
    recover_interrupted_model_download_jobs, start_model_download_payload_for_state,
    start_model_download_payload_with_installer_and_renew_interval_for_test,
    start_model_download_payload_with_installer_for_test,
};
pub use oauth_login::{
    cancel_github_login_payload, complete_github_login_payload_with_clients,
    start_github_login_payload_with_client,
};
use oauth_login::{complete_github_login_payload, start_github_login_payload};
pub use repository_payloads::{
    analyze_repository_payload, get_repository_detail_payload, list_repositories_payload,
};
use repository_payloads::{
    analyze_repository_payload_for_state, get_repository_detail_payload_for_state,
    list_repositories_payload_for_state,
};
use settings_commands::load_settings_payload_for_state;
pub use settings_commands::{
    save_settings_patch_payload_for_state, save_settings_payload_for_state,
    save_settings_payload_with_storage_paths_and_local_embedding_data_dir,
    start_embedding_index_build_job_payload_for_state,
};
use settings_merge::non_empty;
pub use settings_payload::{
    load_settings_payload, load_settings_payload_with_storage_paths,
    load_settings_payload_with_storage_paths_and_local_embedding_data_dir,
};
use state_access::sync_supervisor_required;
use sync_payload::request_sync_payload;

const JOB_WORKER_STALE_AFTER_SECONDS: i64 = 300;

#[tauri::command]
pub async fn retry_failed_jobs(
    state: State<'_, AppState>,
) -> Result<JobMaintenancePayload, CommandError> {
    retry_failed_jobs_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to retry failed jobs"))
}

#[tauri::command]
pub async fn retry_job_items(
    state: State<'_, AppState>,
    input: RetryJobItemsInput,
) -> Result<JobMaintenancePayload, CommandError> {
    retry_job_items_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to retry selected jobs"))
}

#[tauri::command]
pub async fn clear_failed_jobs(
    state: State<'_, AppState>,
) -> Result<JobMaintenancePayload, CommandError> {
    clear_failed_jobs_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to clear failed jobs"))
}

#[tauri::command]
pub async fn get_dashboard(state: State<'_, AppState>) -> Result<DashboardPayload, CommandError> {
    load_dashboard_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load dashboard data"))
}

#[tauri::command]
pub async fn get_job_center(
    state: State<'_, AppState>,
    input: JobCenterInput,
) -> Result<JobCenterPayload, CommandError> {
    get_job_center_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load job center"))
}

#[tauri::command]
pub async fn get_activity_center(
    state: State<'_, AppState>,
) -> Result<ActivityCenterPayload, CommandError> {
    load_activity_center_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load activity center"))
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsPayload, CommandError> {
    load_settings_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load settings"))
}

#[tauri::command]
pub async fn get_local_embedding_models(
    state: State<'_, AppState>,
) -> Result<LocalEmbeddingModelsPayload, CommandError> {
    get_local_embedding_models_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load local embedding models"))
}

#[tauri::command]
pub async fn get_local_embedding_model_install_progress(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelInstallProgressPayload, CommandError> {
    get_local_embedding_model_install_progress_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| {
            sanitize_command_error(
                error,
                "Failed to load local embedding model install progress",
            )
        })
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    input: SettingsPatchInput,
) -> Result<SettingsPayload, CommandError> {
    save_settings_patch_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to save settings"))
}

#[tauri::command]
pub async fn start_embedding_index_build(
    state: State<'_, AppState>,
) -> Result<JobStartPayload, CommandError> {
    start_embedding_index_build_job_payload_for_state(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to start embedding index build"))
}

#[tauri::command]
pub async fn start_github_login(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<GitHubDeviceLoginStartPayload, CommandError> {
    start_github_login_payload(&app, &state).await
}

#[tauri::command]
pub async fn complete_github_login(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
) -> Result<GitHubLoginPayload, CommandError> {
    complete_github_login_payload(&app, &state, &session_id).await
}

#[tauri::command]
pub fn cancel_github_login(
    state: State<'_, AppState>,
    session_id: String,
) -> Result<GitHubDeviceLoginCancelPayload, CommandError> {
    Ok(cancel_github_login_payload(&state, &session_id))
}

#[tauri::command]
pub async fn sign_out_current_account(
    state: State<'_, AppState>,
) -> Result<SettingsPayload, CommandError> {
    sign_out_current_account_payload(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to sign out"))
}

#[tauri::command]
pub async fn purge_current_account_and_sign_out(
    state: State<'_, AppState>,
) -> Result<SettingsPayload, CommandError> {
    purge_current_account_and_sign_out_payload(&state)
        .await
        .map_err(sanitize_purge_command_error)
}

#[tauri::command]
pub async fn sync_github_stars(
    state: State<'_, AppState>,
) -> Result<SyncRequestPayload, CommandError> {
    let supervisor = sync_supervisor_required(&state)
        .map_err(|error| sanitize_command_error(error, "Failed to sync GitHub stars"))?;
    let payload = request_sync_payload(&supervisor, crate::storage::SyncTriggerSource::Manual)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to sync GitHub stars"))?;
    if payload.accepted {
        state.notify_task_workers();
    }
    Ok(payload)
}

#[tauri::command]
pub async fn request_github_star_sync(
    state: State<'_, AppState>,
) -> Result<SyncRequestPayload, CommandError> {
    let supervisor = sync_supervisor_required(&state)
        .map_err(|error| sanitize_command_error(error, "Failed to request GitHub sync"))?;
    let payload = request_sync_payload(&supervisor, crate::storage::SyncTriggerSource::Manual)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to request GitHub sync"))?;
    if payload.accepted {
        state.notify_task_workers();
    }
    Ok(payload)
}

#[tauri::command]
pub async fn test_chat_model(state: State<'_, AppState>) -> Result<ChatTestPayload, CommandError> {
    test_chat_model_payload(&state)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to test chat model"))
}

#[tauri::command]
pub async fn install_local_embedding_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelsPayload, CommandError> {
    install_local_embedding_model_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to install local embedding model"))
}

#[tauri::command]
pub async fn start_model_download(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<JobStartPayload, CommandError> {
    start_model_download_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to start model download"))
}

#[tauri::command]
pub async fn delete_local_embedding_model(
    state: State<'_, AppState>,
    model_id: String,
) -> Result<LocalEmbeddingModelsPayload, CommandError> {
    delete_local_embedding_model_payload_for_state(&state, &model_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to delete local embedding model"))
}

#[tauri::command]
pub async fn analyze_repository(
    state: State<'_, AppState>,
    repository_id: i64,
) -> Result<AnalyzeRepositoryPayload, CommandError> {
    analyze_repository_payload_for_state(&state, repository_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to analyze repository"))
}

#[tauri::command]
pub async fn open_external_url(app: AppHandle, url: String) -> Result<(), CommandError> {
    open_external_url_payload(&app, &url)
        .map_err(|error| sanitize_command_error(error, "Failed to open external URL"))
}

#[tauri::command]
pub async fn list_repositories(
    state: State<'_, AppState>,
    input: RepositoryListInput,
) -> Result<RepositoryListPayload, CommandError> {
    list_repositories_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load repositories"))
}

#[tauri::command]
pub async fn get_repository_detail(
    state: State<'_, AppState>,
    repository_id: i64,
) -> Result<RepositoryDetailPayload, CommandError> {
    get_repository_detail_payload_for_state(&state, repository_id)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to load repository detail"))
}

#[tauri::command]
pub async fn semantic_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<Vec<SearchResultPayload>, CommandError> {
    semantic_search_payloads_for_state(&state, &query)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to search repositories"))
}

#[tauri::command]
pub async fn run_ai_finder(
    state: State<'_, AppState>,
    input: AiFinderInput,
) -> Result<AiFinderPayload, CommandError> {
    run_ai_finder_command_payload_for_state(&state, input)
        .await
        .map_err(|error| sanitize_command_error(error, "Failed to run AI finder"))
}

#[cfg(test)]
mod tests;
