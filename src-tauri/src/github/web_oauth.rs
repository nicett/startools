use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use reqwest::header::ACCEPT;
use sha2::{Digest, Sha256};
use url::Url;
use uuid::Uuid;

use crate::http_client::{DEFAULT_CONNECT_TIMEOUT, OAUTH_REQUEST_TIMEOUT};

use super::{GitHubAccessToken, GitHubOAuthError, GitHubOAuthErrorKind};

const DEFAULT_AUTHORIZE_URL: &str = "https://github.com/login/oauth/authorize";
const DEFAULT_ACCESS_TOKEN_URL: &str = "https://github.com/login/oauth/access_token";
const MAX_OAUTH_RESPONSE_BYTES: usize = 64 * 1024;

const TRANSPORT_MESSAGE: &str = "Could not connect to GitHub";
const HTTP_MESSAGE: &str = "GitHub returned an unsuccessful response";
const RESPONSE_TOO_LARGE_MESSAGE: &str = "GitHub returned an oversized response";
const MALFORMED_RESPONSE_MESSAGE: &str = "GitHub returned an invalid response";

pub struct GitHubWebOAuthClient {
    client_id: String,
    client_secret: String,
    redirect_uri: String,
    authorize_url: Url,
    access_token_url: Url,
    http: reqwest::Client,
}

impl std::fmt::Debug for GitHubWebOAuthClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GitHubWebOAuthClient")
            .field("client_id", &self.client_id)
            .field("client_secret", &"<redacted>")
            .field("redirect_uri", &self.redirect_uri)
            .field("authorize_url", &self.authorize_url)
            .field("access_token_url", &self.access_token_url)
            .finish_non_exhaustive()
    }
}

pub struct GitHubLoginSession {
    pub state: String,
    pub code_verifier: String,
    pub code_challenge: String,
}

impl std::fmt::Debug for GitHubLoginSession {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GitHubLoginSession")
            .field("state", &"<redacted>")
            .field("code_verifier", &"<redacted>")
            .field("code_challenge", &"<redacted>")
            .finish()
    }
}

impl GitHubWebOAuthClient {
    pub fn new(client_id: String, client_secret: String, redirect_uri: String) -> Self {
        Self::with_endpoint_urls(
            client_id,
            client_secret,
            redirect_uri,
            Url::parse(DEFAULT_AUTHORIZE_URL).expect("default GitHub authorize URL is valid"),
            Url::parse(DEFAULT_ACCESS_TOKEN_URL).expect("default GitHub access-token URL is valid"),
        )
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

    pub fn authorize_url(&self, state: &str, code_challenge: &str) -> Url {
        let mut url = self.authorize_url.clone();
        url.query_pairs_mut()
            .append_pair("client_id", &self.client_id)
            .append_pair("redirect_uri", &self.redirect_uri)
            .append_pair("scope", "read:user user:email")
            .append_pair("state", state)
            .append_pair("code_challenge", code_challenge)
            .append_pair("code_challenge_method", "S256");
        url
    }

    pub fn exchange_request(
        &self,
        code: &str,
        verifier: &str,
    ) -> Result<reqwest::Request, GitHubOAuthError> {
        self.http
            .post(self.access_token_url.clone())
            .header(ACCEPT, "application/json")
            .form(&[
                ("client_id", self.client_id.as_str()),
                ("client_secret", self.client_secret.as_str()),
                ("code", code),
                ("redirect_uri", self.redirect_uri.as_str()),
                ("code_verifier", verifier),
            ])
            .build()
            .map_err(|_| transport_error())
    }

    pub async fn exchange_code(
        &self,
        code: &str,
        verifier: &str,
    ) -> Result<GitHubAccessToken, GitHubOAuthError> {
        let response = self
            .http
            .execute(self.exchange_request(code, verifier)?)
            .await
            .map_err(|_| transport_error())?;
        if !response.status().is_success() {
            return Err(http_error());
        }

        let (_, body) = read_response(response).await?;

        parse_access_token(&body)
    }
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

pub fn pkce_code_challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

async fn read_response(
    mut response: reqwest::Response,
) -> Result<(reqwest::StatusCode, Vec<u8>), GitHubOAuthError> {
    let status = response.status();
    if response
        .content_length()
        .is_some_and(|length| length > MAX_OAUTH_RESPONSE_BYTES as u64)
    {
        return Err(response_too_large_error());
    }

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| transport_error())? {
        if chunk.len() > MAX_OAUTH_RESPONSE_BYTES.saturating_sub(body.len()) {
            return Err(response_too_large_error());
        }
        body.extend_from_slice(&chunk);
    }
    Ok((status, body))
}

fn parse_access_token(body: &[u8]) -> Result<GitHubAccessToken, GitHubOAuthError> {
    let serde_json::Value::Object(mut fields) =
        serde_json::from_slice(body).map_err(|_| malformed_response_error())?
    else {
        return Err(malformed_response_error());
    };

    if fields.contains_key("error") {
        return Err(malformed_response_error());
    }

    let access_token = validated_required_field(&mut fields, "access_token")?;
    let token_type = validated_required_field(&mut fields, "token_type")?;
    let scope = validated_required_field(&mut fields, "scope")?;
    if !token_type.eq_ignore_ascii_case("bearer") {
        return Err(malformed_response_error());
    }

    Ok(GitHubAccessToken {
        access_token,
        token_type,
        scope,
    })
}

fn validated_required_field(
    fields: &mut serde_json::Map<String, serde_json::Value>,
    name: &str,
) -> Result<String, GitHubOAuthError> {
    let Some(serde_json::Value::String(value)) = fields.remove(name) else {
        return Err(malformed_response_error());
    };
    if value.is_empty() || value != value.trim() {
        return Err(malformed_response_error());
    }
    Ok(value)
}

fn oauth_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(DEFAULT_CONNECT_TIMEOUT)
        .timeout(OAUTH_REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("bounded GitHub OAuth HTTP client configuration is valid")
}

fn transport_error() -> GitHubOAuthError {
    GitHubOAuthError::new(GitHubOAuthErrorKind::Transport, TRANSPORT_MESSAGE)
}

fn http_error() -> GitHubOAuthError {
    GitHubOAuthError::new(GitHubOAuthErrorKind::Http, HTTP_MESSAGE)
}

fn response_too_large_error() -> GitHubOAuthError {
    GitHubOAuthError::new(
        GitHubOAuthErrorKind::ResponseTooLarge,
        RESPONSE_TOO_LARGE_MESSAGE,
    )
}

fn malformed_response_error() -> GitHubOAuthError {
    GitHubOAuthError::new(
        GitHubOAuthErrorKind::MalformedResponse,
        MALFORMED_RESPONSE_MESSAGE,
    )
}
