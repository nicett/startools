use base64::Engine;
use reqwest::header::ACCEPT;
use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;

use crate::{
    error::{AppError, AppResult},
    http_client::{build_bounded_http_client, DEFAULT_CONNECT_TIMEOUT, OAUTH_REQUEST_TIMEOUT},
};

use super::GitHubAccessToken;

const DEFAULT_AUTHORIZE_URL: &str = "https://github.com/login/oauth/authorize";
const DEFAULT_ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";

#[derive(Debug, Clone)]
pub struct GitHubOAuthClient {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    authorize_url: Url,
    access_token_url: Url,
    http: reqwest::Client,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitHubLoginSession {
    pub state: String,
    pub code_verifier: String,
    pub code_challenge: String,
}

impl GitHubOAuthClient {
    pub fn new(client_id: String, client_secret: String, redirect_uri: String) -> Self {
        Self {
            client_id,
            client_secret,
            redirect_uri,
            authorize_url: Url::parse(DEFAULT_AUTHORIZE_URL)
                .expect("default GitHub authorize URL is valid"),
            access_token_url: Url::parse(DEFAULT_ACCESS_TOKEN_URL)
                .expect("default GitHub access token URL is valid"),
            http: oauth_http_client(),
        }
    }

    #[doc(hidden)]
    pub fn with_endpoint_urls(
        client_id: String,
        client_secret: String,
        redirect_uri: String,
        authorize_url: Url,
        access_token_url: Url,
    ) -> Self {
        Self {
            client_id,
            client_secret,
            redirect_uri,
            authorize_url,
            access_token_url,
            http: oauth_http_client(),
        }
    }

    pub fn authorize_url(&self, state: &str, code_challenge: &str) -> AppResult<Url> {
        let mut url = self.authorize_url.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("scope", "read:user user:email")
            .append_pair("state", state)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");
        Ok(url)
    }

    pub fn exchange_request(&self, code: &str, code_verifier: &str) -> AppResult<reqwest::Request> {
        self.http
            .post(self.access_token_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("code", code),
                ("redirect_uri", self.redirect_uri.as_str()),
                ("code_verifier", code_verifier),
            ])
            .build()
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        code_verifier: &str,
    ) -> AppResult<GitHubAccessToken> {
        let request = self.exchange_request(code, code_verifier)?;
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
            let message = redact_secret(&body, &self.client_secret);
            return Err(AppError::GitHub(format!(
                "GitHub OAuth token exchange failed with status {status}: {message}"
            )));
        }

        response
            .json::<GitHubAccessToken>()
            .await
            .map_err(|err| AppError::GitHub(err.to_string()))
    }

    pub fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }
}

fn oauth_http_client() -> reqwest::Client {
    build_bounded_http_client(None, DEFAULT_CONNECT_TIMEOUT, OAUTH_REQUEST_TIMEOUT)
        .expect("bounded GitHub OAuth HTTP client configuration is valid")
}

pub fn create_login_session() -> GitHubLoginSession {
    let state = Uuid::new_v4().simple().to_string();
    let code_verifier = format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
    let code_challenge = pkce_code_challenge(&code_verifier);

    GitHubLoginSession {
        state,
        code_verifier,
        code_challenge,
    }
}

pub fn pkce_code_challenge(code_verifier: &str) -> String {
    let digest = Sha256::digest(code_verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest)
}

fn redact_secret(message: &str, client_secret: &str) -> String {
    if client_secret.is_empty() {
        return message.to_string();
    }

    message.replace(client_secret, "<redacted>")
}
