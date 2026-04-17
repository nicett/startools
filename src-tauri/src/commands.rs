use serde::{Deserialize, Serialize};
use tauri::State;

use crate::app_state::AppState;
use crate::error::{AppError, AppResult, CommandError};
use crate::storage::Db;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardPayload {
    pub collections_count: i64,
    pub repositories_count: i64,
    pub failed_tasks_count: i64,
    pub total_tokens: i64,
    pub estimated_cost_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsPayload {
    pub github_configured: bool,
    pub chat_model: Option<String>,
    pub embedding_model: Option<String>,
    pub local_credentials_notice: String,
}

impl SettingsPayload {
    pub fn empty() -> Self {
        Self {
            github_configured: false,
            chat_model: None,
            embedding_model: None,
            local_credentials_notice: "Credentials are stored locally on this machine and are not uploaded to an application backend.".to_string(),
        }
    }
}

pub async fn load_dashboard_payload(db: &Db) -> AppResult<DashboardPayload> {
    let usage = db.usage_totals().await?;

    Ok(DashboardPayload {
        collections_count: 0,
        repositories_count: 0,
        failed_tasks_count: 0,
        total_tokens: usage.total_tokens,
        estimated_cost_usd: usage.estimated_cost_usd,
    })
}

pub async fn load_settings_payload(db: &Db) -> AppResult<SettingsPayload> {
    let settings = db.get_settings().await?;

    Ok(match settings {
        Some(settings) => SettingsPayload {
            github_configured: settings
                .github_token
                .as_deref()
                .map(str::trim)
                .is_some_and(|token| !token.is_empty()),
            chat_model: settings.chat_model,
            embedding_model: settings.embedding_model,
            local_credentials_notice: SettingsPayload::empty().local_credentials_notice,
        },
        None => SettingsPayload::empty(),
    })
}

fn command_error_with_message(error: AppError, message: &str) -> CommandError {
    let mut error = CommandError::from(error);
    error.message = message.to_string();
    error
}

#[tauri::command]
pub async fn get_dashboard(state: State<'_, AppState>) -> Result<DashboardPayload, CommandError> {
    load_dashboard_payload(&state.db)
        .await
        .map_err(|error| command_error_with_message(error, "Failed to load dashboard data"))
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsPayload, CommandError> {
    load_settings_payload(&state.db)
        .await
        .map_err(|error| command_error_with_message(error, "Failed to load settings"))
}
