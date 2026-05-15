use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use tokio::net::TcpListener;

use crate::{
    app_state::AppState,
    error::{AppError, AppResult},
    github::{create_login_session, GitHubClient, GitHubOAuthClient},
    storage::{repositories::ensure_account_storage_initialized, SettingsInput},
};

use super::{
    mount_active_account_into_state,
    oauth_callback::{
        accept_github_callback, github_callback_html, github_callback_url_for_port,
        write_html_response, GitHubCallbackQuery, GITHUB_CALLBACK_HOST,
    },
    oauth_config::{embedded_github_oauth_config, resolve_github_oauth_credentials},
    persist_settings_patch, GitHubLoginPayload,
};

pub(super) async fn github_login_payload(
    app: &AppHandle,
    state: &AppState,
) -> AppResult<GitHubLoginPayload> {
    let app_data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|err| AppError::Config(format!("resolve app data directory: {err}")))?;
    let settings = state
        .controller_db
        .get_settings_with_secrets(state.secret_store.as_ref())
        .await?;
    let (client_id, client_secret) =
        resolve_github_oauth_credentials(settings, embedded_github_oauth_config()).ok_or_else(
            || AppError::Config("GitHub sign-in is unavailable in this build".to_string()),
        )?;

    let listener = TcpListener::bind((GITHUB_CALLBACK_HOST, 0))
        .await
        .map_err(|err| {
            AppError::Config(format!(
                "GitHub OAuth callback listener is unavailable: {err}"
            ))
        })?;
    let callback_port = listener
        .local_addr()
        .map_err(|err| {
            AppError::Config(format!(
                "GitHub OAuth callback listener address was unavailable: {err}"
            ))
        })?
        .port();
    let callback_url = github_callback_url_for_port(callback_port);
    let oauth_client = GitHubOAuthClient::new(client_id, client_secret, callback_url);
    let session = create_login_session();
    let authorize_url = oauth_client.authorize_url(&session.state, &session.code_challenge)?;

    app.opener()
        .open_url(authorize_url.as_str(), None::<&str>)
        .map_err(|err| {
            AppError::Config(format!("Failed to open GitHub login in browser: {err}"))
        })?;

    let (mut stream, callback) = accept_github_callback(listener).await?;
    let accept_language = callback.accept_language.clone();
    let outcome =
        finish_github_login(state, &app_data_dir, &oauth_client, &session, callback).await;

    let (status_code, body) = match &outcome {
        Ok(_) => (200, github_callback_html(true, accept_language.as_deref())),
        Err(_) => (400, github_callback_html(false, accept_language.as_deref())),
    };
    let _ = write_html_response(&mut stream, status_code, body).await;

    outcome
}

async fn finish_github_login(
    state: &AppState,
    app_data_dir: &std::path::Path,
    oauth_client: &GitHubOAuthClient,
    session: &crate::github::GitHubLoginSession,
    callback: GitHubCallbackQuery,
) -> AppResult<GitHubLoginPayload> {
    if let Some(error) = callback.error {
        let description = callback.error_description.unwrap_or_default();
        let message = if description.trim().is_empty() {
            format!("GitHub login failed: {error}")
        } else {
            format!("GitHub login failed: {error}: {description}")
        };
        return Err(AppError::GitHub(message));
    }

    let code = callback
        .code
        .as_deref()
        .filter(|code| !code.trim().is_empty())
        .ok_or_else(|| {
            AppError::GitHub("GitHub login failed: missing authorization code".to_string())
        })?;
    let callback_state = callback
        .state
        .as_deref()
        .filter(|state| !state.trim().is_empty())
        .ok_or_else(|| AppError::GitHub("GitHub login failed: missing state".to_string()))?;

    if callback_state != session.state {
        return Err(AppError::GitHub(
            "GitHub login failed: state validation failed".to_string(),
        ));
    }

    let access_token = oauth_client
        .exchange_code(code, &session.code_verifier)
        .await?;
    let client = GitHubClient::new(access_token.access_token.clone());
    let user = client.fetch_current_user().await?;
    let adopt_account_id = state
        .controller_db
        .current_account()
        .await?
        .filter(|account| account.github_user_id == 0)
        .map(|account| account.id);
    let account_id = state
        .controller_db
        .upsert_account_identity_with_adoption(
            user.id,
            &user.login,
            client.token(),
            adopt_account_id,
        )
        .await?;
    let _paths = ensure_account_storage_initialized(app_data_dir, &user.id.to_string()).await?;
    persist_settings_patch(
        state,
        SettingsInput {
            github_client_id: None,
            github_client_secret: None,
            github_token: Some(access_token.access_token),
            active_account_id: Some(account_id),
            chat_provider: None,
            chat_base_url: None,
            chat_api_key: None,
            chat_model: None,
            embedding_provider: None,
            embedding_base_url: None,
            embedding_api_key: None,
            embedding_model: None,
            active_embedding_provider: None,
            active_embedding_model: None,
            input_price_per_million: None,
            output_price_per_million: None,
        },
    )
    .await?;
    mount_active_account_into_state(state, app_data_dir).await?;
    Ok(GitHubLoginPayload {
        github_login: user.login,
    })
}
