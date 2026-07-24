use reqwest::header::{ACCEPT, USER_AGENT};
use url::Url;

use crate::{
    error::{AppError, AppResult},
    http_client::{build_bounded_http_client, DEFAULT_CONNECT_TIMEOUT, GITHUB_REQUEST_TIMEOUT},
};

use super::{GitHubAuthenticatedUser, GitHubRepository, GitHubStarredRepository};

#[derive(Clone)]
pub struct GitHubClient {
    token: String,
    http: reqwest::Client,
    api_base: Url,
}

impl GitHubClient {
    pub fn new(token: String) -> Self {
        let api_base = Url::parse("https://api.github.com").expect("GitHub API base URL is valid");
        Self::with_base_url(token, api_base)
    }

    pub fn with_base_url(token: String, mut api_base: Url) -> Self {
        if !api_base.path().ends_with('/') {
            let path = format!("{}/", api_base.path());
            api_base.set_path(&path);
        }
        api_base.set_query(None);
        api_base.set_fragment(None);

        Self {
            token,
            http: build_bounded_http_client(None, DEFAULT_CONNECT_TIMEOUT, GITHUB_REQUEST_TIMEOUT)
                .expect("bounded GitHub HTTP client configuration is valid"),
            api_base,
        }
    }

    pub fn starred_request(&self, page: u32) -> AppResult<reqwest::Request> {
        let mut url = self
            .api_base
            .join("user/starred")
            .map_err(|err| AppError::GitHub(err.to_string()))?;
        url.query_pairs_mut()
            .append_pair("per_page", "100")
            .append_pair("page", &page.to_string());

        self.http
            .get(url)
            .header(ACCEPT, "application/vnd.github.star+json")
            .header(USER_AGENT, "startools")
            .bearer_auth(&self.token)
            .build()
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub fn current_user_request(&self) -> AppResult<reqwest::Request> {
        let url = self
            .api_base
            .join("user")
            .map_err(|err| AppError::GitHub(err.to_string()))?;

        self.http
            .get(url)
            .header(ACCEPT, "application/vnd.github+json")
            .header(USER_AGENT, "startools")
            .bearer_auth(&self.token)
            .build()
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub fn repository_request(&self, full_name: &str) -> AppResult<reqwest::Request> {
        let path = format!("repos/{full_name}");
        let url = self
            .api_base
            .join(&path)
            .map_err(|err| AppError::GitHub(err.to_string()))?;

        self.http
            .get(url)
            .header(ACCEPT, "application/vnd.github+json")
            .header(USER_AGENT, "startools")
            .bearer_auth(&self.token)
            .build()
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub fn token(&self) -> &str {
        &self.token
    }

    pub async fn fetch_starred_page(&self, page: u32) -> AppResult<Vec<GitHubStarredRepository>> {
        let request = self.starred_request(page)?;
        let response = self
            .http
            .execute(request)
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))?;
        let status = response.status();

        if !status.is_success() {
            let body = response
                .text()
                .await
                .map_err(|err| AppError::GitHub(err.to_string()))?;
            let snippet = sanitized_error_snippet(&body, &self.token);
            let message = if snippet.is_empty() {
                format!("GitHub API request failed with status {status}")
            } else {
                format!("GitHub API request failed with status {status}: {snippet}")
            };
            return Err(AppError::GitHub(message));
        }

        response
            .json::<Vec<GitHubStarredRepository>>()
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub async fn fetch_current_user(&self) -> AppResult<GitHubAuthenticatedUser> {
        let request = self.current_user_request()?;
        let response = self
            .http
            .execute(request)
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))?;
        let status = response.status();

        if !status.is_success() {
            let body = response
                .text()
                .await
                .map_err(|err| AppError::GitHub(err.to_string()))?;
            let snippet = sanitized_error_snippet(&body, &self.token);
            let message = if snippet.is_empty() {
                format!("GitHub API request failed with status {status}")
            } else {
                format!("GitHub API request failed with status {status}: {snippet}")
            };
            return Err(AppError::GitHub(message));
        }

        response
            .json::<GitHubAuthenticatedUser>()
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub async fn fetch_repository(&self, full_name: &str) -> AppResult<GitHubRepository> {
        let request = self.repository_request(full_name)?;
        let response = self
            .http
            .execute(request)
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))?;
        let status = response.status();

        if !status.is_success() {
            let body = response
                .text()
                .await
                .map_err(|err| AppError::GitHub(err.to_string()))?;
            let snippet = sanitized_error_snippet(&body, &self.token);
            let message = if snippet.is_empty() {
                format!("GitHub API request failed with status {status}")
            } else {
                format!("GitHub API request failed with status {status}: {snippet}")
            };
            return Err(AppError::GitHub(message));
        }

        response
            .json::<GitHubRepository>()
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))
    }
}

fn sanitized_error_snippet(body: &str, token: &str) -> String {
    const MAX_SNIPPET_CHARS: usize = 160;

    let message = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| {
            value
                .get("message")
                .and_then(|message| message.as_str())
                .map(str::to_string)
        })
        .unwrap_or_else(|| body.to_string());
    let redacted = if token.is_empty() {
        message
    } else {
        message.replace(token, "<redacted>")
    };
    let normalized = redacted.split_whitespace().collect::<Vec<_>>().join(" ");

    bounded(&normalized, MAX_SNIPPET_CHARS)
}

fn bounded(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.to_string();
    }

    let mut output = value.chars().take(max_chars).collect::<String>();
    output.push_str("...");
    output
}
