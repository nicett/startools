use std::time::Duration;

pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
pub const GITHUB_REQUEST_TIMEOUT: Duration = Duration::from_secs(60);
pub const OAUTH_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
pub const AI_REQUEST_TIMEOUT: Duration = Duration::from_secs(300);
pub const EMBEDDING_REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

pub fn build_bounded_http_client(
    user_agent: Option<&str>,
    connect_timeout: Duration,
    request_timeout: Duration,
) -> reqwest::Result<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(request_timeout);
    if let Some(user_agent) = user_agent {
        builder = builder.user_agent(user_agent);
    }
    builder.build()
}
