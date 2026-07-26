mod client;
mod models;
mod supervisor;
mod sync;
mod web_oauth;

pub use client::GitHubClient;
pub use models::{
    GitHubAccessToken, GitHubAuthenticatedUser, GitHubLicense, GitHubOAuthError,
    GitHubOAuthErrorKind, GitHubOwner, GitHubRepository, GitHubStarredRepository,
};
pub use supervisor::{SyncRequestResult, SyncSupervisor};
pub use sync::{sync_starred_repositories, SyncStarsResult};
pub use web_oauth::{
    create_login_session, pkce_code_challenge, GitHubLoginSession, GitHubWebOAuthClient,
};
