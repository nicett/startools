use std::path::Path;

use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use tokio::net::TcpListener;
use url::Url;

use crate::{
    app_state::AppState,
    error::{AppError, AppResult, CommandError},
    github::{
        create_login_session, GitHubClient, GitHubLoginSession, GitHubOAuthErrorKind,
        GitHubWebOAuthClient,
    },
    storage::secrets::{account_secret_key, SecretKind},
};

use super::{
    account_session::mount_active_account_into_state,
    oauth_callback::{
        accept_github_callback, github_callback_url_for_port, write_html_response,
        GitHubCallbackError, GitHubCallbackQuery,
    },
    oauth_config::{embedded_github_oauth_config, EmbeddedGitHubOAuthConfig},
    GitHubLoginPayload,
};

const GITHUB_AUTHORIZE_ENDPOINT: &str = "https://github.com/login/oauth/authorize";
const GITHUB_TOKEN_ENDPOINT: &str = "https://github.com/login/oauth/access_token";
const GITHUB_API_BASE: &str = "https://api.github.com/";

pub(super) async fn github_login_payload(
    app: &AppHandle,
    state: &AppState,
) -> Result<GitHubLoginPayload, CommandError> {
    let credentials = embedded_github_oauth_config().ok_or_else(github_login_unavailable)?;
    let app_data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| github_login_storage())?;
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .map_err(|_| github_login_callback())?;

    github_login_payload_with_dependencies(
        state,
        &app_data_dir,
        credentials,
        listener,
        Url::parse(GITHUB_AUTHORIZE_ENDPOINT).expect("default GitHub authorize URL is valid"),
        Url::parse(GITHUB_TOKEN_ENDPOINT).expect("default GitHub token URL is valid"),
        Url::parse(GITHUB_API_BASE).expect("default GitHub API base URL is valid"),
        |authorize_url| {
            app.opener()
                .open_url(authorize_url.as_str(), None::<&str>)
                .map_err(|_| AppError::Config("open GitHub authorization page".to_string()))
        },
    )
    .await
}

#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub async fn github_login_payload_with_dependencies<F>(
    state: &AppState,
    app_data_dir: &Path,
    credentials: EmbeddedGitHubOAuthConfig,
    listener: TcpListener,
    authorize_endpoint: Url,
    token_endpoint: Url,
    github_api_base: Url,
    open_browser: F,
) -> Result<GitHubLoginPayload, CommandError>
where
    F: FnOnce(&Url) -> AppResult<()>,
{
    let _login_guard = state
        .try_begin_github_login()
        .ok_or_else(github_login_in_progress)?;
    let callback_port = listener
        .local_addr()
        .map_err(|_| github_login_callback())?
        .port();
    let callback_url = github_callback_url_for_port(callback_port);
    let oauth_client = GitHubWebOAuthClient::with_endpoint_urls(
        credentials.client_id.to_owned(),
        credentials.client_secret.to_owned(),
        callback_url,
        authorize_endpoint,
        token_endpoint,
    );
    let login_session = create_login_session();
    let authorize_url =
        oauth_client.authorize_url(&login_session.state, &login_session.code_challenge);
    open_browser(&authorize_url).map_err(|_| github_login_browser())?;

    let (mut stream, callback) = accept_github_callback(listener)
        .await
        .map_err(callback_command_error)?;
    let accept_language = callback.accept_language.clone();
    let result = finish_github_login_callback(
        state,
        app_data_dir,
        &oauth_client,
        login_session,
        callback,
        github_api_base,
    )
    .await;
    if let Err(error) = &result {
        eprintln!("GitHub OAuth login failed with kind: {}", error.kind);
    }
    let _ = write_html_response(&mut stream, result.is_ok(), accept_language.as_deref()).await;
    result
}

async fn finish_github_login_callback(
    state: &AppState,
    app_data_dir: &Path,
    oauth_client: &GitHubWebOAuthClient,
    login_session: GitHubLoginSession,
    callback: GitHubCallbackQuery,
    github_api_base: Url,
) -> Result<GitHubLoginPayload, CommandError> {
    let callback_state = callback
        .state
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(github_login_failed)?;
    if callback_state != login_session.state {
        return Err(github_login_failed());
    }
    match callback.error.as_deref() {
        Some("access_denied") => return Err(github_login_denied()),
        Some(_) => return Err(github_login_failed()),
        None => {}
    }
    let code = callback
        .code
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(github_login_failed)?;

    let access_token = match oauth_client
        .exchange_code(&code, &login_session.code_verifier)
        .await
    {
        Ok(access_token) => access_token,
        Err(error) => {
            eprintln!(
                "GitHub OAuth login failed during token exchange: {:?}",
                error.kind()
            );
            return Err(match error.kind() {
                GitHubOAuthErrorKind::Transport => github_login_network(),
                GitHubOAuthErrorKind::Http
                | GitHubOAuthErrorKind::ResponseTooLarge
                | GitHubOAuthErrorKind::MalformedResponse => github_login_failed(),
            });
        }
    };

    persist_and_mount_github_session(
        state,
        app_data_dir,
        access_token.access_token,
        github_api_base,
    )
    .await
}

