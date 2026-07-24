use tauri::AppHandle;

use crate::{
    app_state::AppState,
    error::{AppError, AppResult},
};

use super::GitHubLoginPayload;

pub(super) async fn github_login_payload(
    _app: &AppHandle,
    _state: &AppState,
) -> AppResult<GitHubLoginPayload> {
    Err(AppError::Config(
        "GitHub sign-in is unavailable while Device Flow initialization is incomplete".to_string(),
    ))
}
