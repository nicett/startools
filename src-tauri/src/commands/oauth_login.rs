use std::path::Path;

use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::{
    app_state::AppState,
    error::{AppError, AppResult, CommandError},
    github::{
        GitHubClient, GitHubDeviceFlowError, GitHubDeviceFlowErrorKind, GitHubDeviceTokenPoll,
        GitHubOAuthClient, GitHubPollWaitOutcome, PendingGitHubLogin,
    },
    storage::secrets::{account_secret_key, SecretKind},
};

use super::{
    account_session::mount_active_account_into_state, oauth_config::embedded_github_client_id,
    GitHubDeviceLoginCancelPayload, GitHubDeviceLoginStartPayload, GitHubLoginPayload,
};

pub(super) async fn start_github_login_payload(
    app: &AppHandle,
    state: &AppState,
) -> Result<GitHubDeviceLoginStartPayload, CommandError> {
    let client = GitHubOAuthClient::new(embedded_github_client_id());
    start_github_login_payload_with_client(state, &client, |verification_uri| {
        app.opener()
            .open_url(verification_uri.as_str(), None::<&str>)
            .map_err(|_| AppError::Config("open GitHub device authorization page".to_string()))
    })
    .await
}

#[doc(hidden)]
pub async fn start_github_login_payload_with_client<F>(
    state: &AppState,
    oauth_client: &GitHubOAuthClient,
    open_browser: F,
) -> Result<GitHubDeviceLoginStartPayload, CommandError>
where
    F: FnOnce(&Url) -> AppResult<()>,
{
    let _start_guard = state.github_device_logins().lock_start().await;
    if let Some(existing) = state.github_device_logins().active() {
        let browser_opened = open_browser(&existing.verification_uri).is_ok();
        return Ok(start_payload(&existing, browser_opened));
    }

    let code = oauth_client
        .request_device_code()
        .await
        .map_err(device_flow_command_error)?;
    let verification_uri = validate_github_verification_uri(&code.verification_uri)?;
    let pending = PendingGitHubLogin::from_device_code(code, verification_uri)
        .map_err(device_flow_command_error)?;
    state.github_device_logins().install(pending.clone());
    let browser_opened = open_browser(&pending.verification_uri).is_ok();
    Ok(start_payload(&pending, browser_opened))
}

pub(super) async fn complete_github_login_payload(
    app: &AppHandle,
    state: &AppState,
    session_id: &str,
) -> Result<GitHubLoginPayload, CommandError> {
    let app_data_dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| github_login_storage())?;
    let oauth_client = GitHubOAuthClient::new(embedded_github_client_id());
    let github_api_base =
        Url::parse("https://api.github.com/").expect("default GitHub API base URL is valid");
    complete_github_login_payload_with_clients(
        state,
        &app_data_dir,
        session_id,
        &oauth_client,
        github_api_base,
    )
    .await
}

#[doc(hidden)]
pub async fn complete_github_login_payload_with_clients(
    state: &AppState,
    app_data_dir: &Path,
    session_id: &str,
    oauth_client: &GitHubOAuthClient,
    github_api_base: Url,
) -> Result<GitHubLoginPayload, CommandError> {
    let pending = state
        .github_device_logins()
        .claim_for_completion(session_id)
        .ok_or_else(github_login_failed)?;

    let access_token = loop {
        match pending.wait_for_next_poll().await {
            GitHubPollWaitOutcome::Ready => {}
            GitHubPollWaitOutcome::Cancelled => return Err(github_login_cancelled()),
            GitHubPollWaitOutcome::Expired => {
                state.github_device_logins().remove(session_id);
                return Err(command_error(
                    "github_login_expired",
                    "GitHub device authorization expired. Start sign-in again.",
                ));
            }
        }

        match oauth_client.poll_access_token(&pending.device_code).await {
            Ok(GitHubDeviceTokenPoll::Pending) => {}
            Ok(GitHubDeviceTokenPoll::SlowDown) => {
                pending.increase_poll_interval_for_slow_down();
            }
            Ok(GitHubDeviceTokenPoll::Authorized(access_token)) => break access_token,
            Err(error) => {
                state.github_device_logins().remove(session_id);
                return Err(device_flow_command_error(error));
            }
        }
    };

    if pending.is_cancelled() || !state.github_device_logins().finish_completion(session_id) {
        return Err(github_login_cancelled());
    }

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

#[doc(hidden)]
pub fn cancel_github_login_payload(
    state: &AppState,
    session_id: &str,
) -> GitHubDeviceLoginCancelPayload {
    GitHubDeviceLoginCancelPayload {
        cancelled: state.github_device_logins().cancel(session_id),
    }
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

fn start_payload(
    pending: &PendingGitHubLogin,
    browser_opened: bool,
) -> GitHubDeviceLoginStartPayload {
    GitHubDeviceLoginStartPayload {
        session_id: pending.session_id.clone(),
        user_code: pending.user_code.clone(),
        verification_uri: pending.verification_uri.to_string(),
        expires_at_ts: pending.expires_at_ts,
        interval_seconds: pending.poll_interval().as_secs(),
        browser_opened,
    }
}

fn validate_github_verification_uri(value: &str) -> Result<Url, CommandError> {
    let parsed = Url::parse(value).map_err(|_| github_login_failed())?;
    let valid = parsed.scheme() == "https"
        && parsed.host_str() == Some("github.com")
        && parsed.path() == "/login/device"
        && parsed.username().is_empty()
        && parsed.password().is_none()
        && parsed.fragment().is_none();
    valid.then_some(parsed).ok_or_else(github_login_failed)
}

fn device_flow_command_error(error: GitHubDeviceFlowError) -> CommandError {
    match error.kind() {
        GitHubDeviceFlowErrorKind::Expired => command_error(
            "github_login_expired",
            "GitHub device authorization expired. Start sign-in again.",
        ),
        GitHubDeviceFlowErrorKind::AccessDenied => command_error(
            "github_login_denied",
            "GitHub device authorization was denied.",
        ),
        GitHubDeviceFlowErrorKind::DeviceFlowDisabled => command_error(
            "github_device_flow_disabled",
            "GitHub Device Flow is disabled for this OAuth application.",
        ),
        GitHubDeviceFlowErrorKind::InvalidClient => command_error(
            "github_invalid_client",
            "The GitHub OAuth client ID is invalid.",
        ),
        GitHubDeviceFlowErrorKind::Transport | GitHubDeviceFlowErrorKind::Http => command_error(
            "github_login_network",
            "Could not connect to GitHub. Check the network and try again.",
        ),
        GitHubDeviceFlowErrorKind::ResponseTooLarge
        | GitHubDeviceFlowErrorKind::MalformedResponse => github_login_failed(),
    }
}

fn github_login_failed() -> CommandError {
    command_error(
        "github_login_failed",
        "GitHub sign-in could not be completed. Start sign-in again.",
    )
}

fn github_login_cancelled() -> CommandError {
    command_error("github_login_cancelled", "GitHub sign-in was cancelled.")
}

fn github_login_storage() -> CommandError {
    command_error(
        "github_login_storage",
        "GitHub sign-in credentials could not be stored.",
    )
}

fn command_error(kind: &str, message: &str) -> CommandError {
    CommandError {
        kind: kind.to_string(),
        message: message.to_string(),
    }
}
