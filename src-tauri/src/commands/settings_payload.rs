use crate::{
    error::AppResult,
    search::fastembed_store::is_supported_fastembed_model,
    storage::{
        secrets::{account_secret_key, SecretKind},
        AppSettings, Db,
    },
    system::storage_usage::calculate_storage_usage_async,
};

use super::{
    local_embedding_payload::local_embedding_ready_for_catalog_model,
    vector_index_payload::embedding_search_payload_for_settings, GitHubAuthorizationState,
    SettingsPayload, StorageUsagePayload,
};

pub async fn load_settings_payload(db: &Db) -> AppResult<SettingsPayload> {
    let _ = db.current_account().await?;
    build_settings_payload(
        db.get_settings().await?,
        StorageUsagePayload::empty(),
        None,
        db,
        Some(db),
    )
    .await
}

pub async fn load_settings_payload_with_storage_paths(
    db: &Db,
    sqlite_db_path: &str,
    vector_db_path: &str,
) -> AppResult<SettingsPayload> {
    let _ = db.current_account().await?;
    let settings = db.get_settings().await?;
    let storage_usage = calculate_storage_usage_async(sqlite_db_path, vector_db_path)
        .await
        .map(StorageUsagePayload::from)
        .unwrap_or_else(|_| StorageUsagePayload::empty());
    build_settings_payload(settings, storage_usage, None, db, Some(db)).await
}

pub async fn load_settings_payload_with_storage_paths_and_local_embedding_data_dir(
    db: &Db,
    sqlite_db_path: &str,
    vector_db_path: &str,
    local_embedding_data_dir: &std::path::Path,
) -> AppResult<SettingsPayload> {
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
        db,
        Some(db),
    )
    .await
}

pub(super) async fn build_settings_payload(
    settings: Option<AppSettings>,
    storage_usage: StorageUsagePayload,
    local_embedding_data_dir_override: Option<&std::path::Path>,
    controller_db: &Db,
    library_db: Option<&Db>,
) -> AppResult<SettingsPayload> {
    let github_authorization_state = match settings.as_ref() {
        Some(settings) => {
            github_authorization_state(
                controller_db,
                settings.active_account_id,
                settings.github_token.as_deref(),
            )
            .await?
        }
        None => GitHubAuthorizationState::Disconnected,
    };
    let github_configured = github_authorization_state == GitHubAuthorizationState::Connected;
    Ok(match settings {
        Some(settings) => {
            let chat_provider = settings
                .chat_provider
                .as_deref()
                .map(str::trim)
                .filter(|provider| !provider.is_empty());
            let chat_model = settings
                .chat_model
                .as_deref()
                .map(str::trim)
                .filter(|model| !model.is_empty());
            let chat_api_key_set = settings
                .chat_api_key
                .as_deref()
                .map(str::trim)
                .is_some_and(|key| !key.is_empty());
            let chat_configured = chat_provider.is_some()
                && chat_model.is_some()
                && (chat_provider == Some("ollama") || chat_api_key_set);
            let embedding_provider = settings
                .embedding_provider
                .as_deref()
                .map(str::trim)
                .filter(|provider| !provider.is_empty());
            let embedding_model = settings
                .embedding_model
                .as_deref()
                .map(str::trim)
                .filter(|model| !model.is_empty());
            let embedding_api_key_set = settings
                .embedding_api_key
                .as_deref()
                .map(str::trim)
                .is_some_and(|key| !key.is_empty());
            let embedding_configured = match embedding_provider {
                Some("local-fastembed") | Some("local_fastembed") => {
                    embedding_model.is_some_and(is_supported_fastembed_model)
                }
                Some("openai" | "openai-compatible" | "openai_compatible") => {
                    embedding_model.is_some() && embedding_api_key_set
                }
                Some(_) => false,
                None => false,
            };
            let local_embedding_ready = local_embedding_ready_for_catalog_model(
                embedding_provider,
                embedding_model,
                local_embedding_data_dir_override,
            )
            .await;
            let embedding_search = embedding_search_payload_for_settings(
                library_db,
                &settings,
                local_embedding_data_dir_override,
            )
            .await?;
            let vector_index = embedding_search.desired_index.clone();
            SettingsPayload {
                github_configured,
                github_authorization_state,
                chat_provider: settings.chat_provider,
                chat_model: settings.chat_model,
                chat_api_key_set,
                embedding_api_key_set,
                chat_configured,
                chat_base_url: settings.chat_base_url,
                embedding_provider: settings.embedding_provider,
                embedding_model: settings.embedding_model,
                embedding_configured,
                local_embedding_ready,
                embedding_base_url: settings.embedding_base_url,
                active_embedding_provider: settings.active_embedding_provider,
                active_embedding_model: settings.active_embedding_model,
                input_price_per_million: settings.input_price_per_million,
                output_price_per_million: settings.output_price_per_million,
                local_credentials_notice: SettingsPayload::empty().local_credentials_notice,
                storage_usage,
                vector_index,
                embedding_search,
            }
        }
        None => SettingsPayload {
            github_configured,
            github_authorization_state,
            storage_usage,
            ..SettingsPayload::empty()
        },
    })
}

async fn github_authorization_state(
    controller_db: &Db,
    active_account_id: Option<i64>,
    controller_token: Option<&str>,
) -> AppResult<GitHubAuthorizationState> {
    let Some(account_id) = active_account_id else {
        return Ok(GitHubAuthorizationState::Disconnected);
    };
    let secret_store = controller_db.secret_store();
    let account_token = secret_store
        .get_secret(&account_secret_key(account_id, SecretKind::GithubToken))
        .map_err(|_| {
            crate::error::AppError::Storage("load account GitHub session secret failed".to_string())
        })?;
    let controller_token = controller_token.filter(|token| !token.trim().is_empty());
    let account_token = account_token
        .as_deref()
        .filter(|token| !token.trim().is_empty());

    Ok(
        if matches!(
            (controller_token, account_token),
            (Some(controller_token), Some(account_token)) if controller_token == account_token
        ) {
            GitHubAuthorizationState::Connected
        } else {
            GitHubAuthorizationState::ReauthorizationRequired
        },
    )
}
