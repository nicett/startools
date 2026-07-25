use std::fmt;

include!(concat!(env!("OUT_DIR"), "/github_oauth_config.rs"));

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct EmbeddedGitHubOAuthConfig {
    pub(super) client_id: &'static str,
    pub(super) client_secret: &'static str,
}

impl fmt::Debug for EmbeddedGitHubOAuthConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("EmbeddedGitHubOAuthConfig")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .finish()
    }
}

pub(super) const OFFICIAL_GITHUB_CLIENT_ID: &str = "Ov23li6lfP9lDSfpnrLW";

pub(super) fn embedded_github_oauth_config_from_pair(
    client_id: Option<&'static str>,
    client_secret: Option<&'static str>,
) -> Option<EmbeddedGitHubOAuthConfig> {
    match (client_id, client_secret) {
        (Some(client_id), Some(client_secret)) => Some(EmbeddedGitHubOAuthConfig {
            client_id,
            client_secret,
        }),
        _ => None,
    }
}

pub(super) fn embedded_github_oauth_config() -> Option<EmbeddedGitHubOAuthConfig> {
    embedded_github_oauth_config_from_pair(GITHUB_CLIENT_ID, GITHUB_CLIENT_SECRET)
}

pub(super) fn embedded_github_client_id() -> String {
    embedded_github_oauth_config()
        .map(|config| config.client_id.to_owned())
        .unwrap_or_else(|| OFFICIAL_GITHUB_CLIENT_ID.to_owned())
}
