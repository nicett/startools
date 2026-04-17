use reqwest::header::{ACCEPT, USER_AGENT};
use url::Url;

use crate::error::{AppError, AppResult};

use super::GitHubRepository;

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

    pub fn with_base_url(token: String, api_base: Url) -> Self {
        Self {
            token,
            http: reqwest::Client::new(),
            api_base,
        }
    }

    pub fn starred_request(&self, page: u32) -> AppResult<reqwest::Request> {
        let mut url = self
            .api_base
            .join("/user/starred")
            .map_err(|err| AppError::GitHub(err.to_string()))?;
        url.query_pairs_mut()
            .append_pair("per_page", "100")
            .append_pair("page", &page.to_string());

        self.http
            .get(url)
            .header(ACCEPT, "application/vnd.github+json")
            .header(USER_AGENT, "startools")
            .bearer_auth(&self.token)
            .build()
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub async fn fetch_starred_page(&self, page: u32) -> AppResult<Vec<GitHubRepository>> {
        let request = self.starred_request(page)?;
        let response = self
            .http
            .execute(request)
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))?;
        let status = response.status();

        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            let message = if body.is_empty() {
                format!("GitHub API request failed with status {status}")
            } else {
                format!("GitHub API request failed with status {status}: {body}")
            };
            return Err(AppError::GitHub(message));
        }

        response
            .json::<Vec<GitHubRepository>>()
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))
    }
}