async fn persist_and_mount_github_session(
    state: &AppState,
    app_data_dir: &Path,
    token: String,
    github_api_base: Url,
) -> Result<GitHubLoginPayload, CommandError> {
    let client = GitHubClient::with_base_url(token, github_api_base);
    let user = client.fetch_current_user().await.map_err(|_| {
        command_error(
            "github_login_network",
            "Could not verify the GitHub account.",
        )
    })?;
    let adopt_account_id = state
        .controller_db
        .current_account()
        .await
        .map_err(|_| github_login_storage())?
        .filter(|account| account.github_user_id == 0)
        .map(|account| account.id);
    let existing_account_id = state
        .controller_db
        .account_by_github_user_id(user.id)
        .await
        .map_err(|_| github_login_storage())?
        .map(|account| account.id)
        .or(adopt_account_id);
    let prior_account_secret = match existing_account_id {
        Some(account_id) => Some((
            account_id,
            read_account_secret(state, account_id).map_err(|_| github_login_storage())?,
        )),
        None => None,
    };

    let account_id = state
        .controller_db
        .upsert_account_identity_with_adoption(
            user.id,
            &user.login,
            client.token(),
            adopt_account_id,
        )
        .await
        .map_err(|_| github_login_storage())?;
    let session_snapshot = match state
        .controller_db
        .activate_github_session(account_id, client.token(), state.secret_store.as_ref())
        .await
    {
        Ok(snapshot) => snapshot,
        Err(_) => {
            restore_target_account_secret(state, account_id, prior_account_secret.as_ref())?;
            return Err(github_login_storage());
        }
    };

    if mount_active_account_into_state(state, app_data_dir)
        .await
        .is_err()
    {
        let session_restored = state
            .controller_db
            .restore_github_session(session_snapshot, state.secret_store.as_ref())
            .await
            .is_ok();
        let account_restored =
            restore_target_account_secret(state, account_id, prior_account_secret.as_ref()).is_ok();
        if !(session_restored && account_restored) {
            return Err(command_error(
                "github_login_storage",
                "GitHub sign-in storage recovery failed.",
            ));
        }
        return Err(github_login_storage());
    }

    Ok(GitHubLoginPayload {
        github_login: user.login,
    })
}

fn read_account_secret(state: &AppState, account_id: i64) -> AppResult<Option<String>> {
    state
        .secret_store
        .get_secret(&account_secret_key(account_id, SecretKind::GithubToken))
}

fn restore_target_account_secret(
    state: &AppState,
    account_id: i64,
    prior: Option<&(i64, Option<String>)>,
) -> Result<(), CommandError> {
    let previous = prior
        .filter(|(previous_account_id, _)| *previous_account_id == account_id)
        .and_then(|(_, secret)| secret.as_deref());
    let key = account_secret_key(account_id, SecretKind::GithubToken);
    let write_result = match previous {
        Some(secret) => state.secret_store.set_secret(&key, secret),
        None => state.secret_store.delete_secret(&key),
    };
    if write_result.is_err() {
        return Err(github_login_storage());
    }
    let restored = state
        .secret_store
        .get_secret(&key)
        .map_err(|_| github_login_storage())?;
    if restored.as_deref() != previous {
        return Err(github_login_storage());
    }
    Ok(())
}

fn callback_command_error(error: GitHubCallbackError) -> CommandError {
    match error {
        GitHubCallbackError::Timeout => github_login_timeout(),
        GitHubCallbackError::Invalid | GitHubCallbackError::Io => github_login_callback(),
    }
}

fn github_login_unavailable() -> CommandError {
    command_error(
        "github_login_unavailable",
        "GitHub sign-in is unavailable in this build.",
    )
}

fn github_login_in_progress() -> CommandError {
    command_error(
        "github_login_in_progress",
        "GitHub sign-in is already in progress.",
    )
}

fn github_login_browser() -> CommandError {
    command_error(
        "github_login_browser",
        "Could not open the GitHub sign-in page.",
    )
}

fn github_login_callback() -> CommandError {
    command_error(
        "github_login_callback",
        "Could not receive the GitHub sign-in callback.",
    )
}

fn github_login_timeout() -> CommandError {
    command_error(
        "github_login_timeout",
        "GitHub sign-in timed out. Start sign-in again.",
    )
}

fn github_login_denied() -> CommandError {
    command_error("github_login_denied", "GitHub authorization was denied.")
}

fn github_login_network() -> CommandError {
    command_error(
        "github_login_network",
        "Could not connect to GitHub. Check the network and try again.",
    )
}

fn github_login_storage() -> CommandError {
    command_error(
        "github_login_storage",
        "GitHub sign-in credentials could not be stored.",
    )
}

fn github_login_failed() -> CommandError {
    command_error(
        "github_login_failed",
        "GitHub sign-in could not be completed. Start sign-in again.",
    )
}

fn command_error(kind: &str, message: &str) -> CommandError {
    CommandError {
        kind: kind.to_string(),
        message: message.to_string(),
    }
}
