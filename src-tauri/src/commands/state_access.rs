use std::sync::Arc;

use crate::{
    app_state::{AppState, MountedAccountState},
    error::{AppError, AppResult},
    github::SyncSupervisor,
    storage::{repositories::AccountRow, Db},
};

pub(super) fn mounted_account(state: &AppState) -> Option<Arc<MountedAccountState>> {
    state.mounted_account()
}

pub(super) fn account_db_required(state: &AppState) -> AppResult<Db> {
    mounted_account(state)
        .map(|account| account.db.clone())
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

pub(super) fn sync_supervisor_required(state: &AppState) -> AppResult<SyncSupervisor> {
    mounted_account(state)
        .map(|account| account.sync_supervisor.clone())
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

pub(super) fn mounted_storage_paths(state: &AppState) -> (String, String) {
    mounted_account(state)
        .map(|account| {
            (
                account.sqlite_db_path.clone(),
                account.vector_db_path.clone(),
            )
        })
        .unwrap_or_else(|| ("".to_string(), "".to_string()))
}

pub(super) async fn current_account_required_from_controller(
    state: &AppState,
) -> AppResult<AccountRow> {
    state
        .controller_db
        .current_account()
        .await?
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}

pub(super) async fn current_account_required(db: &Db) -> AppResult<AccountRow> {
    db.current_account()
        .await?
        .ok_or_else(|| AppError::Config("GitHub account is not configured".to_string()))
}
