use crate::storage::AppSettings;

use super::non_empty;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EmbeddedGitHubOAuthConfig {
    pub(super) client_id: Option<&'static str>,
    pub(super) client_secret: Option<&'static str>,
}

pub(super) fn embedded_github_oauth_config() -> EmbeddedGitHubOAuthConfig {
    EmbeddedGitHubOAuthConfig {
        client_id: non_empty(option_env!("STARTOOLS_GITHUB_CLIENT_ID")),
        client_secret: non_empty(option_env!("STARTOOLS_GITHUB_CLIENT_SECRET")),
    }
}

pub(super) fn resolve_github_oauth_credentials(
    settings: Option<AppSettings>,
    embedded: EmbeddedGitHubOAuthConfig,
) -> Option<(String, String)> {
    if let (Some(client_id), Some(client_secret)) = (embedded.client_id, embedded.client_secret) {
        return Some((client_id.to_string(), client_secret.to_string()));
    }

    let settings = settings?;
    let client_id = non_empty(settings.github_client_id.as_deref())?;
    let client_secret = non_empty(settings.github_client_secret.as_deref())?;

    Some((client_id.to_string(), client_secret.to_string()))
}
