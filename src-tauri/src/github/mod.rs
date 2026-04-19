mod client;
mod models;
mod oauth;
mod sync;

pub use client::GitHubClient;
pub use models::{
    GitHubAccessToken, GitHubAuthenticatedUser, GitHubLicense, GitHubOwner, GitHubRepository,
    GitHubStarredRepository,
};
pub use oauth::{create_login_session, pkce_code_challenge, GitHubLoginSession, GitHubOAuthClient};
pub use sync::{sync_starred_repositories, SyncStarsResult};
