mod client;
mod device_login;
mod models;
mod oauth;
mod supervisor;
mod sync;
mod web_oauth;

pub use client::GitHubClient;
#[allow(unused_imports)]
pub(crate) use device_login::GitHubPollWaitOutcome;
pub use device_login::{GitHubDeviceLoginStore, PendingGitHubLogin};
pub use models::{
    GitHubAccessToken, GitHubAuthenticatedUser, GitHubDeviceCode, GitHubDeviceFlowError,
    GitHubDeviceFlowErrorKind, GitHubDeviceTokenPoll, GitHubLicense, GitHubOAuthError,
    GitHubOAuthErrorKind, GitHubOwner, GitHubRepository, GitHubStarredRepository,
};
pub use oauth::GitHubOAuthClient;
pub use supervisor::{SyncRequestResult, SyncSupervisor};
pub use sync::{sync_starred_repositories, SyncStarsResult};
pub use web_oauth::{
    create_login_session, pkce_code_challenge, GitHubLoginSession, GitHubWebOAuthClient,
};
