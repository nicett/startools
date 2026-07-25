use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubOwner {
    pub login: String,
    #[serde(rename = "type")]
    pub owner_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubLicense {
    pub spdx_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubRepository {
    pub id: i64,
    pub name: String,
    pub full_name: String,
    pub owner: GitHubOwner,
    pub description: Option<String>,
    pub language: Option<String>,
    pub stargazers_count: i64,
    pub forks_count: i64,
    pub watchers_count: i64,
    pub html_url: String,
    pub visibility: Option<String>,
    pub archived: Option<bool>,
    pub disabled: Option<bool>,
    pub fork: Option<bool>,
    pub default_branch: Option<String>,
    pub homepage: Option<String>,
    pub open_issues_count: Option<i64>,
    pub size: Option<i64>,
    pub has_issues: Option<bool>,
    pub has_discussions: Option<bool>,
    pub has_wiki: Option<bool>,
    pub has_pages: Option<bool>,
    #[serde(default)]
    pub topics: Vec<String>,
    pub license: Option<GitHubLicense>,
    pub created_at: String,
    pub updated_at: String,
    pub pushed_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubStarredRepository {
    pub starred_at: String,
    pub repo: GitHubRepository,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubAuthenticatedUser {
    pub id: i64,
    pub login: String,
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubAccessToken {
    pub access_token: String,
    pub token_type: String,
    pub scope: String,
}

impl std::fmt::Debug for GitHubAccessToken {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GitHubAccessToken")
            .field("credential", &"<redacted>")
            .field("token_type", &self.token_type)
            .field("scope", &self.scope)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Deserialize)]
pub struct GitHubDeviceCode {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "default_device_poll_interval")]
    pub interval: u64,
}

impl std::fmt::Debug for GitHubDeviceCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GitHubDeviceCode")
            .field("credentials", &"<redacted>")
            .field("verification_uri", &self.verification_uri)
            .field("expires_in", &self.expires_in)
            .field("interval", &self.interval)
            .finish()
    }
}

fn default_device_poll_interval() -> u64 {
    5
}

#[derive(Clone, PartialEq, Eq)]
pub enum GitHubDeviceTokenPoll {
    Pending,
    SlowDown,
    Authorized(GitHubAccessToken),
}

impl std::fmt::Debug for GitHubDeviceTokenPoll {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pending => formatter.write_str("Pending"),
            Self::SlowDown => formatter.write_str("SlowDown"),
            Self::Authorized(token) => formatter.debug_tuple("Authorized").field(token).finish(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubDeviceFlowErrorKind {
    Expired,
    AccessDenied,
    DeviceFlowDisabled,
    InvalidClient,
    Transport,
    Http,
    ResponseTooLarge,
    MalformedResponse,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubDeviceFlowError {
    kind: GitHubDeviceFlowErrorKind,
    safe_message: &'static str,
}

impl GitHubDeviceFlowError {
    pub(crate) fn new(kind: GitHubDeviceFlowErrorKind, safe_message: &'static str) -> Self {
        Self { kind, safe_message }
    }

    pub fn kind(&self) -> GitHubDeviceFlowErrorKind {
        self.kind
    }

    pub fn safe_message(&self) -> &'static str {
        self.safe_message
    }
}

impl std::fmt::Display for GitHubDeviceFlowError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.safe_message)
    }
}

impl std::error::Error for GitHubDeviceFlowError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitHubOAuthErrorKind {
    Transport,
    Http,
    ResponseTooLarge,
    MalformedResponse,
}

#[derive(Clone, PartialEq, Eq)]
pub struct GitHubOAuthError {
    kind: GitHubOAuthErrorKind,
}

impl GitHubOAuthError {
    pub fn new(kind: GitHubOAuthErrorKind) -> Self {
        Self { kind }
    }

    pub fn kind(&self) -> GitHubOAuthErrorKind {
        self.kind
    }

    pub fn safe_message(&self) -> &'static str {
        match self.kind {
            GitHubOAuthErrorKind::Transport => "Could not connect to GitHub",
            GitHubOAuthErrorKind::Http => "GitHub returned an unsuccessful response",
            GitHubOAuthErrorKind::ResponseTooLarge => "GitHub returned an oversized response",
            GitHubOAuthErrorKind::MalformedResponse => "GitHub returned an invalid response",
        }
    }
}

impl std::fmt::Debug for GitHubOAuthError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GitHubOAuthError")
            .field("kind", &self.kind)
            .field("message", &self.safe_message())
            .finish()
    }
}

impl std::fmt::Display for GitHubOAuthError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.safe_message())
    }
}

impl std::error::Error for GitHubOAuthError {}
