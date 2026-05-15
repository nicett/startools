use std::path::Path;

use crate::{
    app_state::{AppState, MountedAccountState},
    error::{AppError, AppResult},
    storage::{repositories::ensure_account_storage_initialized, Db},
};

use super::{
    account_storage::delete_account_storage_root,
    command_errors::{PURGE_REPOSITORY_JOBS_RUNNING_MESSAGE, PURGE_SYNC_RUNNING_MESSAGE},
    load_settings_payload_for_state,
    state_access::{current_account_required_from_controller, mounted_account},
    SettingsPayload,
};

pub(super) async fn mount_active_account_into_state(
    state: &AppState,
    app_data_dir: &Path,
) -> AppResult<()> {
    let account = current_account_required_from_controller(state).await?;
    let storage_paths =
        ensure_account_storage_initialized(app_data_dir, &account.github_user_id.to_string())
            .await?;
    let db = Db::connect(&storage_paths.sqlite_path).await?;
    state.replace_mounted_account(Some(MountedAccountState::new(
        state.controller_db.clone(),
        account.id,
        db,
        storage_paths.sqlite_path.to_string_lossy().into_owned(),
        storage_paths.vector_path.to_string_lossy().into_owned(),
    )));
    Ok(())
}

pub async fn sign_out_current_account_payload(state: &AppState) -> AppResult<SettingsPayload> {
    state.controller_db.clear_github_session().await?;
    state
        .secret_store
        .delete_secret(&crate::storage::secrets::secret_key_for(
            None,
            "github_token",
        ))?;
    state.replace_mounted_account(None);
    load_settings_payload_for_state(state).await
}

pub async fn purge_current_account_and_sign_out_payload(
    state: &AppState,
) -> AppResult<SettingsPayload> {
    let current_account = current_account_required_from_controller(state).await?;
    let mounted = mounted_account(state)
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))?;
    if mounted.db.has_running_sync(current_account.id).await? {
        return Err(AppError::Config(PURGE_SYNC_RUNNING_MESSAGE.to_string()));
    }
    if mounted
        .db
        .has_running_repository_jobs(current_account.id)
        .await?
    {
        return Err(AppError::Config(
            PURGE_REPOSITORY_JOBS_RUNNING_MESSAGE.to_string(),
        ));
    }

    let account_root = Path::new(&mounted.sqlite_db_path)
        .parent()
        .ok_or_else(|| AppError::Storage("resolve account root".to_string()))?
        .to_path_buf();

    // Release the mounted runtime handles before deleting the account directory on disk.
    state.replace_mounted_account(None);
    mounted.db.pool().close().await;
    drop(mounted);

    delete_account_storage_root(&account_root).await?;
    state
        .controller_db
        .delete_account_by_id(current_account.id)
        .await?;
    state
        .controller_db
        .clear_user_profile_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    load_settings_payload_for_state(state).await
}
